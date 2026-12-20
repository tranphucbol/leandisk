const UNITS = ["B", "KB", "MB", "GB", "TB", "PB"];

/** Decimal units, like Finder: 1 KB = 1000 bytes. */
export function formatBytes(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < UNITS.length - 1) {
    value /= 1000;
    unit += 1;
  }
  return `${value.toFixed(value < 10 ? 1 : 0)} ${UNITS[unit]}`;
}

const counts = new Intl.NumberFormat("en-US");

export function formatCount(n: number): string {
  return counts.format(n);
}

export function plural(n: number, one: string, many = `${one}s`): string {
  return `${formatCount(n)} ${n === 1 ? one : many}`;
}

const WHOLE_MB_FROM = 1e8;

/** A size split into figure and unit, as the window shows it: one decimal, whole megabytes from 100 MB. */
export function sizeParts(bytes: number): [string, string] {
  if (bytes >= 1e12) return [(bytes / 1e12).toFixed(1), "TB"];
  if (bytes >= 1e9) return [(bytes / 1e9).toFixed(1), "GB"];
  if (bytes >= 1e6) return [(bytes / 1e6).toFixed(bytes >= WHOLE_MB_FROM ? 0 : 1), "MB"];
  if (bytes >= 1e3) return [(bytes / 1e3).toFixed(0), "KB"];
  return [String(bytes), bytes === 1 ? "byte" : "bytes"];
}

export function sizeText(bytes: number): string {
  return sizeParts(bytes).join(" ");
}

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
const DAY_MS = 24 * HOUR_MS;
const DAYS_IN_WORDS = 30;

/** "just now", "5 min ago", "3 h ago", "yesterday", "4 days ago", then the date. */
export function ago(at: number, now = Date.now()): string {
  const ms = Math.max(now - at, 0);
  if (ms < MINUTE_MS) return "just now";
  if (ms < HOUR_MS) return `${Math.floor(ms / MINUTE_MS)} min ago`;
  if (ms < DAY_MS) return `${Math.floor(ms / HOUR_MS)} h ago`;
  const days = Math.floor(ms / DAY_MS);
  if (days === 1) return "yesterday";
  if (days < DAYS_IN_WORDS) return `${days} days ago`;
  return new Date(at).toLocaleDateString(undefined, { day: "numeric", month: "short" });
}

/** "2:05" for 125 seconds. */
export function clock(ms: number): string {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
