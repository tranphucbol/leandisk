import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type {
  DeleteProgress,
  DockerItem,
  DockerReport,
  DockerStep,
  FullDiskAccess,
  Ineligibility,
  Unreadable,
  UpdateStatus,
  Volume,
} from "./api";
import { formatCount, plural, sizeText } from "./format";
import { dockerDetail, dockerKey, dockerTitle, total } from "./rebuild";
import { SHARED_NOTE, parentPath, tilde, whereabouts, type Item } from "./tree";
import { Capacity, Icon, ProgressBar, Size, TailPath } from "./ui";

/** Pixels a tooltip or menu keeps from the window edge, and from the pointer. */
const EDGE = 8;
const TIP_GAP = 14;
const MENU_GAP = 2;

/** Keeps a floating box inside the window, flipping it to the other side of the pointer near an edge. */
function useClamped(x: number, y: number, gap: number) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: x + gap, top: y + gap });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const { width, height } = el.getBoundingClientRect();
    const left = x + gap + width > innerWidth - EDGE ? Math.max(EDGE, x - gap - width) : x + gap;
    const top = y + gap + height > innerHeight - EDGE ? Math.max(EDGE, y - gap - height) : y + gap;
    setPos((p) => (p.left === left && p.top === top ? p : { left, top }));
  }, [x, y, gap]);
  return [ref, pos] as const;
}

/** The first tooltip waits this long; while the pointer moves between targets the next ones show at once. */
const TIP_DELAY_MS = 500;
const TIP_WARM_MS = 300;
let tipWarmUntil = 0;

export function Tip({ item, x, y, home }: { item: Item; x: number; y: number; home: string }) {
  const [ref, pos] = useClamped(x, y, TIP_GAP);
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => setShown(true), performance.now() < tipWarmUntil ? 0 : TIP_DELAY_MS);
    return () => {
      clearTimeout(t);
      tipWarmUntil = performance.now() + TIP_WARM_MS;
    };
  }, []);
  return (
    <div className={shown ? "tip" : "tip wait"} ref={ref} style={pos} role="tooltip">
      <div className="n">{item.name}</div>
      <div className="l">
        {sizeText(item.size)}
        {item.kind === "dir" ? `, ${plural(item.files, "file")}` : ""}
      </div>
      {item.kind === "shared" ? (
        <>
          <div className="p">In {tilde(parentPath(item.path), home)}</div>
          <div className="p note">{SHARED_NOTE}</div>
        </>
      ) : (
        <div className="p">{tilde(item.path, home)}</div>
      )}
    </div>
  );
}

export function Menu(props: {
  item: Item;
  x: number;
  y: number;
  /** Why the item never goes in the basket, or null when it can. */
  locked: string | null;
  shared: boolean;
  inBasket: boolean;
  coveredByParent: boolean;
  onOpen: () => void;
  onReveal: () => void;
  onToggle: () => void;
  onCopy: () => void;
}) {
  const [ref, pos] = useClamped(props.x, props.y, MENU_GAP);
  useLayoutEffect(() => {
    ref.current?.querySelector<HTMLButtonElement>("button:not([disabled])")?.focus();
  }, [ref]);
  return (
    <div className="menu" ref={ref} style={pos} role="menu" onClick={(e) => e.stopPropagation()}>
      <button role="menuitem" disabled={props.shared} onClick={props.onOpen}>
        Open <kbd>⌘O</kbd>
      </button>
      <button role="menuitem" disabled={props.shared} onClick={props.onReveal}>
        Reveal in Finder <kbd>⇧⌘R</kbd>
      </button>
      <hr />
      {props.shared ? (
        <button role="menuitem" disabled>
          Freed with the last copy
        </button>
      ) : props.locked ? (
        <button role="menuitem" disabled>
          {props.locked}
        </button>
      ) : (
        <button role="menuitem" disabled={props.coveredByParent} onClick={props.onToggle}>
          {props.inBasket ? "Remove from basket" : "Add to basket"} <kbd>⌘⌫</kbd>
        </button>
      )}
      <button role="menuitem" disabled={props.shared} onClick={props.onCopy}>
        Copy path <kbd>⌥⌘C</kbd>
      </button>
    </div>
  );
}

function DockerLine({ item, children }: { item: DockerItem; children?: ReactNode }) {
  const detail = dockerDetail(item);
  return (
    <>
      <Icon name={item.kind === "volume" ? "drive" : "file"} />
      <span className="n" title={dockerTitle(item)}>
        {dockerTitle(item)}
      </span>
      <span className="r">
        <Size bytes={item.size} />
      </span>
      {children ?? <span />}
      {detail ? <span className="p">{detail}</span> : null}
    </>
  );
}

export function Review(props: {
  items: Item[];
  total: number;
  /** Deleted through Docker, apart from the files: it has no Trash. */
  docker: DockerItem[];
  volume: Volume | null;
  busy: boolean;
  home: string;
  onRemove: (item: Item) => void;
  onClose: () => void;
  onTrash: () => void;
  onDelete: () => void;
  onRemoveDocker: (item: DockerItem) => void;
  onDeleteDocker: () => void;
}) {
  const v = props.volume;
  const { docker } = props;
  const files = props.items.length > 0;
  const empty = !files && docker.length === 0;
  const both = files && docker.length > 0;
  return (
    <section className="panel" aria-label="Basket">
      <div className="dh">
        <h2>Basket</h2>
        <button className="ibtn" aria-label="Back to the folder" title="Back (Esc)" onClick={props.onClose}>
          <Icon name="x" />
        </button>
      </div>
      {empty ? (
        <p className="quiet">The basket is empty. Add items with + or ⌘⌫.</p>
      ) : (
        <>
          <div className="big">
            <Size bytes={props.total + total(docker)} />
            <span className="u"> in {plural(props.items.length + docker.length, "item")}</span>
          </div>
          {v && files ? (
            <div className="proj">
              <div className="l1">
                <span>{v.name}</span>
                <span>
                  <b>{sizeText(v.available)}</b> free now, <b>{sizeText(v.available + props.total)}</b> after
                </span>
              </div>
              <Capacity volume={v} basket={props.total} />
              <p>Items moved to the Trash keep using space until you empty the Trash.</p>
            </div>
          ) : null}
          <div className="blist">
            {docker.length > 0 ? (
              <>
                <div className="panel-h">
                  <h3>
                    Docker <span className="u">{sizeText(total(docker))}</span>
                  </h3>
                  {both ? (
                    <button className="btn sm danger" disabled={props.busy} onClick={props.onDeleteDocker}>
                      Delete from Docker…
                    </button>
                  ) : null}
                </div>
                <p className="said">Docker has no Trash. These can’t be restored.</p>
                {docker.map((d) => (
                  <div className="bi" key={dockerKey(d)}>
                    <DockerLine item={d}>
                      <button
                        className="rowbtn"
                        aria-label={`Remove ${dockerTitle(d)} from basket`}
                        onClick={() => props.onRemoveDocker(d)}
                      >
                        <Icon name="x" />
                      </button>
                    </DockerLine>
                  </div>
                ))}
              </>
            ) : null}
            {both ? (
              <div className="panel-h gap">
                <h3>
                  Files <span className="u">{sizeText(props.total)}</span>
                </h3>
              </div>
            ) : null}
            {props.items.map((b) => (
              <div className="bi" key={b.id}>
                <Icon name={b.kind === "dir" ? "folder" : "file"} />
                <span className="n">{b.name}</span>
                <span className="r">
                  <Size bytes={b.size} />
                </span>
                <button
                  className="rowbtn"
                  aria-label={`Remove ${b.name} from basket`}
                  onClick={() => props.onRemove(b)}
                >
                  <Icon name="x" />
                </button>
                <TailPath className="p" path={whereabouts(b, props.home)} />
                {b.notInGit?.length ? <span className="p held">Not in git: {b.notInGit.join(", ")}</span> : null}
              </div>
            ))}
          </div>
        </>
      )}
      <div className="dfoot">
        {docker.length > 0 && !files ? (
          <button className="btn danger" disabled={props.busy} onClick={props.onDeleteDocker}>
            Delete from Docker…
          </button>
        ) : (
          <>
            <button className="btn danger" disabled={empty || props.busy} onClick={props.onDelete}>
              {both ? "Delete files permanently…" : "Delete permanently…"}
            </button>
            <button className="btn primary" disabled={empty || props.busy} onClick={props.onTrash}>
              {both ? "Move files to Trash" : "Move to Trash"}
              <kbd>⌘↩</kbd>
            </button>
          </>
        )}
      </div>
    </section>
  );
}

/** A bar and a count of files; it sweeps until the first count arrives. */
function DeleteBar({ progress }: { progress: DeleteProgress | null }) {
  const share = progress && progress.total > 0 ? progress.files / progress.total : null;
  return (
    <div className="del-prog">
      <ProgressBar share={share} label="Delete progress" />
      <p className="num">
        {progress && share !== null
          ? `${formatCount(progress.files)} of ${plural(progress.total, "file")} deleted`
          : "Starting…"}
      </p>
    </div>
  );
}

export interface LastRun {
  mode: "trash" | "delete";
  items: Item[];
  done: Item[];
  failed: { item: Item; error: string }[];
  freed: number;
  /** Free space on the volume before the run. */
  before: number | null;
}

export function Done(props: {
  run: LastRun;
  volume: Volume | null;
  busy: boolean;
  progress: DeleteProgress | null;
  home: string;
  onRetry: (item: Item) => void;
  onReveal: (path: string) => void;
  onOpenTrash: () => void;
  onClose: () => void;
}) {
  const { run, volume: v } = props;
  const trash = run.mode === "trash";
  return (
    <section className="panel" aria-label={trash ? "Moved to Trash" : "Deleted"}>
      <div className="dh">
        <h2>{trash ? "Moved to Trash" : "Deleted"}</h2>
        <button className="ibtn" aria-label="Close" onClick={props.onClose}>
          <Icon name="x" />
        </button>
      </div>
      <div className="done-fig">
        <div className="big">
          <Size bytes={run.freed} />
        </div>
        <span className="u">{trash ? "in the Trash" : "freed"}</span>
      </div>
      <p className="quiet" style={{ marginTop: "var(--s1)" }}>
        {formatCount(run.done.length)} of {plural(run.items.length, "item")}
      </p>
      {props.busy && !trash ? <DeleteBar progress={props.progress} /> : null}
      {v ? (
        <div className="proj">
          <div className="l1">
            <span>{v.name}</span>
            <span>
              <b>{sizeText(v.available)}</b> free
              {!trash && run.before !== null ? `, was ${sizeText(run.before)}` : ""}
            </span>
          </div>
          {trash ? <Capacity volume={v} basket={run.freed} /> : <Capacity volume={v} />}
          {trash ? <p>{sizeText(v.available + run.freed)} free after you empty the Trash.</p> : null}
        </div>
      ) : null}
      {trash && run.done.some((i) => i.notInGit) ? (
        <p className="quiet">If you put a worktree back, switch to its branch again.</p>
      ) : null}
      <div className="blist">
        {run.failed.length > 0 ? (
          <>
            <div className="panel-h">
              <h3>{plural(run.failed.length, "item")} failed</h3>
            </div>
            {run.failed.map(({ item, error }) => (
              <div key={item.id}>
                <div className="bi fail">
                  <Icon name={item.kind === "dir" ? "folder" : "file"} />
                  <span className="n">{item.name}</span>
                  <span className="r">
                    <Size bytes={item.size} />
                  </span>
                  <span />
                  <span className="p">{error}</span>
                </div>
                <div className="bi-acts">
                  <button className="btn sm" disabled={props.busy} onClick={() => props.onRetry(item)}>
                    Try again
                  </button>
                  <button className="btn sm" onClick={() => props.onReveal(item.path)}>
                    Reveal in Finder
                  </button>
                </div>
              </div>
            ))}
          </>
        ) : null}
        {run.done.length > 0 ? (
          <>
            <div className={run.failed.length > 0 ? "panel-h gap" : "panel-h"}>
              <h3>
                {formatCount(run.done.length)} {trash ? "moved" : "deleted"}
              </h3>
            </div>
            {run.done.map((b) => (
              <div className="bi" key={b.id}>
                <Icon name={b.kind === "dir" ? "folder" : "file"} />
                <span className="n">{b.name}</span>
                <span className="r">
                  <Size bytes={b.size} />
                </span>
                <span />
                <TailPath className="p" path={whereabouts(b, props.home)} />
              </div>
            ))}
          </>
        ) : null}
      </div>
      <div className="dfoot">
        {trash ? (
          <button className="btn lead" onClick={props.onOpenTrash}>
            Open Trash
          </button>
        ) : null}
        <button className="btn primary" onClick={props.onClose}>
          Done
        </button>
      </div>
    </section>
  );
}

export function DockerDone(props: {
  run: DockerReport;
  busy: boolean;
  onRetry: (item: DockerItem) => void;
  onClose: () => void;
}) {
  const { deleted, failed, freed } = props.run;
  return (
    <section className="panel" aria-label="Deleted from Docker">
      <div className="dh">
        <h2>Deleted from Docker</h2>
        <button className="ibtn" aria-label="Close" onClick={props.onClose}>
          <Icon name="x" />
        </button>
      </div>
      <div className="done-fig">
        <div className="big">
          <Size bytes={freed} />
        </div>
        <span className="u">freed in Docker</span>
      </div>
      <p className="quiet" style={{ marginTop: "var(--s1)" }}>
        {formatCount(deleted.length)} of {plural(deleted.length + failed.length, "item")}.
        {freed > 0 ? " This Mac’s free space can take a minute to show it." : ""}
      </p>
      <div className="blist">
        {failed.length > 0 ? (
          <div className="panel-h">
            <h3>{plural(failed.length, "item")} failed</h3>
          </div>
        ) : null}
        {failed.map(({ item, error }) => (
          <div key={dockerKey(item)}>
            <div className="bi fail">
              <DockerLine item={item} />
              <span className="p">{error}</span>
            </div>
            <div className="bi-acts">
              <button className="btn sm" disabled={props.busy} onClick={() => props.onRetry(item)}>
                Try again
              </button>
            </div>
          </div>
        ))}
        {deleted.length > 0 ? (
          <div className={failed.length > 0 ? "panel-h gap" : "panel-h"}>
            <h3>{formatCount(deleted.length)} deleted</h3>
          </div>
        ) : null}
        {deleted.map((d) => (
          <div className="bi" key={dockerKey(d)}>
            <DockerLine item={d} />
          </div>
        ))}
      </div>
      <div className="dfoot">
        <button className="btn primary" onClick={props.onClose}>
          Done
        </button>
      </div>
    </section>
  );
}

/** Keeps Tab inside a modal: nothing behind the scrim can be reached while it is open. */
function trapFocus(e: KeyboardEvent<HTMLElement>) {
  if (e.key !== "Tab") return;
  const stops = [...e.currentTarget.querySelectorAll<HTMLElement>("button:not([disabled])")];
  const first = stops[0];
  const last = stops[stops.length - 1];
  if (!first || !last) return;
  if (e.shiftKey && document.activeElement === first) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && document.activeElement === last) {
    e.preventDefault();
    first.focus();
  }
}

function holds(holding: number, of: number): string {
  if (of === 1) return "It holds";
  return holding === 1 ? "One holds" : `${formatCount(holding)} hold`;
}

export function ConfirmDelete(props: {
  items: Item[];
  total: number;
  busy: boolean;
  progress: DeleteProgress | null;
  onCancel: () => void;
  onDelete: () => void;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => cancel.current?.focus(), []);
  const n = props.items.length;
  const what = n === 1 ? props.items[0].name : `${formatCount(n)} items`;
  // These are named in full, since nothing can bring their files back.
  const holding = props.items.filter((b) => b.notInGit?.length);
  const others = props.items.filter((b) => !b.notInGit?.length);
  return (
    <div className="scrim" onClick={props.onCancel}>
      <div
        className="dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="dlg-t"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => trapFocus(e)}
      >
        <h2 id="dlg-t">{props.busy ? `Deleting ${what}` : `Delete ${what} permanently?`}</h2>
        {props.busy ? (
          <DeleteBar progress={props.progress} />
        ) : (
          <p>
            {sizeText(props.total)} will be erased now. {n === 1 ? "It won’t" : "These items won’t"} go to the Trash,
            and you can’t undo this.
            {holding.length > 0 ? ` ${holds(holding.length, n)} files git doesn’t have.` : null}
          </p>
        )}
        <ul className={holding.length > 0 ? "all" : undefined}>
          {holding.map((b) => (
            <li key={b.id} className="holds">
              <span>{b.name}</span>
              <span className="num u">{sizeText(b.size)}</span>
              <div>{b.notInGit?.join(", ")}</div>
            </li>
          ))}
          {others.slice(0, 3).map((b) => (
            <li key={b.id}>
              <span>{b.name}</span>
              <span className="num u">{sizeText(b.size)}</span>
            </li>
          ))}
          {others.length > 3 ? (
            <li>
              <span className="u">and {formatCount(others.length - 3)} more</span>
              <span />
            </li>
          ) : null}
        </ul>
        <div className="bt">
          <button className="btn" ref={cancel} disabled={props.busy} onClick={props.onCancel}>
            Cancel
          </button>
          <button className="btn danger-fill" disabled={props.busy} onClick={props.onDelete}>
            {props.busy ? "Deleting…" : "Delete permanently"}
          </button>
        </div>
      </div>
    </div>
  );
}

/** What is lost with each kind; the worst one present is said. */
function dockerLoss(items: DockerItem[]): string {
  const has = (kind: DockerItem["kind"]) => items.some((i) => i.kind === kind);
  if (has("volume")) return "Data in the volumes is lost.";
  if (has("container")) return "Files inside the containers are lost.";
  if (has("image")) return "An image built on this Mac has to be built again.";
  return "The next image build is slower.";
}

/** Docker says nothing of how far one item is, so the bar moves by whole items and names the one it is on. */
function DockerBar({ items, done }: { items: DockerItem[]; done: number }) {
  const current = items[Math.min(done, items.length - 1)];
  return (
    <div className="del-prog">
      <ProgressBar share={done > 0 ? done / items.length : null} label="Delete progress" />
      {items.length > 1 ? (
        <p className="now" role="status">
          <span>{done < items.length ? dockerTitle(current) : "Finishing…"}</span>
          <span className="num">
            {formatCount(done)} of {formatCount(items.length)}
          </span>
        </p>
      ) : null}
    </div>
  );
}

/** Names every item: unlike a folder in the basket, a volume can't be looked into or brought back. */
export function ConfirmDocker(props: {
  items: DockerItem[];
  busy: boolean;
  step: DockerStep | null;
  onCancel: () => void;
  onDelete: () => void;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => cancel.current?.focus(), []);
  const n = props.items.length;
  const what = n === 1 ? dockerTitle(props.items[0]) : `${formatCount(n)} items`;
  const at = props.busy ? (props.step?.done ?? 0) : -1;
  const current = useRef<HTMLLIElement>(null);
  useEffect(() => {
    current.current?.scrollIntoView({ block: "nearest" });
  }, [at]);
  return (
    <div className="scrim" onClick={props.onCancel}>
      <div
        className="dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="dlg-t"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => trapFocus(e)}
      >
        <h2 id="dlg-t">{props.busy ? `Deleting ${what} from Docker` : `Delete ${what} from Docker?`}</h2>
        {props.busy ? (
          <DockerBar items={props.items} done={at} />
        ) : (
          <p>{dockerLoss(props.items)} Docker has no Trash, so you can’t undo this.</p>
        )}
        <ul className="all">
          {props.items.map((d, i) => (
            <li key={dockerKey(d)} ref={i === at ? current : undefined} className={i < at ? "past" : undefined}>
              <span title={dockerTitle(d)}>
                {dockerTitle(d)}
                {d.unnamed && d.database ? <span className="u"> {d.title}</span> : null}
              </span>
              <span className="num u">{sizeText(d.size)}</span>
            </li>
          ))}
        </ul>
        <div className="bt">
          <button className="btn" ref={cancel} disabled={props.busy} onClick={props.onCancel}>
            Cancel
          </button>
          <button className="btn danger-fill" disabled={props.busy} onClick={props.onDelete}>
            {props.busy ? "Deleting…" : "Delete from Docker"}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Shown at most in the popover. */
const PATHS_SHOWN = 4;

export function FdaPop(props: {
  count: number;
  unreadable: Unreadable[];
  fda: FullDiskAccess;
  scanName: string;
  home: string;
  onClose: () => void;
  onOpen: () => void;
}) {
  const granted = props.fda === "granted";
  return (
    <div className="pop" role="dialog" aria-labelledby="fda-t">
      <h2 id="fda-t">
        {props.count > 0 ? `${plural(props.count, "item")} couldn’t be read` : "Full Disk Access is off"}
      </h2>
      <p>
        {props.count === 0
          ? "macOS keeps some folders private until leandisk has Full Disk Access, so a scan would miss their sizes."
          : granted
            ? "leandisk has Full Disk Access, so macOS refused these for another reason. Their sizes are missing from the map."
            : "macOS keeps these folders private until leandisk has Full Disk Access, so their sizes are missing from the map."}
      </p>
      {props.unreadable.length > 0 ? (
        <div className="paths">
          {props.unreadable.slice(0, PATHS_SHOWN).map((u) => (
            <div key={u.path} title={u.error}>
              {tilde(u.path, props.home)}
            </div>
          ))}
          {props.count > PATHS_SHOWN ? <div>and {formatCount(props.count - PATHS_SHOWN)} more</div> : null}
        </div>
      ) : null}
      {granted ? null : (
        <ol>
          <li>Open Privacy &amp; Security, Full Disk Access.</li>
          <li>Turn on leandisk. macOS asks to quit and reopen it.</li>
          <li>Scan {props.scanName} again.</li>
        </ol>
      )}
      <div className="bt">
        <button className="btn" onClick={props.onClose}>
          {granted ? "Close" : "Not now"}
        </button>
        {granted ? null : (
          <button className="btn primary" onClick={props.onOpen}>
            Open Full Disk Access settings
          </button>
        )}
      </div>
    </div>
  );
}

/** Asked before restarting: installing quits the app, and the scan and the basket live only in memory. */
export function ConfirmRestart(props: { version: string; busy: boolean; onCancel: () => void; onRestart: () => void }) {
  const cancel = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => cancel.current?.focus(), []);
  return (
    <div className="scrim" onClick={props.onCancel}>
      <div
        className="dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="dlg-t"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => trapFocus(e)}
      >
        <h2 id="dlg-t">Restart to install leandisk {props.version}?</h2>
        <p>leandisk quits and opens again. The current scan and the basket are cleared.</p>
        <p>
          If leandisk has Full Disk Access, macOS may forget it after the update. Then remove leandisk with − in Privacy
          &amp; Security, Full Disk Access, and add it again with +.
        </p>
        <div className="bt">
          <button className="btn" ref={cancel} disabled={props.busy} onClick={props.onCancel}>
            Cancel
          </button>
          <button className="btn primary" disabled={props.busy} onClick={props.onRestart}>
            {props.busy ? "Restarting…" : "Restart"}
          </button>
        </div>
      </div>
    </div>
  );
}

const UNSUPPORTED: Record<Ineligibility, string> = {
  diskImage: "leandisk is running from a disk image. Drag it to Applications and reopen it.",
  translocated: "macOS is running leandisk from a temporary copy. Move it to Applications and reopen it.",
  notWritable: "leandisk can’t write to the folder it’s in. Install the next version from the DMG.",
  unpackaged: "This is a development build.",
};

/** The phases a manual check or a failed download owes the user a dialog for. */
export type UpdateAnswerStatus = Extract<
  UpdateStatus,
  { phase: "current" | "available" | "ready" | "unsupported" | "failed" }
>;

export function isAnswer(s: UpdateStatus): s is UpdateAnswerStatus {
  return ["current", "available", "ready", "unsupported", "failed"].includes(s.phase);
}

export function UpdateAnswer(props: {
  status: UpdateAnswerStatus;
  onClose: () => void;
  onDownload: () => void;
  onRestart: () => void;
  onReleasePage: (url: string) => void;
}) {
  const s = props.status;
  const main = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => main.current?.focus(), []);
  const ok = (
    <button className="btn primary" ref={main} onClick={props.onClose}>
      OK
    </button>
  );
  let title: string;
  let body: ReactNode;
  let buttons: ReactNode = ok;
  switch (s.phase) {
    case "current":
      title = "leandisk is up to date";
      body = <p>leandisk {s.version} is the latest version.</p>;
      break;
    case "unsupported":
      title = "leandisk can’t update itself";
      body = <p>{UNSUPPORTED[s.reason]}</p>;
      break;
    case "failed":
      title = s.message;
      body = s.detail ? <p className="detail">{s.detail}</p> : null;
      break;
    case "available":
    case "ready": {
      const ready = s.phase === "ready";
      const page = s.releasePage;
      title = ready ? `leandisk ${s.version} is ready to install` : `leandisk ${s.version} is available`;
      body = (
        <p>{ready ? "It installs when leandisk restarts." : "It downloads in the background, then asks to restart."}</p>
      );
      buttons = (
        <>
          <button className="btn ghost lead" onClick={() => props.onReleasePage(page)}>
            Release notes
          </button>
          <button className="btn" onClick={props.onClose}>
            Not now
          </button>
          <button className="btn primary" ref={main} onClick={ready ? props.onRestart : props.onDownload}>
            {ready ? "Restart to update" : "Download"}
          </button>
        </>
      );
      break;
    }
  }
  return (
    <div className="scrim" onClick={props.onClose}>
      <div
        className="dialog"
        role={s.phase === "failed" ? "alertdialog" : "dialog"}
        aria-modal="true"
        aria-labelledby="dlg-t"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => trapFocus(e)}
      >
        <h2 id="dlg-t">{title}</h2>
        {body}
        <div className="bt">{buttons}</div>
      </div>
    </div>
  );
}
