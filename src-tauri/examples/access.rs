//! Prints what the `full_disk_access` command answers for this process (decision 007).
//!
//! cargo run --example access

fn main() {
    println!("{:?}", leandisk_lib::access::full_disk_access());
}
