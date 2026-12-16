// Validates design/themes/*.json against theme.schema.json, audits each theme's numbers, and writes
// the colour custom properties into design/tokens.css between the @generated markers, plus
// design/themes/index.json (the list Settings shows). Exit code 1 when a theme fails.
// Run from anywhere: node design/tools/themes.mjs [--check]
import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const tdir = join(dir, "themes");
const schema = JSON.parse(readFileSync(join(tdir, "theme.schema.json"), "utf8"));
const check = process.argv.includes("--check");

/* ---------- a small JSON Schema walker: the subset theme.schema.json uses ---------- */
function validate(v, s, path, errs) {
  if (s.$ref) s = s.$ref.split("/").slice(1).reduce((o, k) => o[k], schema);
  if (s.enum && !s.enum.includes(v)) errs.push(`${path}: ${JSON.stringify(v)} is not one of ${s.enum.join(", ")}`);
  if (s.type === "string") {
    if (typeof v !== "string") return errs.push(`${path}: expected a string`);
    if (s.pattern && !new RegExp(s.pattern).test(v)) errs.push(`${path}: ${v} does not match ${s.pattern}`);
  }
  if (s.type === "number") {
    if (typeof v !== "number") return errs.push(`${path}: expected a number`);
    if (s.minimum != null && v < s.minimum) errs.push(`${path}: below ${s.minimum}`);
    if (s.maximum != null && v > s.maximum) errs.push(`${path}: above ${s.maximum}`);
  }
  if (s.type === "array") {
    if (!Array.isArray(v)) return errs.push(`${path}: expected an array`);
    if (s.minItems != null && v.length < s.minItems) errs.push(`${path}: needs ${s.minItems} items`);
    if (s.maxItems != null && v.length > s.maxItems) errs.push(`${path}: takes ${s.maxItems} items`);
    v.forEach((x, i) => validate(x, s.items, `${path}[${i}]`, errs));
  }
  if (s.type === "object") {
    if (typeof v !== "object" || v === null || Array.isArray(v)) return errs.push(`${path}: expected an object`);
    for (const k of s.required ?? []) if (!(k in v)) errs.push(`${path}.${k}: missing`);
    for (const [k, x] of Object.entries(v)) {
      if (s.properties?.[k]) validate(x, s.properties[k], `${path}.${k}`, errs);
      else if (s.additionalProperties === false) errs.push(`${path}.${k}: not in the schema`);
    }
  }
  return errs;
}

/* ---------- colour arithmetic ---------- */
const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const lin = c => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
const lum = h => { const [r, g, b] = rgb(h).map(lin); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const contrast = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
function oklab(h) {
  const [r, g, b] = rgb(h).map(lin);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806675291 * g + 0.1073566956 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
}
const dE = (a, b) => { const p = oklab(a), q = oklab(b); return Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]); };
// the same mix the mockup does: straight sRGB interpolation
const mix = (a, b, t) => "#" + rgb(a).map((x, i) => Math.round(x + (rgb(b)[i] - x) * t).toString(16).padStart(2, "0")).join("");
// a label inside a cell takes whichever of the theme's text and sheet reads better
const inkOn = (bg, t) => contrast(bg, t.colors.chart.labelDark) >= contrast(bg, t.colors.chart.labelLight) ? t.colors.chart.labelDark : t.colors.chart.labelLight;

/* ---------- the audit: what every theme must pass ---------- */
function audit(t) {
  const f = [], c = t.colors, S = c.surface, solid = h => h.slice(0, 7);
  const need = (ok, msg) => { if (!ok) f.push(msg); };
  const cr = (a, b, min, what) => { const v = contrast(solid(a), solid(b)); need(v >= min, `${what} ${v.toFixed(2)}:1, needs ${min}:1`); };
  for (const s of ["sheet", "frame", "raised", "select", "active"]) cr(c.ink.text, S[s], 4.5, `ink.text on surface.${s}`);
  for (const k of ["muted", "faint"]) for (const s of ["sheet", "frame", "raised", "select"]) cr(c.ink[k], S[s], 4.5, `ink.${k} on surface.${s}`);
  cr(c.action.accentInk, c.action.accent, 4.5, "accentInk on accent");
  cr(c.action.primaryInk, c.action.primary, 4.5, "primaryInk on primary");
  cr(c.action.negativeInk, c.action.negative, 4.5, "negativeInk on negative");
  cr(c.action.negative, S.sheet, 4.5, "negative as text on sheet");
  cr(c.action.positive, S.sheet, 4.5, "positive as text on sheet");
  cr(c.action.accent, S.sheet, 3, "accent on sheet (tab underline)");
  cr(c.action.focus, S.sheet, 3, "focus ring on sheet");
  cr(c.action.focus, S.frame, 3, "focus ring on frame");
  for (const k of ["neutral", "negative", "warning"]) cr(c.pill[k + "Ink"], c.pill[k + "Bg"], 4.5, `pill.${k}Ink on pill.${k}Bg`);
  // The warning ink also marks the unreadable-folders hint and its icon outside a pill.
  for (const s of ["sheet", "frame", "raised"]) cr(c.pill.warningInk, S[s], 4.5, `pill.warningInk on surface.${s}`);
  cr(c.capacity.used, c.capacity.track, 3, "capacity.used on capacity.track");
  need(dE(c.capacity.basket, c.capacity.used) >= 0.08, `capacity.basket too close to capacity.used (ΔE ${dE(c.capacity.basket, c.capacity.used).toFixed(3)})`);
  const B = c.chart.branches, d = t.chartMix.depth;
  B.forEach((h, i) => cr(h, S.sheet, 3, `chart.branches[${i}] on sheet`));
  for (let i = 0; i < 6; i++) for (let j = i + 1; j < 6; j++) {
    need(dE(B[i], B[j]) >= 0.08, `branches[${i}] and [${j}] too close (ΔE ${dE(B[i], B[j]).toFixed(3)}, needs 0.080)`);
    const a = mix(B[i], S.sheet, d[3]), b = mix(B[j], S.sheet, d[3]);
    need(dE(a, b) >= 0.04, `branches[${i}] and [${j}] too close at ring 4 (ΔE ${dE(a, b).toFixed(3)}, needs 0.040)`);
  }
  B.forEach((h, i) => need(dE(h, c.chart.other) >= 0.06, `branches[${i}] too close to chart.other (ΔE ${dE(h, c.chart.other).toFixed(3)})`));
  B.forEach((h, i) => { const fl = mix(h, c.chart.fileNeutral, t.chartMix.file); need(dE(fl, h) >= 0.04, `a file in branches[${i}] reads as a folder (ΔE ${dE(fl, h).toFixed(3)})`); });
  need(dE(c.chart.container, S.sheet) >= 0.03, "chart.container disappears into the sheet");
  need(dE(c.chart.smallerItems, c.chart.container) >= 0.02, "chart.smallerItems too close to chart.container");
  // a label in a treemap cell, at every ring
  [...B, c.chart.other].forEach((h, i) => d.slice(0, 3).forEach((m, r) => {
    const bg = mix(h, S.sheet, m); const v = contrast(bg, inkOn(bg, t));
    need(v >= 4.5, `label on ${i < 6 ? `branches[${i}]` : "other"} ring ${r + 1} ${v.toFixed(2)}:1, needs 4.5:1`);
  }));
  return f;
}

/* ---------- css ---------- */
const kebab = s => s.replace(/[A-Z]/g, m => "-" + m.toLowerCase());
const NAMES = { "action.focus": "focus", "capacity.track": "capacity-track", "capacity.used": "capacity-used", "capacity.basket": "basket",
  "chart.other": "branch-none", "chart.container": "container", "chart.fileNeutral": "file-neutral", "chart.smallerItems": "smaller-items", "chart.labelDark": "label-dark", "chart.labelLight": "label-light", "chart.seam": "seam",
  "overlay.scrim": "scrim", "overlay.shadow": "float-shadow" };
function vars(t) {
  const out = [`color-scheme: ${t.variant};`];
  for (const [g, o] of Object.entries(t.colors)) for (const [k, v] of Object.entries(o)) {
    if (k === "branches") { v.forEach((h, i) => out.push(`--branch-${i + 1}: ${h};`)); continue; }
    const name = NAMES[`${g}.${k}`] ?? (g === "pill" ? `pill-${kebab(k)}` : kebab(k));
    out.push(`--${name}: ${v};`);
  }
  out.push(`--depth-mix: ${t.chartMix.depth.join(", ")};`, `--file-mix: ${t.chartMix.file};`);
  return out;
}
const block = (sel, t) => `${sel} {\n${vars(t).map(l => "  " + l).join("\n")}\n}`;

const files = readdirSync(tdir).filter(f => f.endsWith(".json") && !["theme.schema.json", "index.json"].includes(f));
const themes = files.map(f => JSON.parse(readFileSync(join(tdir, f), "utf8")));
const order = t => (t.id === "leandisk-light" ? 0 : t.id === "leandisk-dark" ? 1 : 2);
themes.sort((a, b) => order(a) - order(b) || a.name.localeCompare(b.name));

let bad = 0;
for (const t of themes) {
  const errs = validate(t, schema, t.id ?? "?", []);
  if (!files.includes(`${t.id}.json`)) errs.push(`${t.id}: file name must be ${t.id}.json`);
  const fails = errs.length ? [] : audit(t);
  const all = [...errs, ...fails];
  console.log(`${all.length ? "FAIL" : "ok  "} ${t.id}${all.length ? "" : ` (${t.variant})`}`);
  all.forEach(e => console.log(`     ${e}`));
  bad += all.length;
}
if (bad) process.exit(1);
if (check) process.exit(0);

const light = themes.find(t => t.id === "leandisk-light"), dark = themes.find(t => t.id === "leandisk-dark");
const css = [
  "/* @generated by tools/themes.mjs from themes/*.json. Edit the JSON, then run the script. */",
  "/* No data-theme follows the system: leandisk-light, or leandisk-dark when macOS is dark. */",
  block(':root, :root[data-theme="leandisk-light"]', light),
  `@media (prefers-color-scheme: dark) {\n${block(":root:not([data-theme])", dark).replace(/^/gm, "  ")}\n}`,
  ...themes.filter(t => t !== light).map(t => block(`:root[data-theme="${t.id}"]`, t)),
  "/* @end generated */",
].join("\n");
const tp = join(dir, "tokens.css");
const tokens = readFileSync(tp, "utf8");
const re = /\/\* @generated[\s\S]*?\/\* @end generated \*\//;
if (!re.test(tokens)) throw new Error("tokens.css has no @generated block");
writeFileSync(tp, tokens.replace(re, () => css));
writeFileSync(join(tdir, "index.json"), JSON.stringify(themes.map(t => ({ id: t.id, name: t.name, variant: t.variant, file: `${t.id}.json` })), null, 2) + "\n");
console.log(`tokens.css: ${themes.length} themes written; themes/index.json updated`);
