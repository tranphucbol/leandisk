# 020: Picking a disk asks before it scans

Status: Accepted. Amended by 025

## Decision

A click on a disk, place or recent folder opens the Ready screen (`pick` in `src/App.tsx`), from the
start screen as from the source menu and the palette. The scan starts on Scan or Return; Cancel or
Escape goes back. For a disk the screen says how much there is to read.

Actions that already say what they do start at once: Choose folder…, a folder dropped on the window,
Rescan, and "Scan <disk>" in the menu bar item.

## Rationale

User ruling, 2026-12-31: a click on Macintosh HD started reading the whole disk without asking.

## Consequences

- Benefits: a stray click costs nothing, and a long scan is chosen.
- Trade-offs accepted: every scan from the start screen takes one more click or Return.
- `design/DESIGN.md` describes Ready only for the source menu until the designer updates it.
