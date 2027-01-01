# 018: A build folder is suggested only when git and its project prove a tool can make it again

Status: Accepted. Amended by 026 (unused worktrees are listed too).

## Decision

Build files (`⌘5`) lists folders that a tool made and can make again, from the finished scan.

- A project folder is listed only when all of these hold: a known name (`node_modules`, `target`,
  `build`, `.gradle`, `.venv`, `Pods` and a few web build folders), its marker file beside it, a git
  repository around it that ignores it and tracks nothing inside it, and for `node_modules` a
  lockfile. A folder that fails, or that git gives an error for, is not listed.
- Projects are looked for under the home folder and on external volumes only, never in hidden
  folders of home, `~/Library`, `~/Applications`, `~/extensions` or inside an app.
- Caches come from a fixed list of paths (`CACHES` in `src-tauri/src/builds.rs`).
- Nothing is in the basket until the user adds it. A project used in the last 30 days sits in a group
  of its own, added one folder at a time. The caches' button leaves out the Maven repository and
  Playwright's browsers.
- A folder a running program uses is locked and names the program. `delete_items` checks again just
  before deleting.
- The headline counts only idle projects, caches the group's button takes, and Docker's build cache.

Deleting is unchanged: a suggestion is an id in the same basket and goes through `delete_from`
(decision 006).

## Rationale

The user asked on 2026-12-31 for suggestions that are easy to act on, then asked for proof that each
one is safe, and confirmed these rules the same day.

Name and marker alone, the first draft, matched 359 folders on that Mac. 27 of the 147 idle ones were
installed VS Code extensions, which nothing brings back, and 15 were outside git or not ignored.
Programs were running from `~/.cache/uv` and `~/.npm/_npx`, so a cache is not safe by its path either.

Alternatives considered:

- **Name and marker only.** It lists more and is wrong as above.
- **Each tool's own clean command.** It needs every tool installed and has no Trash.
- **Listing unproven folders with a warning.** The user would have to judge what the app could not;
  they can still be found and deleted in the other views.

## Consequences

- Benefits: "Add all" is a safe first click. On that Mac it lists 177 of the matched folders in about
  3 seconds.
- Trade-offs accepted: projects outside git are never suggested. A package edited by hand inside
  `node_modules`, or one its registry no longer has, passes every check and is lost; the Trash is the
  way back.
- The app runs git in folders the scan found, with `core.fsmonitor` off so that a repository's config
  cannot start a program, and not at all when Apple's command line tools are missing.
- Sizes follow decision 009, so they are smaller than `du` where a tool clones files.
