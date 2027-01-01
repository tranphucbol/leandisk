//! Lists what the Build files screen would for a folder, without the window. Reads only: nothing
//! is deleted, in the folder or in Docker (decisions 018, 019, 026).
//!
//! cargo run --release --example build_files -- <folder> [--all | --json]

use std::path::{Path, PathBuf};
use std::time::Instant;

use leandisk_lib::builds::{self, BuildFile, Suggestions};
use leandisk_lib::docker::{self, DockerUsage};
use leandisk_lib::scan::{Progress, scan};
use leandisk_lib::tree::Tree;

const SHOWN: usize = 12;

fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1e9
}

fn print(title: &str, items: &[&BuildFile], shown: usize) {
    let total = items.iter().map(|b| b.row.size).sum();
    println!("\n{title}: {} folders, {:.2} GB", items.len(), gb(total));
    for b in items.iter().take(shown) {
        println!(
            "  {:7.3} GB  {:<28} {}{}{}",
            gb(b.row.size),
            b.title,
            b.row.path,
            b.used_by
                .as_ref()
                .map_or(String::new(), |p| format!("  [in use by {p}]")),
            b.local_only
                .map_or(String::new(), |n| format!("  [{n} only here]")),
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().expect("a folder to scan");
    let shown = if args.iter().any(|a| a == "--all") {
        usize::MAX
    } else {
        SHOWN
    };
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let s = scan(Path::new(folder), &Progress::default()).expect("scan");
    let tree = Tree::new(1, s.root, s.arena);

    let started = Instant::now();
    let found = Suggestions::read(&tree, &home);
    eprintln!(
        "{} folders and {} worktrees in {:?}",
        found.folders.len(),
        found.worktrees.len(),
        started.elapsed()
    );
    let started = Instant::now();
    let files = builds::verify(found, &builds::Checking::default()).expect("verify");
    eprintln!("verified in {:?}", started.elapsed());
    if args.iter().any(|a| a == "--json") {
        let docker = docker::usage(&home).expect("docker");
        println!(
            "{}",
            serde_json::json!({ "files": files, "docker": docker })
        );
        return;
    }
    let (idle, recent): (Vec<_>, Vec<_>) = files.projects.iter().partition(|b| b.idle);
    print("Idle projects", &idle, shown);
    print("Recent projects", &recent, shown);
    print(
        "Caches",
        &files.caches.iter().collect::<Vec<_>>(),
        usize::MAX,
    );

    let total = files.worktrees.iter().map(|w| w.row.size).sum();
    println!(
        "\nUnused worktrees: {} folders, {:.2} GB",
        files.worktrees.len(),
        gb(total)
    );
    for w in files.worktrees.iter().take(shown) {
        println!(
            "  {:7.3} GB  {:<28} {}{}  {}",
            gb(w.row.size),
            w.title,
            w.row.path,
            w.used_by
                .as_ref()
                .map_or(String::new(), |p| format!("  [in use by {p}]")),
            if w.not_in_git.is_empty() {
                "[fully in git]".to_owned()
            } else {
                format!("[not in git: {}]", w.not_in_git.join(", "))
            },
        );
    }

    let started = Instant::now();
    match docker::usage(&home) {
        Ok(DockerUsage::Ready { items }) => {
            println!("\nDocker, read in {:?}", started.elapsed());
            for item in items.iter().take(shown) {
                println!(
                    "  {:7.3} GB  {:?} {} {}",
                    gb(item.size),
                    item.kind,
                    item.title,
                    item.database.as_deref().unwrap_or_default()
                );
            }
        }
        other => println!("\nDocker: {other:?}"),
    }
}
