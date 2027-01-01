//! Git worktrees nobody has used for a while, and what deleting one would lose. Its branch and its
//! commits live in the main repository; only what git does not have goes with the folder
//! (decision 026). Anything git cannot answer leaves the worktree out.

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Serialize;

use super::git::{git, git_activity, modified, paths, run};
use super::{EXTERNAL_VOLUMES, NODE_MODULES, has_lockfile, made_by_a_tool};
use crate::error::{Error, Result};
use crate::tree::{FileRow, Kind, ROOT, Tree};

/// Shorter than a build folder's: a worktree is made for one task, and its branch outlives it.
pub const IDLE_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Folders of home that hold no worktree anyone would clear from here.
const NOT_SEARCHED: [&str; 3] = ["Library", ".Trash", "OrbStack"];
const VOLUME_TRASH: &str = ".Trashes";

const DOT_GIT: &str = ".git";
const REGISTRATIONS: &str = "worktrees";

/// What git keeps in a worktree's registration while an operation waits to be finished.
const UNFINISHED: [&str; 6] = [
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "BISECT_LOG",
    "rebase-merge",
    "rebase-apply",
];
/// `git worktree lock` is the user saying to keep it.
const LOCKED: &str = "locked";
/// Repositories of its submodules, with commits that may be nowhere else.
const SUBMODULES: &str = "modules";
const SUBMODULE_MODE: &str = "160000";

const FINDER_NOTE: &str = ".DS_Store";
/// Usually made by a build, so they are named after files such as `.env`.
const OUTPUT: [&str; 4] = ["dist", "coverage", "out", "test-results"];

const CHANGED: &str = "This worktree has changes since it was listed";

#[derive(Debug)]
pub struct Found {
    pub path: PathBuf,
    /// Folders inside that a tool can make again, if git ignores them.
    builds: Vec<PathBuf>,
    row: FileRow,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    pub row: FileRow,
    /// The folder's name, after its repository's unless it already starts with that.
    pub title: String,
    /// Milliseconds since 1970 of the last activity.
    pub active_at: u64,
    pub used_by: Option<String>,
    /// What is lost with it, as the window names it.
    pub not_in_git: Vec<String>,
    #[serde(skip)]
    pub listed: Listed,
}

/// What a worktree held when it was listed; anything more stops the delete.
#[derive(Clone, Debug, Default)]
pub struct Listed {
    builds: Vec<PathBuf>,
    ignored: HashSet<PathBuf>,
}

#[derive(Debug)]
struct Checked {
    repository: PathBuf,
    active: SystemTime,
    /// Relative to the worktree: ignored, and nothing a tool is known to make again.
    ignored: Vec<PathBuf>,
}

/// Reads the tree only, never the disk. The scan's own root is left out, since it is never deleted.
pub fn find(tree: &Tree, home: &Path) -> Vec<Found> {
    let mut folders = Vec::new();
    tree.walk(ROOT, |id, _| {
        if tree.name(id) == DOT_GIT && tree.kind(id) == Kind::File && tree.parent(id) != ROOT {
            folders.push(tree.parent(id));
        }
    });
    folders
        .into_iter()
        .filter_map(|id| {
            let path = tree.path(id);
            searched(&path, home).then(|| Found {
                builds: build_folders(tree, id, &path),
                row: tree.row(id),
                path,
            })
        })
        .collect()
}

fn searched(path: &Path, home: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(home) else {
        return path.starts_with(EXTERNAL_VOLUMES)
            && !path.components().any(|c| c.as_os_str() == VOLUME_TRASH);
    };
    matches!(inside.components().next(),
        Some(Component::Normal(top)) if !NOT_SEARCHED.iter().any(|name| top == *name))
}

fn build_folders(tree: &Tree, worktree: u32, path: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(worktree, path.to_path_buf())];
    while let Some((id, path)) = stack.pop() {
        for child in tree.live_children(id) {
            if tree.kind(child) != Kind::Dir {
                continue;
            }
            let inside = path.join(tree.name(child));
            if !made_by_a_tool(tree, id, child) {
                stack.push((child, inside));
            } else if !tree.holds(child, DOT_GIT) {
                out.push(inside);
            }
        }
    }
    out
}

/// The worktree as the window shows it, when it is idle and nothing but what it names is lost.
pub fn list(found: Found, used_by: Option<String>, now: SystemTime) -> Option<Worktree> {
    let checked = check(&found.path, &found.builds)?;
    // A date in the future is a clock gone wrong, not an idle worktree.
    if now.duration_since(checked.active).ok()? < IDLE_AFTER {
        return None;
    }
    let active = checked.active.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    Some(Worktree {
        title: title(&found.path, &checked.repository),
        active_at: active.as_millis() as u64,
        used_by,
        not_in_git: named(&checked.ignored),
        listed: Listed {
            builds: found.builds,
            ignored: checked.ignored.into_iter().collect(),
        },
        row: found.row,
    })
}

/// Why a listed worktree must stay after all, asked just before it goes.
pub fn refusal(path: &Path, listed: &Listed) -> Option<String> {
    let Some(checked) = check(path, &listed.builds) else {
        return Some(CHANGED.to_owned());
    };
    let new: Vec<PathBuf> = checked
        .ignored
        .into_iter()
        .filter(|file| !listed.ignored.contains(file))
        .collect();
    (!new.is_empty()).then(|| {
        format!(
            "It now holds {}, which git doesn't have",
            named(&new).join(", ")
        )
    })
}

fn check(path: &Path, builds: &[PathBuf]) -> Option<Checked> {
    let registration = registration(path)?;
    let busy = UNFINISHED.iter().chain([&LOCKED, &SUBMODULES]);
    if busy
        .into_iter()
        .any(|name| registration.join(name).exists())
        || runs_its_own_filter(path)?
    {
        return None;
    }
    let changes = run(
        git(path).args([
            "status",
            "--porcelain",
            "-z",
            // Each of these can be turned off in the user's or the repository's config.
            "--untracked-files=normal",
            "--ignore-submodules=none",
            "--no-renames",
        ]),
        &[],
    )?;
    let only_here = run(
        git(path).args([
            "rev-list",
            "--max-count=1",
            "HEAD",
            "--not",
            "--branches",
            "--tags",
            "--remotes",
        ]),
        &[],
    )?;
    if !changes.is_empty() || !only_here.is_empty() {
        return None;
    }
    let tracked = run(git(path).args(["ls-files", "-v", "-s", "-z"]), &[])?;
    let tracked = tracked_files(path, &tracked)?;
    let active = tracked
        .iter()
        .filter_map(|file| modified(file))
        .chain(git_activity(path))
        .max()?;
    Some(Checked {
        repository: registration.parent()?.parent()?.to_path_buf(),
        active,
        ignored: ignored(path, builds)?,
    })
}

/// The worktree's own folder in its repository, when that folder names this path back. A submodule
/// has none there, and a copied or moved worktree is named by neither.
fn registration(path: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(path.join(DOT_GIT)).ok()?;
    let dir = path
        .join(text.strip_prefix("gitdir:")?.trim())
        .canonicalize()
        .ok()?;
    if dir.parent()?.file_name()? != REGISTRATIONS {
        return None;
    }
    let back = std::fs::read_to_string(dir.join("gitdir")).ok()?;
    let back = dir.join(back.trim()).canonicalize().ok()?;
    (back == path.join(DOT_GIT).canonicalize().ok()?).then_some(dir)
}

/// `git status` runs a clean filter on files whose dates changed. One from the user's own config is
/// theirs; one from the repository's is a program the scan came across.
fn runs_its_own_filter(path: &Path) -> Option<bool> {
    let out = run(
        git(path).args([
            "config",
            "-z",
            "--show-scope",
            "--name-only",
            "--get-regexp",
            r"^filter\..*\.(clean|process)$",
        ]),
        &[],
    )?;
    Some(
        out.split(|b| *b == 0)
            .any(|f| f == b"local" || f == b"worktree"),
    )
}

/// Every tracked file, or nothing when one could hide an edit from `git status`. Each entry reads
/// `H 100644 <id> 0<tab>path`.
fn tracked_files(path: &Path, listing: &[u8]) -> Option<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in listing.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let tab = entry.iter().position(|b| *b == b'\t')?;
        let (about, name) = (std::str::from_utf8(&entry[..tab]).ok()?, &entry[tab + 1..]);
        let file = path.join(paths(name).next()?);
        let mut about = about.split(' ');
        let (tag, mode) = (about.next()?, about.next()?);
        // Lowercase is `assume-unchanged`; S is `skip-worktree`, which a sparse checkout sets on
        // files it leaves out.
        let unwatched =
            tag.chars().any(char::is_lowercase) || (tag == "S" && file.symlink_metadata().is_ok());
        let submodule = mode == SUBMODULE_MODE && file.join(DOT_GIT).exists();
        if unwatched || submodule {
            return None;
        }
        files.push(file);
    }
    Some(files)
}

fn ignored(path: &Path, builds: &[PathBuf]) -> Option<Vec<PathBuf>> {
    let out = run(
        git(path).args([
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
        ]),
        &[],
    )?;
    Some(
        paths(&out)
            // Drops the slash git ends a folder with.
            .map(|p| p.components().collect::<PathBuf>())
            .filter(|p| {
                let full = path.join(p);
                let rebuilt = builds.contains(&full)
                    && (!full.ends_with(NODE_MODULES) || has_lockfile(&full));
                !rebuilt && !p.ends_with(FINDER_NOTE) && !full.is_symlink()
            })
            .collect(),
    )
}

/// Short enough for a row, and never a folder's bare name when git has the rest of that folder.
fn named(ignored: &[PathBuf]) -> Vec<String> {
    let all: HashSet<&Path> = ignored.iter().map(PathBuf::as_path).collect();
    let mut output: BTreeMap<&str, Vec<&Path>> = BTreeMap::new();
    let mut kept: BTreeMap<&Path, Vec<&Path>> = BTreeMap::new();
    for &path in &all {
        // Git lists an ignored folder, and sometimes what is inside it as well.
        if path.ancestors().skip(1).any(|above| all.contains(above)) {
            continue;
        }
        match OUTPUT.iter().find(|name| path.ends_with(name)) {
            Some(name) => output.entry(name).or_default().push(path),
            None => kept
                .entry(path.parent().unwrap_or(path))
                .or_default()
                .push(path),
        }
    }
    let mut names = Vec::new();
    for (folder, mut files) in kept {
        if files.len() > 1 && !folder.as_os_str().is_empty() {
            names.push(format!("{} items in {}", files.len(), folder.display()));
        } else {
            files.sort();
            names.extend(files.iter().map(|f| f.display().to_string()));
        }
    }
    names.extend(output.into_iter().map(|(name, folders)| match folders[..] {
        [one] => one.display().to_string(),
        _ => format!("{} {name} folders", folders.len()),
    }));
    names
}

fn title(path: &Path, repository: &Path) -> String {
    let name = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let repo = if repository.ends_with(DOT_GIT) {
        name(repository.parent().unwrap_or(repository))
    } else {
        name(repository).trim_end_matches(DOT_GIT).to_owned()
    };
    let folder = name(path);
    if folder.starts_with(&repo) {
        folder
    } else {
        format!("{repo}/{folder}")
    }
}

/// A worktree taken off its branch, and what puts it back.
pub struct Detached {
    path: PathBuf,
    branch: Option<String>,
}

/// Takes the worktree off its branch, which the repository could otherwise neither switch to nor
/// delete while the folder is in the Trash. Files stay as they are, and a folder put back works.
pub fn detach(path: &Path) -> Result<Detached> {
    let failed = || {
        Error::Msg(format!(
            "git could not free the branch of {}",
            path.display()
        ))
    };
    let text = |out: Vec<u8>| {
        String::from_utf8(out)
            .map(|s| s.trim().to_owned())
            .map_err(|_| failed())
    };
    let branch =
        text(run(git(path).args(["symbolic-ref", "-q", "HEAD"]), &[]).ok_or_else(failed)?)?;
    if branch.is_empty() {
        return Ok(Detached {
            path: path.to_path_buf(),
            branch: None,
        });
    }
    let commit = text(run(git(path).args(["rev-parse", "HEAD"]), &[]).ok_or_else(failed)?)?;
    run(
        without_hooks(path).args(["update-ref", "--no-deref", "HEAD", &commit]),
        &[],
    )
    .ok_or_else(failed)?;
    Ok(Detached {
        path: path.to_path_buf(),
        branch: Some(branch),
    })
}

impl Detached {
    pub fn attach(self) -> Result<()> {
        let Some(branch) = self.branch else {
            return Ok(());
        };
        run(
            without_hooks(&self.path).args(["symbolic-ref", "HEAD", &branch]),
            &[],
        )
        .map(drop)
        .ok_or_else(|| {
            Error::Msg(format!(
                "git could not put {} back on {branch}",
                self.path.display()
            ))
        })
    }
}

/// A worktree's entry in its repository, read while the folder still exists.
pub struct Registration {
    path: PathBuf,
    repository: PathBuf,
}

impl Registration {
    pub fn of(path: &Path) -> Option<Registration> {
        Some(Registration {
            path: path.to_path_buf(),
            repository: registration(path)?.parent()?.parent()?.to_path_buf(),
        })
    }

    /// Call once the folder is gone. Not `git worktree prune`, which also drops worktrees on a disk
    /// that is not connected. A failure leaves an entry git lists as prunable and clears itself.
    pub fn drop_entry(self) {
        if !self.path.exists() {
            run(
                without_hooks(&self.repository)
                    .args(["worktree", "remove"])
                    .arg(&self.path),
                &[],
            );
        }
    }
}

fn without_hooks(repo: &Path) -> std::process::Command {
    let mut git = git(repo);
    git.args(["-c", "core.hooksPath=/dev/null"]);
    git
}

#[cfg(test)]
pub(crate) mod fixture {
    use super::*;

    fn walk(path: &Path, out: &mut Vec<PathBuf>) {
        if path.is_symlink() {
            return;
        }
        if path.is_dir() {
            for entry in std::fs::read_dir(path).unwrap() {
                walk(&entry.unwrap().path(), out);
            }
        }
        out.push(path.to_path_buf());
    }

    /// A home folder with a repository at `shop` and its worktree at `task`, on branch `task`.
    pub struct Home {
        _tmp: tempfile::TempDir,
        pub path: PathBuf,
        pub repo: PathBuf,
        pub worktree: PathBuf,
    }

    pub fn sh(repo: &Path, args: &[&str]) -> String {
        let out = git(repo)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(["-c", "protocol.file.allow=always"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    impl Home {
        pub fn new() -> Home {
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().canonicalize().unwrap();
            let (repo, worktree) = (path.join("shop"), path.join("task"));
            std::fs::create_dir(&repo).unwrap();
            sh(&repo, &["init", "-q", "-b", "main"]);
            std::fs::write(repo.join(".gitignore"), "target/\n.env\n*.log\n").unwrap();
            std::fs::write(repo.join("Cargo.toml"), "[package]\n").unwrap();
            sh(&repo, &["add", "."]);
            sh(&repo, &["commit", "-q", "-m", "start"]);
            sh(
                &repo,
                &[
                    "worktree",
                    "add",
                    "-q",
                    "-b",
                    "task",
                    worktree.to_str().unwrap(),
                ],
            );
            Home {
                _tmp: tmp,
                path,
                repo,
                worktree,
            }
        }

        pub fn put(&self, file: &str, text: &str) {
            let path = self.worktree.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }

        pub fn age(&self, days: u32) {
            let mut all = Vec::new();
            walk(&self.worktree, &mut all);
            walk(&self.repo.join(".git/worktrees"), &mut all);
            let then = SystemTime::now() - Duration::from_secs(24 * 60 * 60) * days;
            for path in all {
                std::fs::File::open(path)
                    .unwrap()
                    .set_modified(then)
                    .unwrap();
            }
        }

        /// What is listed once everything in the worktree is a month old.
        pub fn listed(&self) -> Vec<Worktree> {
            self.age(30);
            self.listed_as_dated()
        }

        pub fn listed_as_dated(&self) -> Vec<Worktree> {
            let s = crate::scan::scan(&self.path, &crate::scan::Progress::default()).unwrap();
            find(&Tree::new(1, s.root, s.arena), &self.path)
                .into_iter()
                .filter_map(|w| list(w, None, SystemTime::now()))
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::{Home, sh};
    use super::*;

    fn not_in_git(home: &Home) -> Vec<String> {
        let mut listed = home.listed();
        assert_eq!(listed.len(), 1);
        listed.remove(0).not_in_git
    }

    #[test]
    fn given_a_clean_idle_worktree_when_checking_then_listed() {
        let home = Home::new();
        let listed = home.listed();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].title, "shop/task");
        assert!(listed[0].not_in_git.is_empty());
    }

    #[test]
    fn given_a_worktree_used_this_week_when_checking_then_not_listed() {
        let home = Home::new();
        home.age(6);
        assert!(home.listed_as_dated().is_empty());
        home.age(8);
        assert_eq!(home.listed_as_dated().len(), 1);
    }

    #[test]
    fn given_an_untracked_file_when_checking_a_worktree_then_not_listed() {
        let home = Home::new();
        sh(&home.repo, &["config", "status.showUntrackedFiles", "no"]);
        home.put("draft.rs", "x");
        assert!(home.listed().is_empty());
    }

    #[test]
    fn given_an_ignored_env_file_when_checking_a_worktree_then_it_is_named() {
        let home = Home::new();
        home.put(".env", "KEY=1");
        assert_eq!(not_in_git(&home), [".env"]);
    }

    #[test]
    fn given_only_proven_build_folders_ignored_when_checking_a_worktree_then_nothing_is_named() {
        let home = Home::new();
        home.put("target/debug/app", "x");
        home.put(".DS_Store", "x");
        sh(&home.repo, &["config", "core.excludesFile", "/dev/null"]);
        std::fs::write(home.repo.join(".git/info/exclude"), ".DS_Store\nlink\n").unwrap();
        std::os::unix::fs::symlink("/", home.worktree.join("link")).unwrap();
        assert!(not_in_git(&home).is_empty());
    }

    #[test]
    fn given_a_target_with_no_cargo_file_when_checking_a_worktree_then_it_is_named() {
        let home = Home::new();
        home.put("notes/target/a", "x");
        // Git names the outermost folder with nothing but ignored files in it.
        assert_eq!(not_in_git(&home), ["notes"]);
    }

    #[test]
    fn given_many_ignored_files_when_naming_them_then_each_kind_is_counted_once() {
        let files = [
            "web/dist",
            "api/dist",
            "coverage",
            "docs/a.md",
            "docs/b.md",
            "gdb",
            "gdb/note.md",
            ".env",
        ];
        assert_eq!(
            named(&files.map(PathBuf::from)),
            [
                ".env",
                "gdb",
                "2 items in docs",
                "coverage",
                "2 dist folders"
            ]
        );
    }

    #[test]
    fn given_a_detached_head_with_its_own_commit_when_checking_then_not_listed() {
        let home = Home::new();
        sh(&home.worktree, &["switch", "-q", "--detach"]);
        assert_eq!(home.listed().len(), 1);
        sh(
            &home.worktree,
            &["commit", "-q", "--allow-empty", "-m", "only here"],
        );
        assert!(home.listed().is_empty());
    }

    #[test]
    fn given_unpushed_commits_on_a_branch_when_checking_then_listed() {
        let home = Home::new();
        sh(
            &home.worktree,
            &["commit", "-q", "--allow-empty", "-m", "unpushed"],
        );
        assert_eq!(home.listed().len(), 1);
    }

    #[test]
    fn given_a_rebase_in_progress_when_checking_then_not_listed() {
        let home = Home::new();
        std::fs::create_dir(home.repo.join(".git/worktrees/task/rebase-merge")).unwrap();
        assert!(home.listed().is_empty());
    }

    #[test]
    fn given_a_locked_worktree_when_checking_then_not_listed() {
        let home = Home::new();
        sh(
            &home.repo,
            &["worktree", "lock", home.worktree.to_str().unwrap()],
        );
        assert!(home.listed().is_empty());
    }

    #[test]
    fn given_a_skip_worktree_edit_when_checking_then_not_listed() {
        for flag in ["--skip-worktree", "--assume-unchanged"] {
            let home = Home::new();
            sh(&home.worktree, &["update-index", flag, "Cargo.toml"]);
            home.put("Cargo.toml", "edited");
            assert!(home.listed().is_empty(), "{flag}");
        }
    }

    #[test]
    fn given_a_sparse_checkout_when_checking_then_listed() {
        let home = Home::new();
        sh(
            &home.worktree,
            &["update-index", "--skip-worktree", "Cargo.toml"],
        );
        std::fs::remove_file(home.worktree.join("Cargo.toml")).unwrap();
        assert_eq!(home.listed().len(), 1);
    }

    #[test]
    fn given_a_copied_worktree_when_checking_then_not_listed() {
        let home = Home::new();
        let copy = home.path.join("copy");
        std::fs::create_dir(&copy).unwrap();
        for file in [".git", ".gitignore", "Cargo.toml"] {
            std::fs::copy(home.worktree.join(file), copy.join(file)).unwrap();
        }
        let listed = home.listed();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].title, "shop/task");
    }

    #[test]
    fn given_a_submodule_when_finding_worktrees_then_not_listed() {
        let home = Home::new();
        let lib = home.path.join("lib");
        std::fs::create_dir(&lib).unwrap();
        sh(&lib, &["init", "-q"]);
        sh(&lib, &["commit", "-q", "--allow-empty", "-m", "lib"]);
        sh(
            &home.worktree,
            &["submodule", "--quiet", "add", lib.to_str().unwrap(), "lib"],
        );
        sh(&home.worktree, &["commit", "-q", "-m", "submodule"]);
        assert!(home.listed().is_empty());
    }

    #[test]
    fn given_a_repository_with_its_own_filter_when_checking_then_program_not_run() {
        let home = Home::new();
        let mark = home.path.join("ran");
        std::fs::write(home.repo.join(".git/info/attributes"), "* filter=mine\n").unwrap();
        let filter = format!("touch '{}'; cat", mark.display());
        sh(&home.repo, &["config", "filter.mine.clean", &filter]);
        assert!(home.listed().is_empty());
        assert!(!mark.exists());
    }

    #[test]
    fn given_a_worktree_outside_home_or_in_its_library_when_finding_then_not_searched() {
        let home = Path::new("/Users/me");
        for path in ["/Users/me/work/a", "/Users/me/.local/a", "/Volumes/Disk/a"] {
            assert!(searched(Path::new(path), home), "{path}");
        }
        for path in [
            "/Users/me/Library/a",
            "/Users/me/.Trash/a",
            "/Volumes/Disk/.Trashes/501/a",
            "/opt/a",
        ] {
            assert!(!searched(Path::new(path), home), "{path}");
        }
    }

    #[test]
    fn given_a_detached_worktree_when_attached_again_then_it_is_on_its_branch() {
        let home = Home::new();
        let detached = detach(&home.worktree).unwrap();
        assert!(sh(&home.worktree, &["branch", "--show-current"]).is_empty());
        detached.attach().unwrap();
        assert_eq!(sh(&home.worktree, &["branch", "--show-current"]), "task");
        assert!(sh(&home.worktree, &["status", "--porcelain"]).is_empty());
    }

    #[test]
    fn given_hooks_in_the_repository_when_detaching_then_none_run() {
        use std::os::unix::fs::PermissionsExt;
        let home = Home::new();
        let mark = home.path.join("ran");
        let hook = home.repo.join(".git/hooks/reference-transaction");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", mark.display())).unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        detach(&home.worktree).unwrap().attach().unwrap();
        assert!(!mark.exists());
    }
}
