# leandisk

A macOS app that shows what fills a disk and lets you clean it up: pick a volume or folder, scan
it, collect files and folders in a basket, review them, and move them all to the Trash at once.

Rust + Tauri 2 back end (`src-tauri/`), React + TypeScript + Vite front end (`src/`), bun.

## Develop

```sh
export PATH=$HOME/.cargo/bin:$PATH
bun install
bun run tauri dev
```

## Check

```sh
bun run check
```

It runs Prettier, ESLint, `tsc` and Vite, then `cargo fmt --check`, clippy and `cargo test`
(`scripts/check.sh`). Contributor and agent rules are in `AGENTS.md`; design decisions in
`docs/decisions/`.

Compare the scanner with `du` on a real folder (equal unless the folder holds APFS clones, whose
shared blocks the scan counts once; see `docs/decisions/009-a-file-counts-only-the-blocks-it-holds-alone.md`):

```sh
(cd src-tauri && cargo run --release --example scan -- ~/Documents --children)
du -skx ~/Documents
```

Scanning `/` or another user's folders needs Full Disk Access for the app (System Settings >
Privacy & Security > Full Disk Access); without it those folders count as read errors and are
skipped.
