# 024: Earlier scans stay at hand until the app quits

Status: Accepted. Amends 004 and 006

## Decision

Starting a scan puts the one on screen away instead of dropping it. `Trees` (`src-tauri/src/trees.rs`)
holds the scan shown and up to three earlier ones; the oldest goes first, and scanning a folder again
replaces its earlier scan.

- Picking a disk or folder that has an earlier scan, or that lies inside one, shows it at once
  through `show_scan`. It comes back at the folder it was left at, with its basket. The source menu
  and the palette say how old it is, and Rescan reads the disk again.
- Stopping a scan, or one that fails, goes back to the results it started from.
- Going back while another scan runs stops that scan, so the Ready screen asks first. It also asks
  before the menu bar item scans a folder again whose basket would be emptied.
- `delete_items` names the scan its ids come from and deletes nothing when another one is shown: the
  same id is a different file there.
- What was deleted leaves every scan that holds its path, and the baskets kept with them.

## Rationale

User report, 2027-01-01: going from Macintosh HD to Docker's volumes and back lost the result, and
a disk takes most of a minute to read. One result was kept because it used to cost hundreds of MB of
memory. Since 022 and 023 it is a mapped file: with a whole disk and three smaller scans held, the
debug app settled at 48 MB, and going back took about 0.1 s.

Alternatives:

- **Keep them after quitting too.** It would leave the names of the user's files on the disk, which
  022 avoids.
- **Keep every scan.** Each whole disk holds about 400 MB of temporary files, on a disk that is
  usually short of space.

## Consequences

- Benefits: moving between disks and folders costs no new scan, and Stop loses nothing.
- Trade-offs accepted: a result can be old, so its age is shown. Temporary files can reach about four
  times one scan's, and a rescan holds the old result until the new one is done. Changes made by
  other programs, or by a delete in Docker, are not seen until a rescan.
- When the oldest scan is dropped, its basket goes with it.
