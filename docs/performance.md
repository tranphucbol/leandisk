# Performance

Reading a disk is most of what a user waits for in leandisk, and its result is most of the memory the
app holds. This page has the benchmark against other tools, how to repeat it, and why leandisk's
scans are fast and light.

## The benchmark

The same folders, read by twelve tools on 2027-01-01. gdu and dua ran a second time with their
options for APFS copies. Each figure is the middle one of the runs, with the fastest and slowest in
brackets.

| Time                             | Home, 7.2 million files | `~/Documents`, 1.9 million | `/Applications`, 195,000 |
| -------------------------------- | ----------------------- | -------------------------- | ------------------------ |
| leandisk                         | 30.6 s (30.1 - 42.8)    | 13.0 s (10.0 - 14.6)       | 0.59 s (0.53 - 0.62)     |
| MangoDisk 3.0.3                  | 33.8 s (33.6 - 40.2)    | 11.8 s (10.8 - 18.7)       | 1.31 s (1.24 - 1.34)     |
| Neodisk 2.91.0                   | 55.4 s (49.7 - 66.1)    | 19.2 s (16.8 - 23.2)       | 0.77 s (0.71 - 0.86)     |
| SquirrelDisk 2.7.0               | 58.5 s (55.8 - 69.5)    | 18.3 s (16.4 - 22.8)       | 0.79 s (0.77 - 0.79)     |
| gdu 6.0.0                        | 31.6 s (28.3 - 35.0)    | 11.3 s (7.2 - 20.6)        | 0.64 s (0.62 - 0.66)     |
| gdu, `--exclusive-size`          | 94.7 s (94.7 - 95.8)    | 26.4 s (18.8 - 50.6)       | 1.60 s (1.37 - 1.80)     |
| dua 3.2.0                        | 33.5 s (32.8 - 39.3)    | 14.1 s (10.1 - 22.4)       | 0.66 s (0.62 - 0.82)     |
| dua, `--deduplicate-apfs-clones` | 35.5 s (34.7 - 41.7)    | 15.9 s (9.7 - 18.2)        | 0.63 s (0.61 - 0.71)     |
| pdu 0.24.1                       | 36.6 s (36.5 - 41.3)    | 15.8 s (10.9 - 23.1)       | 0.78 s (0.74 - 0.81)     |
| ncdu 2.9.2                       | 40.8 s (40.6 - 44.5)    | 17.0 s (12.0 - 21.4)       | 0.73 s (0.71 - 0.81)     |
| dust 1.2.8                       | 43.2 s (38.9 - 52.9)    | 16.4 s (11.3 - 34.7)       | 0.77 s (0.74 - 0.81)     |
| dumac, commit `1ffbe3c`          | not run                 | 10.2 s (7.4 - 11.5)        | 0.58 s (0.53 - 0.62)     |
| diskus 0.9.0                     | not run                 | 13.8 s (9.8 - 14.5)        | 0.74 s (0.70 - 0.83)     |
| `du`                             | 209.6 s (193.1 - 262.9) | 75.6 s (54.5 - 92.3)       | 2.08 s (1.97 - 2.66)     |

| Most memory                      | Home    | `~/Documents` | `/Applications` |
| -------------------------------- | ------- | ------------- | --------------- |
| leandisk                         | 64 MB   | 42 MB         | 19 MB           |
| MangoDisk 3.0.3                  | 1287 MB | 524 MB        | 148 MB          |
| Neodisk 2.91.0                   | 6098 MB | 1663 MB       | 15 MB           |
| SquirrelDisk 2.7.0               | 220 MB  | 82 MB         | 20 MB           |
| gdu 6.0.0                        | 83 MB   | 49 MB         | 28 MB           |
| gdu, `--exclusive-size`          | 106 MB  | 45 MB         | 27 MB           |
| dua 3.2.0                        | 76 MB   | 30 MB         | 9 MB            |
| dua, `--deduplicate-apfs-clones` | 264 MB  | 75 MB         | 9 MB            |
| pdu 0.24.1                       | 113 MB  | 90 MB         | 6 MB            |
| ncdu 2.9.2                       | 417 MB  | 119 MB        | 14 MB           |
| dust 1.2.8                       | 3537 MB | 900 MB        | 122 MB          |
| dumac, commit `1ffbe3c`          | not run | 61 MB         | 34 MB           |
| diskus 0.9.0                     | not run | 31 MB         | 19 MB           |
| `du`                             | 34 MB   | 9 MB          | 5 MB            |

What it shows:

- **Large folders:** leandisk has the lowest middle time on Home, but its slowest run took longer than the fastest run of every tool except
  SquirrelDisk, Neodisk, `du` and gdu with `--exclusive-size`. No tool is clearly the fastest. On `~/Documents`, dumac, gdu
  and MangoDisk have lower middle times. SquirrelDisk and Neodisk were slower than leandisk in every
  run on both folders.
- **`/Applications`:** dumac and leandisk come first, within a hundredth of a second. Most tools
  finish in under 0.8 s.
- **Memory:** `du` is the only tool with a lower peak on Home. On the smaller folders, several of the
  command-line tools use less than leandisk.

## What each tool counts

The tools don't all do the same work. Files copied on APFS share their blocks until one changes, and
finding out what is shared takes time.

| Tool                                    | Home   | `~/Documents`  | Copies on APFS                                       |
| --------------------------------------- | ------ | -------------- | ---------------------------------------------------- |
| leandisk                                | 322 GB | 86.2 GB        | shared blocks count once, also when a copy changed   |
| Neodisk                                 | 322 GB | 86.1 GB        | the first copy counts in full, others only their own |
| SquirrelDisk                            | 323 GB | 86.1 GB        | unchanged copies count once                          |
| dua, `--deduplicate-apfs-clones`        | 323 GB | 86.2 GB        | unchanged copies count once                          |
| gdu, `--exclusive-size`                 | 316 GB | 82.7 GB        | shared blocks count nowhere                          |
| `du`, gdu, dua, dust, diskus, MangoDisk | 374 GB | 95.8 - 95.9 GB | every copy counts in full                            |

diskus did not run on Home. pdu and dumac also count every copy in full, and ncdu printed no total.
Home and `~/Documents` changed a little between runs, so small differences mean nothing. On
`/Applications` every tool in this table gives 25.2 GB, except `gdu --exclusive-size` at 23.0 GB.

leandisk also keeps every file it read, so you can look through them. Most
of the command-line tools ran in a mode that only adds up a total, which needs less memory.

## Conditions

- A MacBook Pro with an M4 (10 cores) and 16 GB of memory, on macOS 27.0 and APFS.
- The tools took turns, starting with a different one each round. Home had three rounds, the others
  five. One scan of each folder came first and was not counted, so file information was partly in
  memory already. A first scan after a restart was not measured and will be slower.
- The Mac was in use, with a coding agent, Docker and a virus scanner running. That is why one tool's
  times can differ by a factor of two.
- Every tool ran without a window. leandisk is the scanner of v0.4.0, MangoDisk the benchmark program
  in its own repository, which runs the scan behind its Disk Space Analysis, and Neodisk its
  `diskscan`. The apps themselves may take longer.
- Each tool used its own number of threads, except ncdu, which uses one unless told otherwise and got
  eight.
- diskus and dumac can't be kept to one disk, so they did not run on Home, where Docker's files are
  mounted from elsewhere.
- Two Google Drive folders on Home could not be read.
- Memory is the peak footprint `/usr/bin/time -l` reports, which is close to what Activity Monitor
  shows. It leaves out pages of leandisk's temporary files, which macOS can drop when it needs the
  space. With those counted, leandisk reached 341 MB on Home, more than gdu (98 MB), dua (81 MB) and
  SquirrelDisk (280 MB), and less than MangoDisk (1316 MB) and Neodisk (4162 MB).
- DaisyDisk, GrandPerspective and OmniDiskSweeper are missing because no way to time them without a
  stopwatch was found.

## Repeat it

```sh
cd src-tauri
cargo build --release --example scan
/usr/bin/time -l ./target/release/examples/scan ~/Documents
```

Use `main` and not the v0.4.0 tag: the example there rounds its time up to the next half second. Take
`real` for the time and `peak memory footprint` for the memory. The others, each with the folder last
unless shown:

```sh
/usr/bin/du -skx ~/Documents
squirreldisk scan ~/Documents --json --fresh
diskscan ~/Documents --json
gdu --config-file /dev/null -n -p -x -s -k ~/Documents
dua -x --format bytes aggregate ~/Documents
pdu -x -H -s --max-depth 1 --bytes-format plain ~/Documents
ncdu --ignore-config -x -t8 -0 -o /dev/null ~/Documents
dust -x -P -d 0 -o kib ~/Documents
dumac ~/Documents
diskus ~/Documents
```

`diskscan` is built from Neodisk's source with `swift build -c release --product diskscan`. For
MangoDisk, build the `storage_scan_benchmark` example of `mangodisk-core`, set
`MANGODISK_BENCHMARK_STATE_ROOT` to an empty folder, and run it with the folder and `analysis`.

Run them in turns and more than once, since what else the Mac is doing changes a time more than most
code does.

## Why scans are fast

**One call reads a whole folder.** `getattrlistbulk` returns many files at once, each with its size
and whether it shares blocks with a copy. Nearly all of a scan's processor time is macOS answering
such calls, so fewer calls is where the time is
([021](decisions/021-a-scan-reads-a-whole-folder-in-one-call.md)).

**Only files that share some blocks are asked about twice.** How much of a file is its own is slow to
find out. Asking in the same call for every file took 62 to 69 s on Home in a prototype; asking only
for the partly shared ones took 40 to 45 s.

**As many threads as cores, up to 10.** In the prototype 4 threads took 44 s on Home and 10 took 28 s.
More gave no steady gain, and neither did larger buffers.

**The result is written during the walk.** When the last folder is read, adding up the sizes takes
0.04 s on Home ([023](decisions/023-a-scan-writes-its-result-while-it-walks.md)).

**Earlier scans are kept until you quit.** Going back to one takes about 0.1 s
([024](decisions/024-earlier-scans-stay-at-hand-until-quit.md)).

Not tried: reading again only what changed since the last scan, as Neodisk does. It would shorten a
repeat scan, not the first one.

## Why they are light

**The result lives in temporary files.** macOS loads the parts in use and drops them when it needs the
memory. The files have no name on the disk, and their space comes back on quit, even after a crash
([022](decisions/022-a-large-scan-is-kept-in-a-mapped-temporary-file.md)).

**A folder is written as soon as it is listed.** Nothing holds every file in memory, so memory hardly
grows with the number of files ([023](decisions/023-a-scan-writes-its-result-while-it-walks.md)).

**32 bytes for each file, plus its name.**

The whole app, in a debug build, peaked at 100 MB while scanning Home and held 54 MB afterwards, not
counting the processes macOS runs for its window.

The cost is disk space: about 400 MB of temporary files for a home folder of this size, while its
result is open. When less than 1 GB would be left free, the result stays in memory instead.
