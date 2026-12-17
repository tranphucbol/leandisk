# 011: A v-tag on main is the release and its version; the update key never enters the repository

Status: Accepted

## Decision

- **The tag is the version.** Pushing `v<semver>` on a commit reachable from `main` runs
  `.github/workflows/release.yml`, which injects the version into the build with
  `--config '{"version": …}'`. `tauri.conf.json` and `Cargo.toml` stay at `0.1.0` and are never
  bumped by hand. A tag with a hyphen (`v0.2.0-rc.1`) publishes a GitHub prerelease without
  `latest.json`, so no installed copy is offered it.
- **What a release holds.** One universal build (`--target universal-apple-darwin`): the DMG, the
  update payload `leandisk.app.tar.gz` with its `.sig`, and for a full release `latest.json`
  (written by `scripts/latest-json.sh`, both `darwin-aarch64` and `darwin-x86_64` pointing at the
  one payload).
- **Gates before publishing.** The workflow refuses an empty `plugins.updater.pubkey`, runs
  `bun run check`, and runs `examples/verify_update.rs`, which verifies the payload's signature
  against the key in `tauri.conf.json` and the signed version against the tag.
- **The key.** The owner generates the minisign key pair with `tauri signer generate`. The private
  key and its password live in the owner's password manager and as the secrets
  `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` of the GitHub environment
  `release`, which only `v*` tags may use. The public key is committed in `tauri.conf.json`.
  `.gitignore` refuses `*.key` and `.tauri/`. `bundle.createUpdaterArtifacts` stays `false` in the
  file, so a local `bun run tauri build` needs no key.

## Rationale

A version kept in two files and a tag drifts; the tag is the one thing a release cannot lack, so it
is the only source (preman's decision 081, same ruling). The signed version check in the app
(decision 010) then ties each payload to the tag that built it.

The update key is a distribution root: whoever holds it can ship code to every install, and while
releases are ad-hoc signed (decision 012) nothing else stands behind it. Keeping it out of the
repository and behind an environment limited to release tags is the whole defence.

## Consequences

- Releasing is `git tag v0.2.0 && git push origin v0.2.0`; nothing else is edited.
- A local build reports version 0.1.0, so a copy built from a checkout always sees a release as
  newer. Live tests use a build with `--config '{"version": …}'`.
- Losing the private key or its password strands every install once: each must download the next
  DMG by hand. Rotating the key without stranding needs one release signed with the old key that
  already carries the new public key.
- Each release builds both architectures, about twice the payload of a single-architecture build.
