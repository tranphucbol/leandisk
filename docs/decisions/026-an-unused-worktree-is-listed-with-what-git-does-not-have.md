# 026: An unused worktree is listed with what git does not have

Status: Accepted. Amends 018.

## Decision

Build files lists git worktrees nobody used for 7 days, in a group of their own.

- A worktree is listed only when all of these hold: its repository names this folder as the
  worktree's place; nothing in it is uncommitted or untracked; no merge, rebase, cherry-pick, revert
  or bisect waits in it; it is not locked with `git worktree lock`; it has no submodules; no file is
  marked `assume-unchanged`, or `skip-worktree` while present; and the commit it is on is on a
  branch, a tag or a remote. When git gives an error, it is not listed.
- The last activity is the newest date among its index, its own log of `HEAD` and its tracked files.
- It falls in one of two parts. **Fully in git** holds nothing git lacks except build folders that
  pass decision 018, links and `.DS_Store`. **With files git doesn't have** holds something more, such
  as `.env`, notes or `dist`, and the row, the basket and the permanent delete name it.
- The group's button and the headline take the first part only. The second is added one at a time.
- Whether the branch was merged is neither used nor shown.
- `delete_from` runs every check again just before deleting. It refuses a worktree that changed, or
  that holds an ignored item the list did not name.
- To the Trash: the worktree is taken off its branch, then moved, and stays registered. If the move
  fails it goes back on its branch.
- Permanently: the folder is removed, then `git worktree remove` drops its entry. `git worktree prune`
  is never run, since it also drops worktrees on a disk that is not connected.
- Worktrees are looked for in the home folder, hidden folders included, and on external volumes, but
  not in `~/Library`, `~/OrbStack` or a Trash.
- The build folders inside a worktree that is fully in git are not listed again in their own group.

## Rationale

The user asked for unused worktrees that are safe to clear, and ruled on 2027-01-01 that a week is
unused, that worktrees with files git lacks are listed but added one at a time, and that the screen
keeps its name.

On that Mac 94 worktrees took 30 GB, and 57 of them were in `~/.local/share/opencode`, which the
search for projects skips. 50 passed every check and were idle for a week. 42 of those held ignored
files, and `git worktree remove` deletes ignored files without a word.

A worktree moved to the Trash still counts as holding its branch, so the repository could neither
switch to the branch nor delete it. Taking it off first frees the branch, and a folder put back from
the Trash works again. Dropping the entry would leave a folder put back no longer a repository.

Alternatives considered:

- **Listing only the first part.** It would show 8 of the 50, and 0.2 GB.
- **`git worktree remove` for every delete.** It has no Trash, and the app would not go through
  `delete_from` (decision 006).
- **Listing merged branches only.** A squash merge can't be told from an unmerged branch without the
  host, and the branch stays either way.

## Consequences

- Benefits: clearing the first part loses nothing but build folders, and the second part says what
  goes before it goes.
- Trade-offs accepted: a worktree put back from the Trash is on no branch until the user switches, and
  the window says so. Its entry stays in the repository until git clears it, three months by default.
- A file added later inside an ignored folder the list already named does not stop the delete.
- A repository whose own config names a `clean` or `process` filter is left out, because
  `git status` would run it.
- Sizes follow decision 009, so a worktree whose packages are clones frees less than `du` shows.
