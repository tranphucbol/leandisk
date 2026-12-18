import { useEffect, useState } from "react";
import type { FullDiskAccess, Place, ScanProgress, Unreadable, Volume } from "./api";
import type { Palette } from "./colour";
import { clock, formatCount, plural, sizeText } from "./format";
import { Head } from "./chrome";
import { tilde } from "./tree";
import { Capacity, Icon, Size, TailPath, placeIcon } from "./ui";
import { MIN_BAR } from "./views";

const ELAPSED_TICK_MS = 1000;

// "/" is the sealed system snapshot and always mounts read-only; the files a user can delete live
// on its writable Data volume, reached through firmlinks, so the startup disk is not read-only.
const STARTUP_MOUNT = "/";

export function Start(props: {
  volumes: Volume[];
  places: Place[];
  fda: FullDiskAccess;
  error: string | null;
  home: string;
  onScan: (path: string) => void;
  onScanFolder: () => void;
  openingFda: boolean;
  onOpenFda: () => void;
}) {
  return (
    <div className="start">
      <Head title="Scan a disk or folder" />
      {props.error ? (
        <div className="notice neg" style={{ marginTop: "var(--s4)" }} role="alert">
          <Icon name="warn" size={14} />
          <p>{props.error}</p>
        </div>
      ) : null}
      <div className="vols" style={{ marginTop: "var(--gap)" }}>
        {props.volumes.map((v, i) => {
          return (
            <div className="vcard" key={v.mountPoint}>
              <div className="h">
                <Icon name={v.isRemovable ? "eject" : "drive"} />
                <span className="nm">{v.name}</span>
                {v.isReadOnly && v.mountPoint !== STARTUP_MOUNT ? <span className="pill end">Read only</span> : null}
              </div>
              <div className="fs">
                {v.fileSystem.toUpperCase()}, {v.mountPoint}
              </div>
              <div className="free">
                <Size bytes={v.available} />
                <span className="u"> free</span>
              </div>
              <Capacity volume={v} />
              <div className="of">
                <span>{sizeText(v.used)} used</span>
                <span>{sizeText(v.total)}</span>
              </div>
              <div className="go">
                <button className={i === 0 ? "btn primary" : "btn"} onClick={() => props.onScan(v.mountPoint)}>
                  Scan {v.name}
                </button>
              </div>
            </div>
          );
        })}
      </div>
      <h2 className="sec-h" style={{ marginTop: "var(--s8)" }}>
        Folders
      </h2>
      <div className="places">
        {props.places.map((p) => (
          <div className="place" key={p.path}>
            <Icon name={placeIcon(p.name)} />
            <span className="nm2">
              {p.name}
              <small>{tilde(p.path, props.home)}</small>
            </span>
            <button className="btn sm" onClick={() => props.onScan(p.path)}>
              Scan
            </button>
          </div>
        ))}
      </div>
      <div style={{ marginTop: "var(--s4)" }}>
        <button className="btn" onClick={props.onScanFolder}>
          <Icon name="folder" />
          Scan a folder…
          <kbd>⇧⌘O</kbd>
        </button>
      </div>
      {props.fda === "denied" ? (
        <div className="notice" style={{ marginTop: "var(--s6)" }}>
          <Icon name="info" size={14} />
          <p>Without Full Disk Access, macOS keeps Mail, Messages, Safari and some Library folders out of the scan.</p>
          <button className="btn sm" disabled={props.openingFda} onClick={props.onOpenFda}>
            {props.openingFda ? "Opening System Settings…" : "Open Full Disk Access settings"}
          </button>
        </div>
      ) : null}
    </div>
  );
}

/** A disk or place picked in the sidebar, waiting for the user to start its scan. */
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
    <div className="start">
      <Head
        title={props.name}
        sub={v ? `${v.fileSystem.toUpperCase()}, ${v.mountPoint}` : tilde(props.path, props.home)}
      />
      {v ? (
        <div className="vols" style={{ marginTop: "var(--gap)" }}>
          <div className="vcard">
            <div className="free">
              <Size bytes={v.available} />
              <span className="u"> free</span>
            </div>
            <Capacity volume={v} />
            <div className="of">
              <span>{sizeText(v.used)} used</span>
              <span>{sizeText(v.total)}</span>
            </div>
          </div>
        </div>
      ) : null}
      {props.note ? (
        <div className="notice" style={{ marginTop: "var(--s6)" }}>
          <Icon name="info" size={14} />
          <p>{props.note}</p>
        </div>
      ) : null}
      <div className="ready-go">
        <button className="btn primary" onClick={props.onScan}>
          Scan {props.name}
          <kbd>↩</kbd>
        </button>
        <button className="btn" onClick={props.onCancel}>
          Cancel
        </button>
      </div>
    </div>
  );
}

/** Shown at most; the popover and the sidebar say how many more. */
const ERRORS_SHOWN = 40;

export function Scanning(props: {
  name: string;
  used: number | null;
  started: number;
  progress: ScanProgress | null;
  unreadable: Unreadable[];
  pal: Palette;
  home: string;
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
  const top = p?.topLevel ?? [];
  const biggest = Math.max(top[0]?.bytes ?? 0, 1);
  // A whole-volume scan approaches the volume's own used space from below (decision 009); should it
  // pass it, the figure is no estimate and the bar stops claiming a share.
  const share = props.used && bytes <= props.used ? bytes / props.used : null;
  return (
    <>
      <Head
        title={`Scanning ${props.name}`}
        acts={
          <button className="btn" onClick={props.onStop}>
            Stop scan
            <kbd>⌘.</kbd>
          </button>
        }
      />
      <div style={{ marginTop: "var(--gap)", flex: "none" }}>
        <div className="prog-fig">
          <Size bytes={bytes} />
          <span className="u">
            {" "}
            read{share !== null && props.used ? ` of about ${sizeText(props.used)} in use` : ""}
          </span>
        </div>
        <div
          className={share === null ? "prog-bar open" : "prog-bar"}
          role="progressbar"
          aria-label="Scan progress"
          aria-valuenow={share === null ? undefined : Math.round(share * 100)}
        >
          <i style={share === null ? undefined : { transform: `scaleX(${share})` }} />
        </div>
        <TailPath className="cur" path={p?.current ?? ""} />
        <div className="stats">
          <div>
            Files
            <b className="num">{formatCount(p?.files ?? 0)}</b>
          </div>
          <div>
            Folders
            <b className="num">{formatCount(p?.dirs ?? 0)}</b>
          </div>
          <div>
            Couldn’t read
            <b className={p && p.errors > 0 ? "num warn" : "num"}>{formatCount(p?.errors ?? 0)}</b>
          </div>
          <div>
            Elapsed
            <b className="num">{clock(Math.max(now - props.started, 0))}</b>
          </div>
        </div>
      </div>
      <div className="body">
        <div className="side-col">
          <div className="panel-h">
            <h2>Found so far</h2>
          </div>
          <div className="found">
            {top.map((t, i) => (
              <div className="row" key={t.name}>
                <span className="lbl">
                  <span>{t.name}</span>
                  {t.done ? null : <span className="pill">Reading</span>}
                </span>
                <span className="r num" style={{ textAlign: "right" }}>
                  <Size bytes={t.bytes} />
                </span>
                <i
                  className="b"
                  style={{
                    transform: `scaleX(${Math.max(t.bytes / biggest, MIN_BAR / 100)})`,
                    background: props.pal.hues[i] ?? props.pal.none,
                  }}
                />
              </div>
            ))}
          </div>
        </div>
        <div className="side-col">
          <div className="panel-h">
            <h2>Couldn’t read</h2>
            {props.unreadable.length > 0 ? (
              <button className="btn ghost sm" onClick={props.onWhy}>
                Why?
              </button>
            ) : null}
          </div>
          <div className="errs">
            {props.unreadable.length === 0 ? <p className="quiet">Nothing so far.</p> : null}
            {props.unreadable.slice(0, ERRORS_SHOWN).map((u) => (
              <div className="er" key={u.path}>
                <span className="p">{tilde(u.path, props.home)}</span>
                <small>{u.error}</small>
              </div>
            ))}
            {props.unreadable.length > ERRORS_SHOWN ? (
              <p className="quiet">{plural(props.unreadable.length - ERRORS_SHOWN, "more path")}</p>
            ) : null}
          </div>
        </div>
      </div>
    </>
  );
}
