---
name: local-testing
description: Run and verify leandisk locally - the check gate (cargo fmt, clippy, test, eslint, prettier, tsc, vite), the dev and debug builds, the scan-vs-du comparison, a safe delete check on a throwaway folder, and the in-app update against a local manifest, and a subtitled evidence video (MP4 and GIF) of a UI change recorded from the running app. Use when the user says "local testing", asks how to run or debug this app, asks to verify a change before committing, asks whether scan totals are right, asks for a screenshot of the running app, or asks for a video, GIF or evidence of a change for review.
---

# leandisk local testing

leandisk reads a whole disk and deletes what the user picks, so local testing has two jobs: prove
the code still builds and passes, and prove that sizes are right and deletes only touch what they
should. The second job never uses the user's real files as test data.

## The gate

Every change ends with this, clean. This is not advice, it is `AGENTS.md`:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
bun run check
```

`scripts/check.sh` runs, in order and stopping at the first failure: `bun run format:check`,
`bun run lint`, `bun run build` (tsc and vite), then in `src-tauri`: `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`. Run a single step on its own while
iterating; run the whole script before calling the work done. CI (`.github/workflows/ci.yml`) runs
the same script on every push to `main` and every pull request.

## Pick the path by what changed

| Changed                                                                                  | Do this                                                                                                                                                           |
| ---------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src-tauri/src/scan.rs` or how a size is counted                                         | Gate, then the scan comparison in [references/scan-check.md](references/scan-check.md) on `~/Documents` and `/Applications`                                       |
| `src-tauri/src/tree.rs`                                                                  | Gate; its unit tests cover views, search, removal and `top_level`. Add a `given_x_when_y_then_z` case for the new behaviour                                       |
| `delete_items`, `delete_from` or `Tree::top_level`                                       | Gate, then [references/delete-check.md](references/delete-check.md) on a throwaway folder                                                                         |
| `src-tauri/src/builds.rs`, `src-tauri/src/builds/` or `src-tauri/src/docker.rs`          | Gate (`cargo test builds::`, `cargo test docker::`), then [references/build-files-check.md](references/build-files-check.md)                                      |
| A command or event shape in `src-tauri/src/commands.rs`                                  | Change `src/api.ts` in the same edit, gate, then run the app and exercise the command ([references/running.md](references/running.md))                            |
| `src-tauri/src/volumes.rs`                                                               | Gate, then run the app and compare the volume list with `df -h` (system plumbing such as `/System/Volumes/*` must not appear)                                     |
| `src/` only                                                                              | Gate, then `bun run tauri dev` and look at the screen you changed at 720x480 and at the 520x380 minimum                                                           |
| A UI change a reviewer must see                                                          | Look first, then build the subtitled evidence video in [references/ui-evidence.md](references/ui-evidence.md), before and after when it fixes a flow              |
| `src-tauri/src/menubar.rs` or `src-tauri/icons/menubar*.png`                             | Gate (`cargo test menubar::`), then run the app and check the menu bar item ([references/running.md](references/running.md#window-and-menu-bar-item))             |
| `src-tauri/src/update.rs`, the updater config, `release.yml` or `scripts/latest-json.sh` | Gate (`cargo test update::`), then the local check in [references/update-check.md](references/update-check.md) with a throwaway key; `actionlint` on the workflow |
| `.github/workflows/ci.yml` or `scripts/check.sh`                                         | `actionlint`, gate, then push and watch the run (`gh run watch`); CI runs the same `bun run check`                                                                |
| `tauri.conf.json`, capabilities, `Cargo.toml`                                            | Gate, then `bun run tauri build --debug --no-bundle` and launch the binary                                                                                        |

## What the suites cannot tell you

- Whether totals are right on a real disk. Unit tests use tiny temp trees; only the comparison with
  `du -skx` on a large real folder catches a double count or a missed device (decision 005), and
  only a scan of `/` against the volume's used space, or `cargo run --release --example
clone_check`, shows clones counted once (decision 009).
- Whether the Trash path works. `cargo test` deletes permanently on temp dirs only; moving to the
  Trash goes through `NSFileManager` and is checked with `cargo run --example trash_check` or by
  hand (delete-check).
- Whether Full Disk Access changes the result. Without it, folders under `~/Library` are errors;
  the scan must report them and carry on. `full_disk_access` answers for the process that runs it:
  under `tauri dev` that is the terminal (decision 007).
- Whether the window keeps up. A scan of `/` produces millions of nodes; check that progress events
  keep arriving and the first view renders without a stall.

## Rules

- Never delete, trash or move anything outside a folder you created for the test. Scanning real
  folders is fine; deleting from them is not.
- Throwaway folders, screenshots, logs and scratch output go under `$TMPDIR`, never in the
  repository. Evidence a plan asks for goes to `docs/evidence/NNN/`, which git ignores.
- Read-only checks (`du`, the `scan` example, the app's scan) may run on real folders.
- A scan of `/` takes minutes and loads the disk; run it only when the change is about `/`.
- Evidence shows only what the app produced: never draw a screen you did not capture, and never
  show a chain of actions as a row of screenshots when a clip can show it.

## References

- [references/running.md](references/running.md) - install, build outputs, launching the dev and
  debug app, logs, the web inspector, screenshots, Full Disk Access.
- [references/scan-check.md](references/scan-check.md) - compare scan totals with `du -skx` and
  the volume's used space, check clones, and how to read a difference.
- [references/delete-check.md](references/delete-check.md) - verify Trash and permanent delete on a
  throwaway folder.
- [references/build-files-check.md](references/build-files-check.md) - what Build files suggests, on
  real folders read-only and with throwaway projects and Docker items for the deletes.
- [references/update-check.md](references/update-check.md) - the in-app update against a local
  `latest.json` and a throwaway key: found, no update, guards, offline.
- [references/ui-evidence.md](references/ui-evidence.md) - record the app with
  `scripts/record_window.mjs` and render a subtitled MP4 and GIF with `scripts/evidence_video.mjs`.
