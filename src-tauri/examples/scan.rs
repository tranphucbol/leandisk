//! Scans a folder the way the app does and prints the totals, to compare with `du -sk`.
//!
//! cargo run --release --example scan -- ~/Documents

use std::sync::atomic::Ordering;
use std::time::Instant;

use leandisk_lib::scan::{Progress, scan};

fn main() {
    let path = std::env::args().nth(1).expect("usage: scan <folder>");
    let progress = Progress::default();
    let started = Instant::now();
    let scanned = scan(path.as_ref(), &progress).unwrap_or_else(|e| panic!("{path}: {e}"));
    let elapsed = started.elapsed();
    println!("root     {}", scanned.root.display());
    println!("files    {}", progress.files.load(Ordering::Relaxed));
    println!("dirs     {}", progress.dirs.load(Ordering::Relaxed));
    println!("bytes    {}", scanned.built.size);
    println!("KiB      {}", scanned.built.size / 1024);
    println!("errors   {}", progress.errors.load(Ordering::Relaxed));
    for sample in progress.error_samples.lock().iter().take(5) {
        println!("  {sample}");
    }
    println!("elapsed  {:.2?}", elapsed);
    // Same shape as `du -sk <folder>/*`, to find which child accounts for a difference.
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
