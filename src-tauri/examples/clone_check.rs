//! Shows that a size leandisk shows is what deleting gives back, on clones it makes itself in a
//! throwaway folder under the temp dir and removes again.
//!
//! cargo run --release --example clone_check
//!
//! It writes a 256 MiB file, makes 9 clones with `cp -c`, rewrites 128 MiB of the first clone,
//! scans, then deletes that clone and then the whole folder permanently through `delete_from`,
//! printing the size shown, the size reported freed and how much the volume's used space fell.
//! Other programs write to the volume meanwhile, so the fall is within some MB of the freed size.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use leandisk_lib::apfs::volume_used;
use leandisk_lib::commands::{DeleteProgress, delete_from};
use leandisk_lib::scan::{DATA_VOLUME, Progress, SHARED_NAME, scan};
use leandisk_lib::tree::Tree;
use leandisk_lib::trees::Trees;
use parking_lot::RwLock;

const MIB: u64 = 1 << 20;
const ORIGINAL: u64 = 256 * MIB;
const CLONES: usize = 9;
const REWRITTEN: u64 = 128 * MIB;
const REWRITE_AT: u64 = 64 * MIB;
/// Lets APFS settle freed blocks before the used space is read.
const SETTLE: Duration = Duration::from_secs(2);

fn main() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after 1970")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("leandisk-clone-check-{stamp}"));
    let set = dir.join("set");
    fs::create_dir_all(&set).expect("make the throwaway folder");
    random_file(&set.join("orig.bin"), ORIGINAL);
    for i in 1..=CLONES {
        clone(&set.join("orig.bin"), &set.join(format!("clone{i}.bin")));
    }
    rewrite(&set.join("clone1.bin"));
    println!("made     {}", set.display());

    let scanned = scan(&dir, &Progress::default()).expect("scan the throwaway folder");
    let tree = Tree::new(1, scanned.root, scanned.arena);
    let id = |name: &str| {
        (0..tree.node_count() as u32)
            .find(|&id| tree.path(id).file_name().is_some_and(|n| n == name))
            .unwrap_or_else(|| panic!("{name} not in the tree"))
    };
    let (clone1, shared, set_id) = (id("clone1.bin"), id(SHARED_NAME), id("set"));
    for (label, node) in [
        ("clone1.bin", clone1),
        ("orig.bin", id("orig.bin")),
        ("clone2.bin", id("clone2.bin")),
        (SHARED_NAME, shared),
        ("set", set_id),
    ] {
        println!("shown    {label:<18} {:>10} KiB", tree.size(node) / 1024);
    }
    let tree = {
        let mut trees = Trees::default();
        trees.add(tree);
        Arc::new(RwLock::new(trees))
    };

    let refused = delete_from(&tree, 1, &[shared], true, &DeleteProgress::default())
        .expect("delete the shared node");
    println!(
        "shared   deleted {:?}, refused: {}",
        refused.deleted, refused.failed[0].error
    );
    for (label, node) in [("clone1.bin", clone1), ("set", set_id)] {
        let before = used();
        let report =
            delete_from(&tree, 1, &[node], true, &DeleteProgress::default()).expect("delete");
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        let after = used();
        println!(
            "deleted  {label:<18} freed {:>10} KiB, volume use fell {:>10} KiB",
            report.freed / 1024,
            (before as i64 - after as i64) / 1024
        );
    }
    fs::remove_dir_all(&dir).expect("remove the throwaway folder");
}

/// The temp dir lives on the Data volume.
fn used() -> u64 {
    Command::new("sync").status().expect("sync");
    std::thread::sleep(SETTLE);
    volume_used(Path::new(DATA_VOLUME)).expect("volume used")
}

fn random_file(path: &Path, len: u64) {
    let mut random = File::open("/dev/urandom")
        .expect("open /dev/urandom")
        .take(len);
    let mut out = File::create(path).expect("create the original");
    std::io::copy(&mut random, &mut out).expect("write the original");
    out.sync_all().expect("sync the original");
}

fn clone(from: &Path, to: &Path) {
    let status = Command::new("cp")
        .arg("-c")
        .arg(from)
        .arg(to)
        .status()
        .expect("run cp -c");
    assert!(status.success(), "cp -c {}", to.display());
}

fn rewrite(path: &Path) {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open the clone");
    file.seek(SeekFrom::Start(REWRITE_AT)).expect("seek");
    file.write_all(&vec![9u8; REWRITTEN as usize])
        .expect("rewrite the clone");
    file.sync_all().expect("sync the clone");
}
