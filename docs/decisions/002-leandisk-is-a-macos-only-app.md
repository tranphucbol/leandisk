# 002: leandisk is a macOS-only app

Status: Accepted

## Decision

leandisk targets macOS 11 and later and nothing else. Code may call macOS facilities directly:
`open` and `open -R` for opening and revealing, the `x-apple.systempreferences:` URL for Full Disk
Access, `NSFileManager` for the Trash (006), the Data volume and firmlink layout of `/` (005), and
`st_blocks` from `std::os::unix::fs::MetadataExt`. The bundle targets are `app` and `dmg`
(`src-tauri/tauri.conf.json`).

## Rationale

The app exists to answer "what fills this Mac's disk" the way DaisyDisk does. The parts that make
that answer right are platform specific: how APFS splits `/` into a sealed system volume and a Data
volume joined by firmlinks, which mounts are system plumbing (`/System/Volumes/*`, `/private/var/vm`),
what the Trash is, and the privacy prompt that gates `~/Library`. A cross-platform layer would
either hide those behind lowest-common-denominator calls or grow a branch per OS that nobody runs.
Tauri and Rust would carry the rest to Linux and Windows, so the restriction is a choice, not a
limit of the stack.

## Consequences

- Platform code needs no `cfg` branches or fallbacks; `cargo test` runs on macOS only.
- Anyone who wants Linux or Windows pays for it later: a volume filter, a Trash method, a root
  special case and an "open in file manager" per OS, plus a CI runner for each.
- `minimumSystemVersion` is 11.0 because older releases lack the volume layout 005 relies on.
