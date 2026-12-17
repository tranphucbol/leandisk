# 010: leandisk updates itself through tauri-plugin-updater from GitHub releases

Status: Accepted

## Decision

leandisk updates in place with `tauri-plugin-updater`, driven from Rust in
`src-tauri/src/update.rs`. The window reaches it only through the commands and events in
`src/api.ts` (decision 003); no `updater:*` or `process:*` capability is granted.

- **Where.** The manifest is `latest.json` on the newest full GitHub release of
  `tranphucbol/leandisk` (`releases/latest/download/latest.json`). GitHub never resolves `latest`
  to a prerelease, so the app has one channel: stable. `LEANDISK_UPDATE_ENDPOINT` replaces the URL
  for a live test; the public key cannot be replaced.
- **Trust.** The payload is verified against the minisign public key in `tauri.conf.json`
  (`plugins.updater.pubkey`) and must carry the announced version in its signed comment
  (`requireSignedVersion`). Downgrades are refused.
- **Who may update.** Before any request, `eligibility()` refuses a copy that is not inside a
  `.app` bundle, runs translocated, runs from a disk image, or sits in a folder it cannot write.
  The last guard keeps the plugin's administrator-password fallback unreachable: an ad-hoc-signed
  app asking for an admin password is a worse bargain than installing the next DMG by hand.
- **When.** A first check 10 seconds after launch, then every 2 hours while the app runs, and
  whenever the user picks **Check for Updates…** in the app menu. **Check for Updates
  Automatically** in the same menu turns off the launch and the two-hourly checks; the choice is
  saved in `updates.json` in the app's config folder.
- **Ask first.** A check only offers the update; the download starts when the user presses
  **Update X.Y.Z** in the title bar, and nothing installs until they confirm **Restart to update**.
- **What the window hears.** `update-state` carries every status change and drives the title-bar
  chip; `update-answer` carries what the user is owed a dialog for: the result of a check they
  asked for, or a download or install that failed.

## Rationale

The owner wants releases to reach the installed copy without a trip to GitHub. preman, the sibling
app, ships a custom updater (its decision 075) because it updates several platforms, a CLI and a
web build from one signed manifest per target. leandisk is one macOS app (decision 002), so the
plugin does everything preman's code does for it: fetch the manifest, verify a minisign signature
and the signed version, unpack beside the bundle and swap it atomically, restoring the old bundle
when the swap fails. What the plugin lacks, the install guards and the schedule, is small and
lives in `update.rs` where it is unit-tested with a fake source.

The checks were the owner's choice (2026-12-17): on launch, from the menu and every two hours,
with one switch for the automatic ones; ask before downloading, as preman does; stable only.

## Consequences

- leandisk makes its first network calls: one small JSON file from github.com per check, and the
  payload (about 6 MB) when the user presses Update. No identifier or telemetry is sent.
- A restart into the update drops the current scan and basket; the confirm dialog says so.
- The plugin's single `pubkey` means one key. Rotating it needs a release signed with the old key
  that carries the new one; losing it strands every install until the user downloads a DMG
  (decision 011).
- `Update::install` writes a temporary copy beside the bundle; an app on a volume where that fails
  reports the error and stays as it was.
- Follow-up: the window's chip, dialogs and the restart confirmation (plan 001, phase 2).
