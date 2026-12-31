import { useEffect, useState } from "react";
import type { FullDiskAccess, Place, ScanProgress, Volume } from "./api";
import { ago, clock, formatCount, plural, sizeText } from "./format";
import { MAX_RECENT, type LastScan } from "./recent";
import { baseName, tilde } from "./tree";
import { Capacity, Icon, Size, TailPath, placeIcon } from "./ui";

const ELAPSED_TICK_MS = 1000;
const AGE_TICK_MS = 60_000;

// "/" is the sealed system snapshot and always mounts read-only; the files a user can delete live
// on its writable Data volume, reached through firmlinks, so the startup disk is not read-only.
const STARTUP_MOUNT = "/";

function Last({ scan, now }: { scan: LastScan | undefined; now: number }) {
  if (!scan) return <span className="last" />;
  return (
    <span className="last num" title={`Size at the last scan, ${new Date(scan.at).toLocaleString()}`}>
      {sizeText(scan.size)} · {ago(scan.at, now)}
    </span>
  );
}

/**
 * One row per disk, then the quick places, the folders scanned lately and a folder picker; each
 * row says what its last scan found. The space left is where a folder from Finder can be dropped.
 */
export function Start(props: {
  volumes: Volume[];
  places: Place[];
  scans: LastScan[];
  dragging: boolean;
  fda: FullDiskAccess;
  error: string | null;
  home: string;
  onScan: (path: string) => void;
  onScanFolder: () => void;
  onFda: () => void;
}) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), AGE_TICK_MS);
    return () => clearInterval(t);
  }, []);
  const last = new Map(props.scans.map((s) => [s.path, s]));
  const known = new Set([...props.volumes.map((v) => v.mountPoint), ...props.places.map((p) => p.path)]);
  const recent = props.scans.filter((s) => !known.has(s.path)).slice(0, MAX_RECENT);
  return (
    <div className="start">
      {props.error ? (
        <div className="notice neg" role="alert">
          <Icon name="warn" size={14} />
          <p>{props.error}</p>
        </div>
      ) : null}
      <div className="pick" role="list">
        {props.volumes.map((v) => (
          <button className="vrow" role="listitem" key={v.mountPoint} onClick={() => props.onScan(v.mountPoint)}>
            <Icon name={v.isRemovable ? "eject" : "drive"} />
            <span className="nm">
              <span className="t">
                {v.name}
                {v.isReadOnly && v.mountPoint !== STARTUP_MOUNT ? <span className="pill">Read only</span> : null}
                {v.browseOnly ? <span className="pill">Browse only</span> : null}
              </span>
              <Last scan={last.get(v.mountPoint)} now={now} />
            </span>
            <Capacity volume={v} />
            <span className="fig">
              <Size bytes={v.available} />
              <span className="u"> free</span>
            </span>
          </button>
        ))}
      </div>
      <div className="pick places" role="list">
        {props.places.map((p) => (
          <button className="prow" role="listitem" key={p.path} onClick={() => props.onScan(p.path)}>
            <Icon name={placeIcon(p.name)} size={14} />
            <span className="nm">{p.name}</span>
            <span className="p">{tilde(p.path, props.home)}</span>
            <Last scan={last.get(p.path)} now={now} />
          </button>
        ))}
        {recent.map((s) => (
          <button className="prow" role="listitem" key={s.path} onClick={() => props.onScan(s.path)}>
            <Icon name="folder" size={14} />
            <span className="nm">{baseName(s.path)}</span>
            <span className="p">{tilde(s.path, props.home)}</span>
            <Last scan={s} now={now} />
          </button>
        ))}
        <button className="prow" role="listitem" onClick={props.onScanFolder}>
          <Icon name="folder" size={14} />
          <span className="nm">Choose folder…</span>
          <span className="p" />
          <kbd>⇧⌘O</kbd>
        </button>
      </div>
      {props.fda === "denied" ? (
        <div className="fda-row">
          <Icon name="lock" size={14} />
          <span>Full Disk Access is off, so scans miss the folders macOS keeps private.</span>
          <button className="btn sm" onClick={props.onFda}>
            Open Settings…
          </button>
        </div>
      ) : null}
      <div className={props.dragging ? "drop on" : "drop"} aria-hidden>
        {props.dragging ? "Drop to scan this folder" : "Or drop a folder here"}
      </div>
    </div>
  );
}

/** A disk or place picked from the source menu while results or a scan are on screen. */
export function Ready(props: {
  name: string;
  path: string;
  volume: Volume | null;
  note: string | null;
  home: string;
  onScan: () => void;
  onCancel: () => void;
}) {
  const v = props.volume;
  return (
    <div className="centre">
      <div className="c-title">{props.name}</div>
      <div className="u">
        {v ? `${sizeText(v.available)} free of ${sizeText(v.total)}` : tilde(props.path, props.home)}
      </div>
      {props.note ? <p className="c-note">{props.note}</p> : null}
      <div className="c-acts">
        <button className="btn" onClick={props.onCancel}>
          Cancel
        </button>
        <button className="btn primary" onClick={props.onScan}>
          Scan
          <kbd>↩</kbd>
        </button>
      </div>
    </div>
  );
}

/**
 * The ribbon while a scan runs: a whole-volume scan fills toward the volume's own used space
 * (decision 009); a folder, with no known total, sweeps. Should the read pass the used space, the
 * figure is no estimate and the bar stops claiming a share.
 */
export function ScanBar({ bytes, used }: { bytes: number; used: number | null }) {
  const share = used && bytes <= used ? bytes / used : null;
  return (
    <div
      className={share === null ? "ribbon scan open" : "ribbon scan"}
      role="progressbar"
      aria-label="Scan progress"
      aria-valuenow={share === null ? undefined : Math.round(share * 100)}
    >
      <i style={share === null ? undefined : { transform: `scaleX(${share})` }} />
    </div>
  );
}

/** The ribbon above shows how far a volume scan has come; this says what has been read. */
export function Scanning(props: {
  name: string;
  used: number | null;
  started: number;
  progress: ScanProgress | null;
  onStop: () => void;
  onWhy: () => void;
}) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), ELAPSED_TICK_MS);
    return () => clearInterval(t);
  }, []);
  const p = props.progress;
  const bytes = p?.bytes ?? 0;
  const errors = p?.errors ?? 0;
  return (
    <div className="centre scanning">
      <div className="u">Scanning {props.name}</div>
      <div className="c-fig">
        <Size bytes={bytes} />
      </div>
      <div className="u num">
        {props.used && bytes <= props.used ? `of about ${sizeText(props.used)} in use · ` : ""}
        {formatCount(p?.files ?? 0)} files · {clock(Math.max(now - props.started, 0))}
      </div>
      <TailPath className="cur" path={p?.current ?? ""} />
      <div className="c-acts">
        {errors > 0 ? (
          <button className="btn ghost" onClick={props.onWhy}>
            {plural(errors, "item")} couldn’t be read
          </button>
        ) : null}
        <button className="btn" onClick={props.onStop}>
          Stop
          <kbd>⌘.</kbd>
        </button>
      </div>
    </div>
  );
}
