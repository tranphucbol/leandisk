# 005: A scan counts allocated blocks on one device, hardlinks once

Status: Accepted. Amended by 009 and 021

## Decision

`src-tauri/src/scan.rs` walks with `read_dir` and `DirEntry::metadata`, never following symlinks.
An entry's size is `st_blocks * 512`, the space it occupies, not its length. The walk does not
descend into a directory on another device than the scan root. A file with more than one hard link
is counted once per `(dev, ino)`; later links stay in the tree with size 0. A folder that cannot be
read is counted as an error, sampled (the first 20), and skipped; the scan never aborts for it.

Scanning `/` is a special case: the allowed devices are those of `/` and `/System/Volumes/Data`,
and the walk skips the path `/System/Volumes/Data` itself, because its contents are already reached
through the firmlinks (`/Users`, `/Applications`, `/private`, ...).

The walk runs on its own rayon pool with more threads than cores (the work waits on the disk, not
the CPU) and a 64 MB stack per thread for deeply nested folders.

## Rationale

The question the app answers is "what would I get back by deleting this", and only allocated blocks
answer it: a sparse disk image reports its full length but holds a fraction of it, and APFS clones
and compressed files differ the same way. `du -skx` measures the same thing, which makes it the
reference the scan is checked against (`src-tauri/examples/scan.rs`). Following symlinks or crossing
mounts would count network shares, Time Machine snapshots and other volumes inside this one.
Counting each hard link would double count Xcode simulators, Homebrew and git object stores.
On `/`, APFS shows the Data volume twice, once at its mount point and once through firmlinks;
scanning both would report the user's data twice.

## Consequences

- Totals match `du -skx` on the same folder (checked on `~/Documents` and `/Applications`), not
  Finder's "size", which reports logical length; users comparing with Finder will see differences.
- APFS clones still count fully in each copy, as in `du`: the scan cannot see shared extents, so
  deleting one clone frees less than shown.
- Which link of a hard-linked file carries the size depends on thread timing, so per-folder sizes
  can shift between scans while the total stays the same.
- Without Full Disk Access, protected folders under `~/Library` are errors, not sizes; the app links
  to the settings pane instead of guessing.
