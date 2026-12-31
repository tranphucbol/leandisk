# 022: A large scan is kept in a mapped temporary file

Status: Accepted. Amended by 023

## Decision

A finished scan is a list of 32-byte records and the bytes of their names (`src-tauri/src/arena.rs`).
Equal names are kept once. The tree of decision 004 reads both; its ids and layout do not change.

- From 65,536 records on, the records and names go to a temporary file as the tree is laid out, and
  the file is mapped into memory. macOS loads the pages in use and drops them when it needs the space.
- The file is deleted from the folder as soon as it is opened (`tempfile::tempfile`), and only this
  user could have read it. Its space comes back on the next scan, on quit, and after a crash.
- The mapping is private: a delete changes sizes in memory and never the file.
- The scan stays in memory when the disk would be left with less than 1 GB free, or when a write or
  the mapping fails. What was already written is read back, so the scan is not lost.
- While scanning, a folder keeps its files in one list and their names in one buffer
  (`tree::Leaves`), in place of an allocation or two per file.

`arena.rs` is the second module allowed `unsafe`, for one call: `memmap2`'s `map_copy`.

## Rationale

The user reported that leandisk used too much memory (2027-01-01), and asked why the result was not
kept in a file. With 9.8 million entries the app held 755 MB for as long as it ran, including with
its window closed, and 1.6 GB at the end of the scan. It was not a leak: each name was an allocation
of its own, each record took 48 bytes, and the scanner's nested tree and the flat one existed at once.

Release builds, Home, 8.3 million entries:

|                           | Before  | After                          |
| ------------------------- | ------- | ------------------------------ |
| Held once settled         | 626 MB  | 20 to 36 MB                    |
| Most during the scan      | 1355 MB | 695 to 725 MB                  |
| Laying the tree out       | 0.8 s   | 1.0, 1.9, 3.7 s                |
| Search for `index`, first | 0.4 s   | 0.2 s; 2 s on a loaded machine |

Path, size, file count and kind of every entry were the same before and after on `/Applications` and
`~/Documents`. The app itself, a debug build, held 75 to 81 MB after a scan of Home and 763 MB at most.

Alternatives considered:

- **Compact records in memory only.** About 104 MB for 2.3 million entries, against 23 MB mapped.
  It is what a nearly full disk falls back to.
- **Dropping the result some time after the window closes.** Costs a new scan on return, and saves
  nothing while the window is open.
- **SQLite.** Every view would become queries over millions of rows, for features not needed.
- **Keeping the file after quit.** Would let the app open on the last result and rescan only what
  changed. It also leaves the names of every scanned file on the disk, and needs a date and a way to
  clear it in the window. Left for that work.

## Consequences

- Benefits: the memory held no longer grows with the size of the scan, and the peak is about half.
- A scan takes disk space while its result is open: 32 bytes per entry plus the names, about 300 MB
  for Home. `lsof` shows it; no folder does.
- Reading a page back waits for the disk, under the tree's lock. After a long idle time the first
  search can take a second or two.
- If the disk fails while a page is read back, macOS ends the app. Only the scan is lost.
- A name's offset is 32 bits, so a scan with over 4 GB of different names is refused with an error.
