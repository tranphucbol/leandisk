#!/usr/bin/env node
// Records one flow in a built leandisk as a clip for the evidence video: launches the binary, puts
// its window at a known place and size, records that part of the screen at 30 fps with ffmpeg
// (pointer and clicks drawn), drives the window with cliclick and System Events, and writes each
// moment's second in the clip so captions and marks are timed from the recording, not guessed.
//
//   node record_window.mjs <scene.json>
//
// Scene (paths relative to it):
//   { "app": "leandisk-after", "out": "rec", "name": "after",
//     "steps": [
//       { "wait": 1 },
//       { "moment": "settings" },
//       { "key": "cmd+," },
//       { "click": [560, 410] },
//       { "moment": "answer", "box": [210, 170, 300, 140] },
//       { "shot": "after.png" } ] }
// Coordinates are window points from the window's top-left corner, the same as CSS pixels in the
// page, so a rect read in the web inspector goes in as it is. Writes <out>/<name>.mp4,
// <out>/<name>.moments.json ({ viewport, moments: [{ name, at, box }] }) and any stills.
import { execFile, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);
const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));

const WINDOW_AT = [80, 80];
const WINDOW_SIZE = [720, 480];
const FPS = 30;
const SCREEN = "Capture screen 0:none";
const LAUNCH_TIMEOUT = 20;
const SETTLE = 1;
const TAIL = 1;
// cliclick's easing: higher glides the pointer longer, so a reviewer sees where it is going.
const POINTER_EASING = 40;
const KEY_CODES = { return: 36, escape: 53, tab: 48, space: 49, down: 125, up: 126, left: 123, right: 124 };
const MODIFIERS = { cmd: "command down", shift: "shift down", alt: "option down", ctrl: "control down" };

function fail(message) {
  console.error(`record_window: ${message}`);
  process.exit(1);
}

const osascript = (script) => run("osascript", ["-e", script]).then(({ stdout }) => stdout.trim());

async function scale() {
  const { stdout } = await run("osascript", [
    "-l",
    "JavaScript",
    "-e",
    "ObjC.import('AppKit'); $.NSScreen.mainScreen.backingScaleFactor",
  ]);
  return Number(stdout.trim());
}

async function waitForWindow(process) {
  for (let tried = 0; tried < LAUNCH_TIMEOUT * 4; tried += 1) {
    const count = await osascript(
      `tell application "System Events" to if exists process "${process}" then count windows of process "${process}"`,
    ).catch(() => "");
    if (Number(count) > 0) return;
    await sleep(0.25);
  }
  fail(`no window from process "${process}" after ${LAUNCH_TIMEOUT} s`);
}

function key(chord, process) {
  const parts = chord.split("+");
  const name = parts.pop();
  const using = parts.map((part) => MODIFIERS[part] ?? fail(`unknown modifier "${part}" in "${chord}"`));
  const press = KEY_CODES[name] !== undefined ? `key code ${KEY_CODES[name]}` : `keystroke "${name}"`;
  const suffix = using.length ? ` using {${using.join(", ")}}` : "";
  return osascript(`tell application "System Events" to tell process "${process}" to ${press}${suffix}`);
}

async function main() {
  const scenePath = process.argv[2];
  if (!scenePath || !existsSync(scenePath)) fail("usage: node record_window.mjs <scene.json>");
  const base = dirname(resolve(scenePath));
  const scene = JSON.parse(readFileSync(scenePath, "utf8"));
  const app = resolve(base, scene.app);
  if (!existsSync(app)) fail(`${app} does not exist`);
  const out = resolve(base, scene.out ?? "rec");
  mkdirSync(out, { recursive: true });
  const name = scene.name ?? "clip";
  const proc = basename(app);
  const [left, top] = scene.at ?? WINDOW_AT;
  const [width, height] = scene.size ?? WINDOW_SIZE;
  const factor = await scale();

  const child = spawn(app, [], { stdio: "ignore", env: { ...process.env, ...(scene.env ?? {}) } });
  child.on("exit", (code) => code && console.warn(`${proc} exited ${code}`));
  await waitForWindow(proc);
  await osascript(
    `tell application "System Events" to tell process "${proc}"
       set frontmost to true
       set position of window 1 to {${left}, ${top}}
       set size of window 1 to {${width}, ${height}}
     end tell`,
  );
  await sleep(SETTLE);

  const crop = [width, height, left, top].map((value) => Math.round(value * factor));
  const clip = join(out, `${name}.mp4`);
  const ffmpeg = spawn(
    "ffmpeg",
    [
      ...["-y", "-v", "error", "-f", "avfoundation", "-capture_cursor", "1", "-capture_mouse_clicks", "1"],
      ...["-pixel_format", "bgr0", "-framerate", String(FPS), "-i", SCREEN],
      ...["-vf", `crop=${crop.join(":")},format=yuv420p`, "-c:v", "libx264", "-preset", "veryfast", "-crf", "16"],
      // x264's lookahead holds frames back, so progress would trail the screen and every moment
      // would land early; zerolatency writes each frame as it arrives.
      ...["-tune", "zerolatency"],
      ...["-progress", "pipe:1", "-stats_period", "0.1", clip],
    ],
    { stdio: ["pipe", "pipe", "inherit"] },
  );
  // The clip's zero is the wall time of its first frame: the first progress report, less the
  // seconds it says were already written.
  const zero = await new Promise((done) => {
    let buffer = "";
    ffmpeg.stdout.on("data", (chunk) => {
      buffer += chunk;
      const written = /out_time_us=(\d+)/.exec(buffer);
      if (written && Number(written[1]) > 0) {
        ffmpeg.stdout.removeAllListeners("data");
        ffmpeg.stdout.resume();
        done(performance.now() / 1000 - Number(written[1]) / 1e6);
      }
    });
    ffmpeg.on("exit", (code) => fail(`ffmpeg exited ${code} before recording; grant Screen Recording`));
  });

  const moments = [];
  const screen = ([x, y]) => `${Math.round(left + x)},${Math.round(top + y)}`;
  for (const step of scene.steps ?? []) {
    if (step.wait !== undefined) await sleep(step.wait);
    else if (step.moment) {
      const at = performance.now() / 1000 - zero;
      const [x, y, w, h] = step.box ?? [];
      moments.push({ name: step.moment, at: Number(at.toFixed(2)), ...(step.box ? { box: { x, y, w, h } } : {}) });
    } else if (step.click)
      await run("cliclick", [
        "-e",
        String(POINTER_EASING),
        `m:${screen(step.click)}`,
        "w:150",
        `c:${screen(step.click)}`,
      ]);
    else if (step.move) await run("cliclick", ["-e", String(POINTER_EASING), `m:${screen(step.move)}`]);
    else if (step.key) await key(step.key, proc);
    else if (step.type) await osascript(`tell application "System Events" to keystroke ${JSON.stringify(step.type)}`);
    else if (step.shot)
      await run("screencapture", ["-x", "-o", `-R${left},${top},${width},${height}`, join(out, step.shot)]);
    else fail(`unknown step ${JSON.stringify(step)}`);
  }
  await sleep(TAIL);

  ffmpeg.removeAllListeners("exit");
  const finished = new Promise((done) => ffmpeg.on("exit", done));
  ffmpeg.stdin.end("q");
  await finished;
  child.kill();
  writeFileSync(join(out, `${name}.moments.json`), `${JSON.stringify({ viewport: width, moments }, null, 2)}\n`);
  console.log(`${clip}\n${join(out, `${name}.moments.json`)}`);
  for (const moment of moments) console.log(`  ${moment.at.toFixed(2)} s  ${moment.name}`);
}

await main();
