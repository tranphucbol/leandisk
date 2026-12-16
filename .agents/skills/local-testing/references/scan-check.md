# Scan totals against du

The scan counts allocated blocks on one device and each hard-linked file once (decision 005), which
is what `du -skx` reports. The `scan` example prints the scanner's totals without the window, so
the two can be compared on the same folder.

## Run it

In `src-tauri`, with a release build (a debug walk of a large folder is several times slower):

```sh
cargo run --release --example scan -- ~/Documents
/usr/bin/du -skx ~/Documents
```

The example prints the canonical root, files, dirs, bytes, KiB, the error count with up to ten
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
| None, or a few KiB                                                                         | Expected. Reference results: `/Applications` matched to the KiB; on `~/Documents` 31 of 32 children matched exactly |
| One child differs and it is being written to (a build folder, a repo another session uses) | The folder changed between the two runs; run them back to back or on a quiet folder                                 |
| Scan larger by about a whole volume                                                        | A mount or the `/System/Volumes/Data` firmlink path was crossed; check the device filter in `src-tauri/src/scan.rs` |
| Scan larger in folders full of hard links (`.git/objects`, simulators, Homebrew)           | The `(dev, ino)` set is not deduplicating                                                                           |
| Scan smaller, error count above 0                                                          | Unreadable folders; compare with `du`'s "Permission denied" lines, and grant Full Disk Access (see running.md)      |
| Both differ from Finder                                                                    | Finder shows logical length, not allocated blocks; not a bug                                                        |

Record the numbers (files, KiB, elapsed for both tools) when a plan asks for evidence.

## Against the volume's used space

`df -k /System/Volumes/Data` (or `diskutil apfs list`) counts each block once. The scan and `du`
count every APFS clone in full, so on a disk with clones both can exceed the volume's used space
by a lot: on the reference Mac (2026-12-17) `/` scanned to 676.9 GB of blocks while the Data volume
used 427.1 GB, and 235 GB of the excess was 153 clones of Google Chrome.app in
`/private/var/folders/*/*/X/com.google.Chrome.code_sign_clone`, whose private (unshared) size was
1.4 MB. A clone made with `cp -c` shows the effect on a throwaway folder: `du` and the scan double,
`df` does not move.
