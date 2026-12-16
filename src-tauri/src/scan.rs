//! Walks a folder in parallel and builds the size tree. Disk reads wait on IO more than on the CPU,
//! so the walk runs on its own pool with more threads than cores.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::Mutex;
use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::tree::{Built, Kind};

const MAX_ERROR_SAMPLES: usize = 20;
/// The current path is published once every this many folders, so the walk does not fight over
/// the lock.
const CURRENT_EVERY: u64 = 64;
/// macOS keeps user data on a separate volume and links it into `/` with firmlinks.
const DATA_VOLUME: &str = "/System/Volumes/Data";

/// Shared between the walk and whoever reports on it.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub errors: AtomicU64,
    pub current: Mutex<String>,
    pub cancel: AtomicBool,
    pub error_samples: Mutex<Vec<String>>,
}

impl Progress {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn error(&self, path: &Path, err: &std::io::Error) {
        self.errors.fetch_add(1, Ordering::Relaxed);
        let mut samples = self.error_samples.lock();
        if samples.len() < MAX_ERROR_SAMPLES {
            samples.push(format!("{}: {err}", path.display()));
        }
    }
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
    nodes: AtomicU64,
}

/// Scans `root` without following symlinks or leaving its volume. Folders that cannot be read
/// are counted in `progress.errors` and kept empty. Check `progress.cancelled()` afterwards: a
/// cancelled scan returns a partial tree.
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
        nodes: AtomicU64::new(1),
    };
    let own = meta.blocks() * 512;
    let mut built = pool().install(|| walk.dir(&root, own));
    built.name = root.as_os_str().to_owned();
    Ok(Scanned {
        root,
        built,
        nodes: walk.nodes.load(Ordering::Relaxed) as usize,
    })
}

impl Walk<'_> {
    fn dir(&self, path: &Path, own_size: u64) -> Built {
        let p = self.progress;
        let mut node = Built {
            name: OsString::new(),
            size: own_size,
            files: 0,
            kind: Kind::Dir,
            children: Vec::new(),
        };
        p.bytes.fetch_add(own_size, Ordering::Relaxed);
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
        p.bytes.fetch_add(leaf_bytes, Ordering::Relaxed);
        self.nodes
            .fetch_add(leaves + subdirs.len() as u64, Ordering::Relaxed);
        node.size += leaf_bytes;
        node.files = leaves;

        let sub: Vec<Built> = subdirs
            .into_par_iter()
            .map(|(child, name, own)| {
                let mut built = self.dir(&child, own);
                built.name = name;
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
        assert_eq!(progress.error_samples.lock().len(), 1);
        assert!(child(&scanned.built, "locked").children.is_empty());
        assert_eq!(scanned.built.files, 1);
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
