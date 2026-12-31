//! Moves a folder made for the check to the Trash through `delete_from`, the path the app's Move
//! to Trash takes, and shows it arrived in `~/.Trash`. Touches nothing else in the Trash.
//!
//! cargo run --example trash_check [-- --keep]
//!
//! Without `--keep` it then removes that one folder from the Trash again.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use leandisk_lib::commands::{DeleteProgress, delete_from};
use leandisk_lib::scan::{Progress, scan};
use leandisk_lib::tree::Tree;
use leandisk_lib::trees::Trees;
use parking_lot::RwLock;

const FILE_BYTES: usize = 3_000_000;

fn main() {
    let keep = std::env::args().any(|a| a == "--keep");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after 1970")
        .as_nanos();
    let name = format!("leandisk-trash-check-{}-{stamp}", std::process::id());
    let parent = std::env::temp_dir().join(format!("{name}-parent"));
    let basket = parent.join(&name);
    fs::create_dir_all(basket.join("nested")).expect("make the throwaway folder");
    fs::write(basket.join("nested/data.bin"), vec![7u8; FILE_BYTES]).expect("write data.bin");
    fs::create_dir(parent.join("keep")).expect("make keep");
    fs::write(parent.join("keep/stay.txt"), b"stays").expect("write stay.txt");
    println!("made     {}", basket.display());

    let scanned = scan(&parent, &Progress::default()).expect("scan the throwaway folder");
    let tree = Tree::new(1, scanned.root, scanned.arena);
    let id = (0..tree.node_count() as u32)
        .find(|&id| {
            tree.path(id)
                .file_name()
                .is_some_and(|n| n == name.as_str())
        })
        .expect("basket folder in the tree");
    let shared = {
        let mut trees = Trees::default();
        trees.add(tree);
        Arc::new(RwLock::new(trees))
    };

    let report =
        delete_from(&shared, 1, &[id], false, &DeleteProgress::default()).expect("delete_from");
    println!(
        "report   deleted {:?}, failed {:?}, freed {} bytes",
        report.deleted, report.failed, report.freed
    );

    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let trashed = home.join(".Trash").join(&name);
    println!("source   exists: {}", basket.exists());
    println!("keep     exists: {}", parent.join("keep/stay.txt").exists());
    println!(
        "in Trash {} exists: {}",
        trashed.display(),
        trashed.exists()
    );
    let inside = trashed.join("nested/data.bin");
    let len = fs::metadata(&inside).map(|m| m.len()).unwrap_or(0);
    println!("         nested/data.bin {len} bytes");

    fs::remove_dir_all(&parent).expect("remove the throwaway parent");
    if !keep && trashed.exists() {
        fs::remove_dir_all(&trashed).expect("remove our folder from the Trash");
        println!("cleanup  removed {} from the Trash", trashed.display());
    }
    assert!(report.failed.is_empty() && !basket.exists() && len == FILE_BYTES as u64);
}
