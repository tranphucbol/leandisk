//! What the file system knows and `std` does not reach: a whole folder's entries with their sizes in
//! one call, how much of a file is its own rather than shared with its clones, and how much space
//! one volume of a container uses. Allowed `unsafe` for its libc calls (decision 008).

use std::cell::RefCell;
use std::ffi::{CStr, CString, OsStr};
use std::fs::File;
use std::io;
use std::mem::{offset_of, size_of};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `EF_MAY_SHARE_BLOCKS` from `<sys/stat.h>`: the file may share blocks with another file. Files on
/// the sealed System volume report a private size of 0 without it, so the size is only trusted
/// with it.
const EF_MAY_SHARE_BLOCKS: u64 = 0x1;
/// `EF_SHARES_ALL_BLOCKS` from `<sys/stat.h>`: every block of the file is shared with another file.
const EF_SHARES_ALL_BLOCKS: u64 = 0x40;
/// `SF_FIRMLINK` from `<sys/stat.h>`.
const SF_FIRMLINK: u32 = 0x0080_0000;
/// `ATTR_CMN_ERROR` from `<sys/attr.h>`.
const ATTR_CMN_ERROR: libc::attrgroup_t = 0x2000_0000;
/// `VREG`, `VDIR` and `VLNK` from `<sys/vnode.h>`.
const VREG: u32 = 1;
const VDIR: u32 = 2;
const VLNK: u32 = 5;

const COMMON: libc::attrgroup_t = libc::ATTR_CMN_NAME
    | libc::ATTR_CMN_DEVID
    | libc::ATTR_CMN_OBJTYPE
    | libc::ATTR_CMN_FLAGS
    | libc::ATTR_CMN_FILEID;
const OF_DIR: libc::attrgroup_t = libc::ATTR_DIR_MOUNTSTATUS | libc::ATTR_DIR_ALLOCSIZE;
const OF_FILE: libc::attrgroup_t = libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE;
/// With `FSOPT_ATTR_CMN_EXTENDED` the fork group carries the extended common attributes. The private
/// size is left out: asked of every file, it made a scan half as long again.
const EXTENDED: libc::attrgroup_t = libc::ATTR_CMNEXT_CLONEID | libc::ATTR_CMNEXT_EXT_FLAGS;

/// Indexes of the groups in getattrlist's `attribute_set_t`.
const COMMON_GROUP: usize = 0;
const DIR_GROUP: usize = 2;
const FILE_GROUP: usize = 3;
const FORK_GROUP: usize = 4;

/// Holds a few hundred entries; most folders have fewer, and larger buffers measured no faster.
const LIST_BYTES: usize = 64 * 1024;

thread_local! {
    /// Of `u64`, since the kernel starts each record on 8 bytes.
    static LIST: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// The start of a record from getattrlistbulk(2), all there is when the entry has an error.
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct Head {
    length: u32,
    returned: [libc::attrgroup_t; 5],
    error: u32,
    /// From this field to the name's first byte.
    name_offset: i32,
    /// Counts the name's NUL.
    name_length: u32,
}

/// A whole record: each attribute in bit order, packed to 4 bytes. `FSOPT_PACK_INVAL_ATTRS` keeps a
/// place for those the volume does not have.
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct Record {
    head: Head,
    device: i32,
    object_type: u32,
    flags: u32,
    inode: u64,
    /// The mount status of a folder, the link count of anything else.
    status_or_links: u32,
    allocated: libc::off_t,
    clone_id: u64,
    ext_flags: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Object {
    Dir,
    File,
    Link,
    Other,
}

#[derive(Debug)]
pub struct Item<'a> {
    pub name: &'a OsStr,
    pub object: Object,
    pub device: u64,
    pub inode: u64,
    pub links: u64,
    pub allocated: u64,
    /// `Some` when the file may share blocks; `None` when it shares none or the volume does not
    /// track clones (HFS+, exFAT, the sealed System volume).
    pub clone: Option<Clone>,
    /// The entry is a mount point or a firmlink, and the rest describes what it covers rather than
    /// what is reached through it, or the volume left something out. Only lstat has the answer.
    pub ask_lstat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clone {
    /// The same for a file and its unmodified clones; a modified clone gets an id of its own.
    pub id: u64,
    /// Every block is shared, as with a clone nobody has written to since, so none is private.
    pub shares_all: bool,
}

/// Calls `each` with every entry of `dir`, or with the name and error of one that could not be read.
/// One call returns many entries, where asking per file made a scan twice as long. `each` must not
/// call `list` itself. `dir` is read from its start only when just opened.
pub fn list(dir: &File, mut each: impl FnMut(&OsStr, io::Result<Item>)) -> io::Result<()> {
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_RETURNED_ATTRS | ATTR_CMN_ERROR | COMMON,
        volattr: 0,
        dirattr: OF_DIR,
        fileattr: OF_FILE,
        forkattr: EXTENDED,
    };
    LIST.with_borrow_mut(|buffer| {
        buffer.resize(LIST_BYTES / size_of::<u64>(), 0);
        loop {
            // SAFETY: `dir` is an open descriptor; `request` and `buffer` are live across the call,
            // and the size passed is `buffer`'s own, so the kernel writes only inside it.
            let count = unsafe {
                libc::getattrlistbulk(
                    dir.as_raw_fd(),
                    (&raw mut request).cast(),
                    buffer.as_mut_ptr().cast(),
                    LIST_BYTES,
                    u64::from(libc::FSOPT_PACK_INVAL_ATTRS | libc::FSOPT_ATTR_CMN_EXTENDED),
                )
            };
            if count < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            if count == 0 {
                return Ok(());
            }
            // SAFETY: `buffer` holds `LIST_BYTES` initialized bytes, any of which is a valid `u8`,
            // and is not written while `rest` borrows it.
            let mut rest =
                unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), LIST_BYTES) };
            for _ in 0..count {
                let (name, item, length) = parse(rest).ok_or_else(malformed)?;
                each(name, item);
                rest = rest.get(length..).ok_or_else(malformed)?;
            }
        }
    })
}

fn malformed() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "The folder's listing is malformed",
    )
}

/// The first record in `bytes` and its length, or `None` if it does not fit.
fn parse(bytes: &[u8]) -> Option<(&OsStr, io::Result<Item<'_>>, usize)> {
    let head: Head = read(bytes)?;
    let length = head.length as usize;
    let record = bytes
        .get(..length)
        .filter(|r| r.len() >= size_of::<Head>())?;
    let start = offset_of!(Head, name_offset).checked_add_signed(head.name_offset as isize)?;
    let name = record.get(start..start.checked_add(head.name_length as usize)?)?;
    let name = OsStr::from_bytes(CStr::from_bytes_until_nul(name).ok()?.to_bytes());
    if head.error != 0 {
        let err = io::Error::from_raw_os_error(head.error as i32);
        return Some((name, Err(err), length));
    }

    let r: Record = read(record)?;
    let object = match r.object_type {
        VREG => Object::File,
        VDIR => Object::Dir,
        VLNK => Object::Link,
        _ => Object::Other,
    };
    let has = |group: usize, wanted| head.returned[group] & wanted == wanted;
    let folder = object == Object::Dir;
    let complete = has(COMMON_GROUP, COMMON)
        && if folder {
            has(DIR_GROUP, OF_DIR)
        } else {
            has(FILE_GROUP, OF_FILE)
        };
    let elsewhere = folder && (r.status_or_links != 0 || r.flags & SF_FIRMLINK != 0);
    let item = Item {
        name,
        object,
        device: r.device as u64,
        inode: r.inode,
        links: u64::from(r.status_or_links),
        allocated: u64::try_from(r.allocated).unwrap_or(0),
        clone: (has(FORK_GROUP, EXTENDED) && r.ext_flags & EF_MAY_SHARE_BLOCKS != 0).then_some(
            Clone {
                id: r.clone_id,
                shares_all: r.ext_flags & EF_SHARES_ALL_BLOCKS != 0,
            },
        ),
        ask_lstat: !complete || elsewhere,
    };
    Some((name, Ok(item), length))
}

/// Implemented only for structs of integers, for which any bytes are a value.
trait Plain: Copy {}
impl Plain for Head {}
impl Plain for Record {}

fn read<T: Plain>(bytes: &[u8]) -> Option<T> {
    let bytes = bytes.get(..size_of::<T>())?;
    // SAFETY: `bytes` is exactly as long as `T`, any bytes are a valid `T` (`Plain`), and the read
    // does not need alignment.
    Some(unsafe { bytes.as_ptr().cast::<T>().read_unaligned() })
}

/// The buffer getattrlist(2) fills for the private size alone.
#[repr(C, packed(4))]
#[derive(Default)]
struct PrivateReply {
    length: u32,
    size: libc::off_t,
}

/// The bytes of the file `name` in `dir` that no clone or snapshot shares, freed as soon as it is
/// deleted. Asking relative to the open folder spares the kernel a full path lookup per file.
pub fn private_size(dir: &File, name: &OsStr) -> io::Result<u64> {
    let name = CString::new(name.as_bytes())?;
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: libc::ATTR_CMNEXT_PRIVATESIZE,
    };
    let mut reply = PrivateReply::default();
    // SAFETY: `dir` is an open descriptor and `name` is NUL-terminated, both live across the
    // call; `request` and `reply` are live locals, and the size passed is `reply`'s own, so the
    // kernel writes only inside it.
    let rc = unsafe {
        libc::getattrlistat(
            dir.as_raw_fd(),
            name.as_ptr(),
            (&raw mut request).cast(),
            (&raw mut reply).cast(),
            size_of::<PrivateReply>(),
            libc::c_ulong::from(libc::FSOPT_NOFOLLOW | libc::FSOPT_ATTR_CMN_EXTENDED),
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(u64::try_from(reply.size).unwrap_or(0))
}

/// The buffer getattrlist(2) fills for `SPACE`, each attribute in bit order.
#[repr(C, packed(4))]
#[derive(Default)]
struct SpaceReply {
    length: u32,
    total: libc::off_t,
    available: libc::off_t,
    used: libc::off_t,
}

const SPACE: libc::attrgroup_t =
    libc::ATTR_VOL_SIZE | libc::ATTR_VOL_SPACEAVAIL | libc::ATTR_VOL_SPACEUSED;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Space {
    pub total: u64,
    pub available: u64,
    pub used: u64,
}

/// Bytes the volume mounted at `mount` uses itself, the Used column of `df`. On APFS statfs gives
/// the whole container's blocks and free space, shared by every volume in it, so only the volume's
/// own attribute tells one volume apart. `mount` must be the volume's root.
pub fn volume_used(mount: &Path) -> io::Result<u64> {
    volume_space(mount).map(|s| s.used)
}

/// The size, free space and used space of the volume mounted at `mount`, its root.
pub fn volume_space(mount: &Path) -> io::Result<Space> {
    let mount = CString::new(mount.as_os_str().as_bytes())?;
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: libc::ATTR_VOL_INFO | SPACE,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut reply = SpaceReply::default();
    // SAFETY: `mount` is NUL-terminated and lives across the call; `request` and `reply` are live
    // locals, and the size passed is `reply`'s own, so the kernel writes only inside it.
    let rc = unsafe {
        libc::getattrlist(
            mount.as_ptr(),
            (&raw mut request).cast(),
            (&raw mut reply).cast(),
            size_of::<SpaceReply>(),
            0,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    let bytes = |n: libc::off_t| u64::try_from(n).unwrap_or(0);
    Ok(Space {
        total: bytes(reply.total),
        available: bytes(reply.available),
        used: bytes(reply.used),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::MetadataExt;
    use std::process::Command;

    fn clone_file(from: &Path, to: &Path) {
        let status = Command::new("cp")
            .arg("-c")
            .arg(from)
            .arg(to)
            .status()
            .unwrap();
        assert!(
            status.success(),
            "cp -c {} {}",
            from.display(),
            to.display()
        );
    }

    fn clone_of(file: &Path) -> Option<Clone> {
        let dir = File::open(file.parent().unwrap()).unwrap();
        let mut found = None;
        list(&dir, |name, item| {
            if Some(name) == file.file_name() {
                found = Some(item.unwrap().clone);
            }
        })
        .unwrap();
        found.unwrap()
    }

    #[test]
    fn given_a_plain_file_when_listed_then_it_shares_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("plain.bin");
        fs::write(&file, vec![1u8; 100_000]).unwrap();
        assert_eq!(clone_of(&file), None);
    }

    #[test]
    fn given_a_clone_when_listed_then_both_share_everything_under_one_id() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a.bin"), tmp.path().join("b.bin"));
        fs::write(&a, vec![2u8; 300_000]).unwrap();
        clone_file(&a, &b);

        let (ca, cb) = (clone_of(&a).unwrap(), clone_of(&b).unwrap());
        assert_eq!(ca.id, cb.id);
        assert!(ca.shares_all && cb.shares_all);
        let dir = File::open(tmp.path()).unwrap();
        for name in ["a.bin", "b.bin"] {
            assert_eq!(private_size(&dir, OsStr::new(name)).unwrap(), 0);
        }
    }

    fn assert_matches_lstat(root: &Path) {
        let mut seen = 0;
        list(&File::open(root).unwrap(), |name, item| {
            let item = item.unwrap();
            let meta = fs::symlink_metadata(root.join(name)).unwrap();
            let object = match meta.file_type() {
                t if t.is_dir() => Object::Dir,
                t if t.is_symlink() => Object::Link,
                _ => Object::File,
            };
            assert_eq!(item.object, object, "{name:?}");
            assert_eq!(item.allocated, meta.blocks() * 512, "{name:?}");
            assert_eq!((item.device, item.inode), (meta.dev(), meta.ino()));
            assert!(object == Object::Dir || item.links == meta.nlink());
            assert!(!item.ask_lstat, "{name:?}");
            seen += 1;
        })
        .unwrap();
        assert_eq!(seen, fs::read_dir(root).unwrap().count());
    }

    #[test]
    fn given_every_kind_of_entry_when_listed_then_each_matches_lstat() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join("folder")).unwrap();
        fs::write(root.join("empty"), b"").unwrap();
        fs::write(root.join("tên có dấu.bin"), vec![3u8; 70_000]).unwrap();
        fs::hard_link(root.join("tên có dấu.bin"), root.join("hard")).unwrap();
        std::os::unix::fs::symlink("nowhere", root.join("soft")).unwrap();
        let sparse = File::create(root.join("sparse")).unwrap();
        sparse.set_len(50_000_000).unwrap();
        // More than one call's worth, with names of every length a volume allows.
        for i in 1..=600 {
            let name = format!("{i:03}{}", "x".repeat(i % 250));
            fs::write(root.join(name), vec![4u8; i]).unwrap();
        }

        assert_matches_lstat(root);
    }

    #[test]
    fn given_the_compressed_files_of_the_system_when_listed_then_each_matches_lstat() {
        const UF_COMPRESSED: u32 = 0x20;
        let bin = Path::new("/usr/bin");
        let compressed = |e: io::Result<fs::DirEntry>| {
            let meta = e.unwrap().metadata().unwrap();
            std::os::macos::fs::MetadataExt::st_flags(&meta) & UF_COMPRESSED != 0
        };
        assert!(fs::read_dir(bin).unwrap().any(compressed));
        assert_matches_lstat(bin);
    }

    #[test]
    fn given_the_root_folder_when_listed_then_firmlinks_and_mounts_ask_for_lstat() {
        let mut asks = Vec::new();
        list(&File::open("/").unwrap(), |name, item| {
            if item.unwrap().ask_lstat {
                asks.push(name.to_owned());
            }
        })
        .unwrap();
        assert!(asks.iter().any(|n| n == "Users"), "{asks:?}");
        assert!(asks.iter().any(|n| n == "dev"), "{asks:?}");
        assert!(!asks.iter().any(|n| n == "System"), "{asks:?}");
    }

    #[test]
    fn given_a_record_cut_short_when_parsed_then_it_is_refused() {
        assert!(parse(&[]).is_none());
        assert!(parse(&[0xff; 20]).is_none());
        assert!(parse(&[0xff; 200]).is_none());
        assert!(parse(&[0; 200]).is_none());
    }

    #[test]
    fn given_a_missing_file_when_asked_its_private_size_then_the_error_comes_back() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = File::open(tmp.path()).unwrap();
        let err = private_size(&dir, OsStr::new("gone")).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn given_the_data_volume_when_asked_then_it_uses_more_than_the_sealed_system() {
        let data = volume_used(Path::new(crate::scan::DATA_VOLUME)).unwrap();
        let system = volume_used(Path::new("/")).unwrap();
        assert!(system > 0 && data > system, "system {system}, data {data}");
    }

    #[test]
    fn given_the_data_volume_when_asking_its_space_then_used_and_free_fit_in_the_total() {
        let space = volume_space(Path::new(crate::scan::DATA_VOLUME)).unwrap();
        assert!(space.used > 0 && space.available > 0, "{space:?}");
        assert!(space.used + space.available <= space.total, "{space:?}");
    }
}
