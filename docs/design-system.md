# leandisk design system

This is the design system of the leandisk window. It answers one question: which token do I reach
for, and what breaks if I reach for the wrong one.

The tokens live in `design/tokens.css`. Its first block is structure (type, space, shell, radius,
motion) and holds in every theme. Its second block is colour, generated from `design/themes/*.json`
by `design/tools/themes.mjs`. The mockup in `design/mockup.html` is the reference for every screen;
`design/DESIGN.md` explains its views, its colour logic and what was rejected.

## The rules

1. **A colour is a token, never a hex.** Every colour in `src/` is a `var(--…)` from the generated
   block. A hex in a component is a colour that no theme can change and no audit has checked.
2. **A control is sized by the strip it sits in.** Bars hold 28px controls, rows hold 24px controls.
   Never put a bar control in a row (see Control tiers).
3. **One accent fill per screen.** `--accent` marks where you are and what is in the basket. It is
   not a decoration and not a second primary button.
4. **One filled red per flow.** `--negative` as a fill appears only on the button that deletes
   permanently, inside its confirmation dialog.
5. **The same folder has the same hue everywhere.** Sunburst, treemap, list bars and row dots all
   take the colour from one function (Chart colour). A view that colours by its own rule breaks the
   reader's map.

## Type

The face is the system face (`--font`, San Francisco on macOS). No web fonts: the window is native
and ships no font files.

| Token          | Size | Use it for                                                                                | Not for                            |
| -------------- | ---- | ----------------------------------------------------------------------------------------- | ---------------------------------- |
| `--fs-title`   | 22px | The `h1`: the folder you are in, the screen's name; the four live counters while scanning | Anything repeated per row          |
| `--fs-figure`  | 28px | The one number that answers the screen: free space, basket total, files found             | A second number on the same screen |
| `--fs-section` | 15px | Panel and drawer headings                                                                 | Row names                          |
| `--fs-body`    | 13px | Rows, buttons, menus, fields, tabs                                                        |                                    |
| `--fs-small`   | 12px | Table headers, paths, meta under a name, tooltip detail                                   | Anything a user must act on alone  |
| `--fs-tiny`    | 11px | Sidebar group labels, shortcut hints, pills                                               | Running text; nothing is smaller   |

- Weights: `--weight-regular` for text, `--weight-medium` for buttons, tabs and names,
  `--weight-strong` for the `h1` and figures. No bold inside sentences.
- `--lh-body` (18px) for every 13px line.
- Numbers that align in a column use tabular figures (`.num`, `font-variant-numeric:
tabular-nums`) and are end-aligned.
- `--font-mono` is for one thing: the live path in scan progress, where a proportional face would
  make the line jitter as paths change. Paths elsewhere use the text face.
- Sentence case everywhere. No uppercase letter-spaced labels.

## Space

A 4px base: `--s1` 4, `--s2` 8, `--s3` 12, `--s4` 16, `--s5` 20, `--s6` 24, `--s8` 32.

- `--pad` (24px) is the sheet's inner padding on every side. `--gap` (24px) is the gap between
  columns and panels inside the sheet. Both are the same number on purpose: one edge everywhere.
- Inside a component, gaps are `--s1` to `--s3`. Between components, `--s4` and up.
- A margin that is not one of these tokens is a bug, not a tweak.

## Shell

| Token           | Value | What it is                                                                                                                              |
| --------------- | ----- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `--titlebar-h`  | 52px  | Overlay title bar. Traffic lights at x 20, y 19. The whole strip is the drag region (`data-tauri-drag-region`); controls in it opt out. |
| `--sidebar-w`   | 228px | Disks, places, the FDA hint at the foot. Sits on `--frame`.                                                                             |
| `--sheet-inset` | 8px   | Gap between the sheet and the window's right and bottom edges.                                                                          |
| `--drawer-w`    | 400px | The basket drawer, over the sheet's right side.                                                                                         |

The title bar is three columns: back and forward on the left, the search field (200 to 340px) in
the middle, and a right-aligned group of the update chip, Rescan and Basket. The search is centred
over the sheet while both sides fit; when the right group grows (a chip at the minimum width) the
search narrows and moves left rather than slide under it, and Rescan and Basket never move.

The window opens at 1280×800 and is never smaller than 960×600. At the minimum the sunburst's side
column narrows to 300px and the charts shrink to the space left; the sidebar and title bar do not
move.

## Control tiers

| Tier      | Token          | Height | What lives in it                                                                          |
| --------- | -------------- | ------ | ----------------------------------------------------------------------------------------- |
| Bar       | `--control-h`  | 28px   | Buttons, the search field, icon buttons, nav rows, the basket button, the update chip     |
| Row       | (24px)         | 24px   | Row buttons (add, more), small buttons (`.btn.sm`), segmented control buttons, menu items |
| List row  | `--row-h`      | 32px   | Every table and list row: list view, largest files, search, sunburst's side list, basket  |
| Tab strip |                | 32px   | The view tabs under the header                                                            |
| Title bar | `--titlebar-h` | 52px   | Back and forward, search, the update chip, rescan, basket                                 |

A 32px row holds 24px controls with 4px air above and below. A 28px control in a 32px row leaves
2px and the row looks stuffed; that is why tiers are not mixed.

## Radius

`--radius-window` 12, `--radius-sheet` 12, `--radius-card` 8 (drawer items, empty states,
notices), `--radius-control` 6 (buttons, fields), `--radius-chip` 4 (pills, keyboard hints). A
nested shape takes a smaller radius than the shape that holds it. No pill-shaped buttons.

## Surfaces and ink

Surfaces step by tone, never by a shadow.

| Token       | Use it for                                                                   |
| ----------- | ---------------------------------------------------------------------------- |
| `--frame`   | The window frame: title bar and sidebar                                      |
| `--sheet`   | The working surface, and every floating surface                              |
| `--raised`  | Row hover, notices, the drawer's item cards                                  |
| `--active`  | Pressed buttons, the current nav row                                         |
| `--select`  | The selected row                                                             |
| `--border`  | Under the tab strip and table headers; the one outline a button or field has |
| `--rule`    | Between rows; lighter than `--border`                                        |
| `--control` | Field and empty-state outlines, the hover ring on a list row                 |

Ink has three tiers. Every one clears 4.5:1 on `--sheet`, `--frame`, `--raised` and `--select` in
every theme, so any of them can carry text on any surface.

| Token     | Use it for                                                      |
| --------- | --------------------------------------------------------------- |
| `--text`  | Names, sizes, headings, button labels                           |
| `--muted` | Meta: counts, paths, table headers, inactive tabs, icon buttons |
| `--faint` | Shortcut hints, the third line of a tooltip                     |

Action colours:

| Token        | Use it for                                                                                                                        | Ink on it        |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------- | ---------------- |
| `--accent`   | Current tab underline, basket count, a menu item under the pointer, the app mark, the scan's progress bar, the update chip's icon | `--accent-ink`   |
| `--primary`  | The one primary button on a screen (Scan, Move to Trash, Done)                                                                    | `--primary-ink`  |
| `--negative` | Text of a destructive button; fill only on Delete permanently in its dialog                                                       | `--negative-ink` |
| `--positive` | Text for something that worked ("34.8 GB freed")                                                                                  |                  |
| `--focus`    | The keyboard focus ring, 2px outline                                                                                              |                  |
| `--basket`   | The basket's share on a capacity bar, the `+22.6 GB` figure beside a volume                                                       |                  |

Pills come in three pairs, each a background with its own ink: `--pill-neutral-*` (Read only,
Reading), `--pill-warning-*` (unreadable folders), `--pill-negative-*` (a failed delete). A pill
shows a state the app tracks; it is never a label for flavour.

Capacity bars use `--capacity-track` for the whole volume, `--capacity-used` for the space the
volume uses itself (`Volume.used`, what `df` prints), `--capacity-used` mixed 40% into the track
for what the other volumes of its APFS container use (they share its free space), and `--basket`
for the part the basket would free, at the end of the volume's own part. Every bar is the one
`Capacity` component in `src/ui.tsx`.

## Controls and their states

| Control            | Rest                                     | Hover                                      | Pressed or current                                          | Disabled                      |
| ------------------ | ---------------------------------------- | ------------------------------------------ | ----------------------------------------------------------- | ----------------------------- |
| `.btn`             | `--sheet`, `--border` outline, `--text`  | `--raised`                                 | `--active`                                                  | 45% opacity                   |
| `.btn.ghost`       | no fill, `--muted` text                  | `--raised`, `--text`                       | `--active`                                                  | 45% opacity                   |
| `.btn.primary`     | `--primary` fill, `--primary-ink`        | fill brightened 15%                        |                                                             | 45% opacity                   |
| `.btn.danger`      | as `.btn`, `--negative` text             | `--raised`                                 | `--active`                                                  | 45% opacity                   |
| `.btn.danger-fill` | `--negative` fill, `--negative-ink`      |                                            |                                                             |                               |
| `.ibtn` (icon)     | `--muted` glyph, 28×28                   | `--text` 6% over the frame, glyph `--text` |                                                             | 40% opacity                   |
| `.nav-row`         | `--text`                                 | `--text` 5% over `--frame`                 | `aria-current`: `--active`                                  |                               |
| `.tab`             | `--muted`                                | `--text`                                   | `aria-selected`: `--text` and a 2px `--accent` underline    |                               |
| `.seg`             | `--text` 6% track, `--muted` labels      |                                            | pressed: `--sheet` with a `--border` ring                   |                               |
| `.rowbtn`          | `--muted`, 24×24, radius 5               | `--text` 8% over the row, glyph `--text`   | in basket: `--accent` glyph                                 | locked: lock glyph, no button |
| `.chip` (update)   | no fill, `--text`, `--accent` icon, 28px | `--text` 6% over the frame                 | downloading: `.chip.progress`, `--muted` text, not a button |                               |

Hover tints (`--text` at 5 to 8% over whatever is underneath) are mixed in CSS, not tokens, so they
follow every theme without a role of their own.

- Every icon-only control has an `aria-label`. Every control shows `--focus` when focused from the
  keyboard (`:focus-visible`), never on click.
- A button names what it does: "Move to Trash", "Delete permanently…", "Scan a folder…". An
  ellipsis means a dialog or a picker follows.
- A field keeps its visible label; the search field's label is its magnifier and placeholder,
  nothing else.
- The update chip is the window's one piece of news. It shows only while there is something to do
  ("Update 0.2.0", "Restart to update 0.2.0") or to wait for ("Downloading 42%"), and is absent
  otherwise: no "Up to date" chip, no badge on the app mark. Its icon is the accent; its text stays
  `--text`, so it reads as a quiet bar button, not a second primary action. The icon is the same
  download arrow in every phase: a restart arrow would repeat Rescan's icon right beside it.

## List rows

Every table in the window is the same row: 32px (`--row-h`), `--rule` between rows, `--raised` on
hover, `--select` when selected, `--fs-body` for the name and `--fs-small` `--muted` for meta.

Three lists are not tables and keep their own shape: the sunburst's side list (32px rows without
rules, a 3px bar in the folder's hue under the name, a `--text` ring when selected so the hue bar
stays readable), the Folders list on the start screen (44px, name over path) and the basket's items
(name over parent path).

- Name first, flexible width; numbers in fixed columns at the end, end-aligned, tabular.
- A path that does not fit is cut from the left, so the file name stays: `TailPath` in `src/ui.tsx`
  measures the text and keeps its end after a leading ellipsis. (`direction: rtl` was tried; WebKit
  draws its ellipsis over half a letter.) Tooltips, the detail card and error lists wrap or cut at
  the right instead, because there the start of the path is what tells two items apart.
- Size bars in a table sit in their own column, 6px high, scaled to the largest sibling (not to the parent),
  so the biggest child always reads as full.
- In a table, adding to the basket is a column of its own ("Add", "In basket", or the lock), shown
  at rest: it is the reason these tables exist. In the sunburst's side list the row actions (add,
  more) appear on hover, selection or keyboard focus and take no space at rest.
- A protected item (part of macOS, the scan root) shows a lock in place of the add button and says
  "Part of macOS" in its detail card. Nothing protected can reach the basket.
- A `Shared by clones` node (decision 009) is no file: it shows the clones icon and "Shared" in
  place of the add button, its menu has Open, Reveal, Copy path and the basket item disabled, and
  its detail card and tooltip say that deleting one copy frees only its own part.
- The table header is 28px, `--fs-small`, `--muted`, with `--border` under it.

## Toolbars

A toolbar is one row of 24px or 28px controls above the content it filters: the largest files
filter (`.seg`), the search result count with "Add N to basket". It sits on `--sheet`, with no fill
and no rule of its own; the tab strip above it already divides. One primary action at most, at the
end.

## Floating surfaces

Tooltip, context menu, popover, drawer and dialog all sit on `--sheet` with `--float-shadow`. This
is the only shadow in the system, because these are the only things that float.

- Context menu items are 24px; the item under the pointer is `--accent` with `--accent-ink`, as in
  macOS. Groups are split with one `--rule`.
- A dialog dims the window with `--scrim` and is 420px wide with `--radius-window`. Cancel sits
  left of the action and takes the initial focus, so Return never deletes. A dialog that only
  informs has one primary OK, focused.
- A dialog's title is the outcome as a sentence ("leandisk is up to date", "This update couldn't be
  verified, so it wasn't installed."); the paragraph under it says what to do next. Technical detail
  from the backend goes under that in `--fs-small` `--muted` (`.dialog .detail`).
- A link out of the app (the release notes) is a `.btn.ghost` at the dialog's left edge
  (`.bt .lead`), away from the buttons that decide.
- Updates use two dialogs. The answer to a check (current, available, ready, can't update here,
  failed) and the restart confirmation, which says the scan and the basket are cleared and that
  macOS may drop Full Disk Access (ad-hoc signed builds, decision 012).
- The basket drawer covers the sheet's right side, `--drawer-w` wide; the chart behind it stays
  visible.

## Charts

Charts are the window's content, so they get the strongest colour; chrome stays grey. The full
rule is in `design/DESIGN.md` under Colour logic. In short:

1. A folder that is more than half of the folder in view is a **container**: it is drawn in
   `--container` and its children are coloured instead. This stops one folder (Users, your home)
   painting the whole chart one hue.
2. The remaining folders are **hue owners**, ranked by size at scan time. The six largest take
   `--branch-1` to `--branch-6`; the rest take `--branch-none`. A deletion never moves a hue.
3. Each level below an owner is mixed toward `--sheet` by the next step of `--depth-mix`
   (0, 24, 42, 56%).
4. A file is its owner's hue mixed toward `--file-neutral` by `--file-mix`, so files read apart
   from folders without a second palette.
5. **Smaller items** (the backend's `rest`) are `--smaller-items` hatched with `--container`, so they
   never look like a folder or a container.
6. **Shared by clones** is hatched too, in its own colour from rule 4 over that colour mixed 60%
   toward `--sheet`: it belongs to its folder like a file, and the stripes say it is no file you
   can delete. Its label ink is judged on the tone halfway between ground and stripe.
7. Text on a cell or arc is `--label-dark` or `--label-light`, whichever has the higher contrast on
   that fill.
8. `--seam` separates sunburst arcs (1px). Treemap cells are inset 1px on each side, so a 2px gap
   of the group header or the sheet shows between them.

No legends: treemap groups and the sunburst's side list name the colours directly. No gridlines,
no chart frames, no shadows on marks.

## Motion

| Token         | Value  | Use it for                                                                     |
| ------------- | ------ | ------------------------------------------------------------------------------ |
| `--dur-fast`  | 120ms  | Hover, press, row highlight, chevron turn                                      |
| `--dur-panel` | 200ms  | Drawer, popover, dialog coming in                                              |
| `--dur-zoom`  | 320ms  | Sunburst and treemap zooming in and out                                        |
| `--dur-sweep` | 1400ms | One pass of the scan bar when its end is unknown; stopped under reduced motion |
| `--ease-out`  |        | All of them                                                                    |

Nothing moves at rest. Transform and opacity only. Under `prefers-reduced-motion` every duration is
0ms and things change in place.

## Saying something went wrong

- A scan error is counted, not shown one by one: "37 folders couldn't be read" at the sidebar's
  foot, with the way out (grant Full Disk Access) one click away. It never interrupts the scan.
- A failed delete keeps the item in the basket, says why in one sentence from the error ("Operation
  not permitted. Quit Spotify, then try again.") and offers Try again and Reveal.
- An empty state says what is empty and what to do next, in one or two sentences, with the button
  that does it. No illustrations, no "Oops".
- Red text (`--negative`) is for destructive actions and failures only, never for emphasis.

## Themes

A theme is one JSON file in `design/themes/` that fills every colour role in
`design/themes/theme.schema.json`. The window sets `data-theme="<id>"` on `<html>`; with no
attribute it follows macOS (leandisk-light or leandisk-dark).

| Theme          | id               | Variant |
| -------------- | ---------------- | ------- |
| Leandisk light | `leandisk-light` | light   |
| Leandisk dark  | `leandisk-dark`  | dark    |
| Gruvbox        | `gruvbox`        | dark    |
| Nord           | `nord`           | dark    |
| Vitesse        | `vitesse`        | light   |

A theme is not a set of preferences; it is a set of numbers that pass. `design/tools/themes.mjs`
refuses a theme unless:

- `--text`, `--muted` and `--faint` clear 4.5:1 on `--sheet`, `--frame`, `--raised` and `--select`
  (`--text` also on `--active`);
- every ink on a fill (`--accent-ink`, `--primary-ink`, `--negative-ink`, each pill ink) clears
  4.5:1; `--negative` and `--positive` as text clear 4.5:1 on `--sheet`; `--pill-warning-ink`
  clears 4.5:1 on `--sheet`, `--frame` and `--raised`, where it marks unreadable folders;
  `--accent` and `--focus` clear 3:1;
- `--capacity-used` clears 3:1 on its track, and `--basket` is distinct from it (ΔE OKLab ≥ 0.08);
- every branch clears 3:1 on `--sheet`, branches are pairwise distinct (ΔE ≥ 0.08) and still
  distinct at the fourth ring (≥ 0.04), and distinct from `--branch-none`;
- a file is distinct from its folder, `--container` from `--sheet`, `--smaller-items` from
  `--container`;
- a label clears 4.5:1 on every branch at rings one to three.

To add a theme:

1. Copy the closest existing file in `design/themes/` to `<id>.json`; the id is the file name.
2. Fill every role. Credit the source palette in `credit`.
3. From `design/`, run `node tools/themes.mjs`. Fix what it reports; it writes nothing until the
   theme passes. It then rewrites the generated block of `tokens.css` and `themes/index.json`.
4. Run `node tools/build.mjs` and `node tools/shoot.mjs sunburst,treemap,list`, and look at the
   screenshots in `design/screens/<id>/`. Passing the audit does not mean it looks right.

## What this system does not have

- No gradients, no glows, no glass, no shadows on anything at rest.
- No second typeface, and no monospace outside the live scan path.
- No eyebrow labels, no numbered sections, no badges without a state behind them.
- No drag and drop into the basket; adding is a button, the context menu or ⌘⌫.
- No colour by file type: hue means "which folder", and a second meaning would collide with it.

## Changing this system

Adding a token or a theme is cheap: add it to the schema or the structure block, run the tools,
and use it. Adding a control tier, a second accent or a new kind of floating surface is not; it
changes every screen. A change that touches the whole window gets a decision record in
`docs/decisions/` first, and goes through the designer with the mockup updated in the same change.
