# 012: Releases are ad-hoc signed, without an Apple Developer ID

Status: Accepted. Amended by 013

## Decision

Releases are signed ad hoc, as `tauri build` does without an identity, and are not notarized. The
update path does not depend on Apple signing: the plugin verifies its own minisign signature
(decision 010) and the swap writes no quarantine attribute.

The release notes (`.github/release-notes-macos.md`) and the README give the one Terminal line a
first install from a browser download needs:
`xattr -dr com.apple.quarantine /Applications/leandisk.app`. The restart-to-update dialog warns
that macOS may ask for Full Disk Access again.

## Rationale

A Developer ID costs US$99 a year, an Apple account, and a certificate plus a notary API key as
release secrets. It buys a normal first install and a Full Disk Access grant that survives
updates. The owner chose ad hoc for now (2026-12-17), while leandisk has few users; this record is
what to reverse when that changes.

## Consequences

- **First install.** A quarantined ad-hoc app is reported as damaged on Apple silicon; the
  `xattr` line is needed once per download from a browser. A copy opened straight from
  `~/Downloads` runs translocated and cannot update itself; the app says to move it to
  Applications.
- **Every update may cost Full Disk Access.** TCC ties the grant to the app's designated
  requirement, which for ad-hoc code is the build's code hash. After an update System Settings
  still shows leandisk switched on, but scans read fewer folders and `full_disk_access()`
  (decision 007) answers `denied` until the user switches leandisk off and on again.
- Reversing this needs a new record, the `APPLE_*` secrets in the `release` environment and
  `bundle.macOS.signingIdentity`; the update path stays as it is.
