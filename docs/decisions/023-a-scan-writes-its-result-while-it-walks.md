# 023: A scan writes its result while it walks

Status: Accepted. Amends 022

## Decision

A folder's entries go to the scan's files as soon as the folder is listed (`arena::Writer`). The scan
no longer builds a nested tree in memory and lays it out afterwards.

- The entries of a folder are appended as one block, so its children keep ids next to each other. A
  block is written before the folders in it are walked, so an id is always higher than its parent's.
- A folder is written with its own size only. `Tree::new` adds every record to its parent, from the
  last one back, which also finds each folder's first child and child count.
- Records and names are two files, each written 2 MB at a time. The rules of 022 hold for both: no
  name on the disk, 1 GB left free, and back to memory when a write fails.
- The mapping is shared, not private: totals, and later the sizes a delete changes, go to the file.
- Equal names are no longer kept once. Finding them took a table of every name in memory.
- `Shared by clones` nodes come last, since where clones meet is known only at the end. The tree
  keeps a small map from a folder to its node.
- Children are no longer stored by size. Views sort them when asked, as they already did.

## Rationale

The user reported the app near 1 GB while scanning (2027-01-01). Decision 022 had fixed what is held
after a scan, but the walk still kept every entry in memory until it ended.

Release scanner, Home, 8.3 million entries:

|                      | Before       | After        |
| -------------------- | ------------ | ------------ |
| Most during the walk | 692, 693 MB  | 55, 54 MB    |
| Walk                 | 43.3, 43.8 s | 41.3, 41.3 s |
| Making the tree      | 1.0 to 3.7 s | 0.04 s       |
| Search for `index`   | 0.2 s        | 0.3 s        |

The app itself, a debug build, held 100 MB at most during the same scan and 54 MB after it.

Totals per child were the same before and after on `/Applications` and `~/Documents`. Every folder of
`~/go` and `/Applications` equals `du -kx`. In `/usr/share` 53 folders differ and the whole does not:
it holds hard links, which count where they are met first.

Alternatives considered:

- **Smaller structures in memory.** Would still grow with the number of files.
- **A private mapping, as in 022.** Adding up the totals changes nearly every page, and each changed
  page would then be memory of the app's own.

## Consequences

- Benefits: memory during a scan hardly grows with the number of files, and the result is ready as
  soon as the walk ends.
- The files take more space while a result is open: 32 bytes per entry plus every name, about 400 MB
  for Home against 300 MB.
- Memory still grows with hard links (each counted inode is remembered) and with clone families.
- Names are limited to 4 GB in total, now counting repeats. A larger scan stops with an error.
