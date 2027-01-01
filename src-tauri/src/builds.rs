//! Build folders and tool caches in a finished scan: what a tool made and can make again. A name
//! is never proof on its own, so a project folder is listed only once git confirms it holds
//! nothing of the user's (decision 018). Unused worktrees are found beside them (decision 026).

pub mod git;
pub mod in_use;
pub mod worktrees;

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use serde::Serialize;

use crate::error::Result;
use crate::tree::{FileRow, Kind, ROOT, Tree};
use worktrees::Worktree;

/// A project untouched for this long is idle; anything newer is likely to be built again soon.
const IDLE_AFTER: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Folders in home that hold installed programs, not projects. `extensions` is where VS Code
/// builds keep theirs, each with a `package.json` and a `node_modules` it cannot run without.
const NOT_PROJECTS: [&str; 4] = ["Library", "Applications", "extensions", "OrbStack"];
const EXTERNAL_VOLUMES: &str = "/Volumes";

const NODE_MODULES: &str = "node_modules";
const LOCKFILES: [&str; 6] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "bun.lock",
    "bun.lockb",
    "yarn.lock",
    "pnpm-lock.yaml",
];
const PYTHON_MANIFESTS: [&str; 4] = ["requirements.txt", "pyproject.toml", "uv.lock", "Pipfile"];
const GRADLE_SCRIPTS: [&str; 4] = [
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
];

/// Why a cache is left out of its group's button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Caution {
    /// Holds what `mvn install` put there, which no registry has.
    MavenLocal,
    /// Tests fail until the browsers are installed again by hand.
    Browsers,
}

struct CacheRule {
    name: &'static str,
    /// Relative to the home folder.
    path: &'static str,
    caution: Option<Caution>,
}

const fn cache(name: &'static str, path: &'static str) -> CacheRule {
    CacheRule {
        name,
        path,
        caution: None,
    }
}

/// `~/.npm/_cacache` rather than `~/.npm`: tools started with `npx` run from `_npx` beside it.
const CACHES: [CacheRule; 14] = [
    cache("Go build cache", "Library/Caches/go-build"),
    cache("Go modules", "go/pkg/mod"),
    cache("uv", ".cache/uv"),
    cache("bun", ".bun/install/cache"),
    cache("npm", ".npm/_cacache"),
    cache("Yarn", "Library/Caches/Yarn"),
    cache("Cargo registry", ".cargo/registry"),
    cache("Cargo git checkouts", ".cargo/git"),
    cache("Homebrew", "Library/Caches/Homebrew"),
    cache("pip", "Library/Caches/pip"),
    cache("Gradle", ".gradle/caches"),
    cache("Gradle wrappers", ".gradle/wrapper/dists"),
    CacheRule {
        name: "Maven repository",
        path: ".m2/repository",
        caution: Some(Caution::MavenLocal),
    },
    CacheRule {
        name: "Playwright browsers",
        path: "Library/Caches/ms-playwright",
        caution: Some(Caution::Browsers),
    },
];

#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    Project,
    Cache {
        name: &'static str,
        caution: Option<Caution>,
    },
}

#[derive(Debug)]
pub struct Candidate {
    pub path: PathBuf,
    pub source: Source,
    row: FileRow,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildFile {
    pub row: FileRow,
    /// The project's folder name, after its repository's when it is not the repository; or the cache's.
    pub title: String,
    /// Milliseconds since 1970 of the project's last activity; caches have none.
    pub active_at: Option<u64>,
    /// Belongs to a project with no activity for `IDLE_AFTER`.
    pub idle: bool,
    /// The program running from this folder now, which locks it.
    pub used_by: Option<String>,
    pub caution: Option<Caution>,
    /// Versions in the Maven repository that were installed on this Mac.
    pub local_only: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildFiles {
    pub projects: Vec<BuildFile>,
    pub caches: Vec<BuildFile>,
    pub worktrees: Vec<Worktree>,
    /// False when macOS has no git, without which no project folder can be confirmed.
    pub git: bool,
}

/// What the scan's names suggest; `verify` decides. Reads the tree only, never the disk.
pub fn candidates(tree: &Tree, home: &Path) -> Vec<Candidate> {
    let mut out = Vec::new();
    for rule in CACHES {
        if let Some(id) = tree.find(&home.join(rule.path))
            && id != ROOT
            && tree.kind(id) == Kind::Dir
            && tree.size(id) > 0
        {
            out.push(Candidate {
                path: tree.path(id),
                source: Source::Cache {
                    name: rule.name,
                    caution: rule.caution,
                },
                row: tree.row(id),
            });
        }
    }

    let mut stack = vec![(ROOT, tree.root_path().to_path_buf())];
    while let Some((id, path)) = stack.pop() {
        if !leads_to_projects(&path, home) {
            continue;
        }
        for child in tree.live_children(id) {
            if tree.kind(child) != Kind::Dir {
                continue;
            }
            let name = tree.name(child);
            if made_by_a_tool(tree, id, child) {
                // A repository inside may hold commits that exist nowhere else.
                if holds_projects(&path, home) && tree.size(child) > 0 && !tree.holds(child, ".git")
                {
                    out.push(Candidate {
                        path: path.join(name),
                        source: Source::Project,
                        row: tree.row(child),
                    });
                }
            } else if name != NODE_MODULES && name != ".git" {
                stack.push((child, path.join(name)));
            }
        }
    }
    out
}

/// Whether projects can be in `path` itself: under home outside the folders programs keep, or on
/// another volume.
fn holds_projects(path: &Path, home: &Path) -> bool {
    leads_to_projects(path, home)
        && (path.starts_with(home) || path.starts_with(Path::new(EXTERNAL_VOLUMES)))
}

fn leads_to_projects(path: &Path, home: &Path) -> bool {
    let installed = path.components().any(|part| {
        let name = Path::new(part.as_os_str());
        name == Path::new(NODE_MODULES) || name.extension().is_some_and(|e| e == "app")
    });
    if installed {
        return false;
    }
    let Ok(inside) = path.strip_prefix(home) else {
        return home.starts_with(path) || path.starts_with(Path::new(EXTERNAL_VOLUMES));
    };
    match inside.components().next() {
        Some(Component::Normal(top)) => {
            let top = top.to_string_lossy();
            !top.starts_with('.') && !NOT_PROJECTS.contains(&top.as_ref())
        }
        _ => true,
    }
}

/// A known name with the file beside it that says which tool made it.
fn made_by_a_tool(tree: &Tree, parent: u32, id: u32) -> bool {
    let has = |under: u32, names: &[&str]| {
        tree.live_children(under)
            .any(|c| names.iter().any(|n| tree.name(c) == *n))
    };
    let Some(name) = tree.name(id).to_str() else {
        return false;
    };
    match name {
        NODE_MODULES | ".next" | ".nuxt" | ".svelte-kit" | ".turbo" => {
            has(parent, &["package.json"])
        }
        "target" => has(parent, &["Cargo.toml", "pom.xml"]),
        "build" | ".gradle" => has(parent, &GRADLE_SCRIPTS),
        ".venv" | "venv" => has(id, &["pyvenv.cfg"]) && has(parent, &PYTHON_MANIFESTS),
        "Pods" => has(parent, &["Podfile"]) && has(parent, &["Podfile.lock"]),
        _ => false,
    }
}

/// Many repositories have a `web` or an `e2e`, so a project inside one is named with it.
fn title(folder: &Path) -> String {
    let name = |dir: &Path| {
        dir.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let project = folder.parent().unwrap_or(folder);
    match git::repository(folder) {
        Some(repo) if repo != project => format!("{}/{}", name(repo), name(project)),
        _ => name(project),
    }
}

/// How far `verify` has come, in folders.
#[derive(Default)]
pub struct Checking {
    done: AtomicUsize,
    total: AtomicUsize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CheckStep {
    done: usize,
    total: usize,
}

impl Checking {
    fn checked(&self, folders: usize) {
        self.done.fetch_add(folders, Ordering::Relaxed);
    }

    pub fn read(&self) -> CheckStep {
        CheckStep {
            done: self.done.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
        }
    }
}

/// What the scan suggests before git and the disk are asked.
pub struct Suggestions {
    pub folders: Vec<Candidate>,
    pub worktrees: Vec<worktrees::Found>,
}

impl Suggestions {
    pub fn read(tree: &Tree, home: &Path) -> Suggestions {
        Suggestions {
            folders: candidates(tree, home),
            worktrees: worktrees::find(tree, home),
        }
    }
}

/// Keeps what git confirms and says what is in use. Reads the disk and runs git, so the tree's
/// lock must not be held.
pub fn verify(found: Suggestions, progress: &Checking) -> Result<BuildFiles> {
    progress.total.store(
        found.folders.len() + found.worktrees.len(),
        Ordering::Relaxed,
    );
    let running = in_use::Running::now()?;
    let git = git::available();
    let (projects, caches): (Vec<_>, Vec<_>) = found
        .folders
        .into_iter()
        .partition(|c| c.source == Source::Project);

    let confirmed = if git {
        git::confirm(projects.iter().map(|c| c.path.as_path()), &|n| {
            progress.checked(n);
        })
    } else {
        progress.checked(projects.len());
        Default::default()
    };
    let now = SystemTime::now();
    let mut worktrees: Vec<Worktree> = found
        .worktrees
        .into_par_iter()
        .filter_map(|w| {
            let used_by = running.using(&w.path);
            let listed = git.then(|| worktrees::list(w, used_by, now)).flatten();
            progress.checked(1);
            listed
        })
        .collect();
    // These go with their worktree, and would be counted twice.
    let inside_one = |path: &Path| {
        worktrees
            .iter()
            .any(|w| w.not_in_git.is_empty() && path.starts_with(&w.row.path))
    };
    let mut projects: Vec<BuildFile> = projects
        .into_iter()
        .filter(|c| !inside_one(&c.path))
        .filter_map(|c| {
            let active = *confirmed.get(&c.path)?;
            if c.path.ends_with(NODE_MODULES) && !has_lockfile(&c.path) {
                return None;
            }
            Some(BuildFile {
                title: title(&c.path),
                active_at: active
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_millis() as u64),
                // A date in the future is a clock gone wrong, not an idle project.
                idle: now.duration_since(active).is_ok_and(|d| d >= IDLE_AFTER),
                used_by: running.using(&c.path),
                caution: None,
                local_only: None,
                row: c.row,
            })
        })
        .collect();
    let mut caches: Vec<BuildFile> = caches
        .into_par_iter()
        .filter_map(|c| {
            let Source::Cache { name, caution } = c.source else {
                return None;
            };
            let local_only =
                (caution == Some(Caution::MavenLocal)).then(|| maven_local_versions(&c.path));
            progress.checked(1);
            Some(BuildFile {
                title: name.to_owned(),
                active_at: None,
                idle: false,
                used_by: running.using(&c.path),
                caution,
                local_only,
                row: c.row,
            })
        })
        .collect();
    projects.sort_by_key(|b| std::cmp::Reverse(b.row.size));
    caches.sort_by_key(|b| std::cmp::Reverse(b.row.size));
    worktrees.sort_by_key(|w| std::cmp::Reverse(w.row.size));
    Ok(BuildFiles {
        projects,
        caches,
        worktrees,
        git,
    })
}

/// Beside `node_modules`, or above it up to the repository's root, where workspaces keep theirs.
fn has_lockfile(node_modules: &Path) -> bool {
    for dir in node_modules.ancestors().skip(1) {
        if LOCKFILES.iter().any(|name| dir.join(name).is_file()) {
            return true;
        }
        if dir.join(".git").exists() {
            return false;
        }
    }
    false
}

/// Counts version folders whose artifact came from no remote repository. Maven notes the source of
/// each file in `_remote.repositories` as `name>source=`, empty for `mvn install`; a folder without
/// the note is counted too, since nothing says it can be downloaded.
fn maven_local_versions(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut folders = Vec::new();
    let mut artifact = false;
    for entry in entries.flatten() {
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => folders.push(entry.path()),
            Ok(_) => {
                let path = entry.path();
                artifact |= path.extension().is_some_and(|e| e == "jar" || e == "pom");
            }
            Err(_) => {}
        }
    }
    let local = artifact
        && !std::fs::read_to_string(dir.join("_remote.repositories")).is_ok_and(|note| {
            note.lines().any(|line| {
                line.split_once('>')
                    .is_some_and(|(_, source)| !source.trim_end().trim_end_matches('=').is_empty())
            })
        });
    usize::from(local)
        + folders
            .par_iter()
            .map(|dir| maven_local_versions(dir))
            .sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Progress, scan};

    fn put(root: &Path, files: &[&str]) {
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![1u8; 5_000]).unwrap();
        }
    }

    fn found(home: &Path) -> Vec<String> {
        let s = scan(home, &Progress::default()).unwrap();
        let home = s.root.clone();
        let tree = Tree::new(1, s.root, s.arena);
        let mut out: Vec<String> = candidates(&tree, &home)
            .iter()
            .map(|c| {
                c.path
                    .strip_prefix(&home)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn given_target_without_marker_when_finding_builds_then_not_listed() {
        let tmp = tempfile::tempdir().unwrap();
        put(
            tmp.path(),
            &[
                "notes/target/a",
                "rust/target/a",
                "rust/Cargo.toml",
                "photos/build/a",
            ],
        );
        assert_eq!(found(tmp.path()), ["rust/target"]);
    }

    #[test]
    fn given_node_modules_where_programs_live_when_finding_builds_then_not_listed() {
        let tmp = tempfile::tempdir().unwrap();
        for dir in [
            "extensions/x",
            ".tool/x",
            "Library/x",
            "Applications/x",
            "work/My.app/x",
        ] {
            put(
                &tmp.path().join(dir),
                &["package.json", "node_modules/a/index.js"],
            );
        }
        assert!(found(tmp.path()).is_empty());
    }

    #[test]
    fn given_nested_node_modules_when_finding_builds_then_only_outer_listed() {
        let tmp = tempfile::tempdir().unwrap();
        put(
            tmp.path(),
            &[
                "p/package.json",
                "p/node_modules/a/package.json",
                "p/node_modules/a/node_modules/b/index.js",
            ],
        );
        assert_eq!(found(tmp.path()), ["p/node_modules"]);
    }

    #[test]
    fn given_a_repository_inside_a_build_folder_when_finding_builds_then_not_listed() {
        let tmp = tempfile::tempdir().unwrap();
        put(
            tmp.path(),
            &[
                "p/package.json",
                "p/node_modules/a/.git/HEAD",
                "p/node_modules/b/x",
            ],
        );
        assert!(found(tmp.path()).is_empty());
    }

    #[test]
    fn given_an_npm_folder_when_finding_caches_then_only_its_download_cache_is_listed() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), &[".npm/_cacache/a", ".npm/_npx/tool/a"]);
        assert_eq!(found(tmp.path()), [".npm/_cacache"]);
    }

    #[test]
    fn given_a_scan_of_a_cache_itself_when_finding_caches_then_the_root_is_not_listed() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), &[".cargo/registry/a"]);
        let home = tmp.path().canonicalize().unwrap();
        let s = scan(&home.join(".cargo/registry"), &Progress::default()).unwrap();
        let tree = Tree::new(1, s.root, s.arena);
        assert!(candidates(&tree, &home).is_empty());
    }

    #[test]
    fn given_a_project_inside_a_repository_when_naming_it_then_the_repository_comes_first() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("shop");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        assert_eq!(title(&repo.join("node_modules")), "shop");
        assert_eq!(title(&repo.join("apps/web/node_modules")), "shop/web");
    }

    #[test]
    fn given_no_lockfile_up_to_the_repository_when_looking_for_one_then_none_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        put(
            tmp.path(),
            &["bun.lock", "repo/.git/HEAD", "repo/app/node_modules/a"],
        );
        let modules = tmp.path().join("repo/app/node_modules");
        assert!(!has_lockfile(&modules));
        put(tmp.path(), &["repo/yarn.lock"]);
        assert!(has_lockfile(&modules));
    }

    #[test]
    fn given_installed_and_downloaded_versions_when_reading_maven_then_only_installed_count() {
        let tmp = tempfile::tempdir().unwrap();
        put(
            tmp.path(),
            &["g/a/1/a-1.jar", "g/b/1/b-1.jar", "g/c/1/c-1.jar"],
        );
        std::fs::write(
            tmp.path().join("g/a/1/_remote.repositories"),
            "#note\na-1.jar>central=\n",
        )
        .unwrap();
        std::fs::write(tmp.path().join("g/b/1/_remote.repositories"), "b-1.jar>=\n").unwrap();
        assert_eq!(maven_local_versions(tmp.path()), 2);
    }

    #[test]
    fn given_folders_git_can_and_cannot_answer_for_when_verifying_then_every_one_is_counted() {
        let tmp = tempfile::tempdir().unwrap();
        put(
            tmp.path(),
            &[
                "app/package.json",
                "app/node_modules/a",
                "lib/Cargo.toml",
                "lib/target/b",
                ".cargo/registry/c",
            ],
        );
        std::fs::create_dir(tmp.path().join("lib/.git")).unwrap();
        let s = scan(tmp.path(), &Progress::default()).unwrap();
        let home = s.root.clone();
        let tree = Tree::new(1, s.root, s.arena);
        let progress = Checking::default();
        verify(Suggestions::read(&tree, &home), &progress).unwrap();
        assert_eq!(progress.read(), CheckStep { done: 3, total: 3 });
    }

    #[test]
    fn given_a_worktree_fully_in_git_when_listing_builds_then_its_build_folders_are_not_listed_twice()
     {
        let home = worktrees::fixture::Home::new();
        home.put("target/debug/app", "x");
        let listed = |home: &worktrees::fixture::Home| {
            home.age(30);
            let s = scan(&home.path, &Progress::default()).unwrap();
            let tree = Tree::new(1, s.root, s.arena);
            let files = verify(Suggestions::read(&tree, &home.path), &Checking::default()).unwrap();
            (files.worktrees.len(), files.projects.len())
        };
        assert_eq!(listed(&home), (1, 0));
        home.put(".env", "KEY=1");
        assert_eq!(listed(&home), (1, 1));
    }
}
