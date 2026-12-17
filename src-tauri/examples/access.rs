//! Prints what the `full_disk_access` command answers for this process (decision 007); with
//! `--open`, also opens System Settings the way the window's Full Disk Access button does.
//!
//! cargo run --example access [-- --open]

fn main() {
    println!("{:?}", leandisk_lib::access::full_disk_access());
    if std::env::args().any(|arg| arg == "--open") {
        match leandisk_lib::access::open_settings() {
            Ok(()) => println!("System Settings opened"),
            Err(err) => println!("{err}"),
        }
    }
}
