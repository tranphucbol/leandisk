# 025: A scan without Full Disk Access warns first

Status: Accepted

## Decision

While Full Disk Access is off, a scan that reaches folders macOS guards stops at the Ready screen,
which says that macOS may ask about folders one by one, names them, and says what happens to a folder
that is not allowed. Open Settings… is the default button, Scan anyway starts the scan, Cancel goes
back. `accessGap` in `src/access.ts` holds the folders; a scan that contains none of them starts as
before.

This includes the actions decision 020 starts at once: Choose folder…, a dropped folder, Rescan and
"Scan <disk>" in the menu bar item. After Scan anyway the same path is not asked about again until the
app reopens. The Scanning screen repeats in one line that Allow includes the folder.

The warning shows only when the check of decision 007 says `denied`, never on `unknown`.

## Rationale

User ruling, 2027-01-01: people have to know about the popups before they appear.

What macOS does was read from its privacy log on macOS 27.0, by scanning a home folder from a throwaway
app that had no permissions. It showed five popups: Downloads, Desktop, Documents, Photos and Music.
The scan went on elsewhere while they waited. It refused other folders without asking, among them the
Trash, Safari and Chrome, so answering Allow every time still leaves a gap.

A popup of our own after Scan was drafted and not chosen: the Ready screen already asks once.

## Consequences

- Benefits: the popups are expected, and a total that is too low is explained before the scan.
- Trade-offs accepted: Rescan and the menu bar scan take one more click, once per path and launch.
- macOS remembers earlier answers and does not tell an app about them, so the text says "may".
- A folder inside a guarded one, such as a project in Documents, starts without the warning, though
  macOS can show one popup for it.
- The list is what macOS 27.0 asked for on one Mac; another version may ask for more.
