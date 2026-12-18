import type { ReactNode, RefObject } from "react";
import type { FullDiskAccess, NodeInfo, Place, UpdateStatus, Volume } from "./api";
import { plural, sizeText } from "./format";
import type { ViewName } from "./store";
import { SYSTEM_THEME, THEMES } from "./theme";
import { Capacity, Icon, Mark, Size, placeIcon } from "./ui";

export function Sidebar(props: {
  volumes: Volume[];
  places: Place[];
  current: string | null;
  scanning: string | null;
  basketVolume: string | null;
  basketSize: number;
  placeSize: (path: string) => number | undefined;
  onPick: (path: string) => void;
  onOpen: (path: string) => void;
  onScanFolder: () => void;
  unreadable: number;
  fda: FullDiskAccess;
  onWhy: () => void;
  theme: string;
  onTheme: (id: string) => void;
}) {
  const { volumes, places, current, scanning, basketVolume, basketSize, placeSize } = props;
  return (
    <aside className="side" aria-label="Disks and places">
      <div className="brand" data-tauri-drag-region>
        <Mark />
        leandisk
      </div>
      <div className="side-scroll">
        <div className="grp">Disks</div>
        {volumes.map((v) => {
          const bk = basketVolume === v.mountPoint ? Math.min(basketSize, v.used) : 0;
          return (
            <button
              key={v.mountPoint}
              className="nav-row vol"
              aria-current={current === v.mountPoint}
              onClick={() =>
                placeSize(v.mountPoint) !== undefined ? props.onOpen(v.mountPoint) : props.onPick(v.mountPoint)
              }
              title={v.mountPoint}
            >
              <span className="top">
                <Icon name={v.isRemovable ? "eject" : "drive"} />
                <span className="lbl">{v.name}</span>
                {scanning === v.mountPoint ? <span className="fig">Scanning</span> : null}
              </span>
              <Capacity volume={v} basket={bk} />
              <span className="meta">
                <span>{sizeText(v.available)} free</span>
                {bk > 0 ? <b>+{sizeText(bk)}</b> : null}
              </span>
            </button>
          );
        })}
        <div className="grp">Places</div>
        {places.map((p) => {
          const size = placeSize(p.path);
          return (
            <button
              key={p.path}
              className="nav-row"
              aria-current={current === p.path}
              title={p.path}
              onClick={() => (size !== undefined ? props.onOpen(p.path) : props.onPick(p.path))}
            >
              <Icon name={placeIcon(p.name)} />
              <span className="lbl">{p.name}</span>
              {size !== undefined ? (
                <span className="fig num">{sizeText(size)}</span>
              ) : scanning === p.path ? (
                <span className="fig">Scanning</span>
              ) : null}
            </button>
          );
        })}
        <button className="nav-row" onClick={props.onScanFolder}>
          <Icon name="plus" />
          <span className="lbl">Scan a folder…</span>
          <kbd>⇧⌘O</kbd>
        </button>
        <div className="grow" />
      </div>
      {props.unreadable > 0 ? (
        <button className="side-foot" onClick={props.onWhy}>
          <Icon name="warn" size={14} />
          <span>
            <u>{plural(props.unreadable, "item")}</u> couldn’t be read.
            {props.fda === "granted" ? "" : " Grant Full Disk Access to include them."}
          </span>
        </button>
      ) : null}
      <label className="theme-pick">
        Theme
        <select
          value={props.theme}
          onChange={(e) => {
            props.onTheme(e.target.value);
            // Give the keys back to the window, or the arrows keep changing the theme.
            e.target.blur();
          }}
        >
          <option value={SYSTEM_THEME}>Match macOS</option>
          {THEMES.map((t) => (
            <option key={t.id} value={t.id}>
              {t.name}
            </option>
          ))}
        </select>
      </label>
    </aside>
  );
}

export function TitleBar({
  searchRef,
  ...props
}: {
  canBack: boolean;
  canFwd: boolean;
  onBack: () => void;
  onFwd: () => void;
  query: string;
  onQuery: (q: string) => void;
  searchRef: RefObject<HTMLInputElement | null>;
  searchable: boolean;
  canRescan: boolean;
  onRescan: () => void;
  basketCount: number;
  basketSize: number;
  onBasket: () => void;
  update: UpdateStatus;
  onDownload: () => void;
  onRestart: () => void;
}) {
  return (
    <div className="top" data-tauri-drag-region>
      <div className="top-l" data-tauri-drag-region>
        <button className="ibtn" aria-label="Back" title="Back (⌘[)" disabled={!props.canBack} onClick={props.onBack}>
          <Icon name="back" />
        </button>
        <button
          className="ibtn"
          aria-label="Forward"
          title="Forward (⌘])"
          disabled={!props.canFwd}
          onClick={props.onFwd}
        >
          <Icon name="fwd" />
        </button>
      </div>
      <label className={props.searchable ? "search" : "search off"}>
        <Icon name="search" size={14} />
        <input
          ref={searchRef}
          type="search"
          aria-label="Search names or extensions"
          placeholder={props.searchable ? "Search names or extensions" : "Search after a scan"}
          disabled={!props.searchable}
          value={props.query}
          spellCheck={false}
          autoCorrect="off"
          onChange={(e) => props.onQuery(e.target.value)}
        />
        <kbd>⌘F</kbd>
      </label>
      <div className="top-r" data-tauri-drag-region>
        <UpdateChip status={props.update} onDownload={props.onDownload} onRestart={props.onRestart} />
        <button
          className="ibtn"
          aria-label="Rescan"
          title="Rescan (⌘R)"
          disabled={!props.canRescan}
          onClick={props.onRescan}
        >
          <Icon name="rescan" />
        </button>
        <button className="basket-btn" onClick={props.onBasket} title="Basket (⇧⌘B)">
          <Icon name="basket" />
          Basket
          {props.basketCount > 0 ? (
            <>
              <span className="n">{props.basketCount}</span>
              <span className="num">{sizeText(props.basketSize)}</span>
            </>
          ) : (
            <span className="z">empty</span>
          )}
        </button>
      </div>
    </div>
  );
}

/** Sits left of Rescan in the right-aligned group, so a chip coming and going never moves Rescan or Basket. */
function UpdateChip(props: { status: UpdateStatus; onDownload: () => void; onRestart: () => void }) {
  const s = props.status;
  if (s.phase === "available")
    return (
      <button className="chip" onClick={props.onDownload} title={`Download leandisk ${s.version}`}>
        <Icon name="down" />
        Update {s.version}
      </button>
    );
  if (s.phase === "downloading")
    return (
      <span className="chip progress" role="status">
        <Icon name="down" />
        <span>
          Downloading
          {s.total ? <span className="num"> {Math.min(100, Math.floor((s.received / s.total) * 100))}%</span> : "…"}
        </span>
      </span>
    );
  if (s.phase === "ready")
    return (
      <button className="chip" onClick={props.onRestart}>
        <Icon name="down" />
        Restart to update {s.version}
      </button>
    );
  return null;
}

const TABS: { id: ViewName; label: string; key: string }[] = [
  { id: "sunburst", label: "Sunburst", key: "⌘1" },
  { id: "treemap", label: "Treemap", key: "⌘2" },
  { id: "list", label: "List", key: "⌘3" },
  { id: "largest", label: "Largest files", key: "⌘4" },
];

export function Crumbs({ info, self, onZoom }: { info: NodeInfo; self?: boolean; onZoom: (id: number) => void }) {
  const above = self ? info.ancestors : info.ancestors.slice(0, -1);
  return (
    <nav className="crumbs" aria-label="Path">
      {above.map((c, i) => (
        <span key={c.id}>
          {i > 0 ? <span className="sep">›</span> : null}
          <button onClick={() => onZoom(c.id)}>{c.name}</button>
        </span>
      ))}
      {above.length > 0 ? <span className="sep">›</span> : null}
    </nav>
  );
}

export function Tabs(props: {
  view: ViewName;
  searching: boolean;
  onView: (v: ViewName) => void;
  scannedAt: Date | null;
}) {
  const time = props.scannedAt?.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  return (
    <div className="tabs" role="tablist">
      {TABS.map((t) => (
        <button
          key={t.id}
          role="tab"
          className="tab"
          aria-selected={props.view === t.id}
          title={`${t.label} (${t.key})`}
          onClick={() => props.onView(t.id)}
        >
          {t.label}
        </button>
      ))}
      {props.searching ? (
        <button
          role="tab"
          className="tab"
          aria-selected={props.view === "search"}
          onClick={() => props.onView("search")}
        >
          Search results
        </button>
      ) : null}
      {time ? <span className="end">Scanned at {time}</span> : null}
    </div>
  );
}

export function Head(props: { title: ReactNode; size?: number; sub?: ReactNode; acts?: ReactNode }) {
  return (
    <div className="head">
      <div className="t">
        <h1>
          {props.title}
          {props.size !== undefined ? (
            <span className="sz">
              <Size bytes={props.size} />
            </span>
          ) : null}
        </h1>
        {props.sub ? <p className="sub">{props.sub}</p> : null}
      </div>
      {props.acts ? <div className="acts">{props.acts}</div> : null}
    </div>
  );
}
