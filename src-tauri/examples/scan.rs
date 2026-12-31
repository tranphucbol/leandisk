//! Scans a folder the way the app does and prints the totals, to compare with `du -skx` (equal when
//! nothing in the folder is a clone) and with the volume's used space.
//!
//! cargo run --release --example scan -- ~/Documents [--children] [--progress]
//!
//! `--progress` prints the top-level folders found so far twice a second, as the scanning screen
//! draws them; `--children` prints each child's KiB like `du -sk <folder>/*`.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use leandisk_lib::scan::{Progress, scan};
use leandisk_lib::tree::{Kind, ROOT, Tree};
use leandisk_lib::volumes;

const TICK: Duration = Duration::from_millis(500);
const TOP_SHOWN: usize = 5;
const UNREADABLE_SHOWN: usize = 10;

fn main() {
    let path = std::env::args().nth(1).expect("usage: scan <folder>");
    let show_progress = std::env::args().any(|a| a == "--progress");
    let progress = Progress::default();
    let started = Instant::now();
    let scanned = std::thread::scope(|s| {
        let walk = s.spawn(|| scan(path.as_ref(), &progress));
        while !walk.is_finished() {
            std::thread::sleep(TICK);
            if show_progress {
                print_top_level(&progress, started);
            }
        }
        walk.join().expect("scan thread")
    })
    .unwrap_or_else(|e| panic!("{path}: {e}"));
    let tree = Tree::new(1, scanned.root, scanned.arena);
    let elapsed = started.elapsed();
    if show_progress {
        print_top_level(&progress, started);
    }
    println!("root     {}", tree.root_path().display());
    println!("files    {}", progress.files.load(Ordering::Relaxed));
    println!("dirs     {}", progress.dirs.load(Ordering::Relaxed));
    println!("bytes    {}", tree.size(ROOT));
    println!("KiB      {}", tree.size(ROOT) / 1024);
    let (shared, places) = shared(&tree);
    println!(
        "shared   {} KiB in {places} \"Shared by clones\" nodes",
        shared / 1024
    );
    match volumes::in_use(tree.root_path()) {
        Ok(used) => println!("in use   {} KiB on the volume (df Used)", used / 1024),
        Err(e) => println!("in use   unknown: {e}"),
    }
    println!("errors   {}", progress.errors.load(Ordering::Relaxed));
    let unreadable = progress.unreadable.lock().clone();
    for u in unreadable.iter().take(UNREADABLE_SHOWN) {
        println!("  {}  ({})", u.path, u.error);
    }
    if unreadable.len() > UNREADABLE_SHOWN {
        println!("  and {} more", unreadable.len() - UNREADABLE_SHOWN);
    }
    println!("elapsed  {:.2?}", elapsed);
    if std::env::args().any(|a| a == "--children") {
        let view = tree.view(ROOT, 1, 0, usize::MAX).expect("the root");
        for child in view.children.unwrap_or_default() {
            println!(
                "{}\t{}",
                child.size / 1024,
                tree.root_path().join(child.name).display()
            );
        }
    }
}

fn shared(tree: &Tree) -> (u64, usize) {
    (ROOT..tree.node_count() as u32)
        .filter(|&id| tree.kind(id) == Kind::Shared)
        .fold((0, 0), |(bytes, n), id| (bytes + tree.size(id), n + 1))
}

fn print_top_level(progress: &Progress, started: Instant) {
    let Some(slots) = progress.top_level.get() else {
        return;
    };
    let mut rows: Vec<(u64, &str, bool)> = slots
        .iter()
        .map(|s| {
            let bytes = s.bytes.load(Ordering::Relaxed);
            (bytes, s.name.as_str(), s.done.load(Ordering::Relaxed))
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    let line: Vec<String> = rows
        .iter()
        .take(TOP_SHOWN)
        .map(|(bytes, name, done)| {
            let state = if *done { "" } else { " reading" };
            format!("{name} {} MB{state}", bytes / 1_000_000)
        })
        .collect();
    println!(
        "[{:>5.1}s] {} MB | {}",
        started.elapsed().as_secs_f64(),
        progress.bytes.load(Ordering::Relaxed) / 1_000_000,
        line.join(", ")
    );
}
