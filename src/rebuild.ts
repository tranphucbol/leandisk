import { useCallback, useEffect, useState } from "react";
import {
  buildFiles,
  dockerUsage,
  onBuildFilesProgress,
  type BuildFile,
  type BuildFiles,
  type CheckStep,
  type DockerItem,
  type DockerKind,
  type DockerUsage,
  type FileRow,
  type Worktree,
} from "./api";
import { joinPath, toItem, type Item } from "./tree";

export const dockerKey = (i: DockerItem) => `${i.kind}:${i.id}`;

/** Whether the group's button takes it; the rest are added one at a time, or not at all while in use. */
export const inGroup = (b: BuildFile) => b.usedBy === null && b.caution === null;

/**
 * The basket and the delete dialog say `shop/node_modules`: "shop" alone reads as the project itself
 * going, and "node_modules" alone is the name of every one of them.
 */
export const buildItem = (b: BuildFile): Item => ({
  ...toItem(b.row),
  name: b.activeAt === null ? b.title : joinPath(b.title, b.row.name),
});

export const worktreeItem = (w: Worktree): Item => ({ ...toItem(w.row), name: w.title, notInGit: w.notInGit });

/** Whether the group's button takes it: nothing but build folders goes with it, and nothing uses it. */
export const fullyInGit = (w: Worktree) => w.notInGit.length === 0;

export const total = (items: { size: number }[]) => items.reduce((s, i) => s + i.size, 0);
export const totalOf = (items: { row: FileRow }[]) => total(items.map((b) => b.row));

const DAY_MS = 86_400_000;
const DAYS_IN_MONTH = 30;
const DAYS_IN_YEAR = 365;

/** "today", "12 days ago", "4 months ago", "2 years ago". */
export function since(at: number, now = Date.now()): string {
  const days = Math.floor(Math.max(now - at, 0) / DAY_MS);
  if (days === 0) return "today";
  if (days === 1) return "yesterday";
  if (days < 2 * DAYS_IN_MONTH) return `${days} days ago`;
  if (days < 2 * DAYS_IN_YEAR) return `${Math.floor(days / DAYS_IN_MONTH)} months ago`;
  return `${Math.floor(days / DAYS_IN_YEAR)} years ago`;
}

export type DockerGroup = { id: string; kind: DockerKind; title: string; note: string; items: DockerItem[] };

/** Images, volumes and containers apart; the build cache is a row of its own above them. */
export function dockerGroups(items: DockerItem[]): DockerGroup[] {
  const of = (kind: DockerKind, unnamed = false) => items.filter((i) => i.kind === kind && i.unnamed === unnamed);
  const databases = (list: DockerItem[]) => {
    const n = list.filter((i) => i.database !== null).length;
    return n > 0 ? `${n} ${n === 1 ? "holds" : "hold"} a database` : "";
  };
  const groups: DockerGroup[] = [
    { id: "images", kind: "image", title: "unused image", note: "Some may exist only on this Mac", items: of("image") },
    {
      id: "unnamed",
      kind: "volume",
      title: "unnamed volume",
      note: databases(of("volume", true)),
      items: of("volume", true),
    },
    { id: "named", kind: "volume", title: "named volume", note: databases(of("volume")), items: of("volume") },
    {
      id: "containers",
      kind: "container",
      title: "stopped container",
      note: "Files inside them are lost",
      items: of("container"),
    },
  ];
  return groups.filter((g) => g.items.length > 0);
}

/** A volume Docker named itself is told apart by what it holds. */
export const dockerTitle = (i: DockerItem) => (i.unnamed && i.database ? i.database : i.title);

const DOCKER_KINDS: Record<DockerKind, string> = {
  buildCache: "",
  image: "Image",
  volume: "Volume",
  container: "Container",
};

/** Second line in the basket: the kind, and the id where the title is not one. */
export function dockerDetail(i: DockerItem): string {
  const holds = i.unnamed ? (i.database ? i.title : "") : (i.database ?? "");
  return [DOCKER_KINDS[i.kind], holds].filter(Boolean).join(", ");
}

/** What the screen adds up: only what tools or git bring back, never Docker's images or data. */
export interface Split {
  projects: number;
  worktrees: number;
  caches: number;
  docker: number;
}

export const partsTotal = (s: Split) => s.projects + s.worktrees + s.caches + s.docker;

export function split(files: BuildFiles, docker: DockerUsage | null): Split {
  const cache = docker?.state === "ready" ? docker.items.filter((i) => i.kind === "buildCache") : [];
  return {
    projects: totalOf(files.projects.filter((b) => b.idle && inGroup(b))),
    worktrees: totalOf(files.worktrees.filter((w) => fullyInGit(w) && w.usedBy === null)),
    caches: totalOf(files.caches.filter(inGroup)),
    docker: total(cache),
  };
}

const inside = (path: string, dir: string) => path === dir || path.startsWith(dir.endsWith("/") ? dir : `${dir}/`);

/** The part of the scan's build files under the folder in view. */
export function under(files: BuildFiles, dir: string): BuildFiles {
  const keep = <T extends { row: FileRow }>(list: T[]) => list.filter((b) => inside(b.row.path, dir));
  return {
    ...files,
    projects: keep(files.projects),
    caches: keep(files.caches),
    worktrees: keep(files.worktrees),
  };
}

/** Docker belongs to the home folder, so a view of one project leaves it out. */
export const holdsDocker = (dir: string, home: string) => home !== "" && inside(home, dir);

type Loaded<T> = { value: T | null; error: string | null };
const NOTHING = { value: null, error: null };

/**
 * Reads both lists while the screen is open. The previous list stays up while `version` reads again,
 * and `scan` starts over: ids belong to one scan.
 */
export function useBuildFiles(open: boolean, scan: number | null, version: number, fail: (e: unknown) => void) {
  const [files, setFiles] = useState<Loaded<BuildFiles> & { scan: number | null }>({ ...NOTHING, scan: null });
  const [docker, setDocker] = useState<Loaded<DockerUsage>>(NOTHING);
  const [step, setStep] = useState<CheckStep | null>(null);
  const [tries, setTries] = useState(0);
  const [dockerTries, setDockerTries] = useState(0);

  useEffect(() => {
    if (!open) return;
    let live = true;
    buildFiles().then(
      (value) => live && setFiles({ value, error: null, scan }),
      (e: unknown) => live && setFiles({ value: null, error: String(e), scan }),
    );
    return () => {
      live = false;
    };
  }, [open, scan, version, tries]);

  const loaded = files.scan === scan && files.value !== null;
  useEffect(() => {
    if (!open || loaded) return;
    const off = onBuildFilesProgress(setStep);
    return () => {
      setStep(null);
      off.then((f) => f(), fail);
    };
  }, [open, loaded, scan, fail]);

  useEffect(() => {
    if (!open || !loaded) return;
    // A locked folder is freed by quitting a program, which happens in another window.
    const again = () => setTries((n) => n + 1);
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [open, loaded]);

  useEffect(() => {
    if (!open) return;
    let live = true;
    dockerUsage().then(
      (value) => live && setDocker({ value, error: null }),
      (e: unknown) => live && setDocker({ value: null, error: String(e) }),
    );
    return () => {
      live = false;
    };
  }, [open, dockerTries]);

  /** Drops what was deleted at once, before the next reading. */
  const forget = useCallback((ids: Set<number>) => {
    const keep = <T extends { row: FileRow }>(list: T[]) => list.filter((b) => !ids.has(b.row.id));
    setFiles((f) =>
      f.value
        ? {
            ...f,
            value: {
              ...f.value,
              projects: keep(f.value.projects),
              caches: keep(f.value.caches),
              worktrees: keep(f.value.worktrees),
            },
          }
        : f,
    );
  }, []);

  return {
    files: files.scan === scan ? files : NOTHING,
    step,
    docker,
    retry: useCallback(() => {
      setFiles({ ...NOTHING, scan: null });
      setTries((n) => n + 1);
    }, []),
    retryDocker: useCallback(() => {
      setDocker(NOTHING);
      setDockerTries((n) => n + 1);
    }, []),
    rereadDocker: useCallback(() => setDockerTries((n) => n + 1), []),
    forget,
  };
}
