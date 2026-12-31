//! Walks a folder in parallel and builds the size tree, on a pool of its own so that a scan never
//! holds up other work.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use parking_lot::Mutex;
use rayon::prelude::*;
use serde::Serialize;

use crate::apfs::{self, Object};
use crate::arena::{Arena, Block, Writer};
use crate::error::{Error, Result};
use crate::tree::{Kind, NONE};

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

/// Nearly all of a scan is spent in the kernel, where threads wait for each other's locks: on a
/// 10-core M4, 20 threads were slower than 10 and used over half as much CPU again.
const MOST_THREADS: usize = 10;
const FEWEST_THREADS: usize = 4;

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
    /// What `Tree::new` expects.
    pub arena: Arena,
}

fn pool() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        rayon::ThreadPoolBuilder::new()
            .num_threads(cores.clamp(FEWEST_THREADS, MOST_THREADS))
            // Every folder level nests a rayon join, so deep trees need deep stacks.
            .stack_size(64 << 20)
            .thread_name(|i| format!("scan-{i}"))
            .build()
            .expect("scan thread pool")
    })
}

enum Found {
    Dir(u64),
    Leaf(Kind, u64),
}

struct Subdir {
    /// Its place in the block it was listed in.
    index: u32,
    name: OsString,
    own_size: u64,
}

/// Refuses a symlink that took the folder's place since its parent was listed.
fn open_dir(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}

struct Walk<'a> {
    progress: &'a Progress,
    devices: Vec<u64>,
    skip: Option<PathBuf>,
    /// (device, inode) of hard-linked files already counted.
    seen: Mutex<HashSet<(u64, u64)>>,
    /// Clone families by (device, clone id).
    clones: Mutex<HashMap<(u64, u64), Family>>,
    /// Each folder's entries go here as soon as it is listed, so the walk holds only the folders
    /// it is in.
    out: Writer,
    /// Why `out` refused a folder. The walk stops.
    refused: OnceLock<Error>,
}

/// A folder's id and those of the folders above it. An id is always higher than its parent's.
struct Place {
    id: u32,
    parent: Option<Arc<Place>>,
}

/// The closest folder holding both.
fn meet<'a>(mut a: &'a Arc<Place>, mut b: &'a Arc<Place>) -> Arc<Place> {
    while a.id != b.id {
        let lower = if a.id > b.id { &mut a } else { &mut b };
        let Some(parent) = &lower.parent else { break };
        *lower = parent;
    }
    a.clone()
}

/// Files that share the same blocks: those blocks count once, in the closest folder holding every
/// member, since only deleting all of them gives the blocks back.
struct Family {
    shared: u64,
    dir: Arc<Place>,
}

/// Scans `root` without following symlinks or leaving its volume. A file counts the blocks only it
/// holds; blocks it shares with clones count once per clone family, in a `Kind::Shared` node.
/// Folders that cannot be read are counted in `progress.errors` and kept empty. Check
/// `progress.cancelled()` afterwards: a cancelled scan returns only part of the folder.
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
        out: Writer::default(),
        refused: OnceLock::new(),
    };
    let own = meta.blocks() * 512;
    let mut top = Block::default();
    top.push(NONE, root.as_os_str(), own, Kind::Dir);
    let place = Arc::new(Place {
        id: walk.out.append(top)?,
        parent: None,
    });
    pool().install(|| walk.dir(&root, &place, own, Branch::Root));
    if let Some(err) = walk.refused.into_inner() {
        return Err(err);
    }
    walk.out
        .append(shared_nodes(walk.clones.into_inner().into_values()))?;
    Ok(Scanned {
        root,
        arena: walk.out.finish()?,
    })
}

/// One `SHARED_NAME` node per folder where clone families meet.
fn shared_nodes(families: impl Iterator<Item = Family>) -> Block {
    let mut by_dir: HashMap<u32, u64> = HashMap::new();
    for family in families {
        *by_dir.entry(family.dir.id).or_default() += family.shared;
    }
    let mut nodes = Block::default();
    for (dir, bytes) in by_dir {
        nodes.push(dir, OsStr::new(SHARED_NAME), bytes, Kind::Shared);
    }
    nodes
}

impl Walk<'_> {
    fn dir(&self, path: &Path, place: &Arc<Place>, own_size: u64, branch: Branch) {
        let p = self.progress;
        p.add_bytes(branch, own_size);
        if p.cancelled() || self.refused.get().is_some() {
            return;
        }
        let dirs = p.dirs.fetch_add(1, Ordering::Relaxed) + 1;
        if dirs % CURRENT_EVERY == 1
            && let Some(mut current) = p.current.try_lock()
        {
            current.clear();
            current.push_str(&path.to_string_lossy());
        }
        let Some((first, subdirs)) = self.list(path, place, branch) else {
            return;
        };
        if let Branch::Root = branch {
            let slots = subdirs
                .iter()
                .map(|sub| TopSlot {
                    name: sub.name.to_string_lossy().into_owned(),
                    bytes: AtomicU64::new(0),
                    done: AtomicBool::new(false),
                })
                .collect();
            let _ = p.top_level.set(slots);
        }
        subdirs.into_par_iter().enumerate().for_each(|(i, sub)| {
            let inner = match branch {
                Branch::Root => Branch::Top(i),
                top => top,
            };
            let below = Arc::new(Place {
                id: first + sub.index,
                parent: Some(place.clone()),
            });
            self.dir(&path.join(sub.name), &below, sub.own_size, inner);
            if let Branch::Root = branch
                && let Some(slot) = p.top_level.get().and_then(|slots| slots.get(i))
            {
                slot.done.store(true, Ordering::Relaxed);
            }
        });
    }

    /// Writes the folder's entries, and returns the id of the first with the folders to walk next.
    /// The folder is closed by then, since those may be thousands deep.
    fn list(&self, path: &Path, place: &Arc<Place>, branch: Branch) -> Option<(u32, Vec<Subdir>)> {
        let p = self.progress;
        let mut block = Block::default();
        let mut subdirs = Vec::new();
        let mut leaf_bytes = 0;
        let listed = open_dir(path).and_then(|dir| {
            apfs::list(&dir, |name, item| {
                let read = item.and_then(|item| self.entry(&dir, path, place, item));
                match read {
                    Ok(Some(Found::Dir(own_size))) => {
                        subdirs.push(Subdir {
                            index: block.len() as u32,
                            name: name.to_owned(),
                            own_size,
                        });
                        block.push(place.id, name, own_size, Kind::Dir);
                    }
                    Ok(Some(Found::Leaf(kind, size))) => {
                        leaf_bytes += size;
                        block.push(place.id, name, size, kind);
                    }
                    Ok(None) => {}
                    Err(err) => p.error(&path.join(name), &err),
                }
            })
        });
        if let Err(err) = listed {
            p.error(path, &err);
        }
        let leaves = (block.len() - subdirs.len()) as u64;
        p.files.fetch_add(leaves, Ordering::Relaxed);
        p.add_bytes(branch, leaf_bytes);
        match self.out.append(block) {
            Ok(first) => Some((first, subdirs)),
            Err(err) => {
                let _ = self.refused.set(err);
                None
            }
        }
    }

    /// `None` for a folder on another volume, or one reached by another path.
    fn entry(
        &self,
        dir: &File,
        path: &Path,
        place: &Arc<Place>,
        mut item: apfs::Item,
    ) -> io::Result<Option<Found>> {
        if item.ask_lstat {
            let meta = fs::symlink_metadata(path.join(item.name))?;
            item.device = meta.dev();
            item.inode = meta.ino();
            item.links = meta.nlink();
            item.allocated = meta.blocks() * 512;
        }
        let kind = match item.object {
            Object::Dir => {
                let skipped = |skip: &PathBuf| *skip == path.join(item.name);
                let walked =
                    self.devices.contains(&item.device) && !self.skip.as_ref().is_some_and(skipped);
                return Ok(walked.then_some(Found::Dir(item.allocated)));
            }
            Object::File => Kind::File,
            Object::Link => Kind::Link,
            Object::Other => Kind::Other,
        };
        let mut size = item.allocated;
        if kind == Kind::File
            && item.links > 1
            && !self.seen.lock().insert((item.device, item.inode))
        {
            size = 0;
        }
        if kind == Kind::File
            && size > 0
            && let Some(clone) = item.clone
        {
            size = self.own_part(dir, item.name, place, (item.device, clone), size);
        }
        Ok(Some(Found::Leaf(kind, size)))
    }

    /// The bytes of the file only it holds; the rest goes to its clone family.
    fn own_part(
        &self,
        dir: &File,
        name: &OsStr,
        place: &Arc<Place>,
        (device, clone): (u64, apfs::Clone),
        allocated: u64,
    ) -> u64 {
        // A file written to after cloning leaves its family for an id of its own, and the blocks
        // it still shares are counted by the family that shares all of them, if that family is
        // in the scan. Counting them again here would put them twice into every total above.
        if !clone.shares_all {
            // If the call fails on a file just listed, the file counts in full, as du counts it.
            return apfs::private_size(dir, name).map_or(allocated, |own| own.min(allocated));
        }
        let added = self.join_family((device, clone.id), allocated, place);
        self.progress.add_bytes(Branch::Root, added);
        0
    }

    /// Returns how much the family's shared bytes grew.
    fn join_family(&self, key: (u64, u64), shared: u64, dir: &Arc<Place>) -> u64 {
        let mut clones = self.clones.lock();
        match clones.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(Family {
                    shared,
                    dir: dir.clone(),
                });
                shared
            }
            Entry::Occupied(mut slot) => {
                let family = slot.get_mut();
                family.dir = meet(&family.dir, dir);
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
    use crate::tree::{ROOT, Tree};
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn write(path: &Path, len: usize) {
        fs::write(path, vec![7u8; len]).unwrap();
    }

    fn tree(root: &Path, progress: &Progress) -> Tree {
        let scanned = scan(root, progress).unwrap();
        Tree::new(1, scanned.root, scanned.arena)
    }

    fn child(tree: &Tree, folder: u32, name: &str) -> u32 {
        let mut children = tree.live_children(folder);
        children.find(|&c| tree.name(c) == name).unwrap()
    }

    fn sizes(tree: &Tree, folder: u32) -> Vec<u64> {
        tree.live_children(folder).map(|c| tree.size(c)).collect()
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
        let tree = tree(root, &progress);

        assert_eq!(tree.files(ROOT), 4);
        assert_eq!(progress.files.load(Ordering::Relaxed), 4);
        assert_eq!(progress.dirs.load(Ordering::Relaxed), 3);
        assert_eq!(progress.bytes.load(Ordering::Relaxed), tree.size(ROOT));
        assert_eq!(tree.node_count(), 7);
        let a = child(&tree, ROOT, "a");
        assert!(tree.size(child(&tree, a, "one.bin")) >= 100_000);
        assert_eq!(
            tree.size(a),
            sizes(&tree, a).iter().sum::<u64>()
                + fs::metadata(root.join("a")).unwrap().blocks() * 512
        );
        let link = child(&tree, ROOT, "link");
        assert_eq!(tree.kind(link), Kind::Link);
        assert_eq!(tree.live_children(link).count(), 0);
    }

    #[test]
    fn given_hard_links_when_scanned_then_the_data_is_counted_once() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(&root.join("orig.bin"), 200_000);
        fs::hard_link(root.join("orig.bin"), root.join("copy.bin")).unwrap();

        let tree = tree(root, &Progress::default());
        let sizes = sizes(&tree, ROOT);
        assert_eq!(sizes.iter().filter(|&&s| s == 0).count(), 1);
        assert!(sizes.iter().any(|&s| s >= 200_000));
        assert_eq!(tree.files(ROOT), 2);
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
        let tree = tree(root, &progress);
        fs::set_permissions(root.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(progress.errors.load(Ordering::Relaxed), 1);
        let unreadable = progress.unreadable.lock().clone();
        assert_eq!(unreadable.len(), 1);
        assert_eq!(
            unreadable[0].path,
            tree.root_path().join("locked").to_string_lossy()
        );
        assert_eq!(unreadable[0].error, "Permission denied");
        assert_eq!(progress.error_samples().len(), 1);
        assert!(sizes(&tree, child(&tree, ROOT, "locked")).is_empty());
        assert_eq!(tree.files(ROOT), 1);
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
        let tree = tree(root, &progress);

        let slots = progress.top_level.get().unwrap();
        let mut names: Vec<&str> = slots.iter().map(|s| s.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["big", "small"]);
        for slot in slots {
            assert!(slot.done.load(Ordering::Relaxed));
            assert_eq!(
                slot.bytes.load(Ordering::Relaxed),
                tree.size(child(&tree, ROOT, &slot.name))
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
        let tree = tree(root, &progress);

        let set = child(&tree, ROOT, "set");
        assert_eq!(sizes(&tree, child(&tree, set, "x")), [0, 0]);
        assert_eq!(sizes(&tree, child(&tree, set, "y")), [0, 0]);
        let shared = child(&tree, set, SHARED_NAME);
        assert_eq!(tree.kind(shared), Kind::Shared);
        assert_eq!(tree.size(shared), blocks);
        assert_eq!(tree.files(set), 4);
        assert_eq!(
            tree.size(ROOT),
            blocks + own_dirs(root, &["", "set", "set/x", "set/y"])
        );
        assert_eq!(progress.bytes.load(Ordering::Relaxed), tree.size(ROOT));
        assert_eq!(tree.node_count(), 1 + 1 + 2 + 4 + 1);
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

        let tree = tree(root, &Progress::default());

        let copy = tree.size(child(&tree, ROOT, "copy.bin"));
        assert!(copy >= 409_600 && copy < allocated(&root.join("copy.bin")));
        assert_eq!(tree.size(child(&tree, ROOT, "orig.bin")), copy);
        let shared = tree
            .live_children(ROOT)
            .any(|c| tree.kind(c) == Kind::Shared);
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

        let tree = tree(root, &Progress::default());

        let orig = allocated(&root.join("orig.bin"));
        let edited = tree.size(child(&tree, ROOT, "clone1.bin"));
        assert!(edited >= 409_600 && edited < orig);
        assert_eq!(tree.size(child(&tree, ROOT, "clone2.bin")), 0);
        assert_eq!(tree.size(child(&tree, ROOT, SHARED_NAME)), orig);
        let own = fs::metadata(root).unwrap().blocks() * 512;
        assert_eq!(tree.size(ROOT), own + orig + edited);
    }

    #[test]
    fn given_a_cancelled_scan_when_walking_then_nothing_below_the_root_is_read() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("sub")).unwrap();
        let progress = Progress::default();
        progress.cancel.store(true, Ordering::Relaxed);
        let tree = tree(tmp.path(), &progress);
        assert!(sizes(&tree, ROOT).is_empty());
    }

    #[test]
    fn given_a_file_when_scanned_then_it_is_refused() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        assert!(scan(tmp.path(), &Progress::default()).is_err());
    }
}
