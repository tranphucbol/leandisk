# Decisions

Architecture decision records. One file per decision, numbered, never renumbered. A decision that is
later reversed keeps its file and gains a status pointing at the record that reversed it.

A record is written when a meaningful alternative existed, or when a future reader would otherwise
reopen the choice. A ruling with no live alternative belongs in the diff, not here.

Status is one of `Proposed`, `Accepted`, `Rejected`, `Reversed by NNN`, `Superseded by NNN`; an
accepted record a later one narrows reads `Accepted. Amended by NNN`. Claim the next number when a
record is started, not when it is merged. Name the file `NNN-the-claim-in-kebab-case.md`.

Code, plans and other docs cite a record as `(decision NNN)` next to the rule it explains.

| #   | Decision                                                                                                                                              |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| 001 | [Decisions and plans live in docs](001-decisions-and-plans-live-in-docs.md)                                                                           |
| 002 | [leandisk is a macOS-only app](002-leandisk-is-a-macos-only-app.md)                                                                                   |
| 003 | [Tauri 2 with a React, TypeScript and Vite window](003-tauri-2-with-a-react-window.md)                                                                |
| 004 | [The scan result is an arena tree with u32 ids](004-the-scan-result-is-an-arena-tree.md)                                                              |
| 005 | [A scan counts allocated blocks on one device, hardlinks once](005-a-scan-counts-allocated-blocks-on-one-device.md)                                   |
| 006 | [Deletion goes through a basket to the Trash](006-deletion-goes-through-a-basket-to-the-trash.md)                                                     |
| 007 | [Full Disk Access is detected by opening a file only it unlocks](007-full-disk-access-is-detected-by-opening-a-protected-file.md)                     |
| 008 | [One module may be unsafe: the APFS attributes](008-one-module-may-be-unsafe-apfs-attributes.md)                                                      |
| 009 | [A file counts only the blocks it holds alone; clone blocks count once where the clones meet](009-a-file-counts-only-the-blocks-it-holds-alone.md)    |
| 010 | [leandisk updates itself through tauri-plugin-updater from GitHub releases](010-leandisk-updates-itself-through-tauri-plugin-updater.md)              |
| 011 | [A v-tag on main is the release and its version; the update key never enters the repository](011-a-v-tag-on-main-is-the-release-and-the-version.md)   |
| 012 | [Releases are ad-hoc signed, without an Apple Developer ID](012-releases-are-ad-hoc-signed.md)                                                        |
| 013 | [The release bundle is sealed with an ad-hoc signature](013-the-release-bundle-is-sealed-with-an-ad-hoc-signature.md)                                 |
| 014 | [The window is one small column, and leandisk lives in the menu bar](014-one-small-column-and-a-menu-bar-item.md)                                     |
| 015 | [OrbStack's Docker volumes are listed to browse, never to delete](015-docker-volumes-are-listed-to-browse-only.md)                                    |
| 016 | [A permanent delete walks the folder itself, to count files as they go](016-a-permanent-delete-walks-the-folder-itself-to-count-files.md)             |
| 017 | [A scan opens on the Sunburst](017-a-scan-opens-on-the-sunburst.md)                                                                                   |
| 018 | [A build folder is suggested only when git and its project prove a tool can make it again](018-a-build-folder-is-suggested-only-when-it-is-proven.md) |
| 019 | [Docker data is removed only through Docker, one named item at a time](019-docker-data-is-removed-only-through-docker.md)                             |
| 020 | [Picking a disk asks before it scans](020-picking-a-disk-asks-before-it-scans.md)                                                                     |
| 021 | [A scan reads a whole folder in one call](021-a-scan-reads-a-whole-folder-in-one-call.md)                                                             |
| 022 | [A large scan is kept in a mapped temporary file](022-a-large-scan-is-kept-in-a-mapped-temporary-file.md)                                             |
| 023 | [A scan writes its result while it walks](023-a-scan-writes-its-result-while-it-walks.md)                                                             |
| 024 | [Earlier scans stay at hand until the app quits](024-earlier-scans-stay-at-hand-until-quit.md)                                                        |
| 025 | [A scan without Full Disk Access warns first](025-a-scan-without-full-disk-access-warns-first.md)                                                     |
| 026 | [An unused worktree is listed with what git does not have](026-an-unused-worktree-is-listed-with-what-git-does-not-have.md)                           |
