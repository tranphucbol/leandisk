// The only place JavaScript starts an animation. Durations and curves live in design/tokens.css;
// this file reads them, so CSS and script never disagree (docs/design-system.md, Motion).

const cache = new Map<string, string>();

function cssVar(name: string): string {
  let v = cache.get(name);
  if (v === undefined) {
    v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
    cache.set(name, v);
  }
  return v;
}

const reducedQuery = matchMedia("(prefers-reduced-motion: reduce)");
// Reduce Motion rewrites the duration tokens, so a change invalidates what was read.
reducedQuery.addEventListener("change", () => cache.clear());

/** WKWebView follows the macOS Reduce Motion setting. */
export function reduced(): boolean {
  return reducedQuery.matches;
}

/** A `--dur-*` token in milliseconds. */
export function token(name: string): number {
  const v = cssVar(name);
  const n = parseFloat(v);
  if (Number.isNaN(n)) return 0;
  return v.endsWith("ms") ? n : n * 1000;
}

/** A `--ease-*` token as a timing function string. */
export function easing(name: string): string {
  return cssVar(name) || "ease-out";
}

/** A `--shift` or `--rise` token in pixels; zero under Reduce Motion. */
export function distance(name: string): number {
  return parseFloat(cssVar(name)) || 0;
}

const running = new WeakMap<Element, Animation>();

/** Plays keyframes on `el`, finishing whatever was running on it first so nothing queues. */
export function play(
  el: Element,
  keyframes: Keyframe[],
  dur: number,
  ease = easing("--ease-smooth"),
): Animation | null {
  running.get(el)?.finish();
  if (dur <= 0) return null;
  const a = el.animate(keyframes, { duration: dur, easing: ease });
  running.set(el, a);
  a.addEventListener("finish", () => {
    if (running.get(el) === a) running.delete(el);
  });
  return a;
}

/**
 * A `requestAnimationFrame` loop over `dur` that calls `frame` with eased progress 0..1 and returns
 * a cancel function. Progress comes from the frame timestamp, never a frame count: WKWebView does
 * not promise 120 Hz.
 */
export function tween(dur: number, frame: (t: number) => void, ease: (t: number) => number = smooth): () => void {
  if (dur <= 0) {
    frame(1);
    return () => undefined;
  }
  let start: number | null = null;
  let id = requestAnimationFrame(function step(now) {
    start ??= now;
    const p = Math.min((now - start) / dur, 1);
    frame(ease(p));
    if (p < 1) id = requestAnimationFrame(step);
  });
  return () => cancelAnimationFrame(id);
}

/** The JavaScript twin of `--ease-smooth`: a critically damped spring settled to 0.2% at t = 1. */
const SETTLE = 8.4;
export function smooth(t: number): number {
  if (t >= 1) return 1;
  const u = SETTLE * t;
  return 1 - (1 + u) * Math.exp(-u);
}

let lastNav = 0;
let prevNav = 0;

/** Called by the window on every navigation, before the new view is fetched. */
export function markNav() {
  prevNav = lastNav;
  lastNav = performance.now();
}

/** False when this navigation landed within `--dur-nav` of the previous one (a held key): skip the animation. */
export function navAnimates(): boolean {
  return lastNav - prevNav >= token("--dur-nav");
}
