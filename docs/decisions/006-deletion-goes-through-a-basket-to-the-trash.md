# 006: Deletion goes through a basket to the Trash

Status: Accepted. Amended by 016 and 024

## Decision

The user collects items in a basket, reviews it, and deletes it in one `delete_items(ids,
permanent)` call. The command reduces the ids to top-level ones (`Tree::top_level`: no root, no item
whose ancestor is also listed), refuses the scan root, and handles each item on its own: by default
it moves to the Trash through `NSFileManager` (`trash::macos::DeleteMethod::NsFileManager`), and with
`permanent` it is removed with `remove_dir_all` or `remove_file`. The result lists deleted ids,
failures with their path and error, and bytes freed. Deleted ids are removed from the tree only if
the tree is still from the same scan generation.

## Rationale

Deleting from a size chart is where a disk tool can do real harm, so deleting is a separate,
reviewable step, as in DaisyDisk, rather than an action on each row. The Trash is the default
because it is undoable. The `trash` crate offers two methods: its default drives Finder through
`osascript`, which asks for Automation permission, plays Finder's sound, is slower per item and
needs UTF-8 paths; `NSFileManager.trashItemAtURL` needs no permission and is faster, but on some
macOS releases the item lacks Finder's "Put Back" (trash-rs issue 14). A permission prompt in the
middle of a large delete, and failures on non-UTF-8 names, were judged worse than restoring by
dragging out of the Trash. Permanent deletion stays
available for folders too large or too many for the Trash to be practical. One failing item must
not stop the rest, so every item reports separately.

## Consequences

- Trashed items may have no "Put Back"; the user restores them by dragging them out of the Trash.
- Bytes freed are the scanned sizes, not a measurement: an item on the Trash's volume frees nothing
  until the Trash is emptied, and a hard link or clone frees less than shown (005).
- Permanent deletion has no undo; the window must make the choice explicit, and tests use it only on
  temp folders.
- If a scan started during the delete, the tree is left alone and the next scan shows the result.
- Never deleting the scan root is enforced in Rust, not only in the window.
