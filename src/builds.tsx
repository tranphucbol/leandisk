import { useEffect, type ReactNode } from "react";
import type { BuildFile, BuildFiles, CheckStep, DockerItem, DockerUsage, Worktree } from "./api";
import { formatCount, plural, sizeText } from "./format";
import {
  buildItem,
  dockerGroups,
  dockerKey,
  dockerTitle,
  fullyInGit,
  inGroup,
  partsTotal,
  since,
  total,
  totalOf,
  worktreeItem,
  type Split,
} from "./rebuild";
import type { Ctx } from "./store";
import { parentPath, tilde, type Item } from "./tree";
import { Icon, Size, TailPath, Working } from "./ui";
import { RowBasket } from "./views";

/** Rows a group shows before the rest fold into one. */
const SHOWN = 6;
const SECONDS = 1000;

/** In the order of the groups below, each in its own hue of the theme. */
const PARTS = [
  ["projects", 1],
  ["worktrees", 4],
  ["caches", 2],
  ["docker", 3],
] as const;

/** The head's ribbon for this screen: the parts of its figure. */
export function BuildRibbon({ parts }: { parts: Split }) {
  const sum = partsTotal(parts);
  return (
    <div
      className="ribbon builds"
      role="img"
      aria-label={`Idle build folders ${sizeText(parts.projects)}, unused worktrees ${sizeText(parts.worktrees)}, caches ${sizeText(parts.caches)}, Docker build cache ${sizeText(parts.docker)}`}
    >
      {sum > 0
        ? PARTS.map(([part, hue]) => (
            <i
              key={part}
              data-part={part}
              style={{ width: `${(parts[part] / sum) * 100}%`, background: `var(--branch-${hue})` }}
            />
          ))
        : null}
    </div>
  );
}

/**
 * Moves the focus between rows of every kind and works their controls, so the list reads the same to
 * the keyboard and to VoiceOver. Returns whether the key was one of its own.
 */
export function rowKey(e: KeyboardEvent): boolean {
  const list = document.querySelector<HTMLElement>(".rows[role=treegrid]");
  if (!list) return false;
  const rows = [...list.querySelectorAll<HTMLElement>("[role=row]")];
  const focused = document.activeElement?.closest<HTMLElement>("[role=row]");
  const row = focused && list.contains(focused) ? focused : null;
  if (e.metaKey) {
    if (e.key !== "Backspace" || !row) return false;
    row.querySelector<HTMLButtonElement>("button.rb:not([disabled])")?.click();
    return true;
  }
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    const i = row ? rows.indexOf(row) : -1;
    rows[e.key === "ArrowDown" ? Math.min(i + 1, rows.length - 1) : Math.max(i - 1, 0)]?.focus();
    return true;
  }
  const fold = row?.querySelector<HTMLButtonElement>("button.chev");
  if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
    if (fold && (fold.getAttribute("aria-expanded") === "true") === (e.key === "ArrowLeft")) fold.click();
    return true;
  }
  if (e.key === "Enter" && row === document.activeElement) {
    fold?.click();
    return true;
  }
  return false;
}

function Chevron({ open, label, onClick }: { open: boolean; label: string; onClick: () => void }) {
  return (
    <button
      className={open ? "chev open" : "chev"}
      tabIndex={-1}
      aria-expanded={open}
      aria-label={label}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
    >
      <Icon name="chev" size={12} />
    </button>
  );
}

function note(b: BuildFile): string | null {
  if (b.usedBy !== null) return `In use by ${b.usedBy}`;
  if (b.caution === "mavenLocal" && b.localOnly) return `${plural(b.localOnly, "version")} exist only here`;
  if (b.caution === "browsers") return "Tests need these installed again";
  return null;
}

function BuildRow({ ctx, build: b }: { ctx: Ctx; build: BuildFile }) {
  const project = b.activeAt !== null;
  return (
    <FolderRow
      ctx={ctx}
      item={buildItem(b)}
      title={b.title}
      leaf={project ? b.row.name : undefined}
      said={note(b)}
      path={project ? parentPath(b.row.path) : b.row.path}
      activeAt={b.activeAt}
      usedBy={b.usedBy}
    />
  );
}

function WorktreeRow({ ctx, worktree: w, deep }: { ctx: Ctx; worktree: Worktree; deep: boolean }) {
  return (
    <FolderRow
      ctx={ctx}
      item={worktreeItem(w)}
      title={w.title}
      said={w.usedBy !== null ? `In use by ${w.usedBy}` : w.notInGit.join(", ") || null}
      path={parentPath(w.row.path)}
      activeAt={w.activeAt}
      usedBy={w.usedBy}
      deep={deep}
    />
  );
}

function FolderRow(props: {
  ctx: Ctx;
  item: Item;
  title: string;
  /** The folder that goes, when the title is its project's. */
  leaf?: string;
  /** Said in place of the path. */
  said: string | null;
  path: string;
  activeAt: number | null;
  usedBy: string | null;
  deep?: boolean;
}) {
  const { ctx, item, said, usedBy } = props;
  return (
    <div
      role="row"
      className={`tr build${props.deep ? " deep" : ""}${ctx.sel?.id === item.id ? " sel" : ""}`}
      tabIndex={-1}
      onFocus={() => ctx.select(item)}
      onClick={() => ctx.select(item)}
      onContextMenu={(e) => {
        e.preventDefault();
        ctx.menu(item, { x: e.clientX, y: e.clientY });
      }}
    >
      <span role="gridcell" className="nmc">
        <span className="chev" />
        <span className="t" title={item.name}>
          {props.title}
        </span>
        {props.leaf !== undefined ? <span className="leaf">/{props.leaf}</span> : null}
      </span>
      {said ? (
        <span role="gridcell" className="path said" title={said}>
          {said}
        </span>
      ) : (
        <TailPath className="path" path={tilde(props.path, ctx.home)} />
      )}
      <span role="gridcell" className="when">
        {props.activeAt !== null ? since(props.activeAt) : ""}
      </span>
      <span role="gridcell" className="r">
        <Size bytes={item.size} />
      </span>
      <span role="gridcell" className="end">
        {usedBy !== null ? (
          <span className="rb lock" title={`Quit ${usedBy} first`} role="img" aria-label={`In use by ${usedBy}`}>
            <Icon name="lock" size={14} />
          </span>
        ) : (
          <RowBasket ctx={ctx} item={item} />
        )}
      </span>
    </div>
  );
}

function dockerWhen(i: DockerItem): string {
  if (i.kind === "image") return since(Number(i.created) * SECONDS);
  if (i.kind === "volume" && i.created) return since(Date.parse(i.created));
  return "";
}

/** The line beside a Docker item, and whether it warns or only identifies. */
function dockerNote(i: DockerItem): { text: string; said: boolean } {
  if (i.kind === "buildCache") return { text: "The next image build is slower", said: true };
  if (i.kind === "container") return { text: i.created, said: false };
  if (i.kind === "image") return { text: i.tags.slice(1).join(", "), said: false };
  if (i.unnamed) return { text: i.database ? i.title : "", said: false };
  return { text: i.database ?? "", said: true };
}

function DockerRow(props: {
  item: DockerItem;
  deep?: boolean;
  added: boolean;
  onToggle: () => void;
  onFocus: () => void;
}) {
  const i = props.item;
  const title = dockerTitle(i);
  const { text, said } = dockerNote(i);
  return (
    <div role="row" className={props.deep ? "tr build deep" : "tr build"} tabIndex={-1} onFocus={props.onFocus}>
      <span role="gridcell" className="nmc">
        <span className="chev" />
        <span className="t" title={title}>
          {title}
        </span>
      </span>
      <span role="gridcell" className={said ? "path said" : "path"} title={text}>
        {text}
      </span>
      <span role="gridcell" className="when">
        {dockerWhen(i)}
      </span>
      <span role="gridcell" className="r">
        <Size bytes={i.size} />
      </span>
      <span role="gridcell" className="end">
        <button
          className={props.added ? "rb in" : "rb"}
          aria-label={props.added ? `Remove ${title} from basket` : `Add ${title} to basket`}
          title={props.added ? "Remove from basket" : "Add to basket"}
          onClick={props.onToggle}
        >
          <Icon name={props.added ? "check" : "plus"} size={14} />
        </button>
      </span>
    </div>
  );
}

function Group(props: {
  /** The ribbon's segment for this group; a group outside the figure has none. */
  part?: keyof Split;
  title: string;
  note: string;
  size: number | null;
  open: boolean;
  onToggle: () => void;
  onFocus: () => void;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <>
      <div
        role="row"
        className="tr grp"
        data-part={props.part}
        tabIndex={-1}
        onFocus={props.onFocus}
        onClick={props.onToggle}
      >
        <span role="gridcell" className="nmc">
          <Chevron
            open={props.open}
            label={`${props.open ? "Collapse" : "Expand"} ${props.title}`}
            onClick={props.onToggle}
          />
          <b>{props.title}</b>
          <span className="note">{props.note}</span>
        </span>
        <span role="gridcell" className="act">
          {props.action}
        </span>
        <span role="gridcell" className="r">
          {props.size !== null ? <Size bytes={props.size} /> : null}
        </span>
        <span role="gridcell" />
      </div>
      {props.open ? props.children : null}
    </>
  );
}

/** A row that opens onto more rows, one level in. */
function Fold(props: {
  title: string;
  note?: string;
  size: number;
  deep?: boolean;
  open: boolean;
  onToggle: () => void;
  onFocus: () => void;
}) {
  return (
    <div
      role="row"
      className={props.deep ? "tr build deep" : "tr build"}
      tabIndex={-1}
      onFocus={props.onFocus}
      onClick={props.onToggle}
    >
      <span role="gridcell" className="nmc">
        <Chevron
          open={props.open}
          label={`${props.open ? "Collapse" : "Expand"} ${props.title}`}
          onClick={props.onToggle}
        />
        <span className={props.note === undefined ? "t u" : "t"}>{props.title}</span>
      </span>
      <span role="gridcell" className="path said">
        {props.note}
      </span>
      <span role="gridcell" className="when" />
      <span role="gridcell" className="r">
        <Size bytes={props.size} />
      </span>
      <span role="gridcell" className="end" />
    </div>
  );
}

export function BuildFilesView(props: {
  ctx: Ctx;
  name: string;
  files: BuildFiles | null;
  /** How far the check has come, while `files` is null. */
  step: CheckStep | null;
  error: string | null;
  onRetry: () => void;
  /** Null when the folder in view does not hold the home folder, where Docker belongs to neither. */
  docker: { usage: DockerUsage | null; error: string | null; onRetry: () => void } | null;
  dockerBasket: Map<string, DockerItem>;
  onDocker: (item: DockerItem) => void;
  onGroup: (items: Item[], add: boolean) => void;
  open: ReadonlySet<string>;
  onOpen: (id: string) => void;
  /** Go to the worktrees once they are listed, then call `onSought`. */
  seek: boolean;
  onSought: () => void;
}) {
  const { ctx, files, step, docker, open, onOpen, seek, onSought } = props;
  useEffect(() => {
    if (!seek || !files) return;
    const group = document.querySelector<HTMLElement>('.grp[data-part="worktrees"]');
    group?.focus({ preventScroll: true });
    group?.scrollIntoView({ block: "start" });
    onSought();
  }, [seek, files, onSought]);
  if (props.error)
    return (
      <div className="centre">
        <p>Build files couldn’t be checked. {props.error}</p>
        <div className="c-acts">
          <button className="btn" onClick={props.onRetry}>
            Try again
          </button>
        </div>
      </div>
    );
  if (!files)
    return (
      <Working
        label="Checking build folders, worktrees and caches"
        share={step ? step.done / Math.max(step.total, 1) : null}
        note={step ? `${formatCount(step.done)} of ${plural(step.total, "folder")}` : "Reading the scan"}
      />
    );

  const usage = docker?.usage ?? null;
  const deselect = () => ctx.select(null);
  const idle = files.projects.filter((b) => b.idle);
  const recent = files.projects.filter((b) => !b.idle);
  const inGit = files.worktrees.filter(fullyInGit);
  const notInGit = files.worktrees.filter((w) => !fullyInGit(w));
  const showDocker = docker !== null && usage?.state !== "absent";
  if (files.git && !files.projects.length && !files.caches.length && !files.worktrees.length && !showDocker)
    return (
      <div className="centre">
        <p className="u">{props.name} has no build folders, unused worktrees or caches to clear.</p>
      </div>
    );

  /** `of` is how many the group lists; fewer in `items` and the button says how much it adds. */
  const add = (title: string, items: Item[], of: number) => {
    const able = items.filter((i) => !ctx.locked(i.path));
    if (!able.length) return null;
    const all = able.every((i) => ctx.covered(i.path));
    return (
      <button
        className={all ? "btn sm added" : "btn sm"}
        disabled={all && !able.some((i) => ctx.basket.has(i.id))}
        aria-label={all ? `Remove ${title} from basket` : `Add ${title} to basket`}
        title={all ? "Remove from basket" : undefined}
        onClick={(e) => {
          e.stopPropagation();
          props.onGroup(able, !all);
        }}
      >
        {all ? "Added" : able.length === of ? "Add all" : `Add ${sizeText(total(able))}`}
      </button>
    );
  };

  const folded = <T,>(
    id: string,
    items: T[],
    size: (part: T[]) => number,
    row: (item: T) => ReactNode,
    deep = false,
  ) => {
    // One row folded away would take as much room as the row itself.
    const cut = items.length > SHOWN + 1 ? SHOWN : items.length;
    const more = `${id}+`;
    const rest = items.slice(cut);
    return (
      <>
        {items.slice(0, cut).map(row)}
        {rest.length > 0 ? (
          <Fold
            title={`${formatCount(rest.length)} smaller`}
            size={size(rest)}
            deep={deep}
            open={open.has(more)}
            onToggle={() => onOpen(more)}
            onFocus={deselect}
          />
        ) : null}
        {open.has(more) ? rest.map(row) : null}
      </>
    );
  };

  const worktreePart = (id: string, items: Worktree[], title: string, note: string, alone: boolean) => {
    if (!items.length) return null;
    const rows = (deep: boolean) =>
      folded(id, items, totalOf, (w) => <WorktreeRow key={w.row.id} ctx={ctx} worktree={w} deep={deep} />, deep);
    if (alone) return rows(false);
    return (
      <div role="rowgroup">
        <Fold
          title={`${formatCount(items.length)} ${title}`}
          note={note}
          size={totalOf(items)}
          open={open.has(id)}
          onToggle={() => onOpen(id)}
          onFocus={deselect}
        />
        {open.has(id) ? rows(true) : null}
      </div>
    );
  };

  const dockerRow = (i: DockerItem, deep: boolean) => (
    <DockerRow
      key={dockerKey(i)}
      item={i}
      deep={deep}
      added={props.dockerBasket.has(dockerKey(i))}
      onToggle={() => props.onDocker(i)}
      onFocus={deselect}
    />
  );

  return (
    <div className="rows" role="treegrid" aria-label="Build files">
      {idle.length > 0 || !files.git ? (
        <Group
          part="projects"
          title="Idle build folders"
          note={
            files.git
              ? "The next install or build brings these back"
              : "Install Apple’s command line tools to check projects"
          }
          size={files.git ? totalOf(idle) : null}
          open={open.has("projects")}
          onToggle={() => onOpen("projects")}
          onFocus={deselect}
          action={add("idle build folders", idle.filter(inGroup).map(buildItem), idle.length)}
        >
          {folded("projects", idle, totalOf, (b) => (
            <BuildRow key={b.row.id} ctx={ctx} build={b} />
          ))}
        </Group>
      ) : null}
      {recent.length > 0 ? (
        <Group
          title="Recent build folders"
          note="Used in the last 30 days"
          size={totalOf(recent)}
          // With nothing idle this is the list, so it starts open and its toggle works the other way.
          open={open.has("recent") !== (idle.length === 0)}
          onToggle={() => onOpen("recent")}
          onFocus={deselect}
        >
          {folded("recent", recent, totalOf, (b) => (
            <BuildRow key={b.row.id} ctx={ctx} build={b} />
          ))}
        </Group>
      ) : null}
      {files.worktrees.length > 0 ? (
        <Group
          part="worktrees"
          title="Unused worktrees"
          note="Branches and commits stay in the repository"
          size={totalOf(files.worktrees)}
          open={open.has("worktrees")}
          onToggle={() => onOpen("worktrees")}
          onFocus={deselect}
          action={add(
            "the worktrees fully in git",
            inGit.filter((w) => w.usedBy === null).map(worktreeItem),
            files.worktrees.length,
          )}
        >
          {worktreePart("inGit", inGit, "fully in git", "Apart from build folders", !notInGit.length)}
          {worktreePart("notInGit", notInGit, "with files git doesn’t have", "Added one at a time", !inGit.length)}
        </Group>
      ) : null}
      {files.caches.length > 0 ? (
        <Group
          part="caches"
          title="Caches"
          note="Tools fill these again when needed"
          size={totalOf(files.caches)}
          open={open.has("caches")}
          onToggle={() => onOpen("caches")}
          onFocus={deselect}
          action={add("caches", files.caches.filter(inGroup).map(buildItem), files.caches.length)}
        >
          {files.caches.map((b) => (
            <BuildRow key={b.row.id} ctx={ctx} build={b} />
          ))}
        </Group>
      ) : null}
      {docker && showDocker ? (
        <Group
          part="docker"
          title="Docker"
          note={
            docker.error ??
            (usage === null
              ? "Checking…"
              : usage.state === "stopped"
                ? "Docker isn’t running"
                : usage.state === "ready" && usage.items.length === 0
                  ? "Nothing unused"
                  : "Deleted for good, not moved to the Trash")
          }
          size={usage?.state === "ready" ? total(usage.items) : null}
          open={open.has("docker")}
          onToggle={() => onOpen("docker")}
          onFocus={deselect}
          action={
            docker.error || usage?.state === "stopped" ? (
              <button
                className="btn sm"
                onClick={(e) => {
                  e.stopPropagation();
                  docker.onRetry();
                }}
              >
                Try again
              </button>
            ) : null
          }
        >
          {usage?.state === "ready" ? (
            <>
              {usage.items.filter((i) => i.kind === "buildCache").map((i) => dockerRow(i, false))}
              {dockerGroups(usage.items).map((g) => (
                <div key={g.id} role="rowgroup">
                  <Fold
                    title={plural(g.items.length, g.title)}
                    note={g.note}
                    size={total(g.items)}
                    open={open.has(g.id)}
                    onToggle={() => onOpen(g.id)}
                    onFocus={deselect}
                  />
                  {open.has(g.id) ? folded(g.id, g.items, total, (i) => dockerRow(i, true), true) : null}
                </div>
              ))}
            </>
          ) : null}
        </Group>
      ) : null}
    </div>
  );
}
