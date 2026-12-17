//! Walks a folder in parallel and builds the size tree. Disk reads wait on IO more than on the CPU,
//! so the walk runs on its own pool with more threads than cores.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::Mutex;
use rayon::prelude::*;
use serde::Serialize;

use crate::apfs;
use crate::error::{Error, Result};
use crate::tree::{Built, Kind};

const MAX_ERROR_SAMPLES: usize = 20;
/// Paths kept with their error; `Progress::errors` keeps counting past it. Without Full Disk Access
/// a scan of `/` hits a few hundred.
pub const MAX_UNREADABLE: usize = 1000;
/// The current path is published once every this many folders, so the walk does not fight over
/// the lock.
const CURRENT_EVERY: u64 = 64;
/// macOS keeps user data on a separate volume and links it into `/` with firmlinks.
pub const DATA_VOLUME: &str = "/System/Volumes/Data";
/// Name of the node that holds the blocks clones share, in the folder where they all meet.
pub const SHARED_NAME: &str = "Shared by clones";

/// Shared between the walk and whoever reports on it.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub errors: AtomicU64,
    pub current: Mutex<String>,
    pub cancel: AtomicBool,
    /// In the order they were met, at most `MAX_UNREADABLE`.
    pub unreadable: Mutex<Vec<Unreadable>>,
    /// The scan root's subfolders, set once the root is listed, filled while their walks run.
    /// Blocks shared by clones join `bytes` but no slot, since their family may span several.
    pub top_level: OnceLock<Vec<TopSlot>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Unreadable {
    pub path: String,
    pub error: String,
}

pub struct TopSlot {
    pub name: String,
    pub bytes: AtomicU64,
    /// Its walk has returned, so `bytes` is final.
    pub done: AtomicBool,
}

impl Progress {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// The first unreadable paths as `path: error` lines.
    pub fn error_samples(&self) -> Vec<String> {
        let unreadable = self.unreadable.lock();
        unreadable
            .iter()
            .take(MAX_ERROR_SAMPLES)
            .map(|u| format!("{}: {}", u.path, u.error))
            .collect()
    }

    fn error(&self, path: &Path, err: &std::io::Error) {
        self.errors.fetch_add(1, Ordering::Relaxed);
        let mut unreadable = self.unreadable.lock();
        if unreadable.len() < MAX_UNREADABLE {
            unreadable.push(Unreadable {
                path: path.to_string_lossy().into_owned(),
                error: os_message(err),
            });
        }
    }

    fn add_bytes(&self, branch: Branch, bytes: u64) {
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
        if let Branch::Top(i) = branch
            && let Some(slot) = self.top_level.get().and_then(|slots| slots.get(i))
        {
            slot.bytes.fetch_add(bytes, Ordering::Relaxed);
        }
    }
}

/// `io::Error` prints "Operation not permitted (os error 1)"; the window wants the words only.
fn os_message(err: &std::io::Error) -> String {
    let text = err.to_string();
    match text.find(" (os error ") {
        Some(end) => text[..end].to_owned(),
        None => text,
    }
}

/// Which top-level folder of the scan a walk is in, so its bytes also land in that slot.
#[derive(Clone, Copy)]
enum Branch {
    Root,
    Top(usize),
}

pub struct Scanned {
    pub root: PathBuf,
    pub built: Built,
    /// Number of nodes in `built`, to size the tree up front.
    pub nodes: usize,
}

fn pool() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        rayon::ThreadPoolBuilder::new()
            .num_threads((cores * 2).clamp(8, 48))
            // Every folder level nests a rayon join, so deep trees need deep stacks.
            .stack_size(64 << 20)
            .thread_name(|i| format!("scan-{i}"))
            .build()
            .expect("scan thread pool")
    })
}

struct Walk<'a> {
    progress: &'a Progress,
    devices: Vec<u64>,
    skip: Option<PathBuf>,
    /// (device, inode) of hard-linked files already counted.
    seen: Mutex<HashSet<(u64, u64)>>,
    /// Clone families by (device, clone id).
    clones: Mutex<HashMap<(u64, u64), Family>>,
    nodes: AtomicU64,
}

/// Files that share the same blocks: those blocks count once, in the closest folder holding every
/// member, since only deleting all of them gives the blocks back.
struct Family {
    shared: u64,
    dir: PathBuf,
}

/// Scans `root` without following symlinks or leaving its volume. A file counts the blocks only it
/// holds; blocks it shares with clones count once per clone family, in a `Kind::Shared` node.
/// Folders that cannot be read are counted in `progress.errors` and kept empty. Check
/// `progress.cancelled()` afterwards: a cancelled scan returns a partial tree.
pub fn scan(root: &Path, progress: &Progress) -> Result<Scanned> {
    let root = fs::canonicalize(root)?;
    let meta = fs::metadata(&root)?;
    if !meta.is_dir() {
        return Err(Error::Msg(format!("{} is not a folder", root.display())));
    }
    let mut devices = vec![meta.dev()];
    let mut skip = None;
    if root == Path::new("/") {
        if let Ok(data) = fs::metadata(DATA_VOLUME) {
            devices.push(data.dev());
        }
        // The Data volume shows up again through the firmlinks in `/`; walking it too would count
        // every user file twice.
        skip = Some(PathBuf::from(DATA_VOLUME));
    }
    let walk = Walk {
        progress,
        devices,
        skip,
        seen: Mutex::default(),
        clones: Mutex::default(),
        nodes: AtomicU64::new(1),
    };
    let own = meta.blocks() * 512;
    let mut built = pool().install(|| walk.dir(&root, own, Branch::Root));
    built.name = root.as_os_str().to_owned();
    let placed = place_shared(&mut built, &root, walk.clones.into_inner());
    Ok(Scanned {
        root,
        built,
        nodes: walk.nodes.into_inner() as usize + placed,
    })
}

/// Adds one `SHARED_NAME` node per folder where clone families meet, and its bytes to every folder
/// above. Returns the number of nodes added.
fn place_shared(
    root: &mut Built,
    root_path: &Path,
    families: HashMap<(u64, u64), Family>,
) -> usize {
    let mut by_dir: HashMap<PathBuf, u64> = HashMap::new();
    for family in families.into_values() {
        *by_dir.entry(family.dir).or_default() += family.shared;
    }
    let placed = by_dir.len();
    for (dir, bytes) in by_dir {
        let below = dir.strip_prefix(root_path).unwrap_or(Path::new(""));
        let mut node = &mut *root;
        node.size += bytes;
        for name in below.components() {
            let Some(i) = node
                .children
                .iter()
                .position(|c| c.kind == Kind::Dir && c.name == name.as_os_str())
            else {
                break;
            };
            node = &mut node.children[i];
            node.size += bytes;
        }
        node.children.push(Built {
            name: SHARED_NAME.into(),
            size: bytes,
            files: 0,
            kind: Kind::Shared,
            children: Vec::new(),
        });
    }
    placed
}

fn common_ancestor(a: &Path, b: &Path) -> PathBuf {
    a.components()
        .zip(b.components())
        .take_while(|(x, y)| x == y)
        .map(|(x, _)| x)
        .collect()
}

impl Walk<'_> {
    fn dir(&self, path: &Path, own_size: u64, branch: Branch) -> Built {
        let p = self.progress;
        let mut node = Built {
            name: OsString::new(),
            size: own_size,
            files: 0,
            kind: Kind::Dir,
            children: Vec::new(),
        };
        p.add_bytes(branch, own_size);
        if p.cancelled() {
            return node;
        }
        let dirs = p.dirs.fetch_add(1, Ordering::Relaxed) + 1;
        if dirs % CURRENT_EVERY == 1
            && let Some(mut current) = p.current.try_lock()
        {
            current.clear();
            current.push_str(&path.to_string_lossy());
        }
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(err) => {
                p.error(path, &err);
                return node;
            }
        };

        let mut subdirs = Vec::new();
        let mut leaf_bytes = 0;
        // Opened at the first file that may be a clone, and only then.
        let mut handle: Option<Option<File>> = None;
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(err) => {
                    p.error(path, &err);
                    continue;
                }
            };
            // DirEntry::metadata does not follow symlinks.
            let meta = match entry.metadata() {
                Ok(meta) => meta,
                Err(err) => {
                    p.error(&entry.path(), &err);
                    continue;
                }
            };
            let ft = meta.file_type();
            if ft.is_dir() {
                if !self.devices.contains(&meta.dev()) {
                    continue;
                }
                let child = entry.path();
                if self.skip.as_deref() == Some(child.as_path()) {
                    continue;
                }
                subdirs.push((child, entry.file_name(), meta.blocks() * 512));
                continue;
            }
            let kind = if ft.is_file() {
                Kind::File
            } else if ft.is_symlink() {
                Kind::Link
            } else {
                Kind::Other
            };
            let mut size = meta.blocks() * 512;
            if kind == Kind::File
                && meta.nlink() > 1
                && !self.seen.lock().insert((meta.dev(), meta.ino()))
            {
                size = 0;
            }
            if kind == Kind::File && size > 0 {
                let handle = handle.get_or_insert_with(|| File::open(path).ok());
                size = self.own_part(handle.as_ref(), &entry.file_name(), path, meta.dev(), size);
            }
            leaf_bytes += size;
            node.children.push(Built {
                name: entry.file_name(),
                size,
                files: 1,
                kind,
                children: Vec::new(),
            });
        }
        let leaves = node.children.len() as u64;
        p.files.fetch_add(leaves, Ordering::Relaxed);
        p.add_bytes(branch, leaf_bytes);
        self.nodes
            .fetch_add(leaves + subdirs.len() as u64, Ordering::Relaxed);
        node.size += leaf_bytes;
        node.files = leaves;

        if let Branch::Root = branch {
            let slots = subdirs
                .iter()
                .map(|(_, name, _)| TopSlot {
                    name: name.to_string_lossy().into_owned(),
                    bytes: AtomicU64::new(0),
                    done: AtomicBool::new(false),
                })
                .collect();
            let _ = p.top_level.set(slots);
        }
        let sub: Vec<Built> = subdirs
            .into_par_iter()
            .enumerate()
            .map(|(i, (child, name, own))| {
                let inner = match branch {
                    Branch::Root => Branch::Top(i),
                    top => top,
                };
                let mut built = self.dir(&child, own, inner);
                built.name = name;
                if let Branch::Root = branch
                    && let Some(slot) = p.top_level.get().and_then(|slots| slots.get(i))
                {
                    slot.done.store(true, Ordering::Relaxed);
                }
                built
            })
            .collect();
        for child in &sub {
            node.size += child.size;
            node.files += child.files;
        }
        node.children.extend(sub);
        node
    }

    /// The bytes of `file` only it holds; the rest goes to its clone family.
    fn own_part(
        &self,
        handle: Option<&File>,
        name: &OsStr,
        dir: &Path,
        dev: u64,
        allocated: u64,
    ) -> u64 {
        // On a volume without clone tracking, or if the call fails on a file lstat just read, the
        // file counts in full, as du counts it.
        let Some(Ok(Some(share))) = handle.map(|dir| apfs::share(dir, name)) else {
            return allocated;
        };
        let private = share.private.min(allocated);
        let shared = allocated - private;
        // A file written to after cloning leaves its family for an id of its own, and the blocks
        // it still shares are counted by the family that shares all of them, if that family is
        // in the scan. Counting them again here would put them twice into every total above.
        if shared > 0 && share.shares_all {
            let added = self.join_family((dev, share.clone_id), shared, dir);
            self.progress.add_bytes(Branch::Root, added);
        }
        private
    }

    /// Returns how much the family's shared bytes grew.
    fn join_family(&self, key: (u64, u64), shared: u64, dir: &Path) -> u64 {
        let mut clones = self.clones.lock();
        match clones.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(Family {
                    shared,
                    dir: dir.to_path_buf(),
                });
                shared
            }
            Entry::Occupied(mut slot) => {
                let family = slot.get_mut();
                if !dir.starts_with(&family.dir) {
                    family.dir = common_ancestor(&family.dir, dir);
                }
                let grown = shared.saturating_sub(family.shared);
                family.shared += grown;
                grown
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn write(path: &Path, len: usize) {
        fs::write(path, vec![7u8; len]).unwrap();
    }

    fn child<'a>(node: &'a Built, name: &str) -> &'a Built {
        node.children.iter().find(|c| c.name == name).unwrap()
    }

    #[test]
    fn given_a_folder_when_scanned_then_sizes_add_up_and_links_are_not_followed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("a/b")).unwrap();
        write(&root.join("a/one.bin"), 100_000);
        write(&root.join("a/b/two.bin"), 50_000);
        write(&root.join("top.txt"), 10);
        symlink(root.join("a"), root.join("link")).unwrap();

        let progress = Progress::default();
        let scanned = scan(root, &progress).unwrap();
        let built = &scanned.built;

        assert_eq!(built.files, 4);
        assert_eq!(progress.files.load(Ordering::Relaxed), 4);
        assert_eq!(progress.dirs.load(Ordering::Relaxed), 3);
        assert_eq!(progress.bytes.load(Ordering::Relaxed), built.size);
        assert_eq!(scanned.nodes, 7);
        let a = child(built, "a");
        assert!(child(a, "one.bin").size >= 100_000);
        assert_eq!(
            a.size,
            a.children.iter().map(|c| c.size).sum::<u64>()
                + fs::metadata(root.join("a")).unwrap().blocks() * 512
        );
        assert_eq!(child(built, "link").kind, Kind::Link);
        assert!(child(built, "link").children.is_empty());
    }

    #[test]
    fn given_hard_links_when_scanned_then_the_data_is_counted_once() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(&root.join("orig.bin"), 200_000);
        fs::hard_link(root.join("orig.bin"), root.join("copy.bin")).unwrap();

        let scanned = scan(root, &Progress::default()).unwrap();
        let sizes: Vec<u64> = scanned.built.children.iter().map(|c| c.size).collect();
        assert_eq!(sizes.iter().filter(|&&s| s == 0).count(), 1);
        assert!(sizes.iter().any(|&s| s >= 200_000));
        assert_eq!(scanned.built.files, 2);
    }

    #[test]
    fn given_an_unreadable_folder_when_scanned_then_it_counts_an_error_and_goes_on() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join("locked")).unwrap();
        write(&root.join("locked/x"), 10);
        write(&root.join("ok"), 10);
        fs::set_permissions(root.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();

        let progress = Progress::default();
        let scanned = scan(root, &progress).unwrap();
        fs::set_permissions(root.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(progress.errors.load(Ordering::Relaxed), 1);
        let unreadable = progress.unreadable.lock().clone();
        assert_eq!(unreadable.len(), 1);
        assert_eq!(
            unreadable[0].path,
            scanned.root.join("locked").to_string_lossy()
        );
        assert_eq!(unreadable[0].error, "Permission denied");
        assert_eq!(progress.error_samples().len(), 1);
        assert!(child(&scanned.built, "locked").children.is_empty());
        assert_eq!(scanned.built.files, 1);
    }

    #[test]
    fn given_more_errors_than_the_cap_when_recorded_then_the_list_stops_and_the_count_goes_on() {
        let progress = Progress::default();
        let err = std::io::Error::from_raw_os_error(1);
        for i in 0..MAX_UNREADABLE + 5 {
            progress.error(Path::new(&format!("/x/{i}")), &err);
        }
        assert_eq!(
            progress.errors.load(Ordering::Relaxed),
            MAX_UNREADABLE as u64 + 5
        );
        assert_eq!(progress.unreadable.lock().len(), MAX_UNREADABLE);
        assert_eq!(
            progress.unreadable.lock()[0].error,
            "Operation not permitted"
        );
        assert_eq!(progress.error_samples().len(), MAX_ERROR_SAMPLES);
    }

    #[test]
    fn given_top_level_folders_when_scanned_then_each_slot_ends_with_its_folder_size() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("big/deeper")).unwrap();
        fs::create_dir(root.join("small")).unwrap();
        write(&root.join("big/deeper/a.bin"), 300_000);
        write(&root.join("big/b.bin"), 20_000);
        write(&root.join("small/c.bin"), 5_000);
        write(&root.join("loose.bin"), 7_000);

        let progress = Progress::default();
        let scanned = scan(root, &progress).unwrap();

        let slots = progress.top_level.get().unwrap();
        let mut names: Vec<&str> = slots.iter().map(|s| s.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["big", "small"]);
        for slot in slots {
            assert!(slot.done.load(Ordering::Relaxed));
            assert_eq!(
                slot.bytes.load(Ordering::Relaxed),
                child(&scanned.built, &slot.name).size
            );
        }
    }

    fn clone_file(from: &Path, to: &Path) {
        let ok = std::process::Command::new("cp")
            .arg("-c")
            .arg(from)
            .arg(to)
            .status()
            .unwrap()
            .success();
        assert!(ok, "cp -c {}", to.display());
    }

    fn allocated(path: &Path) -> u64 {
        fs::metadata(path).unwrap().blocks() * 512
    }

    fn own_dirs(root: &Path, dirs: &[&str]) -> u64 {
        dirs.iter().map(|d| allocated(&root.join(d))).sum()
    }

    #[test]
    fn given_a_file_and_its_clones_when_scanned_then_the_blocks_count_once_where_the_clones_meet() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("set/x")).unwrap();
        fs::create_dir_all(root.join("set/y")).unwrap();
        write(&root.join("set/x/orig.bin"), 1_000_000);
        clone_file(&root.join("set/x/orig.bin"), &root.join("set/x/one.bin"));
        clone_file(&root.join("set/x/orig.bin"), &root.join("set/y/two.bin"));
        clone_file(&root.join("set/x/orig.bin"), &root.join("set/y/three.bin"));
        let blocks = allocated(&root.join("set/x/orig.bin"));

        let progress = Progress::default();
        let scanned = scan(root, &progress).unwrap();

        let set = child(&scanned.built, "set");
        let (x, y) = (child(set, "x"), child(set, "y"));
        assert!(x.children.iter().chain(&y.children).all(|f| f.size == 0));
        let shared = child(set, SHARED_NAME);
        assert_eq!(
            (shared.kind, shared.size, shared.files),
            (Kind::Shared, blocks, 0)
        );
        assert_eq!(set.files, 4);
        assert_eq!(
            scanned.built.size,
            blocks + own_dirs(root, &["", "set", "set/x", "set/y"])
        );
        assert_eq!(progress.bytes.load(Ordering::Relaxed), scanned.built.size);
        assert_eq!(scanned.nodes, 1 + 1 + 2 + 4 + 1);
    }

    #[test]
    fn given_a_clone_changed_in_part_when_scanned_then_each_counts_its_own_blocks_and_no_more() {
        use std::io::{Seek, SeekFrom, Write};
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(&root.join("orig.bin"), 1_000_000);
        clone_file(&root.join("orig.bin"), &root.join("copy.bin"));
        let mut copy = fs::OpenOptions::new()
            .write(true)
            .open(root.join("copy.bin"))
            .unwrap();
        copy.seek(SeekFrom::Start(200_704)).unwrap();
        copy.write_all(&[9u8; 409_600]).unwrap();
        copy.sync_all().unwrap();
        drop(copy);

        let scanned = scan(root, &Progress::default()).unwrap();

        let copy = child(&scanned.built, "copy.bin").size;
        assert!(copy >= 409_600 && copy < allocated(&root.join("copy.bin")));
        assert_eq!(child(&scanned.built, "orig.bin").size, copy);
        let shared = scanned
            .built
            .children
            .iter()
            .any(|c| c.kind == Kind::Shared);
        assert!(
            !shared,
            "neither file shares all its blocks, so no family claims them"
        );
    }

    #[test]
    fn given_ten_clones_and_one_changed_in_part_when_scanned_then_the_family_holds_the_shared_blocks_once()
     {
        use std::io::{Seek, SeekFrom, Write};
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(&root.join("orig.bin"), 1_000_000);
        for i in 1..10 {
            clone_file(&root.join("orig.bin"), &root.join(format!("clone{i}.bin")));
        }
        let mut edited = fs::OpenOptions::new()
            .write(true)
            .open(root.join("clone1.bin"))
            .unwrap();
        edited.seek(SeekFrom::Start(200_704)).unwrap();
        edited.write_all(&[9u8; 409_600]).unwrap();
        edited.sync_all().unwrap();
        drop(edited);

        let scanned = scan(root, &Progress::default()).unwrap();

        let orig = allocated(&root.join("orig.bin"));
        let edited = child(&scanned.built, "clone1.bin").size;
        assert!(edited >= 409_600 && edited < orig);
        assert_eq!(child(&scanned.built, "clone2.bin").size, 0);
        assert_eq!(child(&scanned.built, SHARED_NAME).size, orig);
        let own = fs::metadata(root).unwrap().blocks() * 512;
        assert_eq!(scanned.built.size, own + orig + edited);
    }

    #[test]
    fn given_a_cancelled_scan_when_walking_then_nothing_below_the_root_is_read() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("sub")).unwrap();
        let progress = Progress::default();
        progress.cancel.store(true, Ordering::Relaxed);
        let scanned = scan(tmp.path(), &progress).unwrap();
        assert!(scanned.built.children.is_empty());
    }

    #[test]
    fn given_a_file_when_scanned_then_it_is_refused() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        assert!(scan(tmp.path(), &Progress::default()).is_err());
    }
}
