# leandisk - Agent Guidelines

leandisk is a macOS-only desktop app that shows what fills a disk and lets the user clear it the
way DaisyDisk does: scan a volume or folder, browse the sizes, collect items in a basket, review
it, and delete it all at once, to the Trash by default.

It is a Tauri 2 app. Rust in `src-tauri/` scans in parallel, keeps the result as an arena tree,
lists volumes and deletes; the window in `src/` is React, TypeScript and Vite, run with bun, and
reaches Rust only through the commands and events wrapped in `src/api.ts` (decision 003).

## Commands

Put cargo on the PATH first: `export PATH="$HOME/.cargo/bin:$PATH"`.

- `bun install` - install the window's dependencies (bun version in `.bun-version`).
- `bun run tauri dev` - run the app with hot reload; Vite serves on port 1420.
- `bun run build` - type-check (`tsc`) and bundle the window into `dist/`.
- `bun run lint` / `bun run lint:fix` - ESLint with type-aware rules on `src/`.
- `bun run format` / `bun run format:check` - Prettier on everything but `src-tauri/` and `design/`.
- `bun run tauri build --debug --no-bundle` - debug binary at `src-tauri/target/debug/leandisk`.
- `bun run tauri build` - release `.app` and `.dmg` under `src-tauri/target/release/bundle/`.
- `bun run check` - the whole Verify set below, in order, stopping at the first failure.

In `src-tauri/`:

- `cargo test` - unit tests for the scanner, tree, volumes and delete (temp dirs only).
- `cargo clippy --all-targets -- -D warnings` - lint; warnings fail.
- `cargo fmt` / `cargo fmt --check` - format (`style_edition = "2024"`).
- `cargo run --release --example scan -- <folder> [--children] [--progress]` - scan totals without
  the window, to compare with `du -skx` and the volume's used space (the local-testing skill says
  how to read a difference).
- `cargo run --release --example clone_check` - clone a file in a throwaway folder, scan, delete
  through `delete_from`, and print each size shown against the space the volume gave back.
- `cargo run --example trash_check` - move a folder it creates to the Trash through `delete_from`,
  check it arrived in `~/.Trash`, then remove that one folder again (`--keep` leaves it).
- `cargo run --example access [-- --open]` - what the Full Disk Access check answers for this
  process; `--open` also opens System Settings at Full Disk Access the way the window's button does.
- `cargo run --release --example build_files -- <folder> [--all | --json]` - what Build files would
  suggest in a folder and what Docker holds unused, with the time each step took. Read-only.
- `cargo run --example verify_update -- <leandisk.app.tar.gz> <version>` - check an update
  payload's `.sig` against the public key in `tauri.conf.json` and the version it was signed for.

Releasing: push a `v<semver>` tag on `main` (`git tag v0.2.0 && git push origin v0.2.0`);
`.github/workflows/release.yml` builds, signs and publishes it, and a hyphen (`v0.2.0-rc.1`) makes
a prerelease no install is offered (decision 011). Never edit the version in `tauri.conf.json` or
`Cargo.toml`.

## Verify

Run all six before considering a change done: `bun run format:check`, `bun run lint`,
`bun run build`, and in `src-tauri/` `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`. `bun run check` runs them in that order.

Never mark work done without a clean `bun run check`. A change to scanning or deleting also needs
its live check from `.agents/skills/local-testing/SKILL.md`: totals against `du -skx` and the
volume's used space, or a delete on a throwaway folder.

`.github/workflows/ci.yml` runs `bun run check` on every push to `main` and every pull request; a
red run there is a broken `main`. A release does not wait on it, since `release.yml` runs the same
check on the tagged commit.

## Working efficiently

Most of a session's tokens go to finding code, not changing it.

- Map unfamiliar code with one `explore` subagent using the brief below.
- Read a file whole when it fits one read. The largest are `src/app.css` (1786 lines),
  `src/App.tsx` (1639) and `src-tauri/src/update.rs` (1133, half of it tests).
- Send independent reads and searches in one turn.
- Find a spot with `grep -n` and context lines, not `sed -n` windows.
- Do not re-read a file unchanged since you last read it, even after compression.

```text
Map for <plan or task>. For each claim below, return file:line and one line on what is there:
<claims, one per line>
Also list the functions, tests and fixtures the change will touch, with file:line.
Read only; return a list, no advice.
```

## Layout

```text
src/                            the window (React 19, TypeScript, Vite)
  main.tsx                      React entry; loads design/tokens.css and app.css
  App.tsx                       the window's state: scan, zoom, basket, delete, palette, and which screen shows
  api.ts                        typed wrappers for every command and event; types mirror the Rust JSON
  access.ts                     the folders macOS asks about or refuses without Full Disk Access
  screens.tsx                   Start (volumes, places), Ready and Scanning screens, the scan ribbon
  chrome.tsx                    title bar, source menu, crumbs, head with the view switch, footer
  views.tsx                     ribbon, list, treemap, sunburst, and the file table for largest files and search
  builds.tsx                    Build files: idle projects, unused worktrees, caches and Docker in groups that fold
  rebuild.ts                    what Build files reads and adds up, and how its items are named
  floating.tsx                  tooltip, context menu, basket review, confirm, done, Full Disk Access
  palette.tsx                   the ⌘K command palette
  settings.tsx                  the Settings sheet (⌘,): theme, menu bar item, keep running, login, updates
  motion.ts                     motion tokens read from CSS, play, tween, navigation pacing
  ui.tsx                        icons and small shared pieces (size, highlighted match, tail path)
  store.ts                      view names, the context passed to views, box measuring
  tree.ts                       fetched view nodes, basket items, path helpers, treemap layout
  colour.ts                     chart colours mixed from the theme's CSS custom properties
  theme.ts                      theme list from design/themes/index.json and the chosen theme
  format.ts                     bytes, counts and times for display
  app.css                       the window's styles, written against the design tokens
src-tauri/                      the Rust side (crate leandisk_lib)
  src/lib.rs                    builder: dialog and updater plugins, state, command registration
  src/commands.rs               AppState, every #[tauri::command], scan events, delete_from
  src/scan.rs                   parallel scanner on its own rayon pool, Progress counters
  src/arena.rs                  the scan's records and names, written as it walks, in memory or in mapped temporary files
  src/tree.rs                   arena Tree: views, info, largest files, search, removal
  src/trees.rs                  the scan shown and the earlier ones kept to go back to
  src/builds.rs                 folders a tool can make again: names and markers, caches, the proofs
  src/builds/git.rs             asks git what is ignored and tracked, and when a project was last used
  src/builds/worktrees.rs       unused git worktrees: what git lacks, freeing the branch, dropping the entry
  src/builds/in_use.rs          which running program uses a folder
  src/docker.rs                 Docker's unused items over its socket: list and remove
  src/volumes.rs                mounted volumes (sysinfo) and quick places
  src/access.rs                 Full Disk Access check by probing a protected file
  src/apfs.rs                   unsafe libc calls: folder listings, clone private sizes, a volume's used space
  src/update.rs                 self-update: install guards, status machine, menu items, 2-hour timer
  src/menubar.rs                the menu bar item: free-space title, low-space glyph, native menu, 60s refresh
  src/settings.rs               Settings… menu item, keep-running and open-at-login preferences
  src/error.rs                  Error enum, serialized to the window as a string
  examples/scan.rs              command-line scan for comparing with du, live top-level sizes
  examples/build_files.rs       what Build files would suggest, read-only
  examples/trash_check.rs       moves a throwaway folder to the Trash through delete_from
  examples/clone_check.rs       clones in a throwaway folder: size shown against space freed
  examples/verify_update.rs     an update payload's signature against the committed public key
  capabilities/default.json     window permissions (core, start dragging, dialog open)
  icons/menubar*.png            the menu bar template glyphs, drawn by design/tools/menubar.mjs
  tauri.conf.json               window, bundle targets, updater endpoint and public key
docs/decisions/                 decision records, indexed in README.md
docs/performance.md             the benchmark against other disk tools, and how to repeat it
docs/media/                     the README's pictures, with made-up folders
docs/plans/                     TEMPLATE.md only; plans stay local
design/                         designer's mockups and theme tokens (design/themes/)
scripts/check.sh                the Verify set, run by `bun run check`
scripts/latest-json.sh          the update manifest for a release, from its signed payload
.github/workflows/ci.yml        `bun run check` on pushes to main and on pull requests
.github/workflows/release.yml   a v* tag builds the universal app and publishes the release
.github/release-notes-macos.md  install notes every release starts with
.agents/skills/local-testing/   how to run, check totals and check deletes locally
```

## Conventions

- Read `docs/decisions/` before changing what it covers: platform reach (002), the Tauri and React
  split (003), the tree model (004), how a size is counted (005), how deletion works (006), how Full
  Disk Access is detected (007), the unsafe module (008), clones (009), self-update (010), releases
  and the update key (011), ad-hoc signing (012), the sealed bundle (013), the one-column window and
  the menu bar item (014), Docker's volumes (015), the counted delete (016), the Sunburst as the
  first view (017), what counts as a build file (018), removing Docker data (019), asking before a
  scan (020), reading a folder in one call (021), keeping the scan in a mapped file (022), writing
  it during the walk (023), keeping earlier scans (024), warning before a scan
  without Full Disk Access (025), unused worktrees (026). A new durable choice gets the next-numbered record from
  `docs/decisions/TEMPLATE.md`, listed in the index, stating what it costs.
- `docs/design-system.md` says which token to reach for. Read it before adding a control, a toolbar
  or a list row to the window; a colour is a token from `design/themes/` and never a hex.
- macOS facilities are called directly, with no `cfg` branches or fallbacks for other platforms
  (decision 002).
- The window touches the disk only through `src/api.ts`; ESLint refuses `node:*` imports in `src/`.
  A command or event that changes shape in `src-tauri/src/commands.rs` changes `src/api.ts` in the
  same edit, since neither compiler sees the other side.
- Commands and events serialize with `#[serde(rename_all = "camelCase")]`; the TypeScript types use
  the same names.
- The tree never crosses the bridge whole: a new view is a command that returns a capped slice and
  folds the remainder into `rest` (decisions 003, 004).
- A size is what deleting frees: `st_blocks * 512` on the scan root's device, hard links counted
  once (decision 005), and of an APFS clone only its private bytes, the shared ones counted once in
  a `Shared by clones` node (decision 009). Without clones totals equal `du -skx` on the same folder.
- Nothing is deleted except through `delete_from`, which drops the root and nested ids, refuses the
  scan root, and reports each item on its own (decision 006). Its guards fail closed: no tree, ids
  from a scan that is not the one shown (decision 024), an unknown id or the root path deletes nothing. Tests delete only inside temp dirs.
- Build files suggests only what passes every check in decision 018; a new folder name or cache needs
  the same proof, and anything unproven is left out, not listed with a warning.
- A worktree is listed with everything git does not have in it, and `delete_from` checks it again just
  before it goes; `git worktree prune` and `--force` are never run (decision 026).
- Docker data goes only through `docker_remove`, never by force and never through files under
  `~/OrbStack` (decision 019).
- No magic literals: intervals, caps and paths are named constants at module scope (`PROGRESS_EVERY`
  in `src-tauri/src/commands.rs`, `MAX_ERROR_SAMPLES` and `DATA_VOLUME` in `src-tauri/src/scan.rs`).
- `unsafe` is denied (`[lints.rust]` in `src-tauri/Cargo.toml`) except in `src-tauri/src/apfs.rs`
  and `src-tauri/src/arena.rs`, where each block carries a `// SAFETY:` comment (clippy enforces it);
  another unsafe module needs its own record (decisions 008, 022).
- Formatting is the tools' job: `cargo fmt` for Rust, Prettier (`.prettierrc.json`) for the rest.

New and changed code also follows these; existing code is not rewritten to meet them unless the
task is about it.

Errors:

- Errors say what failed and on which path, and keep their cause: Rust returns `Error` from
  `src-tauri/src/error.rs` with `?`, never `unwrap` or `expect` outside tests and one-time setup
  (the app builder, the scan pool); a scan or delete failure on one entry is counted and reported,
  never swallowed and never fatal to the rest.
- Every promise in `src/` is awaited, returned, or ends in `.catch` that shows the error; ESLint's
  `no-floating-promises` and `no-misused-promises` enforce it.

Concurrency and resources:

- A sync `#[tauri::command]` runs on the main thread and freezes the window until it returns, so
  only calls that touch neither the disk nor another process stay sync. The rest go through
  `off_main` in `src-tauri/src/commands.rs` (volumes, the Full Disk Access check, `open`, delete); a
  scan runs on its own thread and rayon pool. Results from an old scan are dropped by comparing
  generations (`AppState.generation`), not by timing.
- Locks are held for the shortest scope and never across file system calls.

Config and secrets:

- The app's only network calls are the update check and download from GitHub releases, made in
  Rust after the install guards pass (decision 010). The update signing key is never in the
  repository or in a log; it lives in the `release` environment's secrets (decision 011).
- New capabilities in `src-tauri/capabilities/default.json` are the minimum the feature needs; the
  update needs none, since the window reaches it through commands.

Tests:

- Rust tests are named `given_x_when_y_then_z` and build their fixtures in a `tempfile` dir.
- No test reads, trashes or deletes a path outside its own temp dir, and nothing touches the Trash
  in `cargo test`.

## Code comments

Default to none. Write one only if a reader would otherwise make a worse decision.

Never restate the code, narrate steps, describe the change (that is the commit message), or leave
banners, commented-out code, or TODOs without a link.

Do explain why, especially why the simpler approach fails; state invariants the types cannot; cite
sources for magic values and workarounds; doc-comment exported API only. Prefer a better name or a
named constant over a comment.

## Documentation

- `docs/decisions/` records durable decisions. Start from `docs/decisions/TEMPLATE.md` when a
  meaningful alternative exists or a future reader would otherwise reopen the choice, claim the next
  number when you start, and add the row to `docs/decisions/README.md`. Records are append-only: a
  changed ruling is a new record whose status reverses the old one.
- `docs/plans/` holds implementation plans. Start from `docs/plans/TEMPLATE.md`. A plan is done when
  its phases are green and its Live test section is filled in with evidence in `docs/evidence/NNN/`.
  Plans and evidence stay out of git; never commit them (decision 001).
- `docs/design-system.md` and `design/` belong to the design work: tokens, themes and mockups. Code
  follows them; changes to them go through the designer.
- `.agents/skills/local-testing/` is how to run and check the app locally; update it when a command,
  a build output or a check changes.
