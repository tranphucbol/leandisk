<div align="center">

<img src="design/icon/leandisk.png" alt="leandisk logo" width="128">

# leandisk

**See what fills your Mac's disk, and clear it**

Scan a disk or a folder, look through it by size, and collect what you don't need in a basket.
Nothing is deleted until you review the basket, and files go to the Trash unless you choose
otherwise.

[![Release](https://img.shields.io/github/v/release/tranphucbol/leandisk?color=orange)](https://github.com/tranphucbol/leandisk/releases/latest)
[![License](https://img.shields.io/github/license/tranphucbol/leandisk?color=blue)](LICENSE)
[![macOS 11+](https://img.shields.io/badge/macOS-11%2B-black?logo=apple&logoColor=white)](#install)
[![Built with Rust](https://img.shields.io/badge/Built_with-Rust-B7410E?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Built with Tauri](https://img.shields.io/badge/Built_with-Tauri-24C8D8?logo=tauri&logoColor=white)](https://tauri.app)
[![CI](https://github.com/tranphucbol/leandisk/actions/workflows/ci.yml/badge.svg)](https://github.com/tranphucbol/leandisk/actions/workflows/ci.yml)

[Why](#why) · [Features](#features) · [Install](#install) · [Quick start](#quick-start) ·
[Speed](#speed-and-memory) · [Compared](#compared-with-other-apps) · [Documentation](#documentation) · [Contributing](CONTRIBUTING.md) ·
[License](#license)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/sunburst-dark.png">
  <img src="docs/media/sunburst-light.png" alt="leandisk showing a home folder as rings, one colour for each large folder, beside a list of the same folders by size" width="720">
</picture>

<sub>The folders in these pictures are made up.</sub>

</div>

## Why

A full disk is rarely one big file. It is build folders from projects you left months ago, caches,
old downloads and Docker volumes, spread over places Finder doesn't add up.

leandisk reads all of it and shows where the space went. The size next to an item is what deleting
it gives back: hard links count once, and so do the blocks that copies share on APFS.

## Features

- Rings, a treemap or a list of any disk or folder, with the same colour for a folder in each
- The largest files anywhere in the scan, and search by name or by type, such as `.mp4`
- [Build files](#build-files): `node_modules`, `target`, unused Git worktrees, caches and Docker leftovers
- A basket to collect in and review, then one delete for everything in it
- Earlier scans kept until you quit, so going back to one needs no new scan
- Free space in the menu bar, with a warning when the disk runs low
- A command palette on ⌘K, so the whole app works from the keyboard
- Five themes, light and dark

## Build files

Press ⌘5 after a scan to see what your tools made and can make again.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/builds-dark.png">
  <img src="docs/media/builds-light.png" alt="The Build files list: idle build folders with their project, age and size, then recent folders, caches and Docker" width="720">
</picture>

A project's folder is listed only when Git ignores it, tracks nothing in it, and the project still
has what it takes to rebuild it, such as a lockfile. Projects you used in the last 30 days are kept
apart, and a folder a running program uses can't be deleted. Nothing is selected for you.

Git worktrees you haven't used for a week are listed too, when everything in them is committed. Their
branches and commits stay in the repository. A worktree that holds files Git doesn't have, such as
`.env`, names them and is added one at a time.

Docker's unused images, containers, volumes and build cache are removed through Docker itself. That
is permanent, because Docker has no Trash.

## Install

Download the `.dmg` from the [latest release](https://github.com/tranphucbol/leandisk/releases/latest),
open it and drag leandisk to Applications. It runs on macOS 11 or later, on Apple silicon and Intel.

The app is not notarized, so macOS refuses to open it the first time. Press Done, clear the
quarantine flag once, then open it again:

```sh
xattr -dr com.apple.quarantine /Applications/leandisk.app
```

After that it updates itself.

## Quick start

1. Pick your disk or a folder, then press **Scan**. You can also drop a folder on the window.
2. Click part of a ring, or a folder in the list beside it, to go into it.
3. Press **+** on what you don't need. It goes to the basket, and nothing is deleted yet.
4. Press **Review**, check the list, and move it to the Trash.

To read everything, leandisk needs Full Disk Access (System Settings → Privacy & Security → Full
Disk Access). Without it, macOS asks about some folders during the scan and refuses others, and
leandisk tells you which before it starts.

## Speed and memory

leandisk reads a home folder of 7.2 million files in about 31 seconds, with a memory peak of 64 MB.

| Scanner                      | Home       | `~/Documents` | Memory on Home | Size it gives for Home |
| ---------------------------- | ---------- | ------------- | -------------- | ---------------------- |
| **leandisk**                 | **30.6 s** | **13.0 s**    | **64 MB**      | **322 GB**             |
| MangoDisk 3.0.3              | 33.8 s     | 11.8 s        | 1287 MB        | 374 GB                 |
| Neodisk 2.91.0               | 55.4 s     | 19.2 s        | 6098 MB        | 322 GB                 |
| SquirrelDisk 2.7.0           | 58.5 s     | 18.3 s        | 220 MB         | 323 GB                 |
| gdu 6.0.0, command line      | 31.6 s     | 11.3 s        | 83 MB          | 374 GB                 |
| dua 3.2.0, command line      | 33.5 s     | 14.1 s        | 76 MB          | 374 GB                 |
| `du`, which comes with macOS | 209.6 s    | 75.6 s        | 34 MB          | 374 GB                 |

leandisk, MangoDisk, gdu and dua are too close to call: their times overlap from run to run. The
374 GB counts every copy of a file in full. The 322 GB counts what copies share on APFS once.

These are middle times of three runs on Home and five on `~/Documents`, without a window, on an M4
MacBook Pro in use at the time. Memory leaves out leandisk's temporary files, about 400 MB on disk
for this folder. [Performance](docs/performance.md) has all twelve tools, the conditions and how
to repeat it.

## Compared with other apps

|                           | leandisk                     | [MangoDisk](https://github.com/harry0703/MangoDisk) | [SquirrelDisk](https://github.com/adileo/squirreldisk) | [Neodisk](https://github.com/tkslucas/Neodisk) | [DaisyDisk](https://daisydiskapp.com/) |
| ------------------------- | ---------------------------- | --------------------------------------------------- | ------------------------------------------------------ | ---------------------------------------------- | -------------------------------------- |
| Price                     | free, GPL-3.0                | free, GPL-3.0                                       | free, AGPL-3.0                                         | free, GPL-3.0                                  | $9.99, closed                          |
| Copies on APFS count once | yes, partly shared ones too  | no                                                  | full copies                                            | yes                                            | full copies, macOS 14+                 |
| Deletes from the map      | to the Trash, or permanently | permanently                                         | to the Trash, or permanently                           | to the Trash                                   | permanently                            |
| Finds build files         | yes, when Git proves it safe | yes                                                 | yes                                                    | no                                             | no                                     |
| Finds duplicate files     | no                           | yes                                                 | yes                                                    | yes                                            | not checked                            |
| Notarized by Apple        | no                           | yes                                                 | yes                                                    | yes                                            | yes                                    |
| Runs on                   | macOS 11+                    | macOS 12.5+, Windows, Linux                         | macOS 11+, Windows, Linux                              | macOS 14+, Linux                               | macOS 12+                              |

From each project's documentation, source and downloads on 1 January 2027.

Another app suits you better if you want to find duplicates, compare a scan with an earlier one
(MangoDisk, Neodisk), look through cloud storage (SquirrelDisk, DaisyDisk) or uninstall apps
(MangoDisk). leandisk is for seeing what deleting really gives back, and for clearing build files and
Docker data. It forgets its scans when you quit, and it leaves out build folders it can't prove safe,
such as those in projects without Git.

## How it works

leandisk is a [Tauri](https://tauri.app) app. Rust reads the disk, keeps the result and does the
deleting; the window is React and asks Rust for one folder at a time. Scan results stay on your Mac
and are gone when you quit. The only network request is the update check, to GitHub.

[The decision records](docs/decisions/README.md) say why it is built this way.

## Documentation

- [Performance](docs/performance.md): the benchmark against eleven other tools, and why scans are fast
  and light.
- [Decisions](docs/decisions/README.md): why leandisk works the way it does, one record at a time.
  Good places to start are [how a size is counted](docs/decisions/005-a-scan-counts-allocated-blocks-on-one-device.md),
  [how deleting works](docs/decisions/006-deletion-goes-through-a-basket-to-the-trash.md) and
  [what counts as a build file](docs/decisions/018-a-build-folder-is-suggested-only-when-it-is-proven.md).
- [Design system](docs/design-system.md): the colours, sizes and rules the window follows.

## Contributing

Bug reports and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains the setup,
the checks a change needs, and how a release is made.

## License

leandisk is free software under the [GNU General Public License v3.0 or later](LICENSE); see
[NOTICE](NOTICE).
