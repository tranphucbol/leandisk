# 007: Full Disk Access is detected by opening a file only it unlocks

Status: Accepted

## Decision

`full_disk_access` in `src-tauri/src/access.rs` opens `/Library/Application Support/com.apple.TCC/TCC.db`
for reading, then `~/Library/Safari` and `~/Library/Mail` if the first is missing. A probe that opens
means `granted`; one refused with `EPERM` means `denied`; a missing file or any other error (such as
`EACCES` from plain Unix permissions) moves on to the next probe, and when none answers the result
is `unknown`. The check runs each time the window calls it; nothing is cached.

## Rationale

The window shows a Full Disk Access notice and re-checks after the user comes back from System
Settings (design/DESIGN.md, "Needs from the backend"). macOS has no public API that says whether an
app holds Full Disk Access. The live alternatives were:

- Reading the TCC database for this app's row. The database itself is behind Full Disk Access, so
  the answer is only readable when it is already yes, and its schema changes between releases.
- Inferring it from the last scan's `EPERM` errors. That needs a scan first, and a folder scan
  outside the protected places says nothing.
- Opening a protected file, as above. It asks the kernel the same question the scanner will meet,
  costs a few system calls, and reflects a changed switch at once.

The system `TCC.db` is mode 644 and present on every macOS, so only privacy protection can refuse
it, and it refuses with `EPERM` where Unix permissions use `EACCES`. The home folder probes cover a
system where it is missing.

## Consequences

- It is a heuristic that relies on Apple keeping `TCC.db` world-readable on disk and protected by
  privacy rules; if that changes the result becomes `unknown`, never a wrong `granted`, unless the
  file becomes readable without Full Disk Access.
- macOS judges the responsible process. Under `bun run tauri dev` that is the terminal or editor
  that started the app, so the answer there is the terminal's; the bundled `.app` gets its own.
- The window must treat `unknown` as "do not nag": show the notice only on `denied`, or when a scan
  reports `Operation not permitted` paths.
- Reading the probe never shows a permission prompt; Full Disk Access has none.
