import {
  useLayoutEffect,
  useMemo,
  useRef,
  type CSSProperties,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
} from "react";
import type { FileRow } from "./api";
import {
  CONTAINER_SHARE,
  colourOf,
  groupTint,
  hatchStyle,
  hatchSvg,
  inkOn,
  inkOnShared,
  sharedStyle,
  sharedSvg,
} from "./colour";
import { plural, sizeParts } from "./format";
import { distance, easing, navAnimates, play, reduced, token, tween } from "./motion";
import { useBox, type Ctx } from "./store";
import { SHARED_NOTE, lockNote, parentPath, squarify, tilde, toItem, type Item, type Rect, type VNode } from "./tree";
import { Icon, Marked, Size, TailPath } from "./ui";

const at = (e: ReactMouseEvent) => ({ x: e.clientX, y: e.clientY });

const kindIcon = (kind: string) => (kind === "dir" ? "folder" : kind === "shared" ? "clones" : "file");

/** A fill for any node: stripes for clone blocks, the plain colour for the rest. */
function paint(n: VNode, colour: string, ctx: Ctx) {
  return n.kind === "shared" ? sharedStyle(colour, ctx.pal) : { background: colour };
}

function pointer(ctx: Ctx, item: Item) {
  return {
    onMouseMove: (e: ReactMouseEvent) => ctx.hover(item, at(e)),
    onMouseLeave: () => ctx.hover(null),
    onContextMenu: (e: ReactMouseEvent) => {
      e.preventDefault();
      ctx.menu(item, at(e));
    },
  };
}

const zoomable = (n: { kind: string; childCount: number }) => n.kind === "dir" && n.childCount > 0;

/** How a view changed root: into a child it drew, back out to a parent that draws the old root, or neither. */
type Travel<G> = { kind: "in"; from: G } | { kind: "out"; to: G } | { kind: "jump" } | null;

/**
 * Remembers what a view drew last, keyed by node id, and on a new root works out where the new root
 * came from. `null` means the new root is shown at rest: a held key.
 * A running animation outlives redraws of the same root, which every mouse move over a chart causes:
 * stopping it there would leave the view half way.
 */
function useTravel<G>(rootId: number, drawn: Map<number, G>, run: (t: Travel<G>) => void | (() => void)) {
  const last = useRef<{ root: number; drawn: Map<number, G> } | null>(null);
  const stop = useRef<(() => void) | void>(undefined);
  const runRef = useRef(run);
  useLayoutEffect(() => {
    runRef.current = run;
  });
  useLayoutEffect(() => {
    const prev = last.current;
    last.current = { root: rootId, drawn };
    if (!prev || prev.root === rootId) return;
    stop.current?.();
    if (!navAnimates()) {
      stop.current = runRef.current(null);
      return;
    }
    const from = prev.drawn.get(rootId);
    const to = drawn.get(prev.root);
    stop.current = runRef.current(
      from !== undefined ? { kind: "in", from } : to !== undefined ? { kind: "out", to } : { kind: "jump" },
    );
  }, [rootId, drawn]);
  useLayoutEffect(() => () => stop.current?.(), []);
}

function crossfade(el: Element | null, dur: number) {
  if (el) play(el, [{ opacity: 0 }, { opacity: 1 }], dur);
}

/** A row's basket control: `+` while hovered or selected, a tick once in, a lock for what never goes in. */
export function RowBasket({ ctx, item }: { ctx: Ctx; item: Item }) {
  if (item.kind === "shared")
    return (
      <span className="rb lock" title={SHARED_NOTE} role="img" aria-label="Shared by clones, cannot be deleted alone">
        <Icon name="clones" size={14} />
      </span>
    );
  if (ctx.locked(item.path)) {
    const note = lockNote(item.path, ctx.home);
    return (
      <span className="rb lock" title={note} role="img" aria-label={note}>
        <Icon name="lock" size={14} />
      </span>
    );
  }
  const by = ctx.covered(item.path);
  const inside = by !== undefined && by.id !== item.id;
  return (
    <button
      className={by ? "rb in" : "rb"}
      disabled={inside}
      aria-label={by ? `Remove ${item.name} from basket` : `Add ${item.name} to basket`}
      title={inside ? `In basket with ${by.name}` : by ? "Remove from basket (⌘⌫)" : "Add to basket (⌘⌫)"}
      onClick={(e) => {
        e.stopPropagation();
        ctx.toggle(item);
      }}
    >
      <Icon name={by ? "check" : "plus"} size={14} />
    </button>
  );
}

/* ---------- ribbon ---------- */

/** A child narrower than this folds into the smaller-items segment at the ribbon's end. */
const MIN_RIBBON_PX = 3;

interface Seg {
  key: string;
  f0: number;
  f1: number;
  node: VNode | null;
  style: CSSProperties;
}

/**
 * The signature strip: the current folder's children side by side at their share of it, in branch
 * hues, the basket's share in `--basket`. Segments are placed with transforms, so a change of size
 * re-proportions on the compositor, and a change of folder zooms the strip from the segment it came from.
 */
export function Ribbon({ ctx, tree }: { ctx: Ctx; tree: VNode }) {
  const [ref, box] = useBox<HTMLDivElement>();
  const inner = useRef<HTMLDivElement>(null);
  const segs = useMemo(() => {
    const out: Seg[] = [];
    const total = tree.size;
    if (total <= 0 || box.w <= 0) return out;
    let f = 0;
    let small = tree.rest?.size ?? 0;
    for (const c of tree.children ?? []) {
      const share = c.size / total;
      if (share * box.w < MIN_RIBBON_PX) {
        small += c.size;
        continue;
      }
      const colour = ctx.hues ? colourOf(c, tree, ctx.hues, ctx.pal) : ctx.pal.none;
      const inBasket = ctx.covered(c.path) !== undefined;
      out.push({
        key: String(c.id),
        f0: f,
        f1: f + share,
        node: c,
        style: { background: inBasket ? "var(--basket)" : colour },
      });
      f += share;
    }
    if (small > 0) out.push({ key: "rest", f0: f, f1: Math.min(f + small / total, 1), node: null, style: {} });
    return out;
  }, [tree, box.w, ctx]);
  const spans = useMemo(
    () => new Map(segs.flatMap((s) => (s.node ? [[s.node.id, [s.f0, s.f1] as const]] : []))),
    [segs],
  );

  useTravel(tree.id, spans, (t) => {
    const el = inner.current;
    if (!el || !t) return;
    if (t.kind === "jump" || reduced()) return crossfade(el, token("--dur-nav"));
    const [a, b] = t.kind === "in" ? t.from : t.to;
    const from =
      t.kind === "in"
        ? `translateX(${a * 100}%) scaleX(${Math.max(b - a, 0.001)})`
        : `scaleX(${1 / Math.max(b - a, 0.001)}) translateX(${-a * 100}%)`;
    play(el, [{ transform: from }, { transform: "none" }], token("--dur-zoom"));
  });

  return (
    <div className="ribbon" ref={ref} role="img" aria-label={`Share of each item in ${tree.name}`}>
      <div className="ribbon-in" ref={inner}>
        {segs.map((s) => {
          const item = s.node ? toItem(s.node) : null;
          const sel = s.node && (ctx.sel?.id === s.node.id || ctx.hoverId === s.node.id);
          return (
            <i
              key={s.key}
              className={s.node ? (sel ? "seg-r hl" : "seg-r") : "seg-r rest"}
              style={{ ...s.style, transform: `translateX(${s.f0 * 100}%) scaleX(${s.f1 - s.f0})` }}
              onClick={s.node && item ? () => (zoomable(s.node!) ? ctx.zoom(s.node!.id) : ctx.select(item)) : undefined}
              {...(item ? pointer(ctx, item) : {})}
            />
          );
        })}
      </div>
    </div>
  );
}

/* ---------- sunburst ---------- */

const RINGS = 4;
const R0 = 92;
const RW = 42;
const W = 548;
/** Percent: a non-empty item never draws as nothing. */
export const MIN_BAR = 0.6;
/** Characters that fit inside the sunburst's centre circle. */
const CENTRE_NAME_MAX = 18;
const CENTRE_UP_MAX = 16;
/** A treemap cell smaller than this shows no label. */
const LABEL_MIN_W = 64;
const LABEL_MIN_H = 34;
const MIN_SPAN = 0.004;
const TAU = Math.PI * 2;

function arcPath(a0: number, a1: number, r0: number, r1: number): string {
  const c = W / 2;
  const span = Math.min(Math.max(a1 - a0, 0), TAU - 1e-4);
  const b = a0 + span;
  const p = (r: number, a: number) => `${(c + r * Math.sin(a)).toFixed(2)} ${(c - r * Math.cos(a)).toFixed(2)}`;
  const large = span > Math.PI ? 1 : 0;
  return `M${p(r1, a0)}A${r1} ${r1} 0 ${large} 1 ${p(r1, b)}L${p(r0, b)}A${r0} ${r0} 0 ${large} 0 ${p(r0, a0)}Z`;
}

function trim(s: string, n: number) {
  return s.length > n ? `${s.slice(0, n - 1)}…` : s;
}

interface Arc {
  key: string;
  a0: number;
  a1: number;
  ring: number;
  node: VNode | null;
  fill: string;
}

function restPath(g: Arc): string {
  const r0 = R0 + (g.ring - 1) * RW;
  return arcPath(g.a0, g.a1, r0, r0 + RW);
}

const clampAngle = (a: number) => Math.min(Math.max(a, 0), TAU);
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export function SunburstView({ ctx, tree, parent }: { ctx: Ctx; tree: VNode; parent: string | null }) {
  const [ref, box] = useBox<HTMLDivElement>();
  const size = Math.max(0, Math.min(box.h, box.w));
  const paths = useRef(new Map<string, SVGPathElement>());
  const group = useRef<SVGGElement>(null);
  const label = useRef<SVGGElement>(null);

  const { arcs, patterns } = useMemo(() => {
    const arcs: Arc[] = [];
    const patterns: ReactNode[] = [];
    const walk = (n: VNode, a0: number, a1: number, ring: number) => {
      if (n.size <= 0) return;
      let a = a0;
      for (const c of n.children ?? []) {
        const span = ((a1 - a0) * c.size) / n.size;
        if (span >= MIN_SPAN) {
          const colour = ctx.hues ? colourOf(c, tree, ctx.hues, ctx.pal) : ctx.pal.none;
          if (c.kind === "shared")
            patterns.push(
              <pattern key={c.id} id={`shared-${c.id}`} width="6" height="6" patternUnits="userSpaceOnUse">
                <image
                  href={`data:image/svg+xml,${encodeURIComponent(sharedSvg(colour, ctx.pal))}`}
                  width="6"
                  height="6"
                />
              </pattern>,
            );
          arcs.push({
            key: String(c.id),
            a0: a,
            a1: a + span,
            ring,
            node: c,
            fill: c.kind === "shared" ? `url(#shared-${c.id})` : colour,
          });
          if (ring < RINGS) walk(c, a, a + span, ring + 1);
        }
        a += span;
      }
      if (n.rest && n.rest.size > 0) {
        const span = ((a1 - a0) * n.rest.size) / n.size;
        if (span >= MIN_SPAN)
          arcs.push({ key: `r${n.id}`, a0: a, a1: a + span, ring, node: null, fill: "url(#hatch)" });
      }
    };
    walk(tree, 0, TAU, 1);
    return { arcs, patterns };
  }, [tree, ctx.hues, ctx.pal]);

  const drawn = useMemo(() => new Map(arcs.flatMap((g) => (g.node ? [[g.node.id, g] as const] : []))), [arcs]);

  const shown = useRef(arcs);
  useLayoutEffect(() => {
    shown.current = arcs;
  }, [arcs]);

  useTravel(tree.id, drawn, (t) => {
    if (!t || t.kind === "jump" || reduced()) {
      // A zoom stopped half way leaves its last frame on the arcs this root shares with the one before.
      for (const g of arcs) paths.current.get(g.key)?.setAttribute("d", restPath(g));
      if (t) crossfade(group.current, token("--dur-zoom"));
      return;
    }
    const z = t.kind === "in" ? t.from : t.to;
    const span = Math.max(z.a1 - z.a0, 1e-4);
    // The d3 zoomable sunburst: angles map from the clicked arc's span to the full circle, and rings
    // shift by the arc's depth, so the new centre grows out of the arc that was clicked.
    const draw = (p: number) => {
      for (const g of shown.current) {
        const el = paths.current.get(g.key);
        if (!el) continue;
        const r0 = R0 + (g.ring - 1) * RW;
        let a0: number, a1: number, shift: number;
        if (t.kind === "in") {
          a0 = lerp(z.a0 + (g.a0 / TAU) * span, g.a0, p);
          a1 = lerp(z.a0 + (g.a1 / TAU) * span, g.a1, p);
          shift = z.ring * RW * (1 - p);
        } else {
          a0 = lerp(clampAngle(((g.a0 - z.a0) * TAU) / span), g.a0, p);
          a1 = lerp(clampAngle(((g.a1 - z.a0) * TAU) / span), g.a1, p);
          shift = -z.ring * RW * (1 - p);
        }
        el.setAttribute("d", arcPath(a0, a1, Math.max(r0 + shift, R0), Math.max(r0 + RW + shift, R0)));
      }
    };
    if (label.current) play(label.current, [{ opacity: 0 }, { opacity: 1 }], token("--dur-zoom"));
    return tween(token("--dur-zoom"), draw);
  });

  const [v, u] = sizeParts(tree.size);
  const c = W / 2;
  return (
    <div className="chart" ref={ref}>
      <svg width={size} height={size} viewBox={`0 0 ${W} ${W}`} role="img" aria-label={`Sunburst of ${tree.name}`}>
        <defs>
          <pattern id="hatch" width="6" height="6" patternUnits="userSpaceOnUse">
            <image href={`data:image/svg+xml,${encodeURIComponent(hatchSvg(ctx.pal))}`} width="6" height="6" />
          </pattern>
          {patterns}
        </defs>
        <g ref={group}>
          {arcs.map((g) => {
            const n = g.node;
            const item = n ? toItem(n) : null;
            return (
              <path
                key={g.key}
                ref={(el) => {
                  if (el) paths.current.set(g.key, el);
                  else paths.current.delete(g.key);
                }}
                className={n && (ctx.hoverId === n.id || ctx.sel?.id === n.id) ? "arc hl" : "arc"}
                d={restPath(g)}
                fill={g.fill}
                onClick={n && item ? () => (zoomable(n) ? ctx.zoom(n.id) : ctx.select(item)) : undefined}
                {...(item ? pointer(ctx, item) : {})}
              />
            );
          })}
        </g>
        <circle
          className={parent ? "centre-hit up" : "centre-hit"}
          cx={c}
          cy={c}
          r={R0 - 3}
          onClick={parent ? ctx.up : undefined}
        >
          {parent ? <title>Up to {parent}</title> : null}
        </circle>
        <g ref={label} pointerEvents="none" textAnchor="middle">
          <text x={c} y={c - 14} className="sb-name">
            {trim(tree.name, CENTRE_NAME_MAX)}
          </text>
          <text x={c} y={c + 14} className="sb-size">
            {v}
            <tspan className="sb-unit"> {u}</tspan>
          </text>
          {parent ? (
            <text x={c} y={c + 36} className="sb-up">
              Up to {trim(parent, CENTRE_UP_MAX)}
            </text>
          ) : null}
        </g>
      </svg>
    </div>
  );
}

/* ---------- treemap ---------- */

type Entry = { value: number; item: VNode | { smaller: true; size: number; count: number } };

function entries(n: VNode): Entry[] {
  const out: Entry[] = (n.children ?? []).map((c) => ({ value: c.size, item: c }));
  if (n.rest && n.rest.size > 0) out.push({ value: n.rest.size, item: { smaller: true, ...n.rest } });
  return out.sort((a, b) => b.value - a.value);
}

const GROUP_MIN_W = 90;
const GROUP_MIN_H = 60;
const GROUP_DEPTH = 3;
const HEADER_H = 21;

export function TreemapView({ ctx, tree }: { ctx: Ctx; tree: VNode }) {
  const [ref, box] = useBox<HTMLDivElement>();
  const inner = useRef<HTMLDivElement>(null);
  const hues = ctx.hues;
  const pal = ctx.pal;

  const { cells, rects } = useMemo(() => {
    const cells: ReactNode[] = [];
    const rects = new Map<number, Rect>();
    const lay = (n: VNode, area: Rect, depth: number) => {
      for (const r of squarify(entries(n), area)) {
        const pos = { left: r.x + 1, top: r.y + 1, width: Math.max(r.w - 2, 0), height: Math.max(r.h - 2, 0) };
        const it = r.item;
        if ("smaller" in it) {
          cells.push(
            <div key={`r${n.id}`} className="leaf" style={{ ...pos, ...hatchStyle(pal), color: inkOn(pal.small, pal) }}>
              {r.w > LABEL_MIN_W && r.h > LABEL_MIN_H ? (
                <>
                  <div className="l">{plural(it.count, "smaller item")}</div>
                  <div className="s">
                    <Size bytes={it.size} />
                  </div>
                </>
              ) : null}
            </div>,
          );
          continue;
        }
        rects.set(it.id, { x: r.x, y: r.y, w: r.w, h: r.h });
        const item = toItem(it);
        const canZoom = zoomable(it);
        if (it.kind === "dir" && it.children?.length && r.w > GROUP_MIN_W && r.h > GROUP_MIN_H && depth < GROUP_DEPTH) {
          const tint = hues ? groupTint(it, tree, hues, pal, depth) : pal.container;
          cells.push(
            <div key={it.id} className="cell" style={{ ...pos, background: tint }}>
              <div
                className="grp-h"
                style={{ color: inkOn(tint, pal) }}
                onClick={() => ctx.zoom(it.id)}
                {...pointer(ctx, item)}
              >
                {it.name}
                <span>{sizeParts(it.size).join(" ")}</span>
              </div>
            </div>,
          );
          // A group that is mostly one child only passes its space on, so it does not use up a nesting level.
          const passThrough = (it.children[0]?.size ?? 0) > it.size * CONTAINER_SHARE;
          lay(
            it,
            { x: r.x + 2, y: r.y + HEADER_H, w: r.w - 4, h: r.h - HEADER_H - 2 },
            passThrough ? depth : depth + 1,
          );
        } else {
          const fill = hues ? colourOf(it, tree, hues, pal) : pal.none;
          const shared = it.kind === "shared";
          cells.push(
            <div
              key={it.id}
              data-id={it.id}
              className="leaf"
              style={{
                ...pos,
                ...paint(it, fill, ctx),
                color: shared ? inkOnShared(fill, pal) : inkOn(fill, pal),
              }}
              onClick={() => (canZoom ? ctx.zoom(it.id) : ctx.select(item))}
              {...pointer(ctx, item)}
            >
              {r.w > LABEL_MIN_W && r.h > LABEL_MIN_H ? (
                <>
                  <div className="l">{it.name}</div>
                  <div className="s">
                    <Size bytes={it.size} />
                  </div>
                </>
              ) : null}
            </div>,
          );
        }
      }
    };
    if (box.w > 0 && box.h > 0) lay(tree, { x: 0, y: 0, w: box.w, h: box.h }, 1);
    return { cells, rects };
  }, [tree, box.w, box.h, hues, pal, ctx]);

  useTravel(tree.id, rects, (t) => {
    const el = inner.current;
    if (!el || !t || box.w <= 0 || box.h <= 0) return;
    if (t.kind === "jump" || reduced()) return crossfade(el, token("--dur-zoom"));
    const r = t.kind === "in" ? t.from : t.to;
    const sx = Math.max(r.w, 1) / box.w;
    const sy = Math.max(r.h, 1) / box.h;
    const from =
      t.kind === "in"
        ? `translate(${r.x}px, ${r.y}px) scale(${sx}, ${sy})`
        : `scale(${1 / sx}, ${1 / sy}) translate(${-r.x}px, ${-r.y}px)`;
    // Labels hide while the layout scales, so text never stretches, and fade back at the end.
    el.dataset.zoom = "";
    const a = play(el, [{ transform: from }, { transform: "none" }], token("--dur-zoom"));
    const settle = () => delete el.dataset.zoom;
    if (a) a.addEventListener("finish", settle);
    else settle();
  });

  const hl = ctx.hoverId ?? ctx.sel?.id;
  return (
    <div className="tm" ref={ref} role="img" aria-label={`Treemap of ${tree.name}`}>
      <div className="tm-in" ref={inner}>
        {cells}
        {hl !== undefined && rects.has(hl) ? <Outline rect={rects.get(hl)!} /> : null}
      </div>
    </div>
  );
}

function Outline({ rect: r }: { rect: Rect }) {
  return <div className="tm-hl" style={{ left: r.x + 1, top: r.y + 1, width: r.w - 2, height: r.h - 2 }} />;
}

/* ---------- list ---------- */

export interface ListRow {
  node: VNode;
  depth: number;
  open: boolean;
}

const LIST_INDENT = 16;

/**
 * Slides a list in from the side it was entered from and brings back the scroll position a folder
 * had when the user left it.
 */
function useListTravel(rootId: number, childIds: Map<number, true>) {
  const scroller = useRef<HTMLDivElement>(null);
  const scrolls = useRef(new Map<number, number>());
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    el.scrollTop = scrolls.current.get(rootId) ?? 0;
    const save = () => scrolls.current.set(rootId, el.scrollTop);
    el.addEventListener("scroll", save, { passive: true });
    return () => el.removeEventListener("scroll", save);
  }, [rootId]);
  useTravel(rootId, childIds, (t) => {
    const el = scroller.current;
    if (!el || !t) return;
    const shift = t.kind === "in" ? distance("--shift") : t.kind === "out" ? -distance("--shift") : 0;
    play(
      el,
      [
        { opacity: 0, transform: `translateX(${shift}px)` },
        { opacity: 1, transform: "none" },
      ],
      token("--dur-nav"),
    );
  });
  return scroller;
}

export function ListView({
  ctx,
  tree,
  rows,
  onToggle,
}: {
  ctx: Ctx;
  tree: VNode;
  rows: ListRow[];
  onToggle: (n: VNode) => void;
}) {
  const big = Math.max(tree.children?.[0]?.size ?? 0, tree.rest?.size ?? 0, 1);
  const ids = useMemo(() => new Map((tree.children ?? []).map((c) => [c.id, true as const])), [tree]);
  const scroller = useListTravel(tree.id, ids);
  return (
    <div className="rows" ref={scroller} role="treegrid" aria-label={`Contents of ${tree.name}`}>
      {rows.map(({ node: n, depth, open }) => {
        const item = toItem(n);
        const colour = ctx.hues ? colourOf(n, tree, ctx.hues, ctx.pal) : ctx.pal.none;
        const canOpen = zoomable(n);
        return (
          <div
            key={n.id}
            role="row"
            aria-level={depth + 1}
            aria-expanded={canOpen ? open : undefined}
            className={ctx.sel?.id === n.id ? "tr sel" : ctx.hoverId === n.id ? "tr hl" : "tr"}
            onClick={() => ctx.select(item)}
            onDoubleClick={() => canOpen && ctx.zoom(n.id)}
            onMouseEnter={() => ctx.hover(item)}
            onMouseLeave={() => ctx.hover(null)}
            onContextMenu={(e) => {
              e.preventDefault();
              ctx.menu(item, at(e));
            }}
          >
            <span role="gridcell" className="nmc" style={{ paddingLeft: depth * LIST_INDENT }}>
              {canOpen ? (
                <button
                  className={open ? "chev open" : "chev"}
                  aria-label={open ? "Collapse" : "Expand"}
                  onClick={(e) => {
                    e.stopPropagation();
                    onToggle(n);
                  }}
                >
                  <Icon name="chev" size={12} />
                </button>
              ) : (
                <span className="chev" />
              )}
              <Icon name={kindIcon(n.kind)} size={14} />
              <span className="t">{n.name}</span>
            </span>
            <span role="gridcell" className="barc">
              <i
                className="bar"
                style={{
                  transform: `scaleX(${n.size > 0 ? Math.max(n.size / big, MIN_BAR / 100) : 0})`,
                  ...paint(n, colour, ctx),
                }}
              />
            </span>
            <span role="gridcell" className="r">
              <Size bytes={n.size} />
            </span>
            <span role="gridcell" className="end">
              <RowBasket ctx={ctx} item={item} />
            </span>
          </div>
        );
      })}
      {tree.rest && tree.rest.count > 0 ? (
        <div className="tr" role="row">
          <span role="gridcell" className="nmc">
            <span className="chev" />
            <span className="t u">{plural(tree.rest.count, "smaller item")}</span>
          </span>
          <span role="gridcell" className="barc">
            <i
              className="bar"
              style={{ transform: `scaleX(${Math.max(tree.rest.size / big, MIN_BAR / 100)})`, ...hatchStyle(ctx.pal) }}
            />
          </span>
          <span role="gridcell" className="r">
            <Size bytes={tree.rest.size} />
          </span>
          <span role="gridcell" />
        </div>
      ) : null}
    </div>
  );
}

/* ---------- largest files and search results ---------- */

export function FileTable({ ctx, rows, query, foot }: { ctx: Ctx; rows: FileRow[]; query?: string; foot?: ReactNode }) {
  const scroller = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el) play(el, [{ opacity: 0 }, { opacity: 1 }], token("--dur-fade"), easing("--ease-smooth"));
  }, [query]);
  return (
    <div className="rows" ref={scroller} role="table">
      {rows.map((r) => {
        const item = toItem(r);
        return (
          <div
            key={r.id}
            role="row"
            className={ctx.sel?.id === r.id ? "tr file sel" : "tr file"}
            onClick={() => ctx.select(item)}
            onContextMenu={(e) => {
              e.preventDefault();
              ctx.menu(item, at(e));
            }}
          >
            <span className="nmc">
              <span className="chev" />
              <Icon name={kindIcon(r.kind)} size={14} />
              <span className="t">{query ? <Marked text={r.name} query={query} /> : r.name}</span>
            </span>
            <TailPath className="path" path={tilde(parentPath(r.path), ctx.home)} />
            <span className="r">
              <Size bytes={r.size} />
            </span>
            <span className="end">
              <RowBasket ctx={ctx} item={item} />
            </span>
          </div>
        );
      })}
      {foot ? <div className="tbl-foot">{foot}</div> : null}
    </div>
  );
}
