# leandisk design

`mockup.html` is the whole window as one interactive page: open it in a browser, pick a state and a
theme in the bar above the window. `screens/<theme>/` holds every state at 1280 x 800, taken in
headless Chrome. Tokens are in `tokens.css`, colours are themes in `themes/`, and the rules for
using them are in `../docs/design-system.md`.

```text
mockup.src.html   source; edit this, then `node tools/build.mjs` writes mockup.html
tokens.css        structure tokens by hand, colour tokens generated from themes/
themes/           theme.schema.json, one JSON file per theme, index.json (generated)
tools/themes.mjs  validates and audits every theme, writes the colour block of tokens.css
tools/build.mjs   inlines tokens.css and the theme list into mockup.html
tools/shoot.mjs   screenshots into screens/ (`node tools/shoot.mjs [state ...]`)
```

Run the tools from `design/`.

## Direction

A Mac window that reads like Finder's quieter sibling: a tinted frame (sidebar and title bar in one
L) around a white sheet that holds the chart, the way Mail or Notes set their content apart. System
font, macOS sizes (13px body), no colour in the chrome except one teal accent.

The signature is the **basket on the capacity bar**. Wherever a disk's capacity is drawn (sidebar
row, volume card, basket drawer) the items in the basket show as a teal segment cut out of the used
part, with `+22.6 GB` beside the free figure. Every add answers the question the user came with:
how much room will I get back.

The charts carry the colour. Six branch hues name the big folders and keep their hue in every
view, so "the blue one" means the same folder in the sunburst, the treemap and the list.

## Layout

```text
+-- 228 sidebar ---+------------------------ sheet --------------------------------+
| traffic lights   | back fwd   [ search names or extensions ⌘F ]  (update) ⟳ Basket |  52 title bar, drag region
| Disks            | +-----------------------------------------------------------+ |
|  Macintosh HD    | | Macintosh HD > Users > minh                breadcrumbs    | |
|  ▬▬▬▬▬▬▬▬▬▬▬▬▬   | | minh 300.4 GB                         [Reveal] [Add]       | |
|  48.2 free +22.6 | | 1,383,957 files                                           | |
|  Lexar SSD ...   | | Sunburst  Treemap  List  Largest files     Scanned at 14:32 | |
| Places           | |                                                           | |
|  Home ... Apps   | |   view                                                    | |
|  Scan a folder…  | |                                                           | |
| ⚠ 37 folders…    | +-----------------------------------------------------------+ |
+------------------+---------------------------------------------------------------+
```

- Window 1280 x 800, minimum 960 x 600. The title bar is an overlay: traffic lights sit on the
  frame at x 20, and the whole 52px strip is a drag region except its controls.
- The sidebar is fixed at 228px: disks with capacity bars, quick places with their scanned size,
  Scan a folder…, and at the foot the Full Disk Access hint, shown only when folders could not be
  read.
- The sheet is inset 8px from the window's right and bottom edges with a 12px radius. Search is
  centred over the sheet, not the window, in the middle of three title-bar columns; the update chip
  sits left of Rescan in the right column, so it can appear without moving Rescan or Basket. The basket drawer (400px) slides over the sheet's right
  side; the sidebar stays visible so the capacity bar keeps answering.
- At the 960px minimum (not drawn) the sunburst's side column narrows to 300px, the chart shrinks
  to the height left, and the treemap fills what is left; the sidebar and title bar do not move.

## States

| State | What it shows |
| --- | --- |
| Start | Volume cards with used and free, quick places, Scan a folder…, the Full Disk Access notice |
| Scanning | Bytes against the disk's used space, files, folders, errors, the current path, top-level folders found so far, Stop |
| Sunburst, Treemap, List | The three views of one folder |
| Largest files | Every file under the view root, biggest first, grouped by kind |
| Search | Matches for a name or extension, with Add all to basket |
| Basket | Drawer: total, capacity projection, each item with its path, remove |
| Confirm | Delete permanently dialog listing what will go |
| After Trash, after delete | Drawer: what was freed, what failed and why, the next step |
| Full Disk Access | Popover from the sidebar hint with the steps and the folders that were skipped |
| Update chip | Title bar: "Update 0.2.0" (downloads), "Downloading 42%", "Restart to update 0.2.0"; absent in every other phase |
| Restart confirm | Restarting clears the scan and the basket; macOS may forget Full Disk Access (ad-hoc builds) |
| Update answers | The result of Check for Updates…: up to date, available (Download, Release notes), can't update here (disk image, temporary copy, read-only folder, development build), failed with the backend's detail |

## The views

**Sunburst.** Four rings around a 92px centre, 42px each. The centre names the folder and its size
and reads "Up to <parent>"; clicking it goes up. Clicking an arc zooms into it (folders only; a
file selects). Beside the chart, "Inside <folder>" lists the children biggest first with a size bar,
and the selection card under it gives size, files, share and the actions. Hovering an arc highlights
its row and the other way round.

**Treemap.** Squarified, nested two levels below the view root when a cell is larger than 90 x 60.
Each folder has a header strip with its name and size in its branch hue, so no legend is needed.
Cells too small to label stay unlabelled; their names come on hover. Clicking a header or a cell
zooms into that folder.

**List.** A tree table: name with disclosure, size, a bar, files, kind. Bars are scaled to the
largest child of the view root, so the first row is full width and the rest compare to it, not to
the total (which would make everything below the first two rows invisible). Rows expand in place;
→ and ← open and close.

**Largest files.** A flat table of files under the view root with their parent path (truncated from
the left so the end of the path stays), a kind filter (All files, Videos, Disk images, Archives)
and Add per row. The kinds are extension groups in the window; they need nothing from the backend.

**Search.** Typing in the search field switches to a "Search results" tab. A leading `.` or `*.`
matches an extension, case-insensitive (`.mov`, `*.MOV`); anything else matches a substring of the
name. Results are a table like Largest files with Add all to basket.

**Smaller items.** Each folder draws at most what fits; the rest is one hatched slice, "N smaller
items", with its total size. The backend's `rest {size, count}` maps onto it one to one.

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

- Add with the row's + button, the context menu, ⌘⌫, or "Add folder to basket" in the header. There
  is no drag: dragging into a basket is hard to do by keyboard and easy to do by accident.
- macOS parts (`/System`, `/usr`, `/private/var/vm`, `/private/var/db`, the volume root and the
  folders above the user's own) show a lock and "Part of macOS" instead of Add.
- A folder in the basket covers everything inside it; adding a child of a basket folder is shown as
  already in.
- Move to Trash is the primary action. The drawer says plainly that the Trash keeps the space until
  it is emptied, and the capacity projection says "free after you empty the Trash".
- Delete permanently… opens a dialog that lists what will go and its total. Its button is the only
  filled red control in the app.
- After either, the drawer lists what went, what did not and why ("Operation not permitted. Quit
  Spotify, then try again.") with Try again and Reveal. Failed items stay in the basket. The tree
  drops what went, and after a permanent delete the free space rises by what was freed.

## Item actions and hover

Every item: Open (⌘O), Reveal in Finder (⇧⌘R), Add to basket (⌘⌫), Copy path (⌥⌘C), from the
context menu, the row's ⋯ button and the selection card. Hover shows name, size, file count and the
full path (with `~` for the home folder).

## Keyboard

| Keys | Does | In the mockup |
| --- | --- | --- |
| ⌘1 ⌘2 ⌘3 ⌘4 | Sunburst, Treemap, List, Largest files | yes |
| ⌘F | Search | yes |
| Esc | Close the top layer: dialog, menu, popover, drawer, then clear search | yes |
| ↑ ↓ | Move the selection among siblings | yes |
| → ← | Expand, collapse (List) | yes |
| Return | Zoom into the selected folder | yes |
| ⌘↑ or ⌫ | Up one folder | yes |
| ⌘⌫ | Add to or remove from the basket (Finder's Move to Trash gesture, made safe) | yes |
| ⇧⌘B | Show or hide the basket | yes |
| ⌘[ ⌘] | Back, forward | no |
| ⌘↩ | Move basket to Trash (in the drawer) | no |
| ⌥⌘⌫ | Delete permanently… (Finder's Delete Immediately) | no |
| ⌘O ⇧⌘R ⌥⌘C | Open, Reveal in Finder, Copy path | menu only |
| ⇧⌘O | Scan a folder… | no |
| ⌘R | Rescan | no |
| ⌘. | Stop the scan | no |

## Empty and error states

- **Folders that could not be read**: the sidebar foot says how many and opens the Full Disk Access
  popover (steps, the button to System Settings, the skipped paths). The start screen shows the same
  notice once, under the places. It never blocks a scan.
- **Scan errors** are counted on the scanning screen; the list is in the popover.
- **Nothing matches a search**: "Nothing in minh is named “.heic”. Search matches names and
  extensions, not file contents." with Clear search.
- **Read-only volume**: a "Read only" pill on its card; it can be scanned, but Add is disabled.

Not drawn in the mockup, specified here:

- **Empty folder**: the sunburst centre shows the folder and "Empty"; the list says "This folder
  is empty."
- **Empty basket**: the basket button reads "Basket empty" (drawn in Start and Scanning); the drawer
  says "Add items with + or ⌘⌫."
- **Scan failed to start** (the folder vanished, no permission on the root): the start screen keeps
  its cards and shows the error in the notice slot with the path and Try again.
- **Space the scan cannot see**: the root's subline says how much of the used space sits outside the
  scan (APFS snapshots, purgeable space, other volumes), so 398.1 of 412.2 GB does not look like a
  bug.

## Needs from the backend

- Per-top-level partial sizes while scanning ("Found so far").
- The list of unreadable paths, not only a count, and whether Full Disk Access is granted.
- Size at scan time per node (`scanSize`) is a window concern and needs nothing new.

## Rejected

- **DaisyDisk's dark chart-only window.** A sidebar costs 228px but keeps the disks, the free space
  and the basket projection in view; without it the signature element has nowhere to live.
- **Colour by file type** (video, images, code). It answers "what kind", but users delete by
  folder, and the same type spread over twenty folders tells them nothing about where to go.
- **One hue for the whole chart**, as the house style prefers. With one hue, neighbouring arcs at
  the same depth are the same colour and the sunburst stops being readable; branch hues are
  categorical identity, not decoration.
- **Drag to basket.** No keyboard path and too easy to drop the wrong thing.
- **A basket view as a fourth tab.** The drawer keeps the chart visible while reviewing, which is
  when you notice the folder you forgot.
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
