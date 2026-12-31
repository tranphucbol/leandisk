import { Fragment, useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import type { NodeInfo, Place, UpdateStatus, Volume } from "./api";
import { ago, formatCount, sizeText } from "./format";
import type { Lens, ViewName } from "./store";
import { baseName, tilde } from "./tree";
import { Icon, placeIcon } from "./ui";

/** Crumbs between the first and the last two hide below this window width (docs/design-system.md, Shell). */
const CRUMBS_KEPT = 2;

export function TitleBar({
  searchRef,
  ...props
}: {
  source: { name: string; free: number | null } | null;
  sourceOpen: boolean;
  onSource: () => void;
  crumbs: ReactNode;
  query: string;
  onQuery: (q: string) => void;
  searchRef: RefObject<HTMLInputElement | null>;
  searchable: boolean;
  warn: boolean;
  onWarn: () => void;
  update: UpdateStatus;
  onDownload: () => void;
  onRestart: () => void;
}) {
  return (
    <header className="top" data-tauri-drag-region>
      {props.source ? (
        <button
          className="source"
          aria-haspopup="menu"
          aria-expanded={props.sourceOpen}
          onClick={props.onSource}
          title="Disks and folders"
        >
          <span className="nm">{props.source.name}</span>
          {props.source.free !== null ? <span className="free">{sizeText(props.source.free)} free</span> : null}
          <Icon name="down2" size={12} />
        </button>
      ) : (
        <span className="brand" data-tauri-drag-region>
          leandisk
        </span>
      )}
      <div className="crumb-slot" data-tauri-drag-region>
        {props.crumbs}
      </div>
      {props.searchable ? (
        <label className={props.query ? "search on" : "search"}>
          <Icon name="search" size={13} />
          <input
            ref={searchRef}
            type="search"
            aria-label="Search names or extensions"
            placeholder="Search"
            value={props.query}
            spellCheck={false}
            autoCorrect="off"
            onChange={(e) => props.onQuery(e.target.value)}
          />
        </label>
      ) : null}
      <UpdateDot status={props.update} onDownload={props.onDownload} onRestart={props.onRestart} />
      {props.warn ? (
        <button
          className="ibtn warn"
          aria-label="Some items couldn’t be read"
          title="Couldn’t read"
          onClick={props.onWarn}
        >
          <Icon name="warn" size={14} />
        </button>
      ) : null}
    </header>
  );
}

function UpdateDot(props: { status: UpdateStatus; onDownload: () => void; onRestart: () => void }) {
  const s = props.status;
  if (s.phase === "available")
    return (
      <button className="ibtn upd" onClick={props.onDownload} title={`Download leandisk ${s.version}`}>
        <Icon name="down" size={14} />
      </button>
    );
  if (s.phase === "downloading")
    return (
      <span className="upd-p num" role="status" title={`Downloading leandisk ${s.version}`}>
        {s.total ? `${Math.min(100, Math.floor((s.received / s.total) * 100))}%` : "…"}
      </span>
    );
  if (s.phase === "ready")
    return (
      <button className="ibtn upd" onClick={props.onRestart} title={`Restart to update to ${s.version}`}>
        <Icon name="rescan" size={14} />
      </button>
    );
  return null;
}

/** The volumes, the quick places and a folder picker, under the source button. */
export function SourceMenu(props: {
  volumes: Volume[];
  places: Place[];
  home: string;
  current: string | null;
  /** When each scan that can come back without reading again was made, by path. */
  kept: ReadonlyMap<string, Date>;
  canRescan: boolean;
  onPick: (path: string) => void;
  onChoose: () => void;
  onRescan: () => void;
  onClose: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const { onClose } = props;
  useEffect(() => {
    ref.current?.querySelector<HTMLButtonElement>("button")?.focus();
    const close = (e: MouseEvent) => {
      if (!(e.target instanceof Element && e.target.closest(".src-menu, .source"))) onClose();
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [onClose]);
  const [now] = useState(() => Date.now());
  const scanned = (path: string) => {
    const at = props.kept.get(path);
    return at ? `scanned ${ago(at.getTime(), now)}` : null;
  };
  const known = new Set([...props.volumes.map((v) => v.mountPoint), ...props.places.map((p) => p.path)]);
  const folders = [...props.kept.keys()].filter((path) => !known.has(path));
  return (
    <div className="menu src-menu" ref={ref} role="menu">
      {props.volumes.map((v) => (
        <button
          key={v.mountPoint}
          role="menuitem"
          aria-current={props.current === v.mountPoint}
          onClick={() => props.onPick(v.mountPoint)}
        >
          <Icon name={v.isRemovable ? "eject" : "drive"} size={14} />
          <span className="lbl">{v.name}</span>
          <span className="fig">{scanned(v.mountPoint) ?? `${sizeText(v.available)} free`}</span>
        </button>
      ))}
      <hr />
      {props.places.map((p) => (
        <button
          key={p.path}
          role="menuitem"
          aria-current={props.current === p.path}
          onClick={() => props.onPick(p.path)}
          title={tilde(p.path, props.home)}
        >
          <Icon name={placeIcon(p.name)} size={14} />
          <span className="lbl">{p.name}</span>
          <span className="fig">{scanned(p.path)}</span>
        </button>
      ))}
      {folders.map((path) => (
        <button key={path} role="menuitem" onClick={() => props.onPick(path)} title={tilde(path, props.home)}>
          <Icon name="folder" size={14} />
          <span className="lbl">{baseName(path)}</span>
          <span className="fig">{scanned(path)}</span>
        </button>
      ))}
      <hr />
      <button role="menuitem" onClick={props.onChoose}>
        <Icon name="folder" size={14} />
        <span className="lbl">Choose folder…</span>
        <kbd>⇧⌘O</kbd>
      </button>
      <button role="menuitem" disabled={!props.canRescan} onClick={props.onRescan}>
        <Icon name="rescan" size={14} />
        <span className="lbl">Rescan</span>
        <kbd>⌘R</kbd>
      </button>
    </div>
  );
}

export function Crumbs({ info, self, onZoom }: { info: NodeInfo; self?: boolean; onZoom: (id: number) => void }) {
  // The source button names the scan root, so the crumbs start below it.
  const below = info.ancestors.slice(1);
  const last = self ? below.length : below.length - 1;
  return (
    <nav className="crumbs" aria-label="Path">
      {below.map((c, i) => {
        const mid = i > 0 && i < below.length - CRUMBS_KEPT;
        return (
          <Fragment key={c.id}>
            {i === 1 && mid ? <span className="gap">/ …</span> : null}
            <span className={mid ? "mid" : undefined}>
              <span className="sep">/</span>
              {i === last ? (
                <span className="here">{c.name}</span>
              ) : (
                <button onClick={() => onZoom(c.id)}>{c.name}</button>
              )}
            </span>
          </Fragment>
        );
      })}
    </nav>
  );
}

const VIEWS: { id: ViewName; label: string; key: string; icon: "list" | "map" | "rings" }[] = [
  { id: "list", label: "List", key: "⌘1", icon: "list" },
  { id: "map", label: "Treemap", key: "⌘2", icon: "map" },
  { id: "rings", label: "Sunburst", key: "⌘3", icon: "rings" },
];

const LENSES: { id: Lens; label: string; key: string }[] = [
  { id: "files", label: "Largest files", key: "⌘4" },
  { id: "builds", label: "Build files", key: "⌘5" },
];

/** The row above the ribbon: what the screen shows on the left, how it is drawn on the right. */
export function Head(props: {
  children: ReactNode;
  view: ViewName;
  onView: (v: ViewName) => void;
  lens: Lens | null;
  onLens: (l: Lens) => void;
  searching: boolean;
}) {
  return (
    <div className="head">
      <div className="head-l">{props.children}</div>
      {LENSES.map((l) => (
        <button
          key={l.id}
          className="tog"
          aria-pressed={props.lens === l.id}
          disabled={props.searching}
          onClick={() => props.onLens(l.id)}
          title={`${l.label} (${l.key})`}
        >
          {l.label}
        </button>
      ))}
      <div className="vsw" role="group" aria-label="View">
        {VIEWS.map((v) => (
          <button
            key={v.id}
            aria-pressed={props.view === v.id && props.lens === null && !props.searching}
            aria-label={v.label}
            title={`${v.label} (${v.key})`}
            onClick={() => props.onView(v.id)}
          >
            <Icon name={v.icon} size={14} />
          </button>
        ))}
      </div>
    </div>
  );
}

/** The figure at the head's left: a size and a muted line after it. */
export function Figure({ size, sub }: { size: string; sub?: ReactNode }) {
  return (
    <span className="fig-l">
      <b className="num">{size}</b>
      {sub ? <span className="u">{sub}</span> : null}
    </span>
  );
}

/**
 * Always there, so the basket filling never moves the list: the selection on the left, the basket
 * on the right once it holds something.
 */
export function Footer(props: {
  status: ReactNode;
  count: number;
  size: number;
  freeAfter: number | null;
  reviewing: boolean;
  onReview: () => void;
  onSettings: () => void;
}) {
  return (
    <footer className="foot">
      <div className="status">{props.status}</div>
      {props.count > 0 ? (
        <div className="bk">
          <Icon name="basket" size={14} />
          <span className="bk-n num" key={`${props.count}:${props.size}`}>
            {formatCount(props.count)} · {sizeText(props.size)}
          </span>
          {props.freeAfter !== null ? <span className="u">{sizeText(props.freeAfter)} free after</span> : null}
          <button className={props.reviewing ? "btn sm" : "btn sm primary"} onClick={props.onReview}>
            {props.reviewing ? "Back" : "Review"}
            <kbd>⇧⌘B</kbd>
          </button>
        </div>
      ) : null}
      <button className="ibtn" aria-label="Settings" title="Settings (⌘,)" onClick={props.onSettings}>
        <Icon name="gear" size={15} />
      </button>
    </footer>
  );
}
