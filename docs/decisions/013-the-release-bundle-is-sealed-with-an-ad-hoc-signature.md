# 013: The release bundle is sealed with an ad-hoc signature

Status: Accepted

## Decision

`bundle.macOS.signingIdentity` in `src-tauri/tauri.conf.json` is `"-"`, so `tauri build` signs the
whole `.app` ad hoc: both slices of the universal binary, `Info.plist` and the resources, under the
identifier `com.leandisk.app`. `release.yml` runs `codesign --verify --deep --strict` on the built
app and fails the release when the bundle is not sealed.

After an update the user restores Full Disk Access by removing leandisk from the list with − and
adding it again with +. The window, the restart dialog and the release notes say so.

## Rationale

Decision 012 meant releases to be ad-hoc signed, but with no signing identity Tauri does not sign at
all. Releases up to 0.1.4 carried only the linker's signature on the arm64 slice: no
`_CodeSignature`, an unsigned x86_64 slice, and `codesign -d -r-` on the app answered "code object is
not signed at all".

Full Disk Access then never took. On 2026-12-18 the system `TCC.db` held leandisk's row as allowed
with the requirement `cdhash H"df561317…" or cdhash H"d7fb0a7d…"`, while the running binary's cdhash
was `172ee08a…`. The kernel matches the running code against that requirement, so every probe in
decision 007 met `EPERM` and the window kept asking for access the switch showed as given. Switching
leandisk off and on changes only the row's allowed flag and keeps the stale requirement; removing and
re-adding the app writes a new one.

The alternatives were a Developer ID, which decision 012 declined for now, and signing in a separate
`codesign` step in `release.yml`, which a local `tauri build` would skip. The config key signs every
build the same way.

## Consequences

- A grant made for a release matches that release, as long as it stays installed.
- Ad-hoc code is still identified by its cdhash, so each update still costs the grant once (decision
  012); the user re-adds leandisk after it.
- Users updating from 0.1.4 or earlier must remove and re-add leandisk once.
- Every build, `tauri dev` excepted, now runs `codesign`, adding a few seconds.
