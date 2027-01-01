# Build files check

Build files says "a tool can make this again" (decision 018), lists unused
worktrees (decision 026) and removes Docker data (decision 019).
A wrong suggestion costs the user work, so check both what is listed and what is not.

## What it suggests, read-only

```sh
cd src-tauri
cargo run --release --example build_files -- ~ --all
```

Look for:

- nothing under `~/extensions`, `~/Library` or a hidden folder of home in the projects;
- a cache with a program running from it named "in use" (`~/.cache/uv` while an MCP server runs);
- a home scan's list in a few seconds. Docker is read apart and can take longer.

## Deleting, on throwaway items only

Make the projects in a new folder under home: elsewhere on the startup disk nothing is suggested. Set
every date back (`find <folder> -exec touch -h -t <date> {} +`) or they count as recent, and do not run
`git status` afterwards, which rewrites the index.

| Project                                 | Expect                                                  |
| --------------------------------------- | ------------------------------------------------------- |
| `node_modules` ignored, with a lockfile | listed; goes to the Trash; `npm install` brings it back |
| `target` ignored, `sleep` started in it | listed; refused at delete, naming `sleep`; still there  |
| `target` committed                      | not listed                                              |
| `node_modules` outside a repository     | not listed                                              |

For worktrees, make a repository in that folder and add one with `git worktree add` for each row, then
set the dates back in the worktrees and in the repository's `.git/worktrees`.

| Worktree                          | Expect                                                                              |
| --------------------------------- | ----------------------------------------------------------------------------------- |
| clean                             | fully in git; to the Trash, its branch can be switched to, and put back it works    |
| with an ignored `.env`            | names `.env` in the row, the basket and the dialog; not taken by the group's button |
| a tracked file edited once listed | refused at delete; still there                                                      |
| deleted permanently               | gone from `git worktree list`; its branch stays                                     |
| an untracked file                 | not listed                                                                          |

For Docker, save `docker volume ls -q`, `docker images -a` and `docker ps -a` first and compare them at
the end. Create a volume, an image (`docker import`, which adds nothing to the build cache) and a
stopped container, all named `leandisk-live-*`. Scan the home folder, since a smaller folder shows no
Docker group. Attach one more volume to a container after the list is up: it must be refused and the
rest must go. Read the basket and the dialog before confirming: only `leandisk-live-*` may be in them.
Never add the build cache, which is the user's.

Free space on the Mac can take a minute to follow Docker.
