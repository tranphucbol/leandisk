//! Asks git whether a build folder is safe to call rebuildable: ignored, and with nothing tracked
//! inside. Anything git cannot answer counts as not confirmed.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use rayon::prelude::*;

/// Without the command line tools `/usr/bin/git` opens an install dialog instead of running.
pub fn available() -> bool {
    Command::new("xcode-select")
        .arg("-p")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// The repository a folder sits in.
pub fn repository(folder: &Path) -> Option<&Path> {
    folder
        .ancestors()
        .skip(1)
        .find(|dir| dir.join(".git").exists())
}

/// The confirmed folders, each with the last activity in its project. `checked` hears how many
/// folders each answer settled.
pub fn confirm<'a>(
    folders: impl Iterator<Item = &'a Path>,
    checked: &(dyn Fn(usize) + Sync),
) -> HashMap<PathBuf, SystemTime> {
    let mut repos: HashMap<&Path, Vec<&Path>> = HashMap::new();
    for folder in folders {
        if let Some(repo) = repository(folder) {
            repos.entry(repo).or_default().push(folder);
        } else {
            checked(1);
        }
    }
    repos
        .into_par_iter()
        .flat_map_iter(|(repo, folders)| {
            let confirmed = confirm_in(repo, &folders).unwrap_or_default();
            checked(folders.len());
            confirmed
        })
        .collect()
}

fn confirm_in(repo: &Path, folders: &[&Path]) -> Option<Vec<(PathBuf, SystemTime)>> {
    let relative: Vec<&Path> = folders
        .iter()
        .filter_map(|f| f.strip_prefix(repo).ok())
        .collect();
    let ignored = ignored(repo, &relative)?;
    if ignored.is_empty() {
        return Some(Vec::new());
    }
    let listed = run(
        git(repo).args(["ls-files", "-z", "-c", "-o", "--exclude-standard"]),
        &[],
    )?;
    let files: Vec<&Path> = paths(&listed).collect();
    let active = files
        .iter()
        .filter_map(|f| modified(&repo.join(f)))
        .chain(git_activity(repo))
        .max()?;
    Some(
        relative
            .iter()
            .filter(|folder| ignored.contains(**folder))
            .filter(|folder| !files.iter().any(|f| f.starts_with(folder)))
            .map(|folder| {
                let path = repo.join(folder);
                let built = built_at(&path).map_or(active, |built| built.max(active));
                (path, built)
            })
            .collect(),
    )
}

/// The folders git ignores, which leaves out any that is itself tracked.
fn ignored(repo: &Path, folders: &[&Path]) -> Option<HashSet<PathBuf>> {
    let mut input = Vec::new();
    for folder in folders {
        input.extend_from_slice(folder.as_os_str().as_bytes());
        // Marks it as a folder, so a `target/` rule matches.
        input.extend_from_slice(b"/\0");
    }
    let out = run(git(repo).args(["check-ignore", "-z", "--stdin"]), &input)?;
    Some(
        paths(&out)
            .map(|p| p.components().collect::<PathBuf>())
            .collect(),
    )
}

/// The newest of the index and the HEAD log, so a commit or a checkout counts as activity.
pub(super) fn git_activity(repo: &Path) -> Vec<SystemTime> {
    let dot_git = repo.join(".git");
    let dir = if dot_git.is_dir() {
        dot_git
    } else {
        // A worktree's `.git` is a file naming its own folder in the main repository.
        let Ok(text) = std::fs::read_to_string(&dot_git) else {
            return Vec::new();
        };
        let Some(dir) = text.strip_prefix("gitdir:") else {
            return Vec::new();
        };
        repo.join(dir.trim())
    };
    ["index", "logs/HEAD"]
        .iter()
        .filter_map(|name| modified(&dir.join(name)))
        .collect()
}

/// A build or an install changes the folder or its direct children even when no source changed.
fn built_at(folder: &Path) -> Option<SystemTime> {
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| modified(&entry.path()))
        .chain(modified(folder))
        .max()
}

pub(super) fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::symlink_metadata(path).ok()?.modified().ok()
}

pub(super) fn paths(output: &[u8]) -> impl Iterator<Item = &Path> {
    output
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| Path::new(OsStr::from_bytes(p)))
}

/// A repository's own config can name a program for git to run as its file system monitor, and
/// these repositories are whatever the scan came across.
pub(super) fn git(repo: &Path) -> Command {
    let mut git = Command::new("/usr/bin/git");
    git.arg("-C")
        .arg(repo)
        .args(["-c", "core.fsmonitor=false"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        // A partial clone would otherwise download what it lacks (decision 010).
        .env("GIT_NO_LAZY_FETCH", "1");
    for inherited in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        git.env_remove(inherited);
    }
    git
}

/// `check-ignore` answers "none of them" with exit code 1.
const NOTHING_MATCHED: i32 = 1;

pub(super) fn run(command: &mut Command, input: &[u8]) -> Option<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let output = std::thread::scope(|scope| {
        // Written from a second thread: git can fill its output pipe before it has read it all.
        scope.spawn(move || stdin.write_all(input));
        child.wait_with_output()
    })
    .ok()?;
    let answered = output.status.success()
        || (output.status.code() == Some(NOTHING_MATCHED) && output.stdout.is_empty());
    answered.then_some(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    fn repo(ignore: &str) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        sh(tmp.path(), &["init", "-q"]);
        std::fs::write(tmp.path().join(".gitignore"), ignore).unwrap();
        std::fs::create_dir(tmp.path().join("target")).unwrap();
        std::fs::write(tmp.path().join("target/out"), b"x").unwrap();
        tmp
    }

    fn sh(repo: &Path, args: &[&str]) {
        assert!(git(repo).args(args).status().unwrap().success());
    }

    fn confirmed(repo: &Path) -> Option<SystemTime> {
        let target = repo.join("target");
        confirm([target.as_path()].into_iter(), &|_| {})
            .get(&target)
            .copied()
    }

    fn age(path: &Path, days: u32) {
        std::fs::File::open(path)
            .unwrap()
            .set_modified(SystemTime::now() - DAY * days)
            .unwrap();
    }

    #[test]
    fn given_an_ignored_folder_when_checking_git_then_confirmed() {
        assert!(confirmed(repo("target/\n").path()).is_some());
    }

    #[test]
    fn given_folder_not_ignored_when_checking_git_then_not_confirmed() {
        assert!(confirmed(repo("other/\n").path()).is_none());
    }

    #[test]
    fn given_tracked_file_inside_when_checking_git_then_not_confirmed() {
        let repo = repo("target/\n");
        sh(repo.path(), &["add", "-f", "target/out"]);
        assert!(confirmed(repo.path()).is_none());
    }

    #[test]
    fn given_folder_outside_repository_when_checking_git_then_not_confirmed() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("target")).unwrap();
        assert!(confirmed(tmp.path()).is_none());
    }

    #[test]
    fn given_a_broken_repository_when_checking_git_then_not_confirmed() {
        let repo = repo("target/\n");
        std::fs::write(repo.path().join(".git/HEAD"), b"").unwrap();
        assert!(confirmed(repo.path()).is_none());
    }

    #[test]
    fn given_repository_with_fsmonitor_when_checking_git_then_program_not_run() {
        let repo = repo("target/\n");
        let mark = repo.path().join("ran");
        let hook = format!("touch '{}' #", mark.display());
        sh(repo.path(), &["config", "core.fsmonitor", &hook]);
        assert!(confirmed(repo.path()).is_some());
        assert!(!mark.exists());
    }

    #[test]
    fn given_recent_untracked_file_when_dating_project_then_not_idle() {
        let repo = repo("target/\n");
        for path in [".gitignore", "target", "target/out"] {
            age(&repo.path().join(path), 60);
        }
        let idle = confirmed(repo.path()).unwrap();
        assert!(idle.elapsed().unwrap() > DAY * 59);

        std::fs::write(repo.path().join("draft.rs"), b"x").unwrap();
        assert!(confirmed(repo.path()).unwrap().elapsed().unwrap() < DAY);
    }

    #[test]
    fn given_a_recent_build_of_old_sources_when_dating_project_then_not_idle() {
        let repo = repo("target/\n");
        age(&repo.path().join(".gitignore"), 60);
        assert!(confirmed(repo.path()).unwrap().elapsed().unwrap() < DAY);
    }
}
