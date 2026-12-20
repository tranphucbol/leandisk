# UI evidence video

A change a reviewer must see gets a short subtitled video built from the running app: a clip for a
chain of actions, a still for a state, a text slide for what was not captured. The reviewer should
understand the change from the GIF alone, without running anything.

Look at the screen yourself first (`references/running.md`). The video proves what you saw; it does
not replace looking.

## 1. Plan before you capture

Write one sentence the reviewer should take away, then one line per slide. Keep it to six slides;
more than ten means the change needs splitting, not a longer video. The plan stays in `$TMPDIR`.

When the change fixes a flow, record the same steps on the base commit too, so the video shows
before and after:

```sh
E=$(mktemp -d "$TMPDIR/evidence.XXXX")
export PATH="$HOME/.cargo/bin:$PATH"
bun run tauri build --debug --no-bundle && cp src-tauri/target/debug/leandisk "$E/leandisk-after"
git stash
bun run tauri build --debug --no-bundle && cp src-tauri/target/debug/leandisk "$E/leandisk-before"
git stash pop
```

Copy the binaries under new names: the recorder finds the window by process name, and an installed
`/Applications/leandisk.app` that is running would answer to `leandisk`.

## 2. Capture

`scripts/record_window.mjs` launches a binary, places its window, records it at 30 fps while it
plays the steps, and writes `<out>/<name>.mp4` and `<name>.moments.json`:

```sh
node .agents/skills/local-testing/scripts/record_window.mjs "$E/after.json"
```

```json
{
  "app": "leandisk-after",
  "out": "rec",
  "name": "after",
  "size": [720, 660],
  "steps": [
    { "move": [560, 560] },
    { "wait": 1 },
    { "moment": "start" },
    { "click": [700, 642] },
    { "wait": 0.8 },
    { "moment": "settings", "box": [488, 449, 76, 22] },
    { "wait": 1.2 },
    { "click": [525, 460] },
    { "moment": "clicked" },
    { "wait": 2.5 },
    { "shot": "after.png" },
    { "wait": 0.5 }
  ]
}
```

- Paths are relative to the scene file. Coordinates are window points, which are the CSS pixels
  the manifest uses, so a box measured in the web inspector works as it is.
- Steps: `wait` (seconds), `move` and `click` (`[x, y]`), `key` (`"cmd+,"`, `"return"`,
  `"escape"`), `type` (text), `shot` (a still of the window), `moment` (a name and an optional
  `box` to highlight; its time in the clip goes to `moments.json`).
- Pick a `size` that shows the whole change. At 720x480 the Settings sheet hides its Updates
  section; 720x660 shows it.
- It needs `ffmpeg`, `cliclick` (`brew install ffmpeg cliclick`), and Screen Recording and
  Accessibility permission for the terminal. It records the main display.
- Leave a second of quiet at the start and at the end; the recorder adds one at the end.

Open the stills and scrub the clip before going on. A moment lands when the action is sent; the
screen answers a few frames later, so a mark on what appears goes at the frame where it shows. Find
that frame with:

```sh
ffmpeg -i rec/after.mp4 -vf "select='gt(scene,0.003)',showinfo" -f null - 2>&1 | grep -o 'pts_time:[0-9.]*'
```

## 3. Slides

- One point per slide, built on one picture.
- A highlight box in the one accent colour means "this changed"; its label sits on the thing, in
  plain words.
- No bullet lists or status tables, and never caption what the picture already shows.
- Show the outcome of each goal: done, failed or not checked. A visible change you did not capture
  gets a text slide saying so.
- Never draw a screen you did not capture, never use a mockup, never invent a number.

## 4. Subtitles

One line of about ten words (the script refuses more than fourteen), saying what it means rather
than naming the control. A clip gets one caption per step, timed from `moments.json`.

## 5. Render

```json
{
  "out": "out",
  "slides": [
    {
      "clip": "rec/before.mp4",
      "viewport": 720,
      "captions": [
        { "from": 0, "to": 2.44, "text": "Before the fix: open Settings" },
        { "from": 2.44, "to": 4.1, "text": "Click Check Now" },
        { "from": 4.1, "text": "Nothing appears: the answer opened behind Settings" }
      ],
      "marks": [{ "at": 2.44, "for": 1.6, "x": 488, "y": 449, "w": 76, "h": 22, "label": "Check Now" }]
    },
    {
      "image": "after.png",
      "viewport": 720,
      "subtitle": "The answer shows on top of Settings",
      "highlight": [{ "x": 159, "y": 70, "w": 401, "h": 121, "label": "answer" }]
    },
    { "text": "Recorded on a development build", "subtitle": "Release answers were not captured" }
  ]
}
```

```sh
node .agents/skills/local-testing/scripts/evidence_video.mjs "$E/evidence.json"
```

It needs `ffmpeg` and Chrome (`CHROME` overrides the path). A slide holds at least two seconds and
one second per three words of subtitle; `hold` lengthens it, `speed` changes a clip's pace. `out/`
gets `evidence.mp4`, `evidence.gif`, one `check-NN.png` per slide and `holds.txt`.

## 6. Verify

The script measures each hold from the encoded file and exits 1 on one that is too short, and it
refuses a clip with no continuous motion as a slideshow. Then open every `check-NN.png`: the mark
sits on the thing, the subtitle reads, nothing is cut off. If the render cannot work, say so and
attach the stills instead.

## 7. Attach

The GIF goes inline in the pull request and the MP4 as a link. Delete the binaries, clips and
scratch files; nothing from this lands in the change.
