//! What the window can call. Arguments and results cross the bridge as camelCase JSON.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use rustix::fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags, openat, statat, unlinkat};
use rustix::io::Errno;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::access::{self, FullDiskAccess};
use crate::builds::worktrees::{Listed, Registration};
use crate::builds::{self, BuildFiles, Checking, Suggestions, in_use::Running, worktrees};
use crate::docker::{self, DockerItem, DockerReport, DockerUsage};
use crate::error::{Error, Result};
use crate::menubar::{self, Display};
use crate::scan::{self, Progress, Unreadable};
use crate::tree::{FileRow, Kind, NodeInfo, NodeView, SearchResult, Tree};
use crate::trees::Trees;
use crate::volumes::{self, Place, Volume};

pub(crate) const PROGRESS_EVERY: Duration = Duration::from_millis(120);
/// The biggest top-level folders sent with each progress event; a root with thousands of
/// subfolders would otherwise send them all eight times a second.
const TOP_LEVEL_SHOWN: usize = 32;
/// Why the "Shared by clones" node stays: it names blocks, not a path, and there is nothing to
/// delete that would free them short of every clone.
const SHARED_REFUSED: &str =
    "shared clone blocks are not a file; they free up once every clone sharing them is deleted";

const OTHER_SCAN: &str = "The basket belongs to another scan. Nothing was deleted.";

/// Why nothing under OrbStack's mount goes (decision 015).
const DOCKER_REFUSED: &str = "Docker's data is browse only; remove it with docker or OrbStack";

/// `u+rwx`: what listing a folder and unlinking its entries needs.
const OWNER_ALL: u32 = 0o700;

/// Asking which programs run costs a fraction of a second, so a long delete does it this often
/// rather than for every item.
const RUNNING_FRESH_FOR: Duration = Duration::from_secs(2);

pub type SharedTrees = Arc<RwLock<Trees>>;

struct ScanHandle {
    generation: u64,
    progress: Arc<Progress>,
}

#[derive(Default)]
pub struct AppState {
    trees: SharedTrees,
    scan: Mutex<Option<ScanHandle>>,
    generation: AtomicU64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanProgress {
    generation: u64,
    files: u64,
    dirs: u64,
    bytes: u64,
    errors: u64,
    current: String,
    /// Biggest first, at most `TOP_LEVEL_SHOWN`; empty until the root is listed.
    top_level: Vec<TopLevel>,
    /// Only the paths met since the previous event; the window appends them.
    unreadable: Vec<Unreadable>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct TopLevel {
    name: String,
    bytes: u64,
    done: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanDone {
    generation: u64,
    path: String,
    files: u64,
    dirs: u64,
    bytes: u64,
    errors: u64,
    error_samples: Vec<String>,
    /// Every path recorded, at most `scan::MAX_UNREADABLE`; `errors` is the full count.
    unreadable: Vec<Unreadable>,
    elapsed_ms: u64,
    cancelled: bool,
    /// Generations of the earlier scans `show_scan` can still show.
    kept: Vec<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl ScanProgress {
    /// `sent` is how many unreadable paths earlier events carried; it moves past the new ones.
    fn read(generation: u64, p: &Progress, sent: &mut usize) -> ScanProgress {
        let mut top_level: Vec<TopLevel> = p
            .top_level
            .get()
            .map(|slots| {
                slots
                    .iter()
                    .map(|s| TopLevel {
                        name: s.name.clone(),
                        bytes: s.bytes.load(Ordering::Relaxed),
                        done: s.done.load(Ordering::Relaxed),
                    })
                    .collect()
            })
            .unwrap_or_default();
        top_level.sort_by_key(|t| std::cmp::Reverse(t.bytes));
        top_level.truncate(TOP_LEVEL_SHOWN);
        let unreadable = {
            let all = p.unreadable.lock();
            let new = all.get(*sent..).unwrap_or_default().to_vec();
            *sent = all.len();
            new
        };
        ScanProgress {
            generation,
            files: p.files.load(Ordering::Relaxed),
            dirs: p.dirs.load(Ordering::Relaxed),
            bytes: p.bytes.load(Ordering::Relaxed),
            errors: p.errors.load(Ordering::Relaxed),
            current: p.current.lock().clone(),
            top_level,
            unreadable,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Failed {
    pub id: u32,
    pub path: String,
    pub error: String,
}

#[derive(Debug, Serialize)]
pub struct DeleteReport {
    pub deleted: Vec<u32>,
    pub failed: Vec<Failed>,
    pub freed: u64,
}

/// How far a delete has come, counted in files because unlinking takes time per file, not per byte.
#[derive(Default)]
pub struct DeleteProgress {
    files: AtomicU64,
    /// What the scan counted in the whole basket.
    total: AtomicU64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct DeleteStep {
    files: u64,
    total: u64,
}

impl DeleteProgress {
    /// Files added since the scan are in no total, so the count stops at `ceiling`.
    fn removed_one(&self, ceiling: u64) {
        if self.files.load(Ordering::Relaxed) < ceiling {
            self.files.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn read(&self) -> DeleteStep {
        DeleteStep {
            files: self.files.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
        }
    }
}

/// Runs `work` and calls `tell` every `PROGRESS_EVERY` until it ends.
fn while_telling<T>(tell: impl Fn() + Send, work: impl FnOnce() -> T) -> T {
    std::thread::scope(|scope| {
        // Dropped when the work ends or panics, which wakes the ticker at once.
        let (_running, ended) = mpsc::channel::<()>();
        scope.spawn(move || {
            while ended.recv_timeout(PROGRESS_EVERY) == Err(RecvTimeoutError::Timeout) {
                tell();
            }
        });
        work()
    })
}

/// Runs `f` on the blocking pool. A sync command runs on the main thread and freezes the window
/// until it returns, and these wait on the file system or on another process.
async fn off_main<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| Error::Msg(e.to_string()))?
}

#[tauri::command]
pub async fn list_volumes() -> Result<Vec<Volume>> {
    off_main(volumes::list_volumes).await
}

#[tauri::command]
pub fn quick_places() -> Vec<Place> {
    volumes::quick_places()
}

/// Starts a scan and returns its generation; events carry it so the window can drop stale ones.
#[tauri::command]
pub fn start_scan(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<u64> {
    let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let progress = Arc::new(Progress::default());
    if let Some(old) = state.scan.lock().replace(ScanHandle {
        generation,
        progress: progress.clone(),
    }) {
        old.progress.cancel.store(true, Ordering::Relaxed);
    }
    state.trees.write().put_away();

    std::thread::Builder::new()
        .name(format!("scan-{generation}"))
        .spawn(move || run_scan(app, generation, PathBuf::from(path), progress))
        .map_err(Error::Io)?;
    Ok(generation)
}

fn run_scan(app: AppHandle, generation: u64, path: PathBuf, progress: Arc<Progress>) {
    let started = Instant::now();
    let finished = Arc::new(AtomicBool::new(false));
    let ticker = {
        let (app, progress, finished) = (app.clone(), progress.clone(), finished.clone());
        std::thread::spawn(move || {
            let mut sent = 0;
            while !finished.load(Ordering::Relaxed) {
                std::thread::sleep(PROGRESS_EVERY);
                let event = ScanProgress::read(generation, &progress, &mut sent);
                let _ = app.emit("scan-progress", event);
            }
        })
    };

    let result = scan::scan(&path, &progress);
    let state = app.state::<AppState>();
    let mut root = path.to_string_lossy().into_owned();
    let mut error = None;
    match result {
        Ok(scanned) => {
            root = scanned.root.to_string_lossy().into_owned();
            if !progress.cancelled() {
                let tree = Tree::new(generation, scanned.root, scanned.arena);
                let mut trees = state.trees.write();
                if state.generation.load(Ordering::SeqCst) == generation {
                    trees.add(tree);
                }
            }
        }
        Err(err) => error = Some(err.to_string()),
    }
    finished.store(true, Ordering::Relaxed);
    let _ = ticker.join();

    let cancelled = progress.cancelled() || state.generation.load(Ordering::SeqCst) != generation;
    {
        let mut slot = state.scan.lock();
        if slot.as_ref().is_some_and(|h| h.generation == generation) {
            *slot = None;
        }
    }
    let _ = app.emit(
        "scan-done",
        ScanDone {
            generation,
            path: root,
            files: progress.files.load(Ordering::Relaxed),
            dirs: progress.dirs.load(Ordering::Relaxed),
            bytes: progress.bytes.load(Ordering::Relaxed),
            errors: progress.errors.load(Ordering::Relaxed),
            error_samples: progress.error_samples(),
            unreadable: progress.unreadable.lock().clone(),
            elapsed_ms: started.elapsed().as_millis() as u64,
            cancelled,
            kept: state.trees.read().kept(),
            error,
        },
    );
    menubar::refresh(&app);
}

#[tauri::command]
pub fn cancel_scan(state: State<'_, AppState>) {
    if let Some(handle) = state.scan.lock().as_ref() {
        handle.progress.cancel.store(true, Ordering::Relaxed);
    }
}

/// Goes back to an earlier scan and stops one that runs. Returns a generation like `start_scan`:
/// events with a lower one are stale.
#[tauri::command]
pub async fn show_scan(state: State<'_, AppState>, generation: u64) -> Result<u64> {
    let mut trees = state.trees.write();
    trees.show(generation)?;
    if let Some(running) = state.scan.lock().take() {
        running.progress.cancel.store(true, Ordering::Relaxed);
    }
    // Raised under the lock, so a scan ending now cannot take the place of the one shown.
    Ok(state.generation.fetch_add(1, Ordering::SeqCst) + 1)
}

fn with_tree<T>(state: &AppState, f: impl FnOnce(&Tree) -> Result<T>) -> Result<T> {
    f(state.trees.read().shown()?)
}

/// `minFraction` of the viewed node's size is the smallest slice shown on its own.
#[tauri::command]
pub async fn node_view(
    state: State<'_, AppState>,
    id: u32,
    depth: u32,
    min_fraction: f64,
    cap: usize,
) -> Result<NodeView> {
    with_tree(&state, |tree| {
        let id = tree.resolve(id)?;
        let min_size = (tree.size(id) as f64 * min_fraction.max(0.0)) as u64;
        tree.view(id, depth, min_size, cap)
    })
}

#[tauri::command]
pub async fn node_info(state: State<'_, AppState>, id: u32) -> Result<NodeInfo> {
    with_tree(&state, |tree| tree.info(id))
}

#[tauri::command]
pub async fn largest_files(
    state: State<'_, AppState>,
    under: u32,
    limit: usize,
) -> Result<Vec<FileRow>> {
    with_tree(&state, |tree| tree.largest_files(under, limit))
}

#[tauri::command]
pub async fn search(
    state: State<'_, AppState>,
    under: u32,
    query: String,
    limit: usize,
) -> Result<SearchResult> {
    with_tree(&state, |tree| tree.search(under, &query, limit))
}

fn open(args: &[&str]) -> Result<()> {
    let status = Command::new("open").args(args).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Msg(format!(
            "open {} failed: {status}",
            args.join(" ")
        )))
    }
}

#[tauri::command]
pub async fn reveal(path: String) -> Result<()> {
    off_main(move || open(&["-R", &path])).await
}

#[tauri::command]
pub async fn open_path(path: String) -> Result<()> {
    off_main(move || open(&[&path])).await
}

#[tauri::command]
pub async fn open_full_disk_access_settings() -> Result<()> {
    off_main(access::open_settings).await
}

#[tauri::command]
pub async fn full_disk_access() -> Result<FullDiskAccess> {
    off_main(|| Ok(access::full_disk_access())).await
}

/// The build folders, caches and unused worktrees of the whole scan. Names are read under the tree's lock; git and
/// the disk are asked after it is released. Sends `build-files-progress` while it runs.
#[tauri::command]
pub async fn build_files(app: AppHandle, state: State<'_, AppState>) -> Result<BuildFiles> {
    let home = volumes::home().ok_or_else(|| Error::Msg("There is no home folder".to_owned()))?;
    let trees = state.trees.clone();
    off_main(move || {
        let home = home.canonicalize().unwrap_or(home);
        let (generation, found) = {
            let guard = trees.read();
            let tree = guard.shown()?;
            (tree.generation, Suggestions::read(tree, &home))
        };
        let progress = Checking::default();
        let files = while_telling(
            || {
                let _ = app.emit("build-files-progress", progress.read());
            },
            || builds::verify(found, &progress),
        )?;
        if let Some(tree) = trees.write().get_mut(generation) {
            // A list is read again after a delete, so ids join what this scan already suggested.
            let listed = files.projects.iter().chain(&files.caches);
            tree.suggested.extend(listed.map(|b| b.row.id));
            // One that changed keeps its entry: it may be in the basket, and is refused from there.
            for w in &files.worktrees {
                tree.suggested.insert(w.row.id);
                tree.worktrees.insert(w.row.id, w.listed.clone());
            }
        }
        Ok(files)
    })
    .await
}

#[tauri::command]
pub async fn docker_usage() -> Result<DockerUsage> {
    off_main(|| docker::usage(&volumes::home().unwrap_or_default())).await
}

/// Removes through Docker, for good: Docker has no Trash (decision 019). Sends `docker-progress` as
/// it goes; the report is the end of it.
#[tauri::command]
pub async fn docker_remove(app: AppHandle, items: Vec<DockerItem>) -> Result<DockerReport> {
    let window = app.clone();
    let report = off_main(move || {
        docker::remove(&volumes::home().unwrap_or_default(), items, |step| {
            let _ = window.emit("docker-progress", step);
        })
    })
    .await;
    tauri::async_runtime::spawn_blocking(move || menubar::refresh(&app));
    report
}

/// `generation` is the scan the ids come from; nothing is deleted unless it is the one shown.
/// Sends `delete-progress` while the delete runs; the report is the end of it.
#[tauri::command]
pub async fn delete_items(
    app: AppHandle,
    state: State<'_, AppState>,
    generation: u64,
    ids: Vec<u32>,
    permanent: bool,
) -> Result<DeleteReport> {
    let trees = state.trees.clone();
    let window = app.clone();
    let report = off_main(move || {
        let progress = DeleteProgress::default();
        while_telling(
            || {
                let _ = window.emit("delete-progress", progress.read());
            },
            || delete_from(&trees, generation, &ids, permanent, &progress),
        )
    })
    .await;
    tauri::async_runtime::spawn_blocking(move || menubar::refresh(&app));
    report
}

#[tauri::command]
pub fn menubar_preference(app: AppHandle) -> Display {
    menubar::display(&app)
}

/// Saves and applies the menu bar display, then sends `menubar-changed`; the way back once the
/// item is hidden.
#[tauri::command]
pub async fn set_menubar_preference(app: AppHandle, display: Display) -> Result<()> {
    off_main(move || menubar::set_display(&app, display)).await
}

/// Deletes the basket and drops what went from every scan that holds it. Ids mean something only in
/// the scan of `generation`, so with another one shown nothing is deleted. What `build_files` listed
/// stays when a program started using it since, and a worktree also when it changed (decision 026).
pub fn delete_from(
    trees: &SharedTrees,
    generation: u64,
    ids: &[u32],
    permanent: bool,
    progress: &DeleteProgress,
) -> Result<DeleteReport> {
    let (suggested, listed, root, items) = {
        let guard = trees.read();
        let tree = guard.shown()?;
        if tree.generation != generation {
            return Err(Error::Msg(OTHER_SCAN.to_owned()));
        }
        let items: Vec<(u32, PathBuf, u64, u64, Kind)> = tree
            .top_level(ids)
            .into_iter()
            .map(|id| {
                (
                    id,
                    tree.path(id),
                    tree.size(id),
                    tree.files(id),
                    tree.kind(id),
                )
            })
            .collect();
        let suggested: HashSet<u32> = items
            .iter()
            .map(|&(id, ..)| id)
            .filter(|id| tree.suggested.contains(id))
            .collect();
        let listed: HashMap<u32, Listed> = items
            .iter()
            .filter_map(|(id, ..)| Some((*id, tree.worktrees.get(id)?.clone())))
            .collect();
        (suggested, listed, tree.root_path().to_path_buf(), items)
    };

    let total = items.iter().map(|(_, _, _, files, _)| files).sum();
    progress.total.store(total, Ordering::Relaxed);
    let mut ceiling = 0;

    let mut trash = trash::TrashContext::default();
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // The Finder method asks for Automation permission and plays a sound per file.
        trash.set_delete_method(DeleteMethod::NsFileManager);
    }
    let mut report = DeleteReport {
        deleted: Vec::new(),
        failed: Vec::new(),
        freed: 0,
    };
    let mut gone = Vec::new();
    let mut running: Option<(Instant, Result<Running>)> = None;
    for (id, path, size, files, kind) in items {
        ceiling += files;
        let in_use = if suggested.contains(&id) {
            if running
                .as_ref()
                .is_none_or(|(read, _)| read.elapsed() > RUNNING_FRESH_FOR)
            {
                running = Some((Instant::now(), Running::now()));
            }
            match &running {
                Some((_, Ok(now))) => now.using(&path).map(|program| {
                    format!("{program} is using this folder; quit it and try again")
                }),
                Some((_, Err(e))) => Some(e.to_string()),
                None => None,
            }
        } else {
            None
        };
        let outcome = if path == root {
            Err("the scanned folder itself is never deleted".to_owned())
        } else if kind == Kind::Shared {
            Err(SHARED_REFUSED.to_owned())
        } else if volumes::holds_docker_data(&path) {
            Err(DOCKER_REFUSED.to_owned())
        } else if let Some(refusal) = in_use {
            Err(refusal)
        } else if let Some(refusal) = listed
            .get(&id)
            .and_then(|listed| worktrees::refusal(&path, listed))
        {
            Err(refusal)
        } else if permanent {
            let entry = listed.get(&id).and_then(|_| Registration::of(&path));
            remove(&path, &|| progress.removed_one(ceiling)).inspect(|()| {
                if let Some(entry) = entry {
                    entry.drop_entry();
                }
            })
        } else if listed.contains_key(&id) {
            trash_worktree(&path, |path| trash.delete(path).map_err(|e| e.to_string()))
        } else {
            trash.delete(&path).map_err(|e| e.to_string())
        };
        match outcome {
            Ok(()) => {
                report.deleted.push(id);
                report.freed += size;
                gone.push(path);
            }
            Err(error) => report.failed.push(Failed {
                id,
                path: path.to_string_lossy().into_owned(),
                error,
            }),
        }
        // A failed item, or one moved to the Trash whole, is behind us too.
        progress.files.store(ceiling, Ordering::Relaxed);
    }

    trees.write().forget(&gone);
    Ok(report)
}

/// Its branch is freed first, and taken back when the folder does not move.
fn trash_worktree(
    path: &Path,
    trash: impl FnOnce(&Path) -> std::result::Result<(), String>,
) -> std::result::Result<(), String> {
    let detached = worktrees::detach(path).map_err(|e| e.to_string())?;
    trash(path).map_err(|error| match detached.attach() {
        Ok(()) => error,
        Err(e) => format!("{error}. {e}"),
    })
}

/// Calls `removed` after each file it unlinks.
fn remove(path: &Path, removed: &dyn Fn()) -> std::result::Result<(), String> {
    match remove_once(path, removed) {
        Err(e) if e.kind() == ErrorKind::PermissionDenied => remove_read_only(path, removed),
        other => other.map_err(|e| e.to_string()),
    }
}

fn remove_once(path: &Path, removed: &dyn Fn()) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() {
        remove_dir(CWD, path, removed)?;
    } else {
        std::fs::remove_file(path)?;
        removed();
    }
    Ok(())
}

/// `std::fs::remove_dir_all`, which cannot say how far it is (decision 016). Like it, each folder is
/// opened through its parent's handle and never through a symlink, so a folder swapped for a link
/// while the delete runs does not lead it elsewhere.
fn remove_dir<P: rustix::path::Arg + Copy>(
    parent: BorrowedFd<'_>,
    name: P,
    removed: &dyn Fn(),
) -> rustix::io::Result<()> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let dir = openat(parent, name, flags, Mode::empty())?;
    // Read whole before unlinking: removing entries while listing can make the listing skip some.
    let entries = Dir::read_from(&dir)?.collect::<rustix::io::Result<Vec<_>>>()?;
    for entry in &entries {
        let child = entry.file_name();
        if child == c"." || child == c".." {
            continue;
        }
        let outcome = is_dir(dir.as_fd(), entry).and_then(|is_dir| {
            if is_dir {
                remove_dir(dir.as_fd(), child, removed)
            } else {
                unlinkat(&dir, child, AtFlags::empty()).inspect(|()| removed())
            }
        });
        match outcome {
            // Another process removed it first.
            Err(Errno::NOENT) => {}
            other => other?,
        }
    }
    unlinkat(parent, name, AtFlags::REMOVEDIR)
}

fn is_dir(dir: BorrowedFd<'_>, entry: &rustix::fs::DirEntry) -> rustix::io::Result<bool> {
    let kind = match entry.file_type() {
        // Some file systems leave the type out of the listing.
        FileType::Unknown => {
            let stat = statat(dir, entry.file_name(), AtFlags::SYMLINK_NOFOLLOW)?;
            FileType::from_raw_mode(stat.st_mode)
        }
        kind => kind,
    };
    Ok(kind == FileType::Directory)
}

/// Unlinking needs write access to the folder holding the entry, and caches such as Go's module
/// cache are read-only all the way down, where `rm -rf` fails too. Folders inside the item go with
/// it; the parent stays, so its mode is put back.
fn remove_read_only(path: &Path, removed: &dyn Fn()) -> std::result::Result<(), String> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    let restore = match parent {
        Some(parent) => writable(parent)?.map(|mode| (parent, mode)),
        None => None,
    };
    let outcome = unlock(path).and_then(|()| remove_once(path, removed).map_err(|e| e.to_string()));
    if let Some((parent, mode)) = restore {
        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(mode))
            .map_err(|e| format!("{e} restoring the mode of {}", parent.display()))?;
    }
    outcome
}

/// Gives the owner full access to a folder lacking it, returning its old mode.
fn writable(dir: &Path) -> std::result::Result<Option<u32>, String> {
    let mode = std::fs::symlink_metadata(dir)
        .map_err(|e| format!("{e}: {}", dir.display()))?
        .permissions()
        .mode();
    if mode & OWNER_ALL == OWNER_ALL {
        return Ok(None);
    }
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode | OWNER_ALL))
        .map_err(|e| format!("{e}: {}", dir.display()))?;
    Ok(Some(mode))
}

/// Makes every folder under `path` writable; symlinks are not followed.
fn unlock(path: &Path) -> std::result::Result<(), String> {
    if !std::fs::symlink_metadata(path)
        .map_err(|e| format!("{e}: {}", path.display()))?
        .is_dir()
    {
        return Ok(());
    }
    writable(path)?;
    for entry in std::fs::read_dir(path).map_err(|e| format!("{e}: {}", path.display()))? {
        let entry = entry.map_err(|e| format!("{e}: {}", path.display()))?;
        if entry
            .file_type()
            .map_err(|e| format!("{e}: {}", entry.path().display()))?
            .is_dir()
        {
            unlock(&entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::worktrees::fixture::{Home, sh};
    use crate::tree::ROOT;

    fn scanned(root: &Path) -> SharedTrees {
        let s = scan::scan(root, &Progress::default()).unwrap();
        let tree = Tree::new(1, s.root, s.arena);
        let mut trees = Trees::default();
        trees.add(tree);
        Arc::new(RwLock::new(trees))
    }

    fn id_of(tree: &SharedTrees, name: &str) -> u32 {
        let guard = tree.read();
        let t = guard.shown().unwrap();
        (0..t.node_count() as u32)
            .find(|&id| t.path(id).file_name().is_some_and(|n| n == name))
            .unwrap()
    }

    #[test]
    fn given_a_basket_when_deleted_permanently_then_files_go_and_the_tree_shrinks() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir(root.join("dir")).unwrap();
        std::fs::write(root.join("dir/inner.bin"), vec![1u8; 100_000]).unwrap();
        std::fs::write(root.join("keep.bin"), vec![1u8; 10]).unwrap();
        let tree = scanned(root);
        let (dir, inner) = (id_of(&tree, "dir"), id_of(&tree, "inner.bin"));
        let before = tree.read().shown().unwrap().size(ROOT);

        let report = delete_from(
            &tree,
            1,
            &[inner, dir, ROOT],
            true,
            &DeleteProgress::default(),
        )
        .unwrap();

        assert_eq!(report.deleted, vec![dir]);
        assert!(report.failed.is_empty());
        assert!(report.freed >= 100_000);
        assert!(!root.join("dir").exists());
        assert!(root.join("keep.bin").exists());
        assert_eq!(
            tree.read().shown().unwrap().size(ROOT),
            before - report.freed
        );
    }

    #[test]
    fn given_a_finished_scan_when_progress_is_read_twice_then_folders_come_biggest_first_and_errors_once()
     {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for (dir, len) in [("small", 4_000), ("big", 400_000), ("mid", 40_000)] {
            std::fs::create_dir(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("f.bin"), vec![1u8; len]).unwrap();
        }
        std::fs::create_dir(root.join("locked")).unwrap();
        std::fs::set_permissions(root.join("locked"), std::fs::Permissions::from_mode(0o000))
            .unwrap();
        let progress = Progress::default();
        scan::scan(root, &progress).unwrap();
        std::fs::set_permissions(root.join("locked"), std::fs::Permissions::from_mode(0o755))
            .unwrap();

        let mut sent = 0;
        let first = ScanProgress::read(1, &progress, &mut sent);
        let second = ScanProgress::read(1, &progress, &mut sent);

        let names: Vec<&str> = first.top_level.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(&names[..3], ["big", "mid", "small"]);
        assert!(first.top_level.iter().all(|t| t.done));
        assert_eq!(first.unreadable.len(), 1);
        assert!(first.unreadable[0].path.ends_with("/locked"));
        assert!(second.unreadable.is_empty());
        assert_eq!(second.top_level, first.top_level);
    }

    #[test]
    fn given_clones_in_a_folder_when_the_shared_node_and_then_the_folder_are_deleted_then_only_the_folder_goes_and_frees_what_it_showed()
     {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir(root.join("set")).unwrap();
        std::fs::write(root.join("set/orig.bin"), vec![4u8; 500_000]).unwrap();
        let cloned = Command::new("cp")
            .arg("-c")
            .arg(root.join("set/orig.bin"))
            .arg(root.join("set/copy.bin"))
            .status()
            .unwrap();
        assert!(cloned.success());
        let tree = scanned(root);
        let set = id_of(&tree, "set");
        let shared = id_of(&tree, scan::SHARED_NAME);
        let shown = tree.read().shown().unwrap().size(set);

        let refused = delete_from(&tree, 1, &[shared], true, &DeleteProgress::default()).unwrap();
        assert!(refused.deleted.is_empty());
        assert_eq!(refused.failed[0].error, SHARED_REFUSED);
        assert!(root.join("set/orig.bin").exists());

        let report = delete_from(&tree, 1, &[set], true, &DeleteProgress::default()).unwrap();
        assert_eq!(report.deleted, vec![set]);
        assert_eq!(report.freed, shown);
        assert!(!root.join("set").exists());
    }

    fn set_mode(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn given_read_only_folders_like_a_go_module_cache_when_deleted_permanently_then_they_go_and_the_parent_keeps_its_mode()
     {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let cache = root.join("mod");
        std::fs::create_dir_all(cache.join("pkg@v1/inner")).unwrap();
        std::fs::write(cache.join("pkg@v1/inner/a.go"), vec![1u8; 10_000]).unwrap();
        std::fs::write(cache.join("keep.go"), b"x").unwrap();
        for dir in ["pkg@v1/inner", "pkg@v1", ""] {
            set_mode(&cache.join(dir), 0o555);
        }
        let tree = scanned(root);
        let pkg = id_of(&tree, "pkg@v1");

        let report = delete_from(&tree, 1, &[pkg], true, &DeleteProgress::default()).unwrap();
        let mode = std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777;
        set_mode(&cache, 0o755);

        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(report.deleted, vec![pkg]);
        assert!(!cache.join("pkg@v1").exists());
        assert!(cache.join("keep.go").exists());
        assert_eq!(mode, 0o555);
    }

    #[test]
    fn given_ids_from_a_scan_no_longer_shown_when_deleting_then_nothing_goes() {
        let tmp = tempfile::tempdir().unwrap();
        for dir in ["a", "b"] {
            std::fs::create_dir(tmp.path().join(dir)).unwrap();
            std::fs::write(tmp.path().join(dir).join("f"), b"x").unwrap();
        }
        let trees = scanned(&tmp.path().join("a"));
        let id = id_of(&trees, "f");
        let s = scan::scan(&tmp.path().join("b"), &Progress::default()).unwrap();
        trees.write().add(Tree::new(2, s.root, s.arena));

        let refused = delete_from(&trees, 1, &[id], true, &DeleteProgress::default());

        assert_eq!(refused.unwrap_err().to_string(), OTHER_SCAN);
        assert!(tmp.path().join("a/f").exists());
        assert!(tmp.path().join("b/f").exists());
    }

    #[test]
    fn given_a_vanished_file_when_deleted_then_it_is_reported_as_failed() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("gone.bin"), b"x").unwrap();
        let tree = scanned(tmp.path());
        let gone = id_of(&tree, "gone.bin");
        std::fs::remove_file(tmp.path().join("gone.bin")).unwrap();

        let report = delete_from(&tree, 1, &[gone], true, &DeleteProgress::default()).unwrap();

        assert!(report.deleted.is_empty());
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].id, gone);
    }

    #[test]
    fn given_nested_folders_and_a_link_when_deleted_permanently_then_every_file_is_counted_and_the_link_is_not_followed()
     {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("dir/a/b")).unwrap();
        std::fs::create_dir(root.join("outside")).unwrap();
        std::fs::write(root.join("outside/stay.bin"), b"x").unwrap();
        for file in ["dir/1", "dir/a/2", "dir/a/b/3", "dir/a/b/4"] {
            std::fs::write(root.join(file), b"x").unwrap();
        }
        std::os::unix::fs::symlink(root.join("outside"), root.join("dir/link")).unwrap();
        let removed = AtomicU64::new(0);

        remove(&root.join("dir"), &|| {
            removed.fetch_add(1, Ordering::Relaxed);
        })
        .unwrap();

        assert_eq!(removed.into_inner(), 5);
        assert!(!root.join("dir").exists());
        assert!(root.join("outside/stay.bin").exists());
    }

    #[test]
    fn given_files_added_since_the_scan_and_a_vanished_item_when_deleted_then_progress_ends_at_the_scanned_total()
     {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir(root.join("dir")).unwrap();
        std::fs::write(root.join("dir/scanned"), b"x").unwrap();
        std::fs::write(root.join("gone"), b"x").unwrap();
        let tree = scanned(root);
        let ids = [id_of(&tree, "dir"), id_of(&tree, "gone")];
        std::fs::write(root.join("dir/new1"), b"x").unwrap();
        std::fs::write(root.join("dir/new2"), b"x").unwrap();
        std::fs::remove_file(root.join("gone")).unwrap();
        let progress = DeleteProgress::default();

        let report = delete_from(&tree, 1, &ids, true, &progress).unwrap();

        assert_eq!(report.deleted, vec![ids[0]]);
        assert_eq!(report.failed.len(), 1);
        assert_eq!(progress.read(), DeleteStep { files: 2, total: 2 });
    }

    #[test]
    fn given_folder_in_use_since_listing_when_deleting_then_refused_and_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        for dir in ["used", "free"] {
            std::fs::create_dir(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("a"), b"x").unwrap();
        }
        let tree = scanned(&root);
        let (used, free) = (id_of(&tree, "used"), id_of(&tree, "free"));
        let listed = [used, free];
        tree.write().get_mut(1).unwrap().suggested.extend(listed);
        let mut program = Command::new("/bin/sleep")
            .arg("30")
            .current_dir(root.join("used"))
            .spawn()
            .unwrap();

        let report = delete_from(&tree, 1, &[used, free], true, &DeleteProgress::default());
        program.kill().unwrap();
        program.wait().unwrap();

        let report = report.unwrap();
        assert_eq!(report.deleted, vec![free]);
        assert!(report.failed[0].error.starts_with("sleep is using"));
        assert!(root.join("used/a").exists());
    }

    /// The home's one worktree, listed the way `build_files` lists it.
    fn listed_worktree(home: &Home) -> (SharedTrees, u32) {
        let worktree = home.listed().remove(0);
        let trees = scanned(&home.path);
        let id = id_of(&trees, "task");
        let mut guard = trees.write();
        let tree = guard.get_mut(1).unwrap();
        tree.suggested.insert(id);
        tree.worktrees.insert(id, worktree.listed);
        drop(guard);
        (trees, id)
    }

    #[test]
    fn given_a_worktree_changed_since_listing_when_deleting_then_refused_and_kept() {
        let home = Home::new();
        let (trees, id) = listed_worktree(&home);
        home.put("Cargo.toml", "edited");
        let report = delete_from(&trees, 1, &[id], true, &DeleteProgress::default()).unwrap();
        assert!(report.deleted.is_empty());
        assert!(
            report.failed[0]
                .error
                .contains("changes since it was listed")
        );
        assert!(home.worktree.join("Cargo.toml").exists());
    }

    #[test]
    fn given_a_new_ignored_file_since_listing_when_deleting_then_refused_and_kept() {
        let home = Home::new();
        home.put(".env", "KEY=1");
        let (trees, id) = listed_worktree(&home);
        home.put("notes.log", "x");
        let report = delete_from(&trees, 1, &[id], true, &DeleteProgress::default()).unwrap();
        assert!(report.deleted.is_empty());
        assert!(report.failed[0].error.contains("now holds notes.log,"));
        assert!(home.worktree.join("notes.log").exists());
    }

    #[test]
    fn given_a_worktree_when_deleted_permanently_then_branch_stays_and_registration_goes() {
        let home = Home::new();
        home.put(".env", "KEY=1");
        let (trees, id) = listed_worktree(&home);
        let report = delete_from(&trees, 1, &[id], true, &DeleteProgress::default()).unwrap();
        assert_eq!(report.deleted, [id]);
        assert!(!home.worktree.exists());
        assert!(!home.repo.join(".git/worktrees/task").exists());
        sh(&home.repo, &["switch", "-q", "task"]);
    }

    #[test]
    fn given_a_worktree_moved_away_when_put_back_then_it_works_and_its_branch_was_free() {
        let home = Home::new();
        let away = home.path.join("away");
        trash_worktree(&home.worktree, |path| {
            std::fs::rename(path, &away).map_err(|e| e.to_string())
        })
        .unwrap();
        sh(&home.repo, &["switch", "-q", "task"]);
        sh(&home.repo, &["switch", "-q", "main"]);
        std::fs::rename(&away, &home.worktree).unwrap();
        sh(&home.worktree, &["switch", "-q", "task"]);
    }

    #[test]
    fn given_a_worktree_that_will_not_move_when_trashing_then_it_keeps_its_branch() {
        let home = Home::new();
        let error = trash_worktree(&home.worktree, |_| Err("no Trash here".to_owned()));
        assert_eq!(error, Err("no Trash here".to_owned()));
        assert_eq!(sh(&home.worktree, &["branch", "--show-current"]), "task");
    }
}
