//! What APFS knows and `std` does not reach: how much of a file is its own rather than shared with
//! its clones, and how much space one volume of a container uses. The crate's one module allowed
//! `unsafe`, for the two libc calls (decision 008).

use std::ffi::{CString, OsStr};
use std::fs::File;
use std::io;
use std::mem::size_of;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// `EF_MAY_SHARE_BLOCKS` from `<sys/stat.h>`: the file may share blocks with another file. Files on
/// the sealed System volume report a private size of 0 without it, so the size is only trusted
/// with it.
const EF_MAY_SHARE_BLOCKS: u64 = 0x1;
/// `EF_SHARES_ALL_BLOCKS` from `<sys/stat.h>`: every block of the file is shared with another file.
const EF_SHARES_ALL_BLOCKS: u64 = 0x40;

/// With `FSOPT_ATTR_CMN_EXTENDED` the fork group carries the extended common attributes.
const EXTENDED: libc::attrgroup_t =
    libc::ATTR_CMNEXT_PRIVATESIZE | libc::ATTR_CMNEXT_CLONEID | libc::ATTR_CMNEXT_EXT_FLAGS;

/// Index of the fork group in getattrlist's `attribute_set_t`.
const FORK_GROUP: usize = 4;

/// The buffer getattrlist(2) fills for `EXTENDED`: its length, the attributes it returned, then
/// each attribute in bit order, packed to 4 bytes.
#[repr(C, packed(4))]
#[derive(Default)]
struct Reply {
    length: u32,
    returned: [libc::attrgroup_t; 5],
    private_size: libc::off_t,
    clone_id: u64,
    ext_flags: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share {
    /// Bytes no clone or snapshot shares, freed as soon as the file is deleted.
    pub private: u64,
    /// The same for a file and its unmodified clones; a modified clone gets an id of its own.
    pub clone_id: u64,
    /// Every block is shared, as with a clone nobody has written to since.
    pub shares_all: bool,
}

/// `Some` when the file `name` in `dir` may share blocks with another file, with its private
/// bytes; `None` when it shares none or the volume does not track clones (HFS+, exFAT, the sealed
/// System volume). Asking relative to the open directory spares the kernel a full path lookup per
/// file, which more than doubled the time of a scan.
pub fn share(dir: &File, name: &OsStr) -> io::Result<Option<Share>> {
    let name = CString::new(name.as_bytes())?;
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_RETURNED_ATTRS,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: EXTENDED,
    };
    let mut reply = Reply::default();
    // SAFETY: `dir` is an open descriptor and `name` is NUL-terminated, both live across the
    // call; `request` and `reply` are live locals, and the size passed is `reply`'s own, so the
    // kernel writes only inside it.
    let rc = unsafe {
        libc::getattrlistat(
            dir.as_raw_fd(),
            name.as_ptr(),
            (&raw mut request).cast(),
            (&raw mut reply).cast(),
            size_of::<Reply>(),
            libc::c_ulong::from(libc::FSOPT_NOFOLLOW | libc::FSOPT_ATTR_CMN_EXTENDED),
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    let returned = reply.returned[FORK_GROUP];
    if returned & EXTENDED != EXTENDED || reply.ext_flags & EF_MAY_SHARE_BLOCKS == 0 {
        return Ok(None);
    }
    Ok(Some(Share {
        private: u64::try_from(reply.private_size).unwrap_or(0),
        clone_id: reply.clone_id,
        shares_all: reply.ext_flags & EF_SHARES_ALL_BLOCKS != 0,
    }))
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

    fn share_of(file: &Path) -> io::Result<Option<Share>> {
        let dir = File::open(file.parent().unwrap()).unwrap();
        share(&dir, file.file_name().unwrap())
    }

    #[test]
    fn given_a_plain_file_when_asked_then_it_shares_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("plain.bin");
        fs::write(&file, vec![1u8; 100_000]).unwrap();
        assert_eq!(share_of(&file).unwrap(), None);
    }

    #[test]
    fn given_a_clone_when_asked_then_both_share_everything_under_one_id() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a.bin"), tmp.path().join("b.bin"));
        fs::write(&a, vec![2u8; 300_000]).unwrap();
        clone_file(&a, &b);

        let (sa, sb) = (
            share_of(&a).unwrap().unwrap(),
            share_of(&b).unwrap().unwrap(),
        );
        assert_eq!((sa.private, sb.private), (0, 0));
        assert_eq!(sa.clone_id, sb.clone_id);
        assert!(sa.shares_all && sb.shares_all);
    }

    #[test]
    fn given_a_missing_file_when_asked_then_the_error_comes_back() {
        let tmp = tempfile::tempdir().unwrap();
        let err = share_of(&tmp.path().join("gone")).unwrap_err();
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
