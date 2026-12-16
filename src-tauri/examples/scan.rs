//! Scans a folder the way the app does and prints the totals, to compare with `du -sk`.
//!
//! cargo run --release --example scan -- ~/Documents [--children] [--progress]
//!
//! `--progress` prints the top-level folders found so far twice a second, as the scanning screen
//! draws them; `--children` prints each child's KiB like `du -sk <folder>/*`.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use leandisk_lib::scan::{Progress, scan};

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
    let elapsed = started.elapsed();
    if show_progress {
        print_top_level(&progress, started);
    }
    println!("root     {}", scanned.root.display());
    println!("files    {}", progress.files.load(Ordering::Relaxed));
    println!("dirs     {}", progress.dirs.load(Ordering::Relaxed));
    println!("bytes    {}", scanned.built.size);
    println!("KiB      {}", scanned.built.size / 1024);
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
        for child in &scanned.built.children {
            println!(
                "{}\t{}",
                child.size / 1024,
                scanned.root.join(&child.name).display()
            );
        }
    }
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
