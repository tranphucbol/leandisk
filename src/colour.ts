// Chart colour, as docs/design-system.md (Charts) and design/DESIGN.md (Colour logic) define it.
// Every colour comes from the theme's CSS custom properties; this file only mixes them.
import type { CSSProperties } from "react";
import type { VNode } from "./tree";

export interface Palette {
  hues: string[];
  none: string;
  file: string;
  small: string;
  container: string;
  sheet: string;
  labelDark: string;
  labelLight: string;
  depth: number[];
  fileMix: number;
}

/** `_theme` is the resolved theme key; the palette is read again whenever it changes. */
export function readPalette(_theme: string): Palette {
  const css = getComputedStyle(document.documentElement);
  const v = (name: string) => css.getPropertyValue(name).trim();
  return {
    hues: [1, 2, 3, 4, 5, 6].map((i) => v(`--branch-${i}`)),
    none: v("--branch-none"),
    file: v("--file-neutral"),
    small: v("--smaller-items"),
    container: v("--container"),
    sheet: v("--sheet"),
    labelDark: v("--label-dark"),
    labelLight: v("--label-light"),
    depth: v("--depth-mix").split(",").map(Number),
    fileMix: Number(v("--file-mix")),
  };
}

/** Reads `#fff` as well as `#ffffff`: the build shortens the theme's colours where it can. */
function rgb(hex: string): [number, number, number] {
  const digits = hex.length < 7 ? hex.slice(1, 4).replace(/./g, "$&$&") : hex.slice(1, 7);
  const n = parseInt(digits, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** `a` moved toward `b` by `t` (0 keeps `a`). */
export function mix(a: string, b: string, t: number): string {
  const x = rgb(a);
  const y = rgb(b);
  return `#${x
    .map((c, i) => Math.round(c + (y[i] - c) * t))
    .map((c) => c.toString(16).padStart(2, "0"))
    .join("")}`;
}

function luminance(hex: string): number {
  const [r, g, b] = rgb(hex).map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** The label token that reads best on `fill`. */
export function inkOn(fill: string, pal: Palette): string {
  return contrast(pal.labelDark, fill) >= contrast(pal.labelLight, fill) ? pal.labelDark : pal.labelLight;
}

export function hatchSvg(pal: Palette): string {
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="6" height="6"><rect width="6" height="6" fill="${pal.small}"/>` +
    `<path d="M-1 1l2-2M0 6l6-6M5 7l2-2" stroke="${pal.container}" stroke-width="1.5"/></svg>`
  );
}

/** Smaller items: hatched, so they never read as a folder or a container. */
export function hatchStyle(pal: Palette): CSSProperties {
  return {
    backgroundColor: pal.small,
    backgroundImage: `url("data:image/svg+xml,${encodeURIComponent(hatchSvg(pal))}")`,
  };
}

/** How far the ground of a shared node's stripes is mixed toward the sheet. */
const SHARED_GROUND = 0.6;

/** Blocks shared by clones: stripes of the folder's own colour, so they belong to it yet read as no file. */
export function sharedSvg(colour: string, pal: Palette): string {
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="6" height="6"><rect width="6" height="6" fill="${mix(colour, pal.sheet, SHARED_GROUND)}"/>` +
    `<path d="M-1 1l2-2M0 6l6-6M5 7l2-2" stroke="${colour}" stroke-width="1.5"/></svg>`
  );
}

export function sharedStyle(colour: string, pal: Palette): CSSProperties {
  return {
    backgroundColor: mix(colour, pal.sheet, SHARED_GROUND),
    backgroundImage: `url("data:image/svg+xml,${encodeURIComponent(sharedSvg(colour, pal))}")`,
  };
}

/** The ink for a label on shared stripes: judged on the mid tone between ground and stripe. */
export function inkOnShared(colour: string, pal: Palette): string {
  return inkOn(mix(colour, pal.sheet, SHARED_GROUND / 2), pal);
}

// Hues are ranked by the size each folder had when the scan finished, so deleting never moves a
// colour to another folder. Sizes are remembered the first time a node is seen after a scan.
const scanSizes = new Map<number, number>();

export function forgetScanSizes() {
  scanSizes.clear();
}

function scanSize(n: VNode): number {
  let size = scanSizes.get(n.id);
  if (size === undefined) {
    size = n.size;
    scanSizes.set(n.id, size);
  }
  return size;
}

/** A folder holding more than this share of the folder in view is split into its children. */
export const CONTAINER_SHARE = 0.5;

export interface Hues {
  containers: Set<number>;
  owner: Map<number, string>;
}

export function assignHues(root: VNode, pal: Palette): Hues {
  const containers = new Set<number>();
  const limit = scanSize(root) * CONTAINER_SHARE;
  let owners = root.children ?? [];
  for (;;) {
    const big = owners.find((n) => n.kind === "dir" && n.children?.length && scanSize(n) > limit);
    if (!big) break;
    containers.add(big.id);
    owners = owners.flatMap((n) => (n === big ? (big.children ?? []) : [n]));
  }
  const ranked = [...owners].sort((a, b) => scanSize(b) - scanSize(a));
  const owner = new Map(ranked.map((n, i) => [n.id, pal.hues[i] ?? pal.none]));
  return { containers, owner };
}

/** The fill of a node in any view: its owner's hue, lightened per level below it, muted for files. */
export function colourOf(n: VNode, root: VNode, hues: Hues, pal: Palette): string {
  if (n.id === root.id || hues.containers.has(n.id)) return pal.container;
  let k = 0;
  let x: VNode | null = n;
  while (x && !hues.owner.has(x.id) && x.id !== root.id && !hues.containers.has(x.id)) {
    x = x.parent;
    k += 1;
  }
  let base = (x && hues.owner.get(x.id)) ?? pal.none;
  if (n.kind !== "dir") base = mix(base, pal.file, pal.fileMix);
  return mix(base, pal.sheet, pal.depth[Math.min(k, pal.depth.length - 1)] ?? 0);
}

/** The header tint of a treemap group: its hue pushed toward the sheet. */
/** How far a treemap group header is mixed toward the sheet, so its children stay the stronger colour. */
const GROUP_TINT_TOP = 0.72;
const GROUP_TINT_NESTED = 0.82;

export function groupTint(n: VNode, root: VNode, hues: Hues, pal: Palette, depth: number): string {
  if (hues.containers.has(n.id)) return pal.container;
  let x: VNode | null = n;
  while (x && !hues.owner.has(x.id) && x.id !== root.id) x = x.parent;
  const base = (x && hues.owner.get(x.id)) ?? pal.none;
  return mix(base, pal.sheet, depth === 1 ? GROUP_TINT_TOP : GROUP_TINT_NESTED);
}
