# 008: One module may be unsafe: the APFS attributes

Status: Accepted. Amended by 021 and 022

## Decision

`unsafe` is denied for the crate (`[lints.rust] unsafe_code = "deny"` in `src-tauri/Cargo.toml`)
and lifted for one module, `src-tauri/src/apfs.rs`, by `#[expect(unsafe_code)]` on its `mod` line
in `src-tauri/src/lib.rs`. The module makes two libc calls through the `libc` crate:

- `getattrlistat(2)` with `FSOPT_ATTR_CMN_EXTENDED` for a file's private size, clone id and
  extended flags (`share`), relative to the open directory being walked;
- `getattrlist(2)` with `ATTR_VOL_SPACEUSED` for the space one volume uses (`volume_used`).

Every `unsafe` block carries a `// SAFETY:` comment, enforced by clippy's
`undocumented_unsafe_blocks = "deny"`. The reply buffers are `#[repr(C, packed(4))]` structs sized
for exactly the attributes requested, and the size passed to the kernel is the struct's own.

## Rationale

Counting what deleting a file frees (decision 009) needs how much of a file is shared with its APFS
clones, and showing a volume's used space next to a scan needs the volume's own figure. Neither is
in `std::fs::Metadata`, and `statfs` reports the whole APFS container's blocks, not one volume's.

Alternatives considered:

- **A crate that wraps getattrlist.** None found that exposes the extended common attributes
  (`ATTR_CMNEXT_PRIVATESIZE`, `ATTR_CMNEXT_CLONEID`, `ATTR_CMNEXT_EXT_FLAGS`) or
  `ATTR_VOL_SPACEUSED`; a wrapper would be the same unsafe code in someone else's crate.
- **Shelling out** (`stat -f`, `df`): `stat` prints no private size, and a process per file on a
  scan of millions of files is out of the question.
- **`getattrlist` by full path** was the first version. Resolving each path again more than
  doubled a scan of `~/Library` (52 s and 47 s against 18 s and 29 s without the call); the
  directory-relative `getattrlistat` brought it back to 22 s and 29 s.
- **`getattrlistbulk`**, one call per directory returning every entry's attributes, would be faster
  still but replaces the whole walk and parses variable-length records; not worth it while the
  walk with `getattrlistat` keeps pace.

`forbid` cannot be lifted, so the crate uses `deny`; the narrower scope is the same rule in practice.

## Consequences

- Benefits: sizes that match what deleting frees, and a used-space figure that matches `df`, with
  the unsafe surface in one file of about 150 lines.
- Trade-offs accepted: the reply layouts are hand-copied from `<sys/attr.h>` and `<sys/stat.h>`
  (`EF_MAY_SHARE_BLOCKS`, `EF_SHARES_ALL_BLOCKS`); a macOS or `libc` upgrade that changes them
  breaks silently, so the `apfs` tests (clone pair, plain file, Data volume against the System
  volume) must stay. Each folder that holds a file is opened a second time, for the relative calls.
- Follow-up: any second module with `unsafe` needs its own record; it does not inherit this one.
