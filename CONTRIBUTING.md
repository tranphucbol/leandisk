# Contributing

Bug reports and pull requests are welcome. [AGENTS.md](AGENTS.md) is the full reference for the
layout, commands and conventions; this file is the short version.

## Setting up

leandisk builds on macOS only. It needs:

- Rust 1.85 or later, with `~/.cargo/bin` on `PATH`
- Bun, at the version in `.bun-version`

```sh
export PATH="$HOME/.cargo/bin:$PATH"
bun install
bun run tauri dev
```

The scanner and everything that deletes are Rust, in `src-tauri/`. The window is React and
TypeScript, in `src/`.

While you develop, Full Disk Access belongs to the terminal or editor that started the app, not to
leandisk. Turn it on there, or the folders macOS protects count as read errors.

## Before you open a pull request

```sh
bun run check
```

It runs Prettier, ESLint, `tsc` and Vite, then `cargo fmt --check`, clippy and `cargo test`, and
stops at the first failure. CI runs the same script on every pull request.

Tests cannot tell whether totals are right on a real disk. After a change to the scanner, compare it
with `du`:

```sh
(cd src-tauri && cargo run --release --example scan -- ~/Documents --children)
du -skx ~/Documents
```

The two agree unless the folder holds APFS clones, whose shared blocks leandisk counts once.
[The scan check](.agents/skills/local-testing/references/scan-check.md) explains how to read a
difference. After a change to deleting, follow
[the delete check](.agents/skills/local-testing/references/delete-check.md), and delete only from a
folder you made for the test.

## Decisions

[`docs/decisions/`](docs/decisions/README.md) says why leandisk works the way it does. Read the
record that covers what you are changing. A new durable choice gets the next number, from
[the template](docs/decisions/TEMPLATE.md).

## Releasing

Push a `v<semver>` tag on `main`:

```sh
git tag v0.5.0
git push origin v0.5.0
```

[`release.yml`](.github/workflows/release.yml) runs the checks, builds one app for Apple silicon and
Intel, signs its update, and publishes the GitHub release that installed copies update from. A tag
with a hyphen (`v0.5.0-rc.1`) publishes a prerelease that no installed copy is offered. The version
lives in the tag only; never edit it in `tauri.conf.json` or `Cargo.toml`. Records
[010](docs/decisions/010-leandisk-updates-itself-through-tauri-plugin-updater.md),
[011](docs/decisions/011-a-v-tag-on-main-is-the-release-and-the-version.md) and
[012](docs/decisions/012-releases-are-ad-hoc-signed.md) have the details.

## License

leandisk is under the [GNU General Public License v3.0 or later](LICENSE), and so is what you
contribute to it.
