import type { Kind, NodeView } from "./api";

/** A node of a fetched view, linked to its parent and carrying its full path. */
export interface VNode extends Omit<NodeView, "children"> {
  parent: VNode | null;
  path: string;
  children?: VNode[];
}

/** What the basket, the menu, the tooltip and the selection need to know about an item. */
export interface Item {
  id: number;
  name: string;
  path: string;
  size: number;
  files: number;
  kind: Kind;
  /** Set on a listed worktree only: what is lost with it because git does not have it. */
  notInGit?: string[];
}

export function link(view: NodeView, path: string, parent: VNode | null = null): VNode {
  const node: VNode = { ...view, parent, path, children: undefined };
  node.children = view.children?.map((c) => link(c, joinPath(path, c.name), node));
  return node;
}

export function joinPath(dir: string, name: string): string {
  return dir.endsWith("/") ? dir + name : `${dir}/${name}`;
}

export function parentPath(path: string): string {
  const i = path.lastIndexOf("/");
  return i <= 0 ? "/" : path.slice(0, i);
}

export function baseName(path: string): string {
  return path === "/" ? "/" : path.slice(path.lastIndexOf("/") + 1);
}

export function toItem(n: Omit<Item, "path"> & { path: string }): Item {
  return { id: n.id, name: n.name, path: n.path, size: n.size, files: n.files, kind: n.kind };
}

/** The line under an item's name: the folder it is in, or its own path when it goes by another name. */
export function whereabouts(item: Item, home: string): string {
  return tilde(item.name === baseName(item.path) ? parentPath(item.path) : item.path, home);
}

/** `~/Movies` for a path under the home folder. */
export function tilde(path: string, home: string): string {
  if (home && (path === home || path.startsWith(`${home}/`))) return `~${path.slice(home.length)}`;
  return path;
}

const PROTECTED_TREES = ["/System", "/private/var/vm", "/private/var/db", "/usr", "/bin", "/sbin"];
const PROTECTED_EXACT = ["/", "/Users", "/Applications", "/Library", "/private", "/private/var", "/Volumes"];

/** Where OrbStack mounts Docker's data in the home folder; `volumes.rs` holds the same name. */
const ORBSTACK_MOUNT = "OrbStack";

function isDocker(path: string, home: string): boolean {
  const mount = joinPath(home, ORBSTACK_MOUNT);
  return home !== "" && (path === mount || path.startsWith(`${mount}/`));
}

/** Said on a locked item, in place of its basket control. */
export function lockNote(path: string, home: string): string {
  return isDocker(path, home) ? "Docker data, browse only" : "Part of macOS";
}

/** Docker's data (decision 015), parts of macOS and the folders that hold everyone's data; none of them can go in the basket. */
export function isProtected(path: string, home: string): boolean {
  if (PROTECTED_EXACT.includes(path) || path === home || isDocker(path, home)) return true;
  // Everything at the top of the startup disk belongs to macOS or to every user (etc, tmp, opt).
  if (path.lastIndexOf("/") === 0) return true;
  return PROTECTED_TREES.some((p) => path === p || path.startsWith(`${p}/`));
}

/** The basket entry that already covers `path` (itself or a folder above it). */
export function coveredBy(path: string, basket: Iterable<Item>): Item | undefined {
  for (const b of basket) if (path === b.path || path.startsWith(`${b.path}/`)) return b;
  return undefined;
}

/** A basket after `gone` was deleted elsewhere: those items leave it, and folders above them shrink. */
export function without(basket: Map<number, Item>, gone: Item[]): Map<number, Item> {
  const next = new Map<number, Item>();
  for (const [id, b] of basket) {
    if (coveredBy(b.path, gone)) continue;
    const inside = gone.filter((g) => coveredBy(g.path, [b]));
    const less = (of: (i: Item) => number) => Math.max(of(b) - inside.reduce((s, g) => s + of(g), 0), 0);
    next.set(id, { ...b, size: less((i) => i.size), files: less((i) => i.files) });
  }
  return next;
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Squarified treemap layout (Bruls, Huizing and van Wijk, 2000). Values must be sorted, largest first. */
export function squarify<T>(items: { value: number; item: T }[], box: Rect): (Rect & { item: T })[] {
  const out: (Rect & { item: T })[] = [];
  const total = items.reduce((s, i) => s + i.value, 0);
  if (total <= 0 || box.w <= 0 || box.h <= 0) return out;
  const scale = (box.w * box.h) / total;
  const areas = items.map((i) => ({ area: i.value * scale, item: i.item }));
  let { x, y, w, h } = box;
  let row: typeof areas = [];
  const worst = (r: typeof areas, side: number) => {
    const s = r.reduce((a, b) => a + b.area, 0);
    const max = Math.max(...r.map((a) => a.area));
    const min = Math.min(...r.map((a) => a.area));
    return Math.max((side * side * max) / (s * s), (s * s) / (side * side * min));
  };
  const lay = (r: typeof areas) => {
    const s = r.reduce((a, b) => a + b.area, 0);
    if (w >= h) {
      const cw = s / h;
      let cy = y;
      for (const a of r) {
        const ch = a.area / cw;
        out.push({ x, y: cy, w: cw, h: ch, item: a.item });
        cy += ch;
      }
      x += cw;
      w -= cw;
    } else {
      const rh = s / w;
      let cx = x;
      for (const a of r) {
        const cw = a.area / rh;
        out.push({ x: cx, y, w: cw, h: rh, item: a.item });
        cx += cw;
      }
      y += rh;
      h -= rh;
    }
  };
  for (const a of areas) {
    if (a.area <= 0) continue;
    const side = Math.min(w, h);
    if (row.length === 0 || worst([...row, a], side) <= worst(row, side)) row.push(a);
    else {
      lay(row);
      row = [a];
    }
  }
  if (row.length) lay(row);
  return out;
}

/** Said wherever a "Shared by clones" node is explained (decision 009). */
export const SHARED_NOTE = "Deleting one copy frees only its own part. This space comes back with the last copy.";
