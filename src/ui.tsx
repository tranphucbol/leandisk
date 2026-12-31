import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import type { Volume } from "./api";
import { sizeParts } from "./format";

const PATHS: Record<string, ReactNode> = {
  drive: (
    <>
      <rect x="1.5" y="4.5" width="13" height="7" rx="1.5" />
      <path d="M11.5 8h.01" />
    </>
  ),
  eject: <path d="M3.5 9.5 8 4l4.5 5.5zM3.5 12.5h9" />,
  lock: (
    <>
      <rect x="3.5" y="7" width="9" height="6.5" rx="1.2" />
      <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" />
    </>
  ),
  clones: (
    <>
      <rect x="5.5" y="5.5" width="8" height="8" rx="1.2" />
      <path d="M10.5 3.5v-.8a1.2 1.2 0 0 0-1.2-1.2H3.7a1.2 1.2 0 0 0-1.2 1.2v5.6a1.2 1.2 0 0 0 1.2 1.2h.8" />
    </>
  ),
  home: <path d="M2.5 7.5 8 3l5.5 4.5M4 6.5v6.5h8V6.5" />,
  folder: (
    <path d="M1.75 4.25c0-.55.45-1 1-1h3.4l1.4 1.5h5.7c.55 0 1 .45 1 1v6.5c0 .55-.45 1-1 1H2.75c-.55 0-1-.45-1-1z" />
  ),
  file: <path d="M4 1.75h5l3 3v9.5H4zM9 1.75v3h3" />,
  desktop: (
    <>
      <rect x="1.75" y="2.75" width="12.5" height="8.5" rx="1" />
      <path d="M6 14h4M8 11.25V14" />
    </>
  ),
  doc: <path d="M4 1.75h5l3 3v9.5H4zM9 1.75v3h3M6 8h4M6 10.5h4" />,
  down: <path d="M8 2.5v8M4.5 7 8 10.5 11.5 7M3 13.5h10" />,
  books: (
    <g transform="translate(-1 0)">
      <path d="M2.5 2.75h3v10.5h-3zM6.5 2.75h3v10.5h-3zm4 .65 2.8-.8 2 10-2.8.8z" />
    </g>
  ),
  apps: (
    <>
      <rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1" />
      <rect x="9" y="2.5" width="4.5" height="4.5" rx="1" />
      <rect x="2.5" y="9" width="4.5" height="4.5" rx="1" />
      <rect x="9" y="9" width="4.5" height="4.5" rx="1" />
    </>
  ),
  plus: <path d="M8 3.5v9M3.5 8h9" />,
  check: <path d="m3.5 8.5 3 3 6-7" />,
  x: <path d="m4.5 4.5 7 7M11.5 4.5l-7 7" />,
  back: <path d="M10 3.5 5.5 8l4.5 4.5" />,
  fwd: <path d="M6 3.5 10.5 8 6 12.5" />,
  search: (
    <>
      <circle cx="7" cy="7" r="4.25" />
      <path d="m10.25 10.25 3.25 3.25" />
    </>
  ),
  rescan: <path d="M13 8a5 5 0 1 1-1.5-3.55M13 2.75v2.5h-2.5" />,
  basket: <path d="M2 6.5h12l-1.3 6.2a1 1 0 0 1-1 .8H4.3a1 1 0 0 1-1-.8zM5.5 6.5 7 2.5M10.5 6.5 9 2.5" />,
  reveal: (
    <>
      <path d="M2.5 8s2-4 5.5-4 5.5 4 5.5 4-2 4-5.5 4-5.5-4-5.5-4z" />
      <circle cx="8" cy="8" r="1.6" />
    </>
  ),
  more: (
    <>
      <circle cx="4" cy="8" r=".6" />
      <circle cx="8" cy="8" r=".6" />
      <circle cx="12" cy="8" r=".6" />
    </>
  ),
  chev: <path d="M6 4l4 4-4 4" />,
  down2: <path d="m4.5 6.5 3.5 3.5 3.5-3.5" />,
  list: <path d="M2.5 4h11M2.5 8h7.5M2.5 12h4.5" />,
  map: (
    <>
      <rect x="2" y="2.5" width="12" height="11" rx="1.2" />
      <path d="M9 2.5v11M9 8h5" />
    </>
  ),
  rings: (
    <>
      <circle cx="8" cy="8" r="2" />
      <path d="M8 2.5A5.5 5.5 0 1 1 2.5 8" />
    </>
  ),
  warn: <path d="M8 2.5 14 13H2zM8 6.5v3M8 11.3v.01" />,
  gear: (
    <>
      <path d="M6.53 3.33 6.93 1.6h2.14l.4 1.73a4.9 4.9 0 0 1 .8.33l1.51-.95 1.51 1.51-.95 1.51a4.9 4.9 0 0 1 .33.8l1.73.4v2.14l-1.73.4a4.9 4.9 0 0 1-.33.8l.95 1.51-1.51 1.51-1.51-.95a4.9 4.9 0 0 1-.8.33l-.4 1.73H6.93l-.4-1.73a4.9 4.9 0 0 1-.8-.33l-1.51.95-1.51-1.51.95-1.51a4.9 4.9 0 0 1-.33-.8L1.6 9.07V6.93l1.73-.4a4.9 4.9 0 0 1 .33-.8l-.95-1.51 1.51-1.51 1.51.95a4.9 4.9 0 0 1 .8-.33z" />
      <circle cx="8" cy="8" r="1.9" />
    </>
  ),
  info: (
    <>
      <circle cx="8" cy="8" r="6" />
      <path d="M8 7.5v3.5M8 5v.01" />
    </>
  ),
};

export type IconName = keyof typeof PATHS;

export function Icon({ name, size = 16 }: { name: IconName; size?: number }) {
  return (
    <svg
      className="ic"
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {PATHS[name]}
    </svg>
  );
}

/**
 * A volume's capacity: its own used space, then what the other volumes of its APFS container use
 * (they share the free space), then free. `basket` marks the end of the used part it would free.
 */
export function Capacity({ volume: v, basket = 0 }: { volume: Volume; basket?: number }) {
  const pct = (n: number) => `${v.total > 0 ? (n / v.total) * 100 : 0}%`;
  const taken = Math.max(v.total - v.available, 0);
  const used = Math.min(v.used, taken);
  const bk = Math.min(basket, used);
  return (
    <span className="cap">
      <i style={{ width: pct(used) }} />
      {taken > used ? <i className="other" style={{ left: pct(used), width: pct(taken - used) }} /> : null}
      {bk > 0 ? <i className="bk" style={{ left: pct(used - bk), width: pct(bk) }} /> : null}
    </span>
  );
}

/** A size as figure and muted unit. */
export function Size({ bytes }: { bytes: number }) {
  const [v, u] = sizeParts(bytes);
  return (
    <>
      <span className="num">{v}</span>
      <span className="u"> {u}</span>
    </>
  );
}

/** A name with the part that matched a search marked. */
export function Marked({ text, query }: { text: string; query: string }) {
  const q = query.replace(/^\*/, "").toLowerCase();
  const i = q ? text.toLowerCase().lastIndexOf(q) : -1;
  if (i < 0) return <>{text}</>;
  return (
    <>
      {text.slice(0, i)}
      <span className="mt">{text.slice(i, i + q.length)}</span>
      {text.slice(i + q.length)}
    </>
  );
}

export function placeIcon(name: string): IconName {
  const map: Record<string, IconName> = {
    Home: "home",
    Desktop: "desktop",
    Documents: "doc",
    Downloads: "down",
    Library: "books",
    Applications: "apps",
  };
  return map[name] ?? "folder";
}

/** A bar that fills to `share`, or sweeps while the end is unknown. */
export function ProgressBar({ share, label }: { share: number | null; label: string }) {
  return (
    <div
      className={share === null ? "ribbon scan open" : "ribbon scan"}
      role="progressbar"
      aria-label={label}
      aria-valuenow={share === null ? undefined : Math.round(share * 100)}
    >
      <i style={share === null ? undefined : { transform: `scaleX(${share})` }} />
    </div>
  );
}

/** Stands where a list will be while it is read. */
export function Working({ label, share, note }: { label: string; share: number | null; note?: string }) {
  return (
    <div className="centre working">
      <p role="status">{label}</p>
      <ProgressBar share={share} label={label} />
      {note ? <p className="u num">{note}</p> : null}
    </div>
  );
}

let measurer: CanvasRenderingContext2D | null = null;

function width(text: string, font: string): number {
  measurer ??= document.createElement("canvas").getContext("2d");
  if (!measurer) return 0;
  measurer.font = font;
  return measurer.measureText(text).width;
}

/** The end of a path that fits `room` pixels, cut at the start: the folder names nearest the file matter most. */
function tail(path: string, room: number, font: string): string {
  if (room <= 0 || width(path, font) <= room) return path;
  let lo = 1;
  let hi = path.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (width(`\u2026${path.slice(mid)}`, font) <= room) hi = mid;
    else lo = mid + 1;
  }
  return `\u2026${path.slice(lo)}`;
}

/**
 * A path cut from the left to fit its box. CSS can only do this with `direction: rtl`, and WebKit then
 * draws the ellipsis over half a letter.
 */
export function TailPath({ path, className }: { path: string; className?: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [box, setBox] = useState<{ room: number; font: string } | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => {
      const cs = getComputedStyle(el);
      const font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
      setBox({ room: e.contentRect.width, font });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return (
    <span ref={ref} className={className} title={path}>
      {box ? tail(path, box.room, box.font) : path}
    </span>
  );
}
