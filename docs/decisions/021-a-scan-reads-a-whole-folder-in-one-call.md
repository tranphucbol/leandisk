# 021: A scan reads a whole folder in one call

Status: Accepted

## Decision

`src-tauri/src/scan.rs` lists each folder with `apfs::list`, which calls `getattrlistbulk(2)`: one
call returns many entries with their type, device, inode, link count, allocated size, clone id and
clone flags. This replaces `read_dir`, `DirEntry::metadata` and `apfs::share` (decisions 005, 008).
What a size means does not change (decisions 005, 009).

- The private size is asked separately, with `getattrlistat(2)` (`apfs::private_size`), and only for
  a file that shares some of its blocks. A file that shares all of them has none.
- A mount point, a firmlink, or an entry whose volume leaves an attribute out is asked again with
  lstat, since the listing describes the folder underneath a mount and not what is mounted.
- The pool has as many threads as cores, from 4 to 10, where it had twice the cores.
- A read the system interrupts is tried again. Before, the folder was counted as unreadable.

`apfs.rs` stays the one module allowed `unsafe`; its calls are now `getattrlistbulk`, `getattrlistat`
and `getattrlist`.

## Rationale

The user found the scan too slow (2026-12-31). On a home folder of 7.2 million files it took 77 s,
of which 14 s of CPU time was the app's own code and over 460 s, across all threads, was the kernel's:
three calls per file, from 20 threads waiting on the same locks.

Decision 008 turned `getattrlistbulk` down because the walk kept pace without it. It no longer did.

Release builds on a 10-core M4 with 16 GB, old and new run one after the other:

| Folder          |     Files | Before        | After        |
| --------------- | --------: | ------------- | ------------ |
| `~/Documents`   | 1,928,483 | 21.6 s        | 11.1 s       |
| `/Applications` |   194,906 | 2.5 s         | 1.0 s        |
| `~/go`          |   270,206 | 3.5 s         | 1.0 s        |
| Home            | 7,176,000 | 107.7, 85.0 s | 54.8, 43.3 s |
| `/`             | 8,271,000 | 120.9, 89.0 s | 50.8, 56.9 s |

The first three gave the same files, folders, KiB and size per child in both. Home and `/` were in use
and differed by what changed between the runs, except that one old run of Home came out 78 GB short,
most likely a folder lost to an interrupted read.

Alternatives considered:

- **The private size in the same call.** 69 s and 62 s on the home folder in a prototype, against
  40 s and 45 s when only partly shared files are asked.
- **Fewer threads.** 4 is the usual advice for this call; here 4 took 44 s and 10 took 28 s, without
  the clone attributes. More than 10 gave no steady gain.
- **Larger buffers.** 32, 64 and 256 KiB measured the same.
- **Reading the APFS structures from the raw device.** Needs root and an undocumented format.
- **Spotlight.** Leaves out folders it does not index, and knows nothing of clones.
- **Keeping the last scan and reading only what FSEvents says changed.** Would make a repeat scan
  much shorter, and can be added on top. It does not help the first scan.

## Consequences

- Benefits: a scan takes about half the time or less, and no longer loses a folder to an
  interrupted read.
- Trade-offs accepted: more unsafe code, which parses variable-length records laid out as in
  `<sys/attr.h>`. The `apfs` tests compare every kind of entry with lstat and must stay.
- A volume without clone tracking still works: exFAT and HFS+ disk images matched `du -skx`.
