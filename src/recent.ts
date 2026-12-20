// The size each scanned folder had at its last scan, kept in the window's storage like the theme.
const STORAGE_KEY = "leandisk.scans";
const MAX_KEPT = 24;
/** Folders that are neither a disk nor a quick place, shown under the places. */
export const MAX_RECENT = 4;

export interface LastScan {
  path: string;
  size: number;
  /** Milliseconds since the epoch. */
  at: number;
}

const isLastScan = (v: unknown): v is LastScan =>
  typeof v === "object" &&
  v !== null &&
  typeof (v as LastScan).path === "string" &&
  typeof (v as LastScan).size === "number" &&
  typeof (v as LastScan).at === "number";

export function loadScans(): LastScan[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
    return Array.isArray(saved) ? saved.filter(isLastScan) : [];
  } catch {
    return [];
  }
}

/** Newest first, one entry per path. */
export function remember(scans: LastScan[], scan: LastScan): LastScan[] {
  const next = [scan, ...scans.filter((s) => s.path !== scan.path)].slice(0, MAX_KEPT);
  localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  return next;
}
