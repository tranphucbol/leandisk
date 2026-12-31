# 014: The window is one small column, and leandisk lives in the menu bar

Status: Accepted. Amended by 017

## Decision

The window is one quiet column on one surface, 720x480 by default and 520x380 at the least: a 38px
title bar (traffic lights, the source button with its free space, the crumbs, search), a 32px head
(the folder's figure on the left, Largest files and the three views on the right), a 6px ribbon,
the content, and a 36px footer (the selection or the scan time on the left, the basket on the
right). There is no sidebar, no sheet inset in a frame, no volume cards, no section headings and no
basket drawer.

- **The ribbon is the signature.** A 6px strip of the current folder's children at their share, in
  the branch hues, with what is in the basket in `--basket`. Entering a folder zooms the strip from
  the segment it came from; leaving shrinks it back. Hovering a row dims the other segments.
- **List is the default view.** Rows carry an inline share bar, the size, and a basket control that
  shows on hover or selection (a tick once in, a lock for what macOS needs); `⌘⌫` still toggles.
  Treemap (`⌘2`) and Sunburst (`⌘3`) fill the content box with no side list or detail card.
  Largest files is a filter (`⌘4`), not a view.
- **The basket is the footer**, always 36px so filling it never moves the list. Review and Done
  replace the content; `Esc` goes back.
- **The start screen is a list**: one row per volume with its capacity bar and free space, then the
  quick places and Choose folder…. After a scan the source button opens the same choices as a menu.
- **⌘K opens a palette** of every command: scan a disk or place, views, Largest files, search,
  Review, theme, menu bar display, Full Disk Access settings, Check for Updates….
- **Full Disk Access and updates are glyphs**, not banners or chips: a warning glyph in the title
  bar opens the Full Disk Access popover; an update shows as a download or restart glyph.
- **Type is smaller**: title 15, figure 20, body 13, small 11; rows 28px, controls 24px, padding 12px.
- **Motion only where something went or came from.** One curve, `--ease-smooth` (SwiftUI's
  `.smooth`, a critically damped spring, as CSS `linear()` with a cubic fallback), and `--ease-exit`
  for what leaves. No bounce, no stagger, no animation library and no View Transitions. Frequent
  actions (selection, hover, adding to the basket) do not move. A navigation closer than
  `--dur-nav` to the last one skips its animation, so held keys never queue motion. Nothing animates
  during a live resize. Under Reduce Motion, travel becomes a short crossfade instead of nothing.
- **leandisk has a menu bar item**, on by default: a monochrome template glyph and the startup
  volume's free space ("78G", "1.2T"). Its native menu lists each volume's free space and offers
  Open leandisk, Scan the startup disk, Choose folder…, Show in Menu Bar (Free Space, Icon Only,
  Hidden), Check for Updates… and Quit. Low space changes the glyph's shape, not its colour (a
  template image is recoloured by macOS): warning under 10% free, critical under 5% or 5 GB, with
  2% hysteresis. The figure is refreshed in Rust from the volume list every 60 seconds and after a
  scan or a delete, never by scanning.
- **Closing the window keeps leandisk running** in the menu bar; the Dock icon stays and reopens
  the window. `⌘Q` and Quit leandisk quit. Settings (`⌘,`) can turn this off, and can start
  leandisk at login through a LaunchAgent (`tauri-plugin-autostart`).

## Rationale

The user found the previous window "too much ugly and non-unique" and asked for minimalism, a
window that can be small, and a mini icon in the menu bar like the status items beside it (user
ruling, 2026-12-20). The previous layout, Finder's tinted frame around a white sheet with a sidebar
of disks and places, made the app read as a generic admin panel and needed 960x600 at the least.

Live alternatives:

- **Keep the sidebar and shrink it.** A sidebar costs 200px at any size; at 520px it leaves no room
  for the list. Its jobs (pick a disk, show the basket's effect on capacity) move to the start list,
  the source menu and the footer.
- **DaisyDisk's dark chart-only window.** Rejected earlier in `design/DESIGN.md`: a chart alone
  hides sizes and names behind hover. The list stays the default; the charts stay one key away.
- **A popover from the menu bar item** instead of a native menu. A popover needs a second webview
  window, positioning across monitors and the notch (tauri #7139, positioner crashes reported in
  2026), and focus handling that races with the status item click. A native menu answers "how much
  is free" and "scan now" without any of that; a popover can come later.
- **A red badge like the reference image.** macOS recolours template images, so colour cannot carry
  the warning; the glyph's shape does.
- **React View Transitions for folder travel.** The snapshot takes clicks while it runs, freezes
  the ribbon's own animation, and needs WebKit 18 while the app runs from macOS 11.

Research behind the numbers: Apple's HIG on menu bar extras and motion, WWDC23 "Animate with
springs" for the `.smooth` curve, and two ChatGPT passes with web search comparing DaisyDisk,
GrandPerspective, Stats, iStat Menus, Raycast and Ice.

## Consequences

- The window fits beside other work and the free space is always visible without opening it.
- Closing the window no longer quits the app by default; a user who expects that turns it off in
  Settings or uses `⌘Q`. The menu bar item can be hidden from its own menu, the palette or Settings.
- Open at login writes a LaunchAgent in `~/Library/LaunchAgents`, the one file outside the app's
  config folder the app writes on its own.
- A disk's capacity bar with the basket's effect is only on the start list and in Review, no longer
  on screen while browsing; the footer says how much will be free after.
- The design system changes as a whole: `design/tokens.css`, `docs/design-system.md` and
  `design/DESIGN.md` follow this record. The HTML mockup (`design/mockup.src.html`) and its
  screenshots still show the old window until the designer redraws them.
- The bridge grows by two commands (`menubar_preference`, `set_menubar_preference`) and two events
  (`menubar-changed`, `menubar-action`).
