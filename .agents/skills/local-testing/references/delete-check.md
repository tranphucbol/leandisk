# Checking deletes on a throwaway folder

Deletion is the one action that can lose the user's data (decision 006). Check it only on a folder
made for the test, and remove that folder afterwards.

## Automated

`cargo test` (in `src-tauri`) covers permanent deletion on temp dirs through `delete_from` in
`src-tauri/src/commands.rs`: a basket holding the root, a folder and a file inside that folder
deletes only the folder, and a file that vanished before the delete is reported as failed. It never
moves anything to the Trash.

## The Trash, without the window

In `src-tauri`, `cargo run --example trash_check` makes
`$TMPDIR/leandisk-trash-check-<pid>-<time>-parent/` with a 3 MB folder and a `keep` folder, scans
it, moves the folder to the Trash through `delete_from(…, permanent = false)`, prints the report and
whether `~/.Trash/<name>` exists with its data, removes the parent, and then removes that one
folder from the Trash again. `--keep` leaves it in the Trash to look at. It exits non-zero when the
folder did not move. Nothing else in the Trash is read or touched.

## By hand, through the window

1. Make the folder:

   ```sh
   T="$TMPDIR/leandisk-delete-check"
   rm -rf "$T" && mkdir -p "$T/keep" "$T/basket/nested"
   mkfile 20m "$T/basket/nested/big.bin"
   mkfile 5m "$T/basket/small.bin"
   mkfile 1m "$T/keep/stay.bin"
   /usr/bin/du -skx "$T" "$T/basket" "$T/keep"
   ```

2. `bun run tauri dev`, choose **Choose folder…** and pick `$T` (press Cmd-Shift-G in the panel and
   paste the path). The view lists `basket` and `keep` with sizes close to `du`'s.
3. Trash `basket`. Expect "Freed" with about 25 MB, `basket` gone from the view, `keep` untouched,
   and `basket` in the Trash (`ls ~/.Trash`). It may lack "Put Back" (decision 006).
4. Check the disk: `ls "$T"` shows only `keep`.
5. Clean up: `rm -rf "$T"` and remove `basket` from the Trash by hand.

Permanent deletion is checked by the automated tests; do not exercise it by hand outside `$TMPDIR`.

To see its progress bar (decision 016), the folder needs many files, since the bar counts files and
a few vanish before it draws. In step 1 also run:

```sh
mkdir "$T/many" && (cd "$T/many" && seq 100000 | xargs touch)
```

Then delete `many` with **Delete permanently…**. The dialog reads "Deleting many", the count climbs
to the scan's 100,000, and it closes on "Deleted" by itself.

## What must never happen

- The scan root itself is deleted, or its children are deleted when the root is in the basket
  (`Tree::top_level` drops the root first).
- An item outside the basket changes size or disappears.
- One failing item stops the rest; each item reports on its own.
