# 009: A file counts only the blocks it holds alone; clone blocks count once where the clones meet

Status: Accepted. Amends 005.

## Decision

A scanned file's size is the bytes deleting it frees. For a file on APFS whose extended flags say
it may share blocks (`EF_MAY_SHARE_BLOCKS`), `src-tauri/src/scan.rs` asks `apfs::share` for its
private size and counts `min(private, st_blocks * 512)`. A file without the flag, or on a volume
that does not track clones, counts `st_blocks * 512` as before (decision 005).

The rest, `st_blocks * 512 - private`, belongs to the file's clone family, keyed by `(dev, clone
id)`. A family counts its shared bytes once, the largest any member reports, in one node of
`Kind::Shared` named `Shared by clones` (`SHARED_NAME`), placed in the deepest folder that holds
every member seen. Its bytes join every folder above it. Only members that share all their blocks
(`EF_SHARES_ALL_BLOCKS`) found or grow a family.

The Shared node is not a path: `delete_from` refuses it with a message that it frees once every
clone sharing it is deleted, and the largest-files and search lists leave it out.

Each volume in `list_volumes` gains `used`, the volume's own used space from `ATTR_VOL_SPACEUSED`
(for `/` the System and Data volumes together), the figure `df` prints as Used.

## Rationale

The app answers "what do I get back by deleting this" (decision 005), and on APFS clones break the
answer `st_blocks` gives. On the reference Mac on 2026-12-17 a scan of `/` added up to 676.9 GB
while the Data volume used 427.1 GB; 235 GB of the excess was 153 clones of Google Chrome.app in
`/private/var/folders/*/*/X/com.google.Chrome.code_sign_clone`, each showing about 1.5 GB while
deleting it would free 1.4 MB. `du` counts the same way, so matching `du` was matching the wrong
number.

APFS keeps the facts per file: the private size (bytes no other file shares), the
clone id (shared by a file and its unmodified clones) and the extended flags. It does not say which
files share a block, so the shared part cannot be split exactly among members:

- **Spread the shared bytes over the members**: each clone shows a fraction, but deleting any one
  frees only its private part, so the shown size would still lie.
- **Count the shared part in the first member found**: the size moves between scans with thread
  timing and lands in whichever folder was walked first.
- **One node where the members meet**, chosen: every file shows what deleting it frees, the
  folder holding all the clones shows what deleting the folder frees, and the shared space stays
  visible under a name that says what it is.

A clone written to after cloning gets a clone id of its own and stops sharing all its blocks. Its
remaining shared bytes are also counted by the family it came from, while that family has a member
sharing everything. Counting both would put those bytes twice into every total above, so only
members that share all their blocks found a family. Measured on `/` on 2026-12-17: 281,828
families with several members held 12.2 GB, 9,521 families with one member in the scan 0.4 GB,
and 58 families with no member sharing all its blocks 86 MB.

## Consequences

- Totals no longer match `du -skx` on a folder that holds clones; they are smaller by the clone
  copies. On a folder without clones they still match to the KiB, which is how the scan is
  checked (`.agents/skills/local-testing/references/scan-check.md`). A full scan of `/` comes
  close to the volume's `used` from below, the gap being unreadable folders and space no folder
  shows (snapshots, the Spotlight index, purgeable space).
- Two clones that have both been written to show only their private parts; the blocks they still
  share appear nowhere. That is the 86 MB above, accepted rather than counting the 12.2 GB of
  healthy families twice in the common case of one edited clone among many.
- A family with members outside the scan root is placed inside it at full size, though deleting
  what the scan shows would not free it while the other members live. The 0.4 GB above is the
  measure on `/`; on a smaller root it can be larger.
- Every file that may share blocks costs one more system call; with the directory-relative call
  (decision 008) a scan of `~/Library` takes the same time as before within run-to-run noise.
- `Kind` gains `shared`; the window must not offer Reveal, Open or the basket for it.
- Decision 006's note that a clone frees less than shown no longer holds for clones the scan sees
  whole.
