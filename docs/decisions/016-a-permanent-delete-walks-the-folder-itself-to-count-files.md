# 016: A permanent delete walks the folder itself, to count files as they go

Status: Accepted

## Decision

`delete_from` removes a folder with its own walk (`remove_dir` in `src-tauri/src/commands.rs`)
instead of `std::fs::remove_dir_all`, and counts each file it unlinks. While it runs, `delete_items`
sends `delete-progress` with the files removed and the files the scan counted in the basket, and the
confirm dialog shows them as a bar.

- Each folder is opened through its parent's handle with `O_NOFOLLOW`, using `rustix`. A symlink is
  unlinked, never followed.
- An entry that is already gone is not an error, as in `remove_dir_all`.
- Files added since the scan are removed but not counted, so the count never passes the total.

## Rationale

On 2026-12-31 the user deleted two Rust `target` folders of 31.9 GB. It worked, but the dialog said
only "Deleting…" for so long that it looked hung. `remove_dir_all` says nothing until it returns.

Alternatives considered:

- **Watching the volume's free space.** Other programs change it too, and APFS gives space back late.
- **Calling `remove_dir_all` on each subfolder the scan found.** The bar stands still on a large flat
  folder, and paths from an old scan may lead through a folder since replaced by a symlink.
- **A walk by path with `std::fs`.** Simpler, but a folder swapped for a symlink between the check and
  the listing would send the delete elsewhere. `std` closed that hole with handles; so does this.
- **Progress in bytes.** Unlinking takes time per file, so one large file would jump the bar.

## Consequences

- Benefits: a long delete shows how far it is, at the cost of no extra system call per file.
- Trade-offs accepted: the code that deletes is ours to keep correct. `rustix` is now a direct
  dependency; it was already in the build, and it keeps `unsafe` out of this module (decision 008).
- Moving to the Trash moves each item whole, so its progress advances per item and is not shown.
