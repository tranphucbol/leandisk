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
Screen Recording permission for the terminal.
