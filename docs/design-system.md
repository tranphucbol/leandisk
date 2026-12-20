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
2. **A control is sized by the strip it sits in.** Every bar and row holds 24px controls; the list
   row is 28px. Nothing taller goes in the title bar, the head or the footer (see Control tiers).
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

| Token          | Size | Use it for                                                                      | Not for                            |
| -------------- | ---- | ------------------------------------------------------------------------------- | ---------------------------------- |
| `--fs-title`   | 15px | The folder's figure in the head, a centred screen's name, the palette's field   | Anything repeated per row          |
| `--fs-figure`  | 20px | The one number that answers a screen: bytes read while scanning, basket, freed  | A second number on the same screen |
| `--fs-section` | 13px | Panel and dialog headings, set strong                                           | Row names                          |
| `--fs-body`    | 13px | Rows, buttons, menus, fields                                                    |                                    |
| `--fs-small`   | 11px | The status line, paths, meta beside a name, tooltip detail, the head's sub line | Anything a user must act on alone  |
| `--fs-tiny`    | 11px | Shortcut hints, pills                                                           | Running text; nothing is smaller   |

- Weights: `--weight-regular` for text, `--weight-medium` for buttons and names,
  `--weight-strong` for the source button, the head's figure and headings. No bold inside sentences.
- `--lh-body` (18px) for every 13px line.
- Numbers that align in a column use tabular figures (`.num`, `font-variant-numeric:
tabular-nums`) and are end-aligned.
- `--font-mono` is for one thing: the live path in scan progress, where a proportional face would
  make the line jitter as paths change. Paths elsewhere use the text face.
- Sentence case everywhere. No uppercase letter-spaced labels.

## Space

A 4px base: `--s1` 4, `--s2` 8, `--s3` 12, `--s4` 16, `--s5` 20, `--s6` 24, `--s8` 32.

- `--pad` (12px) is the column's side inset: the head, the ribbon and the treemap sit 12px in from
  the window's edges. `--gap` (12px) is the gap between components. One edge everywhere.
- Inside a component, gaps are `--s1` to `--s3`. Between components, `--s4` and up.
- A margin that is not one of these tokens is a bug, not a tweak.

## Shell

| Token          | Value | What it is                                                                                                                                     |
| -------------- | ----- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| `--titlebar-h` | 38px  | Overlay title bar: the source button, the crumbs, search, the update and warning glyphs. The whole strip is the drag region; controls opt out. |
| `--lights-w`   | 78px  | Room the traffic lights take at the title bar's left (`trafficLightPosition` in `tauri.conf.json`).                                            |
| `--head-h`     | 32px  | The folder's figure on the left, Largest files and the three views on the right                                                                |
| `--ribbon-h`   | 6px   | The ribbon: the current folder's children at their share                                                                                       |
| `--footer-h`   | 36px  | The status line on the left, the basket and the Settings gear on the right; always there, so filling the basket never moves the list           |

The window is one column on `--sheet`, top to bottom: title bar, head, ribbon, content, footer
(decision 014). No sidebar, no frame around a sheet, no drawer. The window opens at 720×480 and is
never smaller than 520×380. Under 600px wide the crumbs keep only their ends (`/ …`), the search
narrows, and the source's free space, the Largest files toggle, search results' path column and the
footer's "free after" give way; the ⌘K palette still reaches all of them.

## Control tiers

| Tier      | Token          | Height | What lives in it                                                                    |
| --------- | -------------- | ------ | ----------------------------------------------------------------------------------- |
| Control   | `--control-h`  | 24px   | Buttons, the search field, icon buttons, the source button, view switch, row basket |
| Small     | (22px)         | 22px   | `.btn.sm` in the footer and the panels                                              |
| List row  | `--row-h`      | 28px   | Every list row: list view, largest files, search, palette, the start screen places  |
| Head      | `--head-h`     | 32px   | The folder's figure, Largest files, the view switch                                 |
| Footer    | `--footer-h`   | 36px   | Status line, basket count and size, Review, Settings gear                           |
| Title bar | `--titlebar-h` | 38px   | Source, crumbs, search, update and warning glyphs                                   |

A 28px row holds a 24px control with 2px air; anything taller would touch its neighbours.

## Radius

`--radius-window` 12, `--radius-sheet` 12, `--radius-card` 8 (floating surfaces, Review cards,
notices), `--radius-control` 6 (buttons, fields), `--radius-chip` 4 (pills, keyboard hints). A
nested shape takes a smaller radius than the shape that holds it. No pill-shaped buttons.

## Surfaces and ink

Surfaces step by tone, never by a shadow.

| Token       | Use it for                                                               |
| ----------- | ------------------------------------------------------------------------ |
| `--frame`   | Nothing in the window since decision 014; kept for themes and the mockup |
| `--sheet`   | The working surface, and every floating surface                          |
| `--raised`  | Row hover, notices, Review's projection card                             |
| `--active`  | Pressed buttons                                                          |
| `--select`  | The selected row                                                         |
| `--border`  | The one outline a button or field has                                    |
| `--rule`    | Between rows; lighter than `--border`                                    |
| `--control` | Button outlines                                                          |

Ink has three tiers. Every one clears 4.5:1 on `--sheet`, `--frame`, `--raised` and `--select` in
every theme, so any of them can carry text on any surface.

| Token     | Use it for                                                      |
| --------- | --------------------------------------------------------------- |
| `--text`  | Names, sizes, headings, button labels                           |
| `--muted` | Meta: counts, paths, table headers, inactive tabs, icon buttons |
| `--faint` | Shortcut hints, the third line of a tooltip                     |

Action colours:

| Token        | Use it for                                                                                        | Ink on it        |
| ------------ | ------------------------------------------------------------------------------------------------- | ---------------- |
| `--accent`   | A menu item under the pointer, the scan's progress in the ribbon, a basket tick, the update glyph | `--accent-ink`   |
| `--primary`  | The one primary button on a screen (Scan, Move to Trash, Done)                                    | `--primary-ink`  |
| `--negative` | Text of a destructive button; fill only on Delete permanently in its dialog                       | `--negative-ink` |
| `--positive` | Text for something that worked ("34.8 GB freed")                                                  |                  |
| `--focus`    | The keyboard focus ring, 2px outline                                                              |                  |
| `--basket`   | The basket's share on a capacity bar and in the ribbon, the basket glyph in the footer            |                  |

Pills come in three pairs, each a background with its own ink: `--pill-neutral-*` (Read only,
Reading), `--pill-warning-*` (unreadable folders), `--pill-negative-*` (a failed delete). A pill
shows a state the app tracks; it is never a label for flavour.

Capacity bars use `--capacity-track` for the whole volume, `--capacity-used` for the space the
volume uses itself (`Volume.used`, what `df` prints), `--capacity-used` mixed 40% into the track
for what the other volumes of its APFS container use (they share its free space), and `--basket`
for the part the basket would free, at the end of the volume's own part. Every bar is the one
`Capacity` component in `src/ui.tsx`.

## Controls and their states

| Control            | Rest                                    | Hover                                      | Pressed or current                        | Disabled                      |
| ------------------ | --------------------------------------- | ------------------------------------------ | ----------------------------------------- | ----------------------------- |
| `.btn`             | `--sheet`, `--border` outline, `--text` | `--raised`                                 | `--active`                                | 45% opacity                   |
| `.btn.ghost`       | no fill, `--muted` text                 | `--raised`, `--text`                       | `--active`                                | 45% opacity                   |
| `.btn.primary`     | `--primary` fill, `--primary-ink`       | fill brightened 15%                        |                                           | 45% opacity                   |
| `.btn.danger`      | as `.btn`, `--negative` text            | `--raised`                                 | `--active`                                | 45% opacity                   |
| `.btn.danger-fill` | `--negative` fill, `--negative-ink`     |                                            |                                           |                               |
| `.ibtn` (icon)     | `--muted` glyph, 24×24                  | `--text` 6% over the sheet, glyph `--text` |                                           | 40% opacity                   |
| `.source`          | `--text` strong, free space `--muted`   | `--text` 6% over the sheet                 | open: as hover                            |                               |
| `.vsw` (views)     | `--faint` glyphs, 24×24                 | glyph `--text`                             | pressed: `--text` glyph on `--text` 7%    |                               |
| `.tog`             | `--muted`, `--fs-small`                 | `--text` 6%, `--text`                      | pressed: `--select`                       | 40% opacity while searching   |
| `.seg`             | `--text` 5% track, `--muted` labels     |                                            | pressed: `--sheet` with a `--border` ring |                               |
| `.rb` (row basket) | hidden; `+` on row hover or selection   | `--text` 8% over the row, glyph `--text`   | in basket: `--accent` tick, always shown  | locked: lock glyph, no button |

Hover tints (`--text` at 5 to 8% over whatever is underneath) are mixed in CSS, not tokens, so they
follow every theme without a role of their own.

- Every icon-only control has an `aria-label`. Every control shows `--focus` when focused from the
  keyboard (`:focus-visible`), never on click.
- A button names what it does: "Move to Trash", "Delete permanently…", "Scan a folder…". An
  ellipsis means a dialog or a picker follows.
- A field keeps its visible label; the search field's label is its magnifier and placeholder,
  nothing else.
- An update is the window's one piece of news, a glyph in the title bar: a download arrow while one
  is available, the percentage while it downloads, a restart arrow once it is ready. It is absent
  otherwise: no "Up to date", no badge. Its glyph is the accent.
- Unreadable folders and missing Full Disk Access are a `--pill-warning-ink` warning glyph in the
  title bar that opens the Full Disk Access popover; never a banner.

## List rows

Every list in the window is the same row: 28px (`--row-h`), no rules between rows, `--raised` on
hover, `--select` when selected, radius `--radius-control`, `--fs-body` for the name.

- Name first, flexible width; then a share bar (4px, in the folder's hue, scaled to the largest
  sibling so the biggest child always reads as full), the size end-aligned and tabular, and the
  row's basket control.
- The basket control (`RowBasket`) takes no space at rest: `+` shows on hover, selection or keyboard
  focus; once in the basket it stays as an `--accent` tick. `⌘⌫` and the context menu do the same.
- A path that does not fit is cut from the left, so the file name stays: `TailPath` in `src/ui.tsx`
  measures the text and keeps its end after a leading ellipsis. (`direction: rtl` was tried; WebKit
  draws its ellipsis over half a letter.) Tooltips and error lists wrap or cut at the right
  instead, because there the start of the path is what tells two items apart.
- A protected item (part of macOS, the scan root) shows a lock in place of the basket control.
  Nothing protected can reach the basket.
- A `Shared by clones` node (decision 009) is no file: it shows the clones icon in place of the
  basket control, its menu has Open, Reveal, Copy path and the basket item disabled, and its tooltip
  says that deleting one copy frees only its own part.
- No table headers: the columns are name, bar, size, and the bar says what the size means.
- The start screen's volume rows are 40px: icon, name, capacity bar, free space.

## Toolbars

The head is the only toolbar: the folder's figure (or the largest files filter `.seg`, or the
search result count with "Add N") on the left, Largest files and the view switch on the right. No
fill and no rule of its own; one primary action at most, and it lives in the footer.

## Floating surfaces

Tooltip, context menu, source menu, palette, popover and dialog all sit on `--sheet` with
`--float-shadow`. This
is the only shadow in the system, because these are the only things that float.

- Context menu items are 24px; the item under the pointer is `--accent` with `--accent-ink`, as in
  macOS. Groups are split with one `--rule`.
- A dialog dims the window with `--scrim` and is at most 400px wide with `--radius-window`. Cancel sits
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
- The ⌘K palette sits under the title bar, at most 440px wide, on no scrim: a field and up to eight
  28px rows, each with its group in `--faint`, its name and its shortcut.
- The source menu drops from the source button; the Full Disk Access popover drops from the
  warning glyph at the title bar's right.
- Review and Done do not float: they take the content's place and the footer stays (`.panel`).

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

No legends: treemap groups and the list name the colours directly. No gridlines, no chart frames,
no shadows on marks. The ribbon is a chart too: segments narrower than 3px fold into the
smaller-items segment at its end, and what is in the basket is drawn in `--basket`.

## Motion

Motion is only for where something went or came from (decision 014). Frequent actions do not move:
selection, hover, keyboard travel through rows, adding to the basket.

| Token           | Value  | Use it for                                                                       |
| --------------- | ------ | -------------------------------------------------------------------------------- |
| `--dur-fade`    | 100ms  | The basket count changing; a folder's crossfade under Reduce Motion              |
| `--dur-fast`    | 120ms  | Hover colour, chevron turn, the basket tick; never selection                     |
| `--dur-exit`    | 140ms  | Anything leaving                                                                 |
| `--dur-panel`   | 180ms  | Palette, popover, dialog, source menu, Review and Done coming in                 |
| `--dur-nav`     | 240ms  | The list sliding into or out of a folder; a navigation closer than this skips it |
| `--dur-zoom`    | 280ms  | Ribbon, treemap and sunburst zooming; bars re-proportioning                      |
| `--dur-sweep`   | 1400ms | One pass of the scan sweep when its end is unknown, linear                       |
| `--shift`       | 12px   | How far the list slides, toward the side it came from                            |
| `--rise`        | 4px    | How far a palette, popover or dialog drops in                                    |
| `--ease-smooth` |        | Everything that arrives: SwiftUI `.smooth` as `linear()`, cubic fallback         |
| `--ease-exit`   |        | Everything that leaves                                                           |

- Transform and opacity only, on the compositor. No `will-change` in the stylesheet, no animated
  `backdrop-filter`, nothing animating during a live resize (`.win.resizing`).
- Every animation can be interrupted: a new one on the same element finishes the old one first
  (`play` in `src/motion.ts`), and input is never blocked while something moves.
- Hand-rolled: CSS transitions, the Web Animations API and `requestAnimationFrame` by timestamp
  (`src/motion.ts`). No animation library, no View Transitions.
- Under `prefers-reduced-motion` nothing travels: `--shift` and `--rise` are 0, a folder change is
  a `--dur-fade` crossfade and a zoom a `--dur-fast` crossfade, and the scan sweep stands still.

## The menu bar item

The status item is a template image, so macOS paints it in the menu bar's own ink in every
appearance; a colour in it would never show. `src-tauri/icons/menubar.png` (18×18) and
`menubar@2x.png` (36×36) are a ring with a gap at the top right, drawn by `design/tools/menubar.mjs`;
`menubar-low*.png` close the ring and add a centre dot for low space, so the warning is a shape.
Its title is the startup volume's free space in three to five characters ("78G", "1.2T", "512M"),
or nothing when the user picks Icon Only. Its menu is native: no popover, no webview.

## Saying something went wrong

- A scan error is counted, not shown one by one: "37 items couldn't be read" under the scan's
  figure and as the warning glyph afterwards, with the way out (grant Full Disk Access) one click
  away. It never interrupts the scan.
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
