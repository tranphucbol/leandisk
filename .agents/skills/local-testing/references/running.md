# Running leandisk

## Install

```sh
export PATH="$HOME/.cargo/bin:$PATH"
bun install
```

bun's version is pinned in `.bun-version`; Rust needs 1.85 or later (`rust-version` in
`src-tauri/Cargo.toml`).

## Build

| Command                                                           | Output                                                                                       |
| ----------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `bun run build`                                                   | Type-checks and bundles the window into `dist/`                                              |
| `bun run tauri dev`                                               | Vite on port 1420 plus a debug app that reloads on change                                    |
| `bun run tauri build --debug --no-bundle`                         | `src-tauri/target/debug/leandisk`, the debug binary with the window built in                 |
| `bun run tauri build`                                             | `src-tauri/target/release/bundle/macos/leandisk.app` and a `.dmg` beside it in `bundle/dmg/` |
| `cargo run --release --example scan -- <folder>` (in `src-tauri`) | Scan totals on stdout, no window                                                             |

## Launch the desktop app

- Development: `bun run tauri dev`. Rust changes rebuild and restart the app; window changes hot
  reload. Rust panics and `println!` output appear in that terminal.
- Debug binary: `bun run tauri build --debug --no-bundle`, then `src-tauri/target/debug/leandisk`.
  Use it to check a config or capability change without Vite in the loop.
- The web inspector is enabled in debug builds: right-click in the window and choose Inspect
  Element. Console errors from `src/api.ts` calls show there.

## Window and menu bar item

The window opens at 720x480 and shrinks to 520x380; below 600px wide the crumbs collapse to the
last folder and the path column of Largest files and search hides. Check a window change at both
sizes. Closing the window does not quit: the app stays in the menu bar and the Dock, and clicking
the Dock icon or Open leandisk in the menu brings the window back. Quit with ⌘Q or Quit leandisk.

The menu bar item shows the startup volume's free space (`78G`, `1.2T`) beside a ring glyph; below
10% free (or 5 GB) the ring closes and gains a dot, and it opens again only above 12%. It refreshes
every 60 seconds and after a scan or delete, so a delete on a throwaway folder in the window should
move the figure at once once enough space is freed to change the rounded text. Show in Menu Bar
switches between Free Space, Icon Only and Hidden; the choice is kept in `menubar.json` in the app
config directory (`~/Library/Application Support/<identifier>/`).

## Full Disk Access

macOS gates `~/Library/Mail`, `~/Library/Safari`, other apps' containers and Time Machine data
behind Full Disk Access. In development the grant belongs to the app that launched leandisk (the
terminal or the editor), not to leandisk itself; grant it there in System Settings, Privacy &
Security, Full Disk Access, then restart the terminal. Without it a scan reports those folders in
its error count and samples.

## Screenshots

Save them under `$TMPDIR`, never in the repository:

```sh
screencapture -x "$TMPDIR/leandisk.png"
```

That captures the whole screen without a sound; add `-R x,y,w,h` to crop to the window. It needs
Screen Recording permission for the terminal. A video of a flow for review is in
[ui-evidence.md](ui-evidence.md).
