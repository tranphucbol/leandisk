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
