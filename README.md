# leandisk

A macOS app that shows what fills a disk and lets you clean it up: pick a volume or folder, scan
it, collect files and folders in a basket, review them, and move them all to the Trash at once.

Rust + Tauri 2 back end (`src-tauri/`), React + TypeScript + Vite front end (`src/`), bun.

## Install

Download the `.dmg` from [Releases](https://github.com/tranphucbol/leandisk/releases), open it and
drag leandisk to Applications. Releases are signed ad hoc, not with an Apple Developer ID, so the
first time macOS refuses to open it ("Apple could not verify leandisk is free of malware", or
"damaged" on older versions). Press Done, run this once, then open it again:

```sh
xattr -dr com.apple.quarantine /Applications/leandisk.app
```

Later versions arrive inside the app (on launch, every two hours, or **Check for Updates…** in the
app menu).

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

## CI

`.github/workflows/ci.yml` runs `bun run check` on every push to `main` and every pull request, on
a macOS runner. A newer push cancels the older run.

## Release

Push a `v<semver>` tag on `main`:

```sh
git tag v0.2.0
git push origin v0.2.0
```

`.github/workflows/release.yml` runs the checks itself (it does not wait for CI), builds one universal app, signs its update payload
with the key in the `release` environment's secrets, and publishes the DMG, the payload and
`latest.json` as a GitHub release. A tag with a hyphen (`v0.2.0-rc.1`) publishes a prerelease that
no installed copy is offered. See `docs/decisions/010-leandisk-updates-itself-through-tauri-plugin-updater.md`
to `012-releases-are-ad-hoc-signed.md`.
