# leandisk design

`mockup.html` is the whole window as one interactive page: open it in a browser, pick a state and a
theme in the bar above the window. `screens/<theme>/` holds every state, taken in headless Chrome.
Both still draw the window before decision 014 (1280 x 800 with a sidebar); this file and
`../docs/design-system.md` describe the current one until the mockup is redrawn at 720 x 480. Tokens are in `tokens.css`, colours are themes in `themes/`, and the rules for
using them are in `../docs/design-system.md`.

```text
mockup.src.html   source; edit this, then `node tools/build.mjs` writes mockup.html
tokens.css        structure tokens by hand, colour tokens generated from themes/
themes/           theme.schema.json, one JSON file per theme, index.json (generated)
tools/themes.mjs  validates and audits every theme, writes the colour block of tokens.css
tools/build.mjs   inlines tokens.css and the theme list into mockup.html
tools/shoot.mjs   screenshots into screens/ (`node tools/shoot.mjs [state ...]`)
tools/menubar.mjs draws the menu bar template glyphs into ../src-tauri/icons/menubar*.png
icon/             leandisk.png, the 1024 px app icon master; round3-4.png, the ChatGPT image it came from
```

Run the tools from `design/`.

## Direction

One quiet column, small enough to sit beside other work (decision 014). Title bar, head, ribbon,
content and footer all sit on one surface; no sidebar, no tinted frame, no cards. System font,
macOS sizes (13px body, 11px meta), no colour in the chrome except one teal accent. The window
before this one, Finder's quieter sibling with a sidebar and a sheet, read as a generic admin
panel; it is kept in `screens/` until the mockup is redrawn.

The signature is the **ribbon**: a 6px strip under the head with the current folder's children at
their share, in their branch hues, and what is in the basket in the basket colour. Entering a
folder zooms the strip from the segment you came from; leaving shrinks it back. It answers "what
fills this" before any row is read.

The charts carry the colour. Six branch hues name the big folders and keep their hue in every
view, so "the blue one" means the same folder in the ribbon, the list, the treemap and the sunburst.

leandisk also lives in the **menu bar**: a template ring and the startup disk's free space ("78G").
Low space closes the ring and adds a dot; macOS recolours template images, so colour cannot warn.

The **app icon** is "weight lifted": a large cream pebble with three smaller ones drifting off, on a
coral-to-plum plate. It is the one place the brand leaves teal, on purpose, so leandisk is easy to
find in a Dock of grey and blue utilities. Its plate is exactly Apple's shape: an 824 px rounded
square with 185 px corners, centred in the 1024 master, with nothing outside it. macOS 26 and later
put any icon whose outline differs, even by a softer corner or a faint shadow, inside a grey tile.
To rebuild the app's icons, run `bunx tauri icon design/icon/leandisk.png -o <tmp>` and copy
`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png` and `icon.icns` into `src-tauri/icons/`.

## Layout

```text
+-------------------------------------------------------------------+
| ● ● ●  Macintosh HD 78 GB free ▾  / Users / minh     [ Search ]  ⚠ |  38 title bar, drag region
| 300.4 GB  1,383,957 files            Largest files   ☰  ▦  ◎        |  32 head
| ▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬▬ |   6 ribbon
| ▸ Library          ████████████████        120.2 GB             +   |
| ▸ Movies           ████████                 60.4 GB                 |  28 rows
|   …                                                                 |
|-------------------------------------------------------------------|
| Scanned at 14:32                   🧺 3 · 22.6 GB  100 GB free after [Review] |  36 footer
+-------------------------------------------------------------------+
```

- Window 720 x 480, minimum 520 x 380. The title bar is an overlay: traffic lights at x 14, the
  whole 38px strip a drag region except its controls.
- The source button names the disk or folder scanned and its free space; it opens the disks, the
  quick places, Choose folder… and Rescan. The crumbs start below it.
- The gear at the footer's far right opens Settings (⌘,) in every phase.
- The footer is always there, so the basket filling never moves the list. Review and Done take the
  content's place; Esc goes back.
- Under 600px the crumbs keep their ends, the search narrows, and the free space, Largest files and
  "free after" give way to the ⌘K palette.

## States

| State | What it shows |
| --- | --- |
| Start | One row per volume (icon, name, capacity bar, free), then quick places, up to four folders scanned lately and Choose folder…; each row shows its last scan ("48.2 GB · 2 days ago", kept in the window's storage); the space left is a dashed drop target for a folder from Finder, and a drop on any other screen but Scanning scans it too |
| Ready | A disk or place picked from the source menu while results are on screen: its free space, Scan |
| Scanning | The ribbon fills toward the disk's used space (sweeps for a folder); bytes read, files, elapsed, the current path, Stop |
| List, Treemap, Sunburst | The three views of one folder; List by default |
| Largest files | A filter (⌘4): every file under the view root, biggest first, by kind |
| Search | Matches for a name or extension, with Add N |
| Review | In place of the content: total, capacity projection, each item with its path, Move to Trash |
| Confirm | Delete permanently dialog listing what will go |
| After Trash, after delete | In place of the content: what was freed, what failed and why, the next step |
| Full Disk Access | Popover from the warning glyph with the steps and the folders that were skipped; while access is off, a warning row on Start and the Privacy row in Settings open System Settings |
| Update | A glyph in the title bar: download, a percentage, restart; absent in every other phase |
| Restart confirm | Restarting clears the scan and the basket; macOS may forget Full Disk Access (ad-hoc builds) |
| Update answers | The result of Check for Updates…: up to date, available, can't update here, failed |
| Palette | ⌘K: every command, filtered as you type |

## The views

**List.** Name with disclosure, a 4px share bar in the folder's hue, the size, and a basket
control that shows on hover or selection. Bars are scaled to the largest child of the view root, so
the first row is full width and the rest compare to it. Rows expand in place; → and ← open and
close; Return or double-click enters a folder.

**Treemap.** Squarified, nested two levels below the view root when a cell is larger than 90 x 60,
filling the content box. Each folder has a header strip with its name and size in its branch hue.
Clicking a header or a cell zooms into that folder; the layout scales from the cell you clicked.

**Sunburst.** Four rings around a 92px centre, filling the content box. The centre names the folder
and its size and reads "Up to <parent>"; clicking it goes up. Clicking an arc zooms into it; the
arcs tween from where they were.

**Largest files.** A flat list of files under the view root with their parent path (cut from the
left so the end stays) and a kind filter (All files, Videos, Disk images, Archives) in the head.

**Search.** Typing in the search field replaces the view with results. A leading `.` or `*.`
matches an extension, case-insensitive; anything else matches a substring of the name.

**Smaller items.** Each folder draws at most what fits; the rest is one hatched slice, "N smaller
items", with its total size. In the ribbon, segments under 3px join it.

## Colour logic for charts

1. **Hue owners.** Starting at the view root, any folder that holds more than half of it is a
   container: it is drawn in the neutral `--container` and its children are considered instead.
   (At the disk root, `/Users` and `/Users/minh` are containers, so the hues go to Library, Movies,
   Documents and so on rather than painting the whole chart blue.)
2. The remaining folders, ranked by size at scan time, take `--branch-1` to `--branch-6`; the
   seventh and later take `--branch-none`. Ranking uses the size at scan time, so a deletion never
   moves a hue to another folder.
3. **Depth.** Every level below the owner is mixed toward the sheet by `--depth-mix` (0, 24, 42,
   56%), so nesting reads as lighter on light themes and dimmer on dark ones.
4. **Files against folders.** A file is mixed halfway (`--file-mix`) toward `--file-neutral`, so
   files read as the greyer cousins of the folder they sit in.
5. **Smaller items** are `--smaller-items` with diagonal `--container` hatching, so they never read
   as a container or a folder.
6. Labels on a cell take `--label-dark` or `--label-light`, whichever contrasts more.
7. The same rule colours list bars, the dots in "Inside", treemap headers and the scanning chart.

`tools/themes.mjs` checks every theme against these: branches distinct from each other even at the
fourth ring, distinct from `other` and from files, labels at 4.5:1 on every branch up to the third
ring.

## Deletion

- Add with the row's + button, the context menu, ⌘⌫, or the palette. There
  is no drag: dragging into a basket is hard to do by keyboard and easy to do by accident.
- macOS parts (`/System`, `/usr`, `/private/var/vm`, `/private/var/db`, the volume root and the
  folders above the user's own) show a lock and "Part of macOS" instead of Add.
- A folder in the basket covers everything inside it; adding a child of a basket folder is shown as
  already in.
- Move to Trash is the primary action. Review says plainly that the Trash keeps the space until
  it is emptied, and the capacity projection says "free after you empty the Trash".
- Delete permanently… opens a dialog that lists what will go and its total. Its button is the only
  filled red control in the app.
- After either, the content area lists what went, what did not and why ("Operation not permitted. Quit
  Spotify, then try again.") with Try again and Reveal. Failed items stay in the basket. The tree
  drops what went, and after a permanent delete the free space rises by what was freed.

## Item actions and hover

Every item: Open (⌘O), Reveal in Finder (⇧⌘R), Add to basket (⌘⌫), Copy path (⌥⌘C), from the
context menu and the keyboard; the footer names the selection. Hover shows name, size, file count and the
full path (with `~` for the home folder).

## Keyboard

| Keys | Does | In the mockup |
| --- | --- | --- |
| ⌘1 ⌘2 ⌘3 | List, Treemap, Sunburst | no |
| ⌘4 | Largest files on or off | no |
| ⌘K | Command palette | no |
| ⌘F | Search | yes |
| Esc | Close the top layer: dialog, menu, palette, popover, Review, then clear search | yes |
| ↑ ↓ | Move the selection among siblings | yes |
| → ← | Expand, collapse (List) | yes |
| Return | Zoom into the selected folder | yes |
| ⌘↑ or ⌫ | Up one folder | yes |
| ⌘⌫ | Add to or remove from the basket (Finder's Move to Trash gesture, made safe) | yes |
| ⇧⌘B | Review the basket, or go back | yes |
| ⌘[ ⌘] | Back, forward | no |
| ⌘↩ | Move basket to Trash (in Review) | no |
| ⌥⌘⌫ | Delete permanently… (Finder's Delete Immediately) | no |
| ⌘O ⇧⌘R ⌥⌘C | Open, Reveal in Finder, Copy path | menu only |
| ⇧⌘O | Scan a folder… | no |
| ⌘R | Rescan | no |
| ⌘. | Stop the scan | no |

## Empty and error states

- **Folders that could not be read**: a warning glyph in the title bar opens the Full Disk Access
  popover (steps, the button to System Settings, the skipped paths). It never blocks a scan.
- **Scan errors** are counted on the scanning screen; the list is in the popover.
- **Nothing matches a search**: "Nothing in minh is named “.heic”. Search matches names and
  extensions, not file contents." with Clear search.
- **Read-only volume**: a "Read only" pill on its row; it can be scanned, but Add is disabled.

Not drawn in the mockup, specified here:

- **Empty folder**: the sunburst centre shows the folder and "Empty"; the list says "This folder
  is empty."
- **Empty basket**: the footer shows only the status line; Review says "Add items with + or ⌘⌫."
- **Scan failed to start** (the folder vanished, no permission on the root): the start screen keeps
  its rows and shows the error in the notice slot with the path and Try again.
- **Space the scan cannot see**: the footer's status line says how much of the used space sits outside the
  scan (APFS snapshots, purgeable space, other volumes), so 398.1 of 412.2 GB does not look like a
  bug.

## Needs from the backend

- Per-top-level partial sizes while scanning ("Found so far").
- The list of unreadable paths, not only a count, and whether Full Disk Access is granted.
- Size at scan time per node (`scanSize`) is a window concern and needs nothing new.

## Rejected

- **DaisyDisk's dark chart-only window.** A chart alone hides names and sizes behind hover; the
  list stays the default and the charts stay one key away.
- **A sidebar** (the window before decision 014). It cost 228px at any size and made the window
  read as an admin panel; the start list, the source menu and the footer took over its jobs.
- **Colour by file type** (video, images, code). It answers "what kind", but users delete by
  folder, and the same type spread over twenty folders tells them nothing about where to go.
- **One hue for the whole chart**, as the house style prefers. With one hue, neighbouring arcs at
  the same depth are the same colour and the sunburst stops being readable; branch hues are
  categorical identity, not decoration.
- **Drag to basket.** No keyboard path and too easy to drop the wrong thing.
- **A basket view as a fourth tab.** Review replaces the content instead, and Esc goes straight
  back to the folder you were in.
- **A popover from the menu bar item.** A native menu answers how much is free and starts a scan
  without a second webview window or positioning across monitors.
- **Labels on sunburst arcs.** Curved text is unreadable below about 40 degrees; the list beside the
  chart names everything at one reading size.
- **Monospace paths everywhere.** Only the live path while scanning is mono, because it changes
  ten times a second and a proportional face makes it jitter.
- **Empty Trash from leandisk.** It would empty things the user did not put there; Open Trash hands
  them to Finder instead.

## Unslop pass

Removed: the treemap legend (headers label each group), the treemap hint "Click a folder to open
it, ⌘↑ to go up", "Esc clears the search", "Browse only, nothing can be deleted" under the Read only
pill, "Top-level folders" next to "Found so far", the tooltip "Items too small to draw, counted
together", "Open in map" (the chart already does it), the file count after every child name, "398.1
GB scanned" and "Every file in…, biggest first" on Largest files, the file count after "Scanned at
14:32", a mid-sentence colon in the root subline. Renamed "Choose another folder…" to "Scan a
folder…" so one action has one name, and shortened "Part of macOS, can’t be deleted here" to "Part
of macOS".

Kept on purpose: the empty-search sentence and Clear search (it says what happened and what to do),
the Full Disk Access steps (a real order), the Trash note in the drawer (a real cost), the Read only
and Reading pills (real state), and the mono path while scanning.
