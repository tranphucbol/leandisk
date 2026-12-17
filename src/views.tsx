import type { MouseEvent as ReactMouseEvent, ReactNode } from "react";
import type { FileRow, NodeInfo } from "./api";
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
import { formatCount, plural, sizeParts } from "./format";
import { useBox, type Ctx } from "./store";
import { SHARED_NOTE, parentPath, squarify, tilde, toItem, type Item, type Rect, type VNode } from "./tree";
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

/** The add button of a row, the lock of something macOS needs, or the mark of clone blocks. */
export function AddCell({ ctx, item, short }: { ctx: Ctx; item: Item; short?: boolean }) {
  if (item.kind === "shared")
    return (
      <span className="lock" title={SHARED_NOTE} role="img" aria-label="Shared by clones, cannot be deleted alone">
        <Icon name="clones" size={14} />
        {short ? null : "Shared"}
      </span>
    );
  if (ctx.locked(item.path))
    return (
      <span className="lock" title="Part of macOS" role="img" aria-label="Part of macOS">
        <Icon name="lock" size={14} />
        {short ? null : "macOS"}
      </span>
    );
  const by = ctx.covered(item.path);
  const inside = by !== undefined && by.id !== item.id;
  return (
    <button
      className={by ? "addbtn in" : "addbtn"}
      disabled={inside}
      title={inside ? `In basket with ${by.name}` : undefined}
      onClick={(e) => {
        e.stopPropagation();
        ctx.toggle(item);
      }}
    >
      <Icon name={by ? "check" : "plus"} size={14} />
      {by ? "In basket" : "Add"}
    </button>
  );
}

/* ---------- sunburst ---------- */

const RINGS = 4;
const R0 = 92;
const RW = 42;
const W = 548;
/** At the narrowest window the chart gives way so the side list keeps this much (docs/design-system.md, Shell). */
const SIDE_MIN = 300;
/** Percent: a non-empty item never draws as nothing. */
export const MIN_BAR = 0.6;
/** Characters that fit inside the sunburst's centre circle. */
const CENTRE_NAME_MAX = 18;
const CENTRE_UP_MAX = 16;
const SHARE_NAME_MAX = 14;
/** Rows in the sunburst's side list; the scan root shows one fewer to leave room for the note under the header. */
const KIDS_MAX = 9;
/** The kid row's bar starts after the dot and stops before the row actions. */
const KID_BAR_INSET = 36;
const LIST_INDENT = 18;
/** A treemap cell smaller than this shows no label. */
const LABEL_MIN_W = 64;
const LABEL_MIN_H = 34;
const MIN_SPAN = 0.004;

function arcPath(a0: number, a1: number, r0: number, r1: number): string {
  const c = W / 2;
  const span = Math.min(a1 - a0, Math.PI * 2 - 1e-4);
  const b = a0 + span;
  const p = (r: number, a: number) => `${(c + r * Math.sin(a)).toFixed(2)} ${(c - r * Math.cos(a)).toFixed(2)}`;
  const large = span > Math.PI ? 1 : 0;
  return `M${p(r1, a0)}A${r1} ${r1} 0 ${large} 1 ${p(r1, b)}L${p(r0, b)}A${r0} ${r0} 0 ${large} 0 ${p(r0, a0)}Z`;
}

function trim(s: string, n: number) {
  return s.length > n ? `${s.slice(0, n - 1)}…` : s;
}

function Sunburst({ ctx, tree, parent }: { ctx: Ctx; tree: VNode; parent: string | null }) {
  const [ref, box] = useBox<HTMLDivElement>();
  const size = Math.max(0, Math.min(W, box.h, box.w));
  const arcs: ReactNode[] = [];
  const patterns: ReactNode[] = [];
  const walk = (n: VNode, a0: number, a1: number, ring: number) => {
    if (n.size <= 0) return;
    const r0 = R0 + (ring - 1) * RW;
    let a = a0;
    for (const c of n.children ?? []) {
      const span = ((a1 - a0) * c.size) / n.size;
      if (span >= MIN_SPAN) {
        const item = toItem(c);
        const zoomable = c.kind === "dir" && c.childCount > 0;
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
        arcs.push(
          <path
            key={c.id}
            className={ctx.hoverId === c.id || ctx.sel?.id === c.id ? "arc hl" : "arc"}
            d={arcPath(a, a + span, r0, r0 + RW)}
            fill={c.kind === "shared" ? `url(#shared-${c.id})` : colour}
            onClick={() => (zoomable ? ctx.zoom(c.id) : ctx.select(item))}
            {...pointer(ctx, item)}
          />,
        );
        if (ring < RINGS) walk(c, a, a + span, ring + 1);
      }
      a += span;
    }
    if (n.rest && n.rest.size > 0) {
      const span = ((a1 - a0) * n.rest.size) / n.size;
      if (span >= MIN_SPAN)
        arcs.push(<path key={`r${n.id}`} className="arc" d={arcPath(a, a + span, r0, r0 + RW)} fill="url(#hatch)" />);
    }
  };
  walk(tree, 0, Math.PI * 2, 1);
  const [v, u] = sizeParts(tree.size);
  const c = W / 2;
  return (
    <div className="chart-col" ref={ref} style={{ flex: `0 1 ${W}px`, minWidth: 0, alignSelf: "stretch" }}>
      <svg width={size} height={size} viewBox={`0 0 ${W} ${W}`} role="img" aria-label={`Sunburst of ${tree.name}`}>
        <defs>
          <pattern id="hatch" width="6" height="6" patternUnits="userSpaceOnUse">
            <image href={`data:image/svg+xml,${encodeURIComponent(hatchSvg(ctx.pal))}`} width="6" height="6" />
          </pattern>
          {patterns}
        </defs>
        {arcs}
        <circle
          className={parent ? "centre-hit up" : "centre-hit"}
          cx={c}
          cy={c}
          r={R0 - 3}
          onClick={parent ? ctx.up : undefined}
          style={{ cursor: parent ? "pointer" : "default" }}
        >
          {parent ? <title>Up to {parent}</title> : null}
        </circle>
        <g pointerEvents="none" textAnchor="middle">
          <text x={c} y={c - 14} className="sb-name">
            {trim(tree.name, CENTRE_NAME_MAX)}
          </text>
          <text x={c} y={c + 12} className="sb-size">
            {v}
            <tspan className="sb-unit"> {u}</tspan>
          </text>
          {parent ? (
            <text x={c} y={c + 34} className="sb-up">
              Up to {trim(parent, CENTRE_UP_MAX)}
            </text>
          ) : null}
        </g>
      </svg>
    </div>
  );
}

function Kids({ ctx, tree, max }: { ctx: Ctx; tree: VNode; max: number }) {
  const kids = tree.children ?? [];
  const shown = kids.slice(0, max);
  const left = kids.slice(max);
  const smallSize = left.reduce((s, k) => s + k.size, 0) + (tree.rest?.size ?? 0);
  const smallCount = left.length + (tree.rest?.count ?? 0);
  const big = Math.max(shown[0]?.size ?? 0, smallSize, 1);
  return (
    <div className="kids" role="list">
      {shown.map((k) => {
        const item = toItem(k);
        const colour = ctx.hues ? colourOf(k, tree, ctx.hues, ctx.pal) : ctx.pal.none;
        const sel = ctx.sel?.id === k.id;
        const locked = ctx.locked(k.path);
        const inBasket = ctx.covered(k.path);
        return (
          <div
            key={k.id}
            role="listitem"
            className={`kid${sel ? " sel" : ""}${ctx.hoverId === k.id && !sel ? " hl" : ""}`}
            onClick={() => ctx.select(item)}
            onDoubleClick={() => k.kind === "dir" && k.childCount > 0 && ctx.zoom(k.id)}
            onMouseEnter={() => ctx.hover(item)}
            onMouseLeave={() => ctx.hover(null)}
            onContextMenu={(e) => {
              e.preventDefault();
              ctx.menu(item, at(e));
            }}
          >
            <i
              className="fill"
              style={{ width: `calc((100% - ${KID_BAR_INSET}px) * ${k.size / big})`, ...paint(k, colour, ctx) }}
            />
            <span className="dot" style={paint(k, colour, ctx)} />
            <span className="nm">{k.name}</span>
            <span className="sz">
              <Size bytes={k.size} />
            </span>
            <span className={inBasket ? "ra on" : "ra"}>
              {k.kind === "shared" ? (
                <span className="rowbtn" title={SHARED_NOTE}>
                  <Icon name="clones" size={14} />
                </span>
              ) : locked ? (
                <span className="rowbtn" title="Part of macOS">
                  <Icon name="lock" size={14} />
                </span>
              ) : (
                <button
                  className={inBasket ? "rowbtn in" : "rowbtn"}
                  aria-label={inBasket ? "Remove from basket" : "Add to basket"}
                  disabled={inBasket !== undefined && inBasket.id !== k.id}
                  onClick={(e) => {
                    e.stopPropagation();
                    ctx.toggle(item);
                  }}
                >
                  <Icon name={inBasket ? "check" : "plus"} />
                </button>
              )}
              <button
                className="rowbtn"
                aria-label="More actions"
                onClick={(e) => {
                  e.stopPropagation();
                  ctx.menu(item, at(e));
                }}
              >
                <Icon name="more" />
              </button>
            </span>
          </div>
        );
      })}
      {smallCount > 0 ? (
        <div className="kid" role="listitem">
          <i
            className="fill"
            style={{ width: `calc((100% - ${KID_BAR_INSET}px) * ${smallSize / big})`, ...hatchStyle(ctx.pal) }}
          />
          <span className="dot" style={hatchStyle(ctx.pal)} />
          <span className="nm u">{plural(smallCount, "smaller item")}</span>
          <span className="sz">
            <Size bytes={smallSize} />
          </span>
          <span />
        </div>
      ) : null}
    </div>
  );
}

function SelCard({ ctx, sel, parent }: { ctx: Ctx; sel: Item; parent: VNode }) {
  const locked = ctx.locked(sel.path);
  const by = ctx.covered(sel.path);
  const share = parent.size > 0 ? (sel.size / parent.size) * 100 : 0;
  const shared = sel.kind === "shared";
  return (
    <div className="selcard">
      <div className="n">{sel.name}</div>
      <div className="p">{shared ? `In ${tilde(parentPath(sel.path), ctx.home)}` : tilde(sel.path, ctx.home)}</div>
      <div className="kv">
        <div>
          Size
          <b>
            <Size bytes={sel.size} />
          </b>
        </div>
        <div>
          Files
          <b className="num">{sel.kind === "dir" ? formatCount(sel.files) : "—"}</b>
        </div>
        <div>
          Share of {trim(parent.name, SHARE_NAME_MAX)}
          <b className="num">{share < 0.1 ? "<0.1" : share.toFixed(share < 10 ? 1 : 0)}%</b>
        </div>
      </div>
      {shared ? (
        <>
          <p className="note">{SHARED_NOTE}</p>
          <div className="bt">
            <span className="pill">
              <Icon name="clones" size={12} />
              Can’t be deleted alone
            </span>
          </div>
        </>
      ) : (
        <div className="bt">
          {locked ? (
            <span className="pill">
              <Icon name="lock" size={12} />
              Part of macOS
            </span>
          ) : (
            <button className="btn" disabled={by !== undefined && by.id !== sel.id} onClick={() => ctx.toggle(sel)}>
              <Icon name={by ? "check" : "plus"} />
              {by ? "In basket" : "Add to basket"}
              <kbd>⌘⌫</kbd>
            </button>
          )}
          <button className="btn" onClick={() => ctx.reveal(sel.path)}>
            <Icon name="reveal" />
            Reveal in Finder
          </button>
        </div>
      )}
    </div>
  );
}

export function SunburstView({ ctx, tree, info }: { ctx: Ctx; tree: VNode; info: NodeInfo }) {
  const parent = info.ancestors.length > 1 ? info.ancestors[info.ancestors.length - 2].name : null;
  const kids = tree.childCount;
  return (
    <div className="body">
      <Sunburst ctx={ctx} tree={tree} parent={parent} />
      <div className="side-col" style={{ minWidth: SIDE_MIN }}>
        <div className="panel-h">
          <h2>Inside {tree.name}</h2>
          <span className="r">{plural(kids, "item")}</span>
        </div>
        <Kids ctx={ctx} tree={tree} max={parent ? KIDS_MAX : KIDS_MAX - 1} />
        {ctx.sel ? <SelCard ctx={ctx} sel={ctx.sel} parent={tree} /> : null}
      </div>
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
  const cells: ReactNode[] = [];
  const hues = ctx.hues;
  const pal = ctx.pal;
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
      const item = toItem(it);
      const zoomable = it.kind === "dir" && it.childCount > 0;
      if (it.kind === "dir" && it.children?.length && r.w > GROUP_MIN_W && r.h > GROUP_MIN_H && depth < GROUP_DEPTH) {
        const tint = hues ? groupTint(it, tree, hues, pal, depth) : pal.container;
        cells.push(
          <div key={it.id} className="cell" style={{ ...pos, background: tint }}>
            <div
              className="grp-h"
              style={{ color: inkOn(tint, pal), cursor: "pointer" }}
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
        const next = passThrough ? depth : depth + 1;
        lay(it, { x: r.x + 2, y: r.y + HEADER_H, w: r.w - 4, h: r.h - HEADER_H - 2 }, next);
      } else {
        const fill = hues ? colourOf(it, tree, hues, pal) : pal.none;
        const shared = it.kind === "shared";
        const hl = ctx.hoverId === it.id ? " hl" : ctx.sel?.id === it.id ? " sel" : "";
        cells.push(
          <div
            key={it.id}
            className={`leaf${hl}`}
            style={{
              ...pos,
              ...paint(it, fill, ctx),
              color: shared ? inkOnShared(fill, pal) : inkOn(fill, pal),
              cursor: zoomable ? "pointer" : "default",
            }}
            onClick={() => (zoomable ? ctx.zoom(it.id) : ctx.select(item))}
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
  return (
    <div className="body">
      <div className="tm" ref={ref} role="img" aria-label={`Treemap of ${tree.name}`}>
        {cells}
      </div>
    </div>
  );
}

/* ---------- list ---------- */

export interface ListRow {
  node: VNode;
  depth: number;
  open: boolean;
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
  return (
    <div className="body col">
      <div className="tbl" role="treegrid" aria-label={`Contents of ${tree.name}`}>
        <div className="tr hd cols-list" role="row">
          <span role="columnheader">Name</span>
          <span role="columnheader" className="r">
            Size ▾
          </span>
          <span role="columnheader" aria-label="Share" />
          <span role="columnheader" className="r">
            Files
          </span>
          <span role="columnheader" aria-label="Basket" />
        </div>
        <div className="rows" role="rowgroup">
          {rows.map(({ node: n, depth, open }) => {
            const item = toItem(n);
            const colour = ctx.hues ? colourOf(n, tree, ctx.hues, ctx.pal) : ctx.pal.none;
            const canOpen = n.kind === "dir" && n.childCount > 0;
            return (
              <div
                key={n.id}
                role="row"
                aria-level={depth + 1}
                aria-expanded={canOpen ? open : undefined}
                className={ctx.sel?.id === n.id ? "tr cols-list sel" : "tr cols-list"}
                onClick={() => ctx.select(item)}
                onDoubleClick={() => canOpen && ctx.zoom(n.id)}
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
                  <Icon name={kindIcon(n.kind)} />
                  <span className="t">{n.name}</span>
                </span>
                <span role="gridcell" className="r">
                  <Size bytes={n.size} />
                </span>
                <span role="gridcell">
                  <i
                    className="bar"
                    style={{
                      width: `${n.size > 0 ? Math.max((n.size / big) * 100, MIN_BAR) : 0}%`,
                      ...paint(n, colour, ctx),
                    }}
                  />
                </span>
                <span role="gridcell" className="r num u">
                  {n.kind === "dir" ? formatCount(n.files) : "—"}
                </span>
                <span role="gridcell" className="cell-end">
                  <AddCell ctx={ctx} item={item} />
                </span>
              </div>
            );
          })}
          {tree.rest && tree.rest.count > 0 ? (
            <div className="tr cols-list" role="row">
              <span role="gridcell" className="nmc">
                <span className="chev" />
                <span className="t u">{plural(tree.rest.count, "smaller item")}</span>
              </span>
              <span role="gridcell" className="r">
                <Size bytes={tree.rest.size} />
              </span>
              <span role="gridcell">
                <i
                  className="bar"
                  style={{ width: `${Math.max((tree.rest.size / big) * 100, MIN_BAR)}%`, ...hatchStyle(ctx.pal) }}
                />
              </span>
              <span role="gridcell" className="r num u">
                {formatCount(tree.rest.count)}
              </span>
              <span role="gridcell" />
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}

/* ---------- largest files and search results ---------- */

export function FileTable({ ctx, rows, query, foot }: { ctx: Ctx; rows: FileRow[]; query?: string; foot?: ReactNode }) {
  return (
    <div className="tbl">
      <div className="tr hd cols-file" role="row">
        <span>Name</span>
        <span>Folder</span>
        <span className="r">Size ▾</span>
        <span />
      </div>
      <div className="rows" role="table">
        {rows.map((r) => {
          const item = toItem(r);
          return (
            <div
              key={r.id}
              role="row"
              className={ctx.sel?.id === r.id ? "tr cols-file sel" : "tr cols-file"}
              onClick={() => ctx.select(item)}
              onContextMenu={(e) => {
                e.preventDefault();
                ctx.menu(item, at(e));
              }}
            >
              <span className="nmc">
                <Icon name={kindIcon(r.kind)} />
                <span className="t">{query ? <Marked text={r.name} query={query} /> : r.name}</span>
              </span>
              <TailPath className="path" path={tilde(parentPath(r.path), ctx.home)} />
              <span className="r">
                <Size bytes={r.size} />
              </span>
              <AddCell ctx={ctx} item={item} />
            </div>
          );
        })}
      </div>
      {foot ? <div className="tbl-foot">{foot}</div> : null}
    </div>
  );
}
