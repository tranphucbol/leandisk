# Scan totals against du

The scan counts allocated blocks on one device and each hard-linked file once (decision 005), which
is what `du -skx` reports, except that an APFS clone counts only its private bytes and the blocks
clones share count once, in a `Shared by clones` node (decision 009). On a folder without clones
the scan and `du` agree to the KiB; on one with clones the scan is smaller and comes close to the
volume's used space instead. The `scan` example prints the scanner's totals without the window, so
they can be compared with both.

## Run it

In `src-tauri`, with a release build (a debug walk of a large folder is several times slower):

```sh
cargo run --release --example scan -- ~/Documents
/usr/bin/du -skx ~/Documents
```

The example prints the canonical root, files, dirs, bytes, KiB, the shared clone bytes and how many
`Shared by clones` nodes hold them, the volume's used space (`df`'s Used column; for `/` System
plus Data), the error count with up to ten
unreadable paths and their errors, and the elapsed time. Compare its KiB line with `du`'s first
column. Add `--progress` to see the top-level sizes the scanning screen draws, twice a second
("reading" marks a folder whose walk has not finished).

To find where a difference sits, compare per top-level child:

```sh
cargo run --release --example scan -- ~/Documents --children > "$TMPDIR/scan.txt"
cd ~/Documents && /usr/bin/du -skx ./* ./.[!.]* > "$TMPDIR/du.txt"
```

Both print `KiB<TAB>path`, one line per child. macOS `du` refuses `-s` with `-d`, so list the
children with globs as above.

## Reading a difference

| Difference                                                                                 | Likely cause                                                                                                        |
| ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------- |
| Scan smaller by about the `shared` line times the number of extra copies                   | Clones counted once (decision 009); check that `du` minus the scan is made of folders with clones, not of errors    |
| None, or a few KiB                                                                         | Expected. Reference results: `/Applications` matched to the KiB; on `~/Documents` 31 of 32 children matched exactly |
| One child differs and it is being written to (a build folder, a repo another session uses) | The folder changed between the two runs; run them back to back or on a quiet folder                                 |
| Scan larger by about a whole volume                                                        | A mount or the `/System/Volumes/Data` firmlink path was crossed; check the device filter in `src-tauri/src/scan.rs` |
| Scan larger in folders full of hard links (`.git/objects`, simulators, Homebrew)           | The `(dev, ino)` set is not deduplicating                                                                           |
| Scan smaller, error count above 0                                                          | Unreadable folders; compare with `du`'s "Permission denied" lines, and grant Full Disk Access (see running.md)      |
| Both differ from Finder                                                                    | Finder shows logical length, not allocated blocks; not a bug                                                        |

Record the numbers (files, KiB, elapsed for both tools) when a plan asks for evidence.

## Against the volume's used space

`df -k /System/Volumes/Data` counts each block once, and so does a scan since decision 009. Scan
`/` and compare its KiB line with the `in use` line (System plus Data volumes):

```sh
./target/release/examples/scan / --children
df -k / /System/Volumes/Data
```

The scan stays below the volume by what no folder shows: unreadable folders (the error count; grant
Full Disk Access), local snapshots, the Spotlight index and other system state outside the walk.
A scan above the volume's used space is a double count; look for a folder that holds many clones
and check its `Shared by clones` node.

Reference result (2026-12-17, release build, Full Disk Access granted to the terminal): `/` scanned
to 410,049,964 KiB in 95.9 s, 6,819,432 files, 311 errors, with 12,480,128 KiB in 533
`Shared by clones` nodes (mostly the Chrome code-sign clones under `/private/var/folders`); the
volume used 448,295,000 KiB. Before decision 009 the same disk scanned to about 676.9 GB, above
the volume's 427.1 GB.

Since decision 021 the same disk takes about half as long (2026-12-31): `/` scanned to
399,471,912 KiB in 56.9 s, 8,271,298 files, 309 errors; the volume used 437,555,608 KiB.

## Clones, end to end

```sh
cargo run --release --example clone_check
```

It writes a 256 MiB file in a throwaway folder under the temp dir, makes 9 clones with `cp -c`,
rewrites 128 MiB of the first clone, scans, then deletes that clone and the folder permanently
through `delete_from`, and prints each size shown, the size reported freed and how much the Data
volume's used space fell. It also asks to delete the `Shared by clones` node, which must be
refused. Other programs write to the volume meanwhile, so the fall can differ from the freed size
by tens of MB on a busy machine; run it twice if it does.
