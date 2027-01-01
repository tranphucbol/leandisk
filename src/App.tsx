import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { accessGap } from "./access";
import {
  ROOT,
  cancelScan,
  checkForUpdates,
  chooseFolder,
  deleteItems,
  dockerRemove,
  downloadUpdate,
  fullDiskAccess,
  largestFiles,
  listVolumes,
  menubarPreference,
  nodeInfo,
  nodeView,
  onDeleteProgress,
  onDockerProgress,
  onMenubarAction,
  onOpenSettings,
  onMenubarChanged,
  onDragDrop,
  onScanDone,
  onScanProgress,
  onUpdateAnswer,
  onUpdateState,
  openFullDiskAccessSettings,
  openPath,
  quickPlaces,
  restartToUpdate,
  reveal,
  search,
  setMenubarPreference,
  showScan,
  startScan,
  updateStatus,
  type DeleteProgress,
  type DockerItem,
  type DockerReport,
  type DockerStep,
  type FileRow,
  type FullDiskAccess,
  type MenubarAction,
  type MenubarDisplay,
  type NodeInfo,
  type Place,
  type ScanDone,
  type ScanProgress,
  type SearchResult,
  type Unreadable,
  type UpdateStatus,
  type Volume,
} from "./api";
import { BuildFilesView, BuildRibbon, rowKey } from "./builds";
import { Crumbs, Figure, Footer, Head, SourceMenu, TitleBar } from "./chrome";
import { assignHues, forgetScanSizes, readPalette } from "./colour";
import {
  ConfirmDelete,
  ConfirmDocker,
  ConfirmRestart,
  DockerDone,
  Done,
  FdaPop,
  Menu,
  Review,
  Tip,
  UpdateAnswer,
  isAnswer,
  type LastRun,
  type UpdateAnswerStatus,
} from "./floating";
import { ago, formatCount, plural, sizeText } from "./format";
import { markNav } from "./motion";
import { Palette, type Action } from "./palette";
import { dockerKey, holdsDocker, partsTotal, split, total, under, useBuildFiles, worktreeItem } from "./rebuild";
import { loadScans, remember } from "./recent";
import { Ready, ScanBar, Scanning, Start } from "./screens";
import type { Ctx, Lens, ViewName } from "./store";
import { SettingsSheet } from "./settings";
import { SYSTEM_THEME, THEMES, useTheme } from "./theme";
import {
  baseName,
  coveredBy,
  isProtected,
  link,
  lockNote,
  tilde,
  toItem,
  without,
  type Item,
  type VNode,
} from "./tree";
import { Icon, ProgressBar, Size, TailPath, Working } from "./ui";
import { FileTable, ListView, Ribbon, SunburstView, TreemapView, type ListRow } from "./views";

type Phase = "start" | "scanning" | "results";

interface Scan {
  path: string;
  name: string;
  started: number;
  /** Space in use on the volume when the scan started, when the scan covers a whole volume. */
  used: number | null;
}

interface Main {
  key: string;
  info: NodeInfo;
  /** A few levels deep, for the ribbon, the treemap and the sunburst. */
  tree: VNode;
  /** One level, for the list. */
  list: VNode;
}

/** An earlier scan as it was left, to come back to without reading the disk again (decision 024). */
interface Kept {
  scan: Scan;
  done: ScanDone;
  scannedAt: Date;
  main: Main | null;
  overview: VNode | null;
  rootId: number;
  back: number[];
  fwd: number[];
  lens: Lens | null;
  openGroups: ReadonlySet<string>;
  basket: Map<number, Item>;
}

/** Views fetch at most this much: rings and treemap levels drawn, and children per folder. */
const CHART_DEPTH = 4;
const CHART_MIN_FRACTION = 0.002;
const CHART_CAP = 40;
const LIST_CAP = 200;
const OVERVIEW_DEPTH = 3;
const OVERVIEW_MIN_FRACTION = 0.0005;
const FILES_LIMIT = 200;
const SEARCH_DELAY_MS = 150;
/** Space outside the scan is mentioned once it passes this share of the space in use. */
const OUTSIDE_NOTE_SHARE = 0.01;
/** Free space is read again this often while the window is visible; other apps change it all the time. */
const VOLUME_POLL_MS = 5000;
/** Transitions stay off until the window has not been resized for this long. */
const RESIZE_SETTLE_MS = 150;
const DELETE_RUNS = "A delete is still running. Try again when it’s done.";

const GROUPS = {
  all: { label: "All", ext: null },
  video: { label: "Videos", ext: ["mov", "mp4", "m4v", "mkv", "avi"] },
  disk: { label: "Disk images", ext: ["iso", "dmg", "raw", "sparseimage", "img"] },
  archive: { label: "Archives", ext: ["zip", "xip", "gz", "tar", "7z", "rar"] },
} as const;
type Group = keyof typeof GROUPS;

/** Groups open when Build files is first shown. */
const FIRST_OPEN: ReadonlySet<string> = new Set(["projects"]);
const NOT_IN_USE: ReadonlyMap<number, string> = new Map();

const VIEW_KEYS: ViewName[] = ["list", "map", "rings"];
const VIEW_TITLES: Record<ViewName, string> = { list: "List", map: "Treemap", rings: "Sunburst" };
const MENUBAR_TITLES: Record<MenubarDisplay, string> = {
  freeSpace: "Free space",
  iconOnly: "Icon only",
  hidden: "Hidden",
};

function volumeOf(path: string, volumes: Volume[]): Volume | null {
  let best: Volume | null = null;
  for (const v of volumes) {
    const inside = v.mountPoint === "/" || path === v.mountPoint || path.startsWith(`${v.mountPoint}/`);
    if (inside && (!best || v.mountPoint.length > best.mountPoint.length)) best = v;
  }
  return best;
}

function sameVolumes(a: Volume[], b: Volume[]): boolean {
  return (
    a.length === b.length &&
    a.every((v, i) => {
      const w = b[i];
      return (
        w !== undefined &&
        v.mountPoint === w.mountPoint &&
        v.name === w.name &&
        v.total === w.total &&
        v.available === w.available &&
        v.used === w.used &&
        v.isReadOnly === w.isReadOnly
      );
    })
  );
}

/** "at 14:05", with the day once that is not today. */
function scanTime(at: Date): string {
  const time = at.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  if (at.toDateString() === new Date().toDateString()) return `at ${time}`;
  return `on ${at.toLocaleDateString("en-GB", { day: "numeric", month: "short" })} at ${time}`;
}

function findPath(tree: VNode | null, path: string): VNode | undefined {
  if (!tree) return undefined;
  if (tree.path === path) return tree;
  const prefix = tree.path.endsWith("/") ? tree.path : `${tree.path}/`;
  if (!path.startsWith(prefix)) return undefined;
  let node: VNode | undefined = tree;
  for (const name of path.slice(prefix.length).split("/")) {
    node = node?.children?.find((c) => c.name === name);
    if (!node) return undefined;
  }
  return node;
}

export default function App() {
  const [theme, setTheme, themeKey] = useTheme();
  const pal = useMemo(() => readPalette(themeKey), [themeKey]);

  const [volumes, setVolumes] = useState<Volume[]>([]);
  const [places, setPlaces] = useState<Place[]>([]);
  const [fda, setFda] = useState<FullDiskAccess>("unknown");
  const [phase, setPhase] = useState<Phase>("start");
  const [scan, setScan] = useState<Scan | null>(null);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [unreadable, setUnreadable] = useState<Unreadable[]>([]);
  const [done, setDone] = useState<ScanDone | null>(null);
  const [scannedAt, setScannedAt] = useState<Date | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  /** A disk or place picked while results or a scan are on screen; it scans only when the user says so. */
  const [ready, setReady] = useState<string | null>(null);
  const [kept, setKept] = useState<Kept[]>([]);
  /** Scanned without Full Disk Access after the warning; not asked again until the app reopens. */
  const [scanAnyway, setScanAnyway] = useState<ReadonlySet<string>>(new Set());

  const [rootId, setRootId] = useState(ROOT);
  const [back, setBack] = useState<number[]>([]);
  const [fwd, setFwd] = useState<number[]>([]);
  const [view, setView] = useState<ViewName>("rings");
  const [lens, setLens] = useState<Lens | null>(null);
  const [openGroups, setOpenGroups] = useState(FIRST_OPEN);
  const [seekWorktrees, setSeekWorktrees] = useState(false);
  const [query, setQuery] = useState("");
  const [version, setVersion] = useState(0);
  const [group, setGroup] = useState<Group>("all");

  const [main, setMain] = useState<Main | null>(null);
  const [overview, setOverview] = useState<{ version: number; tree: VNode } | null>(null);
  const [opened, setOpened] = useState<{ key: string; nodes: Map<number, VNode> }>({ key: "", nodes: new Map() });
  const [largest, setLargest] = useState<{ key: string; rows: FileRow[] } | null>(null);
  const [found, setFound] = useState<{ key: string; result: SearchResult } | null>(null);

  const [sel, setSel] = useState<Item | null>(null);
  const [hover, setHover] = useState<{ item: Item; x?: number; y?: number } | null>(null);
  const [menu, setMenu] = useState<{ item: Item; x: number; y: number } | null>(null);
  const [basket, setBasket] = useState<Map<number, Item>>(new Map());
  const [dockerBasket, setDockerBasket] = useState<Map<string, DockerItem>>(new Map());
  const [dockerRun, setDockerRun] = useState<DockerReport | null>(null);
  const [dockerStep, setDockerStep] = useState<DockerStep | null>(null);
  const [panel, setPanel] = useState<"review" | "done" | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [confirming, setConfirming] = useState<"files" | "docker" | null>(null);
  const [fdaOpen, setFdaOpen] = useState(false);
  const [sourceOpen, setSourceOpen] = useState(false);
  const [palette, setPalette] = useState<Action[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [deleted, setDeleted] = useState<DeleteProgress | null>(null);
  const [lastRun, setLastRun] = useState<LastRun | null>(null);
  const [update, setUpdate] = useState<UpdateStatus>({ phase: "idle" });
  const [answer, setAnswer] = useState<UpdateAnswerStatus | null>(null);
  const [restartAsk, setRestartAsk] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const [menubar, setMenubar] = useState<MenubarDisplay | null>(null);
  const [scans, setScans] = useState(loadScans);
  const [dragging, setDragging] = useState(false);

  const winRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  /** Events from scans older than this are dropped; generations only grow. */
  const minGeneration = useRef(0);
  /** The scan that was on screen when the running one began; stopping goes back to it. */
  const before = useRef<number | null>(null);
  const scanDoneRef = useRef<(d: ScanDone) => void>(() => undefined);

  const fail = useCallback((e: unknown) => setNotice(String(e)), []);
  const run = useCallback(
    (p: Promise<unknown>) => {
      p.catch(fail);
    },
    [fail],
  );

  const openFda = useCallback(() => {
    openFullDiskAccessSettings().catch(fail);
  }, [fail]);

  const home = places.find((p) => p.name === "Home")?.path ?? "";
  const key = `${rootId}:${version}`;
  // The folder on screen stays until the next one has arrived, so navigating never flashes empty.
  const info = main?.info ?? null;
  const tree = main?.tree ?? null;
  const listTree = main?.list ?? null;
  const shownKey = main?.key ?? "";
  const shownName = info?.id === ROOT && scan ? scan.name : (info?.name ?? "");
  // One object per folder shown: the charts lay themselves out again whenever it changes.
  const chart = useMemo(() => tree && { ...tree, name: shownName }, [tree, shownName]);
  const hues = useMemo(() => (tree ? assignHues(tree, pal) : null), [tree, pal]);
  const keptTimes = useMemo(() => new Map(kept.map((k) => [k.scan.path, k.scannedAt])), [kept]);
  const scanVolume = scan ? volumeOf(scan.path, volumes) : null;
  const basketItems = useMemo(() => [...basket.values()], [basket]);
  const basketSize = basketItems.reduce((s, b) => s + b.size, 0);
  const dockerItems = useMemo(() => [...dockerBasket.values()], [dockerBasket]);
  const basketCount = basket.size + dockerBasket.size;
  const q = query.trim();
  const searching = q !== "";

  const builds = useBuildFiles(phase === "results" && lens === "builds", scan?.started ?? null, version, fail);
  const buildsHere = useMemo(
    () => (builds.files.value && info ? under(builds.files.value, info.path) : null),
    [builds.files.value, info],
  );
  const dockerHere = info !== null && holdsDocker(info.path, home);
  const inUse = useMemo(() => {
    if (lens !== "builds" || !builds.files.value) return NOT_IN_USE;
    const used = new Map<number, string>();
    for (const b of [...builds.files.value.projects, ...builds.files.value.worktrees, ...builds.files.value.caches])
      if (b.usedBy !== null) used.set(b.row.id, b.usedBy);
    return used;
  }, [lens, builds.files.value]);

  /** So that a worktree added from the list or the chart also says what is lost with it. */
  const worktrees = useMemo(
    () => new Map((builds.files.value?.worktrees ?? []).map((w) => [w.row.id, worktreeItem(w)])),
    [builds.files.value],
  );

  /* ---------- backend events and lists ---------- */

  const readVolumes = useCallback(() => {
    // An unchanged reading keeps the old array, so nothing re-renders between changes.
    listVolumes().then((next) => setVolumes((prev) => (sameVolumes(prev, next) ? prev : next)), fail);
  }, [fail]);

  const refreshVolumes = useCallback(() => {
    readVolumes();
    fullDiskAccess().then(setFda, fail);
  }, [fail, readVolumes]);

  useEffect(() => {
    let timer: number | undefined;
    // WebKit reports the page hidden while the window is minimised, hidden or covered.
    const sync = () => {
      window.clearInterval(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      readVolumes();
      timer = window.setInterval(readVolumes, VOLUME_POLL_MS);
    };
    sync();
    document.addEventListener("visibilitychange", sync);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", sync);
    };
  }, [readVolumes]);

  useEffect(() => {
    refreshVolumes();
    quickPlaces().then(setPlaces, fail);
    window.addEventListener("focus", refreshVolumes);
    const seen = (g: number) => g >= minGeneration.current;
    const progressOff = onScanProgress((p) => {
      if (!seen(p.generation)) return;
      setProgress(p);
      if (p.unreadable.length) setUnreadable((u) => [...u, ...p.unreadable]);
    });
    const doneOff = onScanDone((d) => {
      if (!seen(d.generation)) return;
      minGeneration.current = d.generation + 1;
      scanDoneRef.current(d);
    });
    const deleteOff = onDeleteProgress(setDeleted);
    const dockerOff = onDockerProgress(setDockerStep);
    return () => {
      window.removeEventListener("focus", refreshVolumes);
      deleteOff.then((off) => off(), fail);
      dockerOff.then((off) => off(), fail);
      progressOff.then((off) => off(), fail);
      doneOff.then((off) => off(), fail);
    };
  }, [fail, refreshVolumes]);

  useEffect(() => {
    let heard = false;
    const stateOff = onUpdateState((s) => {
      heard = true;
      setUpdate(s);
    });
    const answerOff = onUpdateAnswer((s) => {
      if (isAnswer(s)) setAnswer(s);
    });
    updateStatus().then((s) => heard || setUpdate(s), fail);
    return () => {
      stateOff.then((off) => off(), fail);
      answerOff.then((off) => off(), fail);
    };
  }, [fail]);

  useEffect(() => {
    let heard = false;
    const off = onMenubarChanged((d) => {
      heard = true;
      setMenubar(d);
    });
    menubarPreference().then((d) => heard || setMenubar(d), fail);
    return () => {
      off.then((f) => f(), fail);
    };
  }, [fail]);

  useEffect(() => {
    const win = winRef.current;
    if (!win) return;
    let timer: number | undefined;
    const resized = () => {
      win.classList.add("resizing");
      window.clearTimeout(timer);
      timer = window.setTimeout(() => win.classList.remove("resizing"), RESIZE_SETTLE_MS);
    };
    window.addEventListener("resize", resized);
    return () => {
      window.removeEventListener("resize", resized);
      window.clearTimeout(timer);
    };
  }, []);

  /** A failure the backend explains arrives as an update-answer; this covers a refusal it sends no answer for. */
  const updateFailed = useCallback((e: unknown) => {
    setAnswer((a) => a ?? { phase: "failed", message: "The update didn’t go through.", detail: String(e) });
  }, []);

  const startDownload = useCallback(() => {
    setAnswer(null);
    downloadUpdate().catch(updateFailed);
  }, [updateFailed]);

  const askRestart = useCallback(() => {
    setAnswer(null);
    setRestartAsk(true);
  }, []);

  const restart = useCallback(() => {
    setRestarting(true);
    restartToUpdate().catch((e: unknown) => {
      setRestarting(false);
      setRestartAsk(false);
      updateFailed(e);
    });
  }, [updateFailed]);

  const wholeVolume = useCallback(
    (path: string) => {
      const vol = volumeOf(path, volumes);
      return vol && vol.mountPoint === path ? vol : null;
    },
    [volumes],
  );
  const nameOf = useCallback(
    (path: string) => wholeVolume(path)?.name ?? places.find((p) => p.path === path)?.name ?? baseName(path),
    [wholeVolume, places],
  );

  /** The results on screen, as `show` puts them back. */
  const leaving = useCallback((): Kept[] => {
    if (phase !== "results" || !scan || !done || !scannedAt) return [];
    const tree = overview?.tree ?? null;
    return [{ scan, done, scannedAt, main, overview: tree, rootId, back, fwd, lens, openGroups, basket }];
  }, [phase, scan, done, scannedAt, main, overview, rootId, back, fwd, lens, openGroups, basket]);

  /** Closes what floats over the results and forgets what was pointed at. */
  const clearScreen = useCallback(() => {
    setReady(null);
    setQuery("");
    setSel(null);
    setHover(null);
    setMenu(null);
    setPanel(null);
    setLastRun(null);
    setDockerRun(null);
    setFdaOpen(false);
    setSourceOpen(false);
  }, []);

  /** Goes back to an earlier scan, at the folder `id`; `gone` runs when it is no longer kept. */
  const show = useCallback(
    (k: Kept, id: number, gone: () => void) => {
      const generation = k.done.generation;
      showScan(generation).then(
        (g) => {
          minGeneration.current = Math.max(minGeneration.current, g);
          forgetScanSizes();
          clearScreen();
          setKept((ks) => [...ks.filter((x) => x.done.generation !== generation), ...leaving()]);
          setScan(k.scan);
          setDone(k.done);
          setUnreadable(k.done.unreadable);
          setScannedAt(k.scannedAt);
          setMain(k.main);
          setOverview(null);
          setRootId(id);
          setBack(id === k.rootId ? k.back : [...k.back, k.rootId]);
          setFwd(id === k.rootId ? k.fwd : []);
          setLens(k.lens);
          setOpenGroups(k.openGroups);
          setBasket(k.basket);
          setVersion((v) => v + 1);
          setPhase("results");
        },
        () => {
          setKept((ks) => ks.filter((x) => x.done.generation !== generation));
          gone();
        },
      );
    },
    [clearScreen, leaving],
  );

  useEffect(() => {
    scanDoneRef.current = (d) => {
      if (d.cancelled || d.error) {
        const last = kept.find((k) => k.done.generation === before.current);
        setNotice(d.error ? `The scan stopped. ${d.error}` : null);
        if (last) show(last, last.rootId, () => setPhase("start"));
        else setPhase("start");
        return;
      }
      forgetScanSizes();
      setDone(d);
      setUnreadable(d.unreadable);
      setKept((ks) => ks.filter((k) => d.kept.includes(k.done.generation)));
      setScans((s) => remember(s, { path: d.path, size: d.bytes, at: Date.now() }));
      setScannedAt(new Date());
      setVersion((v) => v + 1);
      setPhase("results");
      refreshVolumes();
    };
  });

  const beginScan = useCallback(
    (path: string) => {
      if (busy) return setNotice(DELETE_RUNS);
      const vol = wholeVolume(path);
      const here = leaving();
      // The scan this one replaces still reports that it was cancelled.
      if (phase === "scanning") minGeneration.current += 1;
      else before.current = here[0]?.done.generation ?? null;
      setKept((ks) => [...ks, ...here]);
      clearScreen();
      setScan({
        path,
        name: nameOf(path),
        started: Date.now(),
        // A browse-only volume's figure covers more than the folder scanned (decision 015).
        used: vol && !vol.browseOnly ? vol.used : null,
      });
      setPhase("scanning");
      setProgress(null);
      setUnreadable([]);
      setDone(null);
      setNotice(null);
      setMain(null);
      setOverview(null);
      setRootId(ROOT);
      setBack([]);
      setFwd([]);
      setLens(null);
      setOpenGroups(FIRST_OPEN);
      setBasket(new Map());
      startScan(path).then((g) => {
        minGeneration.current = Math.max(minGeneration.current, g);
      }, fail);
    },
    [busy, phase, leaving, clearScreen, nameOf, wholeVolume, fail],
  );

  const gapFor = useCallback(
    (path: string) => (fda === "denied" && !scanAnyway.has(path) ? accessGap(path, home) : null),
    [fda, scanAnyway, home],
  );
  /** Starts at once, unless Full Disk Access is off and the scan would run into it. */
  const scanOrWarn = useCallback(
    (path: string) => {
      if (busy || !gapFor(path)) return beginScan(path);
      setSourceOpen(false);
      setPanel(null);
      setReady(path);
    },
    [busy, gapFor, beginScan],
  );

  // A drop while a scan runs is ignored rather than cancelling the scan the user is waiting on.
  const scanning = phase === "scanning";
  useEffect(() => {
    const off = onDragDrop((e) => {
      if (scanning) return;
      if (e.type === "enter") setDragging(true);
      else if (e.type === "leave") setDragging(false);
      else if (e.type === "drop") {
        setDragging(false);
        const [path] = e.paths;
        if (path) scanOrWarn(path);
      }
    });
    return () => {
      off.then((f) => f(), fail);
    };
  }, [scanning, scanOrWarn, fail]);

  const scanFolder = useCallback(() => {
    setSourceOpen(false);
    chooseFolder().then((path) => {
      if (path) scanOrWarn(path);
    }, fail);
  }, [scanOrWarn, fail]);

  /* ---------- data for the views ---------- */

  useEffect(() => {
    if (phase !== "results") return;
    let live = true;
    Promise.all([
      nodeInfo(rootId),
      nodeView(rootId, CHART_DEPTH, CHART_MIN_FRACTION, CHART_CAP),
      nodeView(rootId, 1, 0, LIST_CAP),
    ]).then(([i, v, l]) => {
      if (!live) return;
      // A deleted folder resolves to its closest remaining parent.
      if (i.id !== rootId) setRootId(i.id);
      else setMain({ key: `${rootId}:${version}`, info: i, tree: link(v, i.path), list: link(l, i.path) });
    }, fail);
    return () => {
      live = false;
    };
  }, [phase, rootId, version, fail]);

  useEffect(() => {
    if (phase !== "results") return;
    let live = true;
    Promise.all([nodeInfo(ROOT), nodeView(ROOT, OVERVIEW_DEPTH, OVERVIEW_MIN_FRACTION, LIST_CAP)]).then(
      ([i, v]) => live && setOverview({ version, tree: link(v, i.path) }),
      fail,
    );
    return () => {
      live = false;
    };
  }, [phase, version, fail]);

  useEffect(() => {
    if (lens !== "files" || phase !== "results") return;
    const k = `${rootId}:${version}`;
    largestFiles(rootId, FILES_LIMIT).then((rows) => setLargest({ key: k, rows }), fail);
  }, [lens, phase, rootId, version, fail]);

  useEffect(() => {
    if (!q || phase !== "results") return;
    const k = `${rootId}:${version}:${q}`;
    const t = setTimeout(() => {
      search(rootId, q, FILES_LIMIT).then((result) => setFound({ key: k, result }), fail);
    }, SEARCH_DELAY_MS);
    return () => clearTimeout(t);
  }, [q, phase, rootId, version, fail]);

  const openNodes = useMemo(
    () => (opened.key === shownKey ? opened.nodes : new Map<number, VNode>()),
    [opened, shownKey],
  );
  const listRows = useMemo(() => {
    const rows: ListRow[] = [];
    const add = (nodes: VNode[] | undefined, depth: number) => {
      for (const n of nodes ?? []) {
        const open = openNodes.get(n.id);
        rows.push({ node: n, depth, open: !!open });
        if (open) add(open.children, depth + 1);
      }
    };
    add(listTree?.children, 0);
    return rows;
  }, [listTree, openNodes]);

  const toggleOpen = useCallback(
    (n: VNode) => {
      if (openNodes.has(n.id)) {
        const next = new Map(openNodes);
        next.delete(n.id);
        setOpened({ key: shownKey, nodes: next });
        return;
      }
      nodeView(n.id, 1, 0, LIST_CAP).then((v) => {
        const node = link(v, n.path, n.parent);
        setOpened((o) => {
          const next = new Map(o.key === shownKey ? o.nodes : []);
          next.set(n.id, node);
          return { key: shownKey, nodes: next };
        });
      }, fail);
    },
    [openNodes, shownKey, fail],
  );

  const largestRows = useMemo(() => {
    const rows = largest?.key === key ? largest.rows : null;
    const ext = GROUPS[group].ext;
    if (!rows || !ext) return rows;
    return rows.filter((r) => (ext as readonly string[]).includes(r.name.split(".").pop()?.toLowerCase() ?? ""));
  }, [largest, key, group]);
  const results = found?.key === `${key}:${q}` ? found.result : null;

  /* ---------- basket, navigation, item actions ---------- */

  const scanRoot = overview?.tree.path ?? scan?.path ?? "";
  const locked = useCallback((path: string) => path === scanRoot || isProtected(path, home), [scanRoot, home]);
  const covered = useCallback((path: string) => coveredBy(path, basket.values()), [basket]);

  const toggle = useCallback(
    (item: Item) => {
      if (item.kind === "shared" || locked(item.path)) return;
      setBasket((b) => {
        const next = new Map(b);
        if (next.delete(item.id)) return next;
        if (inUse.has(item.id) || coveredBy(item.path, b.values())) return b;
        for (const [id, x] of b) if (x.path.startsWith(`${item.path}/`)) next.delete(id);
        next.set(item.id, worktrees.get(item.id) ?? item);
        return next;
      });
    },
    [locked, inUse, worktrees],
  );

  const toggleGroup = useCallback((items: Item[], add: boolean) => {
    setBasket((b) => {
      const next = new Map(b);
      for (const item of items) {
        if (!add) next.delete(item.id);
        else if (!coveredBy(item.path, next.values())) {
          for (const [id, x] of next) if (x.path.startsWith(`${item.path}/`)) next.delete(id);
          next.set(item.id, item);
        }
      }
      return next;
    });
  }, []);

  const toggleDocker = useCallback((item: DockerItem) => {
    setDockerBasket((b) => {
      const next = new Map(b);
      if (!next.delete(dockerKey(item))) next.set(dockerKey(item), item);
      return next;
    });
  }, []);

  const toggleOpenGroup = useCallback((id: string) => {
    setOpenGroups((o) => {
      const next = new Set(o);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }, []);

  const zoom = useCallback(
    (id: number) => {
      if (id === rootId) return;
      markNav();
      setBack((b) => [...b, rootId]);
      setFwd([]);
      setRootId(id);
      setSel(null);
      setHover(null);
      setPanel(null);
      if (searching) setQuery("");
    },
    [rootId, searching],
  );

  const up = useCallback(() => {
    const parent = info?.ancestors[info.ancestors.length - 2];
    if (parent) zoom(parent.id);
  }, [info, zoom]);

  const goBack = useCallback(() => {
    const to = back[back.length - 1];
    if (to === undefined) return;
    markNav();
    setBack(back.slice(0, -1));
    setFwd([rootId, ...fwd]);
    setRootId(to);
    setSel(null);
  }, [back, fwd, rootId]);

  const goFwd = useCallback(() => {
    const to = fwd[0];
    if (to === undefined) return;
    markNav();
    setFwd(fwd.slice(1));
    setBack([...back, rootId]);
    setRootId(to);
    setSel(null);
  }, [back, fwd, rootId]);

  const chooseView = useCallback((v: ViewName) => {
    setView(v);
    setLens(null);
    setQuery("");
    setPanel(null);
    setSel(null);
  }, []);

  const toggleLens = useCallback((l: Lens) => {
    setSeekWorktrees(false);
    setLens((cur) => (cur === l ? null : l));
    setQuery("");
    setPanel(null);
    setSel(null);
  }, []);

  const worktreesSought = useCallback(() => setSeekWorktrees(false), []);
  const showWorktrees = useCallback(() => {
    setSeekWorktrees(true);
    setLens("builds");
    setOpenGroups((o) => new Set(o).add("worktrees"));
    setQuery("");
    setPanel(null);
    setSel(null);
  }, []);

  const typeQuery = useCallback((text: string) => {
    setQuery(text);
    setPanel(null);
  }, []);

  /** The earlier scan of a folder, or one that holds it, and the folder's id there. */
  const keptFor = useCallback(
    (path: string) => {
      const same = kept.find((k) => k.scan.path === path);
      if (same) return { k: same, id: same.rootId };
      for (const k of kept) {
        const node = findPath(k.overview, path);
        if (node) return { k, id: node.id };
      }
      return null;
    },
    [kept],
  );
  const showKept = useCallback(
    (path: string, to: { k: Kept; id: number }) => {
      if (busy) return setNotice(DELETE_RUNS);
      setNotice(null);
      show(to.k, to.id, () => setReady(path));
    },
    [busy, show],
  );

  /** A disk or place from the source menu, the palette or the menu bar. */
  const pick = useCallback(
    (path: string) => {
      setSourceOpen(false);
      if (phase === "scanning" && scan?.path === path) return setReady(null);
      const node = phase === "results" ? findPath(overview?.tree ?? null, path) : undefined;
      if (node) {
        setReady(null);
        return zoom(node.id);
      }
      const earlier = keptFor(path);
      // Going back stops a running scan, so that is asked first.
      if (earlier && phase !== "scanning") showKept(path, earlier);
      else setReady(path);
    },
    [phase, scan, overview, zoom, keptFor, showKept],
  );

  const ctx: Ctx = {
    home,
    pal,
    hues,
    root: tree,
    basket,
    covered,
    locked,
    toggle,
    sel,
    select: setSel,
    hoverId: hover?.item.id ?? null,
    hover: (item, pos) => setHover(item ? { item, ...pos } : null),
    menu: (item, pos) => {
      setHover(null);
      setSel(item);
      setMenu({ item, ...pos });
    },
    zoom,
    up,
    reveal: (path) => run(reveal(path)),
  };

  /* ---------- deleting ---------- */

  const { forget, rereadDocker } = builds;
  const remove = useCallback(
    (mode: LastRun["mode"], items: Item[], retry = false) => {
      if (!items.length || busy || !done) return;
      const freeBefore = scanVolume?.available ?? null;
      setBusy(true);
      setDeleted(null);
      deleteItems(
        done.generation,
        items.map((b) => b.id),
        mode === "delete",
      )
        .then((report) => {
          const gone = new Set(report.deleted);
          const errors = new Map(report.failed.map((f) => [f.id, f.error]));
          const failed = items
            .filter((b) => errors.has(b.id))
            .map((item) => ({ item, error: errors.get(item.id) ?? "" }));
          const went = items.filter((b) => gone.has(b.id));
          setLastRun((prev) =>
            retry && prev
              ? {
                  ...prev,
                  done: [...prev.done, ...went],
                  failed: [...prev.failed.filter((f) => !items.some((b) => b.id === f.item.id)), ...failed],
                  freed: prev.freed + report.freed,
                }
              : { mode, items, done: went, failed, freed: report.freed, before: freeBefore },
          );
          setBasket((prev) => new Map([...prev].filter(([id]) => !gone.has(id))));
          setKept((ks) => ks.map((k) => ({ ...k, basket: without(k.basket, went) })));
          forget(gone);
          setDockerRun(null);
          setPanel("done");
          setSel(null);
          setHover(null);
          setVersion((v) => v + 1);
          refreshVolumes();
          const root = scan?.path;
          if (root && went.length)
            nodeInfo(ROOT).then(
              (i) =>
                setScans((s) => {
                  const prev = s.find((x) => x.path === root);
                  return prev ? remember(s, { ...prev, size: i.size }) : s;
                }),
              fail,
            );
        }, fail)
        .finally(() => {
          setBusy(false);
          setConfirming(null);
        });
    },
    [busy, done, scanVolume, scan, fail, refreshVolumes, forget],
  );

  const removeDocker = useCallback(
    (items: DockerItem[], retry = false) => {
      if (!items.length || busy) return;
      setBusy(true);
      setDockerStep(null);
      dockerRemove(items)
        .then((report) => {
          const gone = new Set(report.deleted.map(dockerKey));
          const tried = new Set(items.map(dockerKey));
          setDockerRun((prev) =>
            retry && prev
              ? {
                  deleted: [...prev.deleted, ...report.deleted],
                  failed: [...prev.failed.filter((f) => !tried.has(dockerKey(f.item))), ...report.failed],
                  freed: prev.freed + report.freed,
                }
              : report,
          );
          setDockerBasket((prev) => new Map([...prev].filter(([k]) => !gone.has(k))));
          setLastRun(null);
          setPanel("done");
          setSel(null);
          rereadDocker();
          refreshVolumes();
        }, fail)
        .finally(() => {
          setBusy(false);
          setConfirming(null);
        });
    },
    [busy, fail, refreshVolumes, rereadDocker],
  );

  /* ---------- the menu bar item and the palette ---------- */

  /** Items in the basket that scanning this folder again would empty. */
  const lostBasket = (path: string) =>
    phase === "results" && scan?.path === path
      ? basket.size
      : (kept.find((k) => k.scan.path === path)?.basket.size ?? 0);

  const menubarActionRef = useRef<(a: MenubarAction) => void>(() => undefined);
  useEffect(() => {
    menubarActionRef.current = (a) => {
      if (a.action === "chooseFolder") scanFolder();
      else if (a.action === "scan" && a.path) {
        if (lostBasket(a.path) > 0) setReady(a.path);
        else if (!(phase === "scanning" && scan?.path === a.path)) scanOrWarn(a.path);
      }
    };
  });
  useEffect(() => {
    const off = onMenubarAction((a) => menubarActionRef.current(a));
    const settingsOff = onOpenSettings(() => {
      setPalette(null);
      setSettingsOpen(true);
    });
    return () => {
      off.then((f) => f(), fail);
      settingsOff.then((f) => f(), fail);
    };
  }, [fail]);

  const chooseMenubar = useCallback(
    (d: MenubarDisplay) => {
      setMenubar(d);
      setMenubarPreference(d).catch(fail);
    },
    [fail],
  );

  const focusSearch = () => {
    requestAnimationFrame(() => document.querySelector<HTMLInputElement>(".search input")?.focus());
  };

  const actions = (): Action[] => {
    const out: Action[] = [];
    const scannedHint = (path: string) => {
      const at = keptTimes.get(path);
      return at && `scanned ${ago(at.getTime())}`;
    };
    for (const v of volumes)
      out.push({
        id: `v:${v.mountPoint}`,
        group: "Scan",
        title: v.name,
        hint: scannedHint(v.mountPoint) ?? `${sizeText(v.available)} free`,
        run: () => pick(v.mountPoint),
      });
    for (const p of places)
      out.push({
        id: `p:${p.path}`,
        group: "Scan",
        title: p.name,
        hint: scannedHint(p.path),
        run: () => pick(p.path),
      });
    for (const { scan: s } of kept)
      if (!out.some((a) => a.id === `v:${s.path}` || a.id === `p:${s.path}`))
        out.push({
          id: `k:${s.path}`,
          group: "Scan",
          title: s.name,
          hint: scannedHint(s.path),
          run: () => pick(s.path),
        });
    out.push({ id: "choose", group: "Scan", title: "Choose folder…", hint: "⇧⌘O", run: scanFolder });
    if (scan && phase !== "scanning")
      out.push({
        id: "rescan",
        group: "Scan",
        title: `Rescan ${scan.name}`,
        hint: "⌘R",
        run: () => scanOrWarn(scan.path),
      });
    if (phase === "results") {
      VIEW_KEYS.forEach((v, i) =>
        out.push({
          id: `view:${v}`,
          group: "View",
          title: VIEW_TITLES[v],
          hint: `⌘${i + 1}`,
          run: () => chooseView(v),
        }),
      );
      out.push({ id: "files", group: "View", title: "Largest files", hint: "⌘4", run: () => toggleLens("files") });
      out.push({ id: "builds", group: "View", title: "Build files", hint: "⌘5", run: () => toggleLens("builds") });
      out.push({ id: "worktrees", group: "View", title: "Unused worktrees", run: showWorktrees });
      out.push({ id: "find", group: "View", title: "Search", hint: "⌘F", run: focusSearch });
      if (basketCount > 0)
        out.push({ id: "review", group: "Basket", title: "Review", hint: "⇧⌘B", run: () => setPanel("review") });
    }
    out.push({
      id: `theme:${SYSTEM_THEME}`,
      group: "Theme",
      title: "Match macOS",
      hint: theme === SYSTEM_THEME ? "✓" : undefined,
      run: () => setTheme(SYSTEM_THEME),
    });
    for (const t of THEMES)
      out.push({
        id: `theme:${t.id}`,
        group: "Theme",
        title: t.name,
        hint: theme === t.id ? "✓" : undefined,
        run: () => setTheme(t.id),
      });
    for (const d of Object.keys(MENUBAR_TITLES) as MenubarDisplay[])
      out.push({
        id: `menubar:${d}`,
        group: "Menu bar",
        title: MENUBAR_TITLES[d],
        hint: menubar === d ? "✓" : undefined,
        run: () => chooseMenubar(d),
      });
    out.push({ id: "settings", group: "leandisk", title: "Settings…", hint: "⌘,", run: () => setSettingsOpen(true) });
    out.push({ id: "fda", group: "macOS", title: "Full Disk Access settings", run: openFda });
    out.push({ id: "update", group: "leandisk", title: "Check for Updates…", run: () => run(checkForUpdates()) });
    return out;
  };

  /** The Ready screen's button: with an earlier scan at hand it goes back to that. */
  const readyEarlier = ready !== null && phase === "scanning" ? keptFor(ready) : null;
  const readyGap = ready !== null && !readyEarlier ? gapFor(ready) : null;
  const goReady = (path: string) => {
    if (readyEarlier) return showKept(path, readyEarlier);
    if (readyGap) setScanAnyway((s) => new Set(s).add(path));
    beginScan(path);
  };

  /* ---------- keyboard ---------- */

  const navItems = useMemo((): Item[] => {
    if (searching) return (results?.rows ?? []).map(toItem);
    if (lens === "files") return (largestRows ?? []).map(toItem);
    if (view === "list") return listRows.map((r) => toItem(r.node));
    return (tree?.children ?? []).map(toItem);
  }, [searching, lens, view, listRows, largestRows, results, tree]);

  const onKey = (e: KeyboardEvent) => {
    const cmd = e.metaKey;
    const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
    const k = e.key;
    const target = sel;
    const stop = () => e.preventDefault();
    if (k === "Escape") {
      if (answer) setAnswer(null);
      else if (restartAsk) setRestartAsk(restarting);
      else if (confirming) {
        if (!busy) setConfirming(null);
      } else if (settingsOpen) setSettingsOpen(false);
      else if (palette) setPalette(null);
      else if (sourceOpen) setSourceOpen(false);
      else if (menu) setMenu(null);
      else if (fdaOpen) setFdaOpen(false);
      else if (panel) setPanel(null);
      else if (ready) setReady(null);
      else if (query) typeQuery("");
      else if (lens) setLens(null);
      else setSel(null);
      return;
    }
    if (confirming || answer || restartAsk || settingsOpen) return;
    if (cmd && k === "k") return (stop(), setPalette(palette ? null : actions()));
    if (palette) return;
    if (cmd && k === "f" && phase === "results") return (stop(), searchRef.current?.focus());
    if (cmd && e.shiftKey && k.toLowerCase() === "o") return (stop(), scanFolder());
    if (cmd && e.shiftKey && k.toLowerCase() === "b")
      return (stop(), basketCount > 0 && setPanel(panel === "review" ? null : "review"));
    if (cmd && k === ".") return (stop(), phase === "scanning" && run(cancelScan()));
    if (cmd && k === "r" && !e.shiftKey) return (stop(), scan && phase !== "scanning" && scanOrWarn(scan.path));
    if (cmd && k === "Enter" && panel === "review") return (stop(), remove("trash", basketItems));
    if (cmd && e.altKey && k === "Backspace" && panel === "review" && basketItems.length)
      return (stop(), setConfirming("files"));
    if (ready) {
      // A focused button answers Enter itself.
      const onButton = e.target instanceof HTMLButtonElement;
      if (k === "Enter" && !cmd && !typing && !onButton) return (stop(), readyGap ? openFda() : goReady(ready));
      return;
    }
    if (phase !== "results") return;
    if (cmd && ["1", "2", "3"].includes(k)) return (stop(), chooseView(VIEW_KEYS[Number(k) - 1]));
    if (cmd && k === "4") return (stop(), toggleLens("files"));
    if (cmd && k === "5") return (stop(), toggleLens("builds"));
    const inBuilds = lens === "builds" && !searching;
    if (inBuilds && !typing && !panel && rowKey(e)) return stop();
    if (cmd && k === "[") return (stop(), goBack());
    if (cmd && k === "]") return (stop(), goFwd());
    if (cmd && k === "ArrowUp") return (stop(), up());
    if (cmd && !typing && k === "Backspace" && target) return (stop(), toggle(target));
    const real = target && target.kind !== "shared" ? target : null;
    if (cmd && !typing && k === "o" && real) return (stop(), run(openPath(real.path)));
    if (cmd && !typing && e.shiftKey && k.toLowerCase() === "r" && real) return (stop(), run(reveal(real.path)));
    if (cmd && !typing && e.altKey && (k === "c" || k === "ç") && real)
      return (stop(), run(navigator.clipboard.writeText(real.path)));
    if (typing || cmd || panel) return;
    if (k === "Backspace") return (stop(), up());
    if (k === "ArrowDown" || k === "ArrowUp") {
      stop();
      const i = navItems.findIndex((n) => n.id === target?.id);
      const next = k === "ArrowDown" ? Math.min(i + 1, navItems.length - 1) : Math.max(i - 1, 0);
      if (navItems[next]) setSel(navItems[next]);
      return;
    }
    if ((k === "ArrowRight" || k === "ArrowLeft") && view === "list" && !lens && !searching && target) {
      const row = listRows.find((r) => r.node.id === target.id);
      if (row && row.node.kind === "dir" && row.node.childCount > 0 && row.open === (k === "ArrowLeft"))
        toggleOpen(row.node);
      return;
    }
    if (k === "Enter" && !inBuilds && target?.kind === "dir") return (stop(), zoom(target.id));
  };
  const keyRef = useRef(onKey);
  useEffect(() => {
    keyRef.current = onKey;
  });
  useEffect(() => {
    const handler = (e: KeyboardEvent) => keyRef.current(e);
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

  useEffect(() => {
    if (!menu) return;
    const close = (e: MouseEvent) => {
      if (!(e.target instanceof Element && e.target.closest(".menu"))) setMenu(null);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [menu]);

  /* ---------- the screen ---------- */

  const rootName = (i: NodeInfo) => (i.id === ROOT && scan ? scan.name : i.name);
  const named = (i: NodeInfo): NodeInfo => ({
    ...i,
    name: rootName(i),
    ancestors: i.ancestors.map((c) => (c.id === ROOT && scan ? { ...c, name: scan.name } : c)),
  });

  const unreadableCount = done?.errors ?? progress?.errors ?? 0;
  const results$ = phase === "results" && !ready && info && chart && listTree;

  let head: ReactNode = null;
  let ribbon: ReactNode = null;
  let content: ReactNode = null;
  let crumbs: ReactNode = null;
  let status: ReactNode = null;

  if (ready) {
    const name = nameOf(ready);
    const disk = wholeVolume(ready);
    const lost = lostBasket(ready);
    const reads = disk && !disk.browseOnly ? `${sizeText(disk.used)} to read. ` : "";
    const note =
      phase === "scanning" && scan
        ? `${readyEarlier ? "Showing" : "Scanning"} ${name} stops the scan of ${scan.name}.`
        : lost > 0
          ? `Scanning ${name} again empties its basket of ${plural(lost, "item")}.`
          : disk
            ? `${reads}This can take a few minutes.`
            : null;
    content = (
      <Ready
        name={name}
        path={ready}
        volume={disk}
        note={note}
        home={home}
        action={readyEarlier ? "Show" : "Scan"}
        gap={readyGap}
        onFda={openFda}
        onGo={() => goReady(ready)}
        onCancel={() => setReady(null)}
      />
    );
  } else if (phase === "start") {
    content = (
      <Start
        volumes={volumes}
        places={places}
        scans={scans}
        dragging={dragging}
        fda={fda}
        error={notice}
        home={home}
        onPick={pick}
        onScanFolder={scanFolder}
        onFda={openFda}
      />
    );
    status = <span className="hint">⌘K for every command</span>;
  } else if (phase === "scanning" && scan) {
    ribbon = <ScanBar bytes={progress?.bytes ?? 0} used={scan.used} />;
    content = (
      <Scanning
        name={scan.name}
        used={scan.used}
        started={scan.started}
        progress={progress}
        asks={fda === "denied" && (accessGap(scan.path, home)?.asked.length ?? 0) > 0}
        onStop={() => run(cancelScan())}
        onWhy={() => setFdaOpen(true)}
      />
    );
  }

  if (results$) {
    const shown = named(info);
    crumbs = <Crumbs info={shown} self={lens !== null || searching} onZoom={zoom} />;
    ribbon = <Ribbon key={scan?.started} ctx={ctx} tree={chart} />;
    let left: ReactNode;
    if (searching) {
      const rows = results?.rows ?? [];
      const addable = rows.filter((r) => !locked(r.path) && !covered(r.path));
      left = (
        <>
          <Figure
            size={results ? plural(results.total, "match", "matches") : "Searching…"}
            sub={results ? `for “${q}” in ${shown.name}` : undefined}
          />
          {addable.length > 0 ? (
            <button
              className="btn sm ghost"
              onClick={() =>
                setBasket((b) => {
                  const next = new Map(b);
                  for (const r of addable) if (!coveredBy(r.path, next.values())) next.set(r.id, toItem(r));
                  return next;
                })
              }
            >
              <Icon name="plus" size={14} />
              Add {formatCount(addable.length)}
            </button>
          ) : null}
        </>
      );
      content =
        results && results.total === 0 ? (
          <div className="centre">
            <p className="u">
              Nothing in {shown.name} is named “{q}”. Search matches names and extensions, not file contents.
            </p>
          </div>
        ) : (
          <FileTable
            ctx={ctx}
            rows={rows}
            query={q}
            foot={
              results && results.total > rows.length ? (
                <span>{formatCount(results.total - rows.length)} more below</span>
              ) : null
            }
          />
        );
    } else if (lens === "files") {
      left = (
        <div className="seg" role="group" aria-label="File kind">
          {(Object.keys(GROUPS) as Group[]).map((g) => (
            <button key={g} aria-pressed={group === g} onClick={() => setGroup(g)}>
              {GROUPS[g].label}
            </button>
          ))}
        </div>
      );
      content = largestRows ? (
        <FileTable ctx={ctx} rows={largestRows} />
      ) : (
        <Working label={`Finding the largest files in ${shown.name}`} share={null} />
      );
    } else if (lens === "builds") {
      const docker = dockerHere
        ? { usage: builds.docker.value, error: builds.docker.error, onRetry: builds.retryDocker }
        : null;
      const parts = buildsHere && split(buildsHere, docker?.usage ?? null);
      const read = parts && (!docker || docker.usage !== null || docker.error !== null);
      if (builds.files.error) left = <Figure size="Build files" />;
      else if (!read) left = <Figure size={parts ? "Checking Docker…" : "Checking…"} />;
      else left = <Figure size={sizeText(partsTotal(parts))} sub="can be brought back" />;
      ribbon =
        parts && !read ? (
          <ProgressBar share={null} label="Checking Docker" />
        ) : (
          <BuildRibbon parts={read ? parts : { projects: 0, worktrees: 0, caches: 0, docker: 0 }} />
        );
      content = (
        <BuildFilesView
          ctx={ctx}
          name={shown.name}
          files={buildsHere}
          step={builds.step}
          error={builds.files.error}
          onRetry={builds.retry}
          docker={docker}
          dockerBasket={dockerBasket}
          onDocker={toggleDocker}
          onGroup={toggleGroup}
          open={openGroups}
          onOpen={toggleOpenGroup}
          seek={seekWorktrees}
          onSought={worktreesSought}
        />
      );
    } else {
      left = <Figure size={sizeText(info.size)} sub={plural(info.files, "file")} />;
      const parent = shown.ancestors.length > 1 ? shown.ancestors[shown.ancestors.length - 2].name : null;
      if (view === "list") content = <ListView ctx={ctx} tree={listTree} rows={listRows} onToggle={toggleOpen} />;
      else if (view === "map") content = <TreemapView key={scan?.started} ctx={ctx} tree={chart} />;
      else
        content = (
          <div className="split">
            <SunburstView key={scan?.started} ctx={ctx} tree={chart} parent={parent} />
            <ListView ctx={ctx} tree={listTree} rows={listRows} onToggle={toggleOpen} />
          </div>
        );
    }
    head = (
      <Head view={view} onView={chooseView} lens={lens} onLens={toggleLens} searching={searching}>
        {left}
      </Head>
    );

    if (sel) {
      status = (
        <>
          <b>{sel.name}</b>
          <span className="num">
            <Size bytes={sel.size} />
            {sel.kind === "dir" ? `, ${plural(sel.files, "file")}` : ""}
          </span>
          {sel.kind === "shared" ? null : <TailPath className="p" path={tilde(sel.path, home)} />}
        </>
      );
    } else {
      const outside = info.id === ROOT && scan?.used ? Math.max(scan.used - info.size, 0) : 0;
      status = (
        <span className="hint">
          {scannedAt ? `Scanned ${scanTime(scannedAt)}` : ""}
          {scan?.used && outside > scan.used * OUTSIDE_NOTE_SHARE
            ? `. ${sizeText(outside)} sits outside the scan, in APFS snapshots, purgeable space and other volumes.`
            : ""}
        </span>
      );
    }
    if (panel === "review")
      content = (
        <Review
          items={basketItems}
          total={basketSize}
          docker={dockerItems}
          volume={scanVolume}
          busy={busy}
          home={home}
          onRemove={toggle}
          onClose={() => setPanel(null)}
          onTrash={() => remove("trash", basketItems)}
          onDelete={() => setConfirming("files")}
          onRemoveDocker={toggleDocker}
          onDeleteDocker={() => setConfirming("docker")}
        />
      );
    if (panel === "done" && dockerRun)
      content = (
        <DockerDone
          run={dockerRun}
          busy={busy}
          onRetry={(item) => removeDocker([item], true)}
          onClose={() => {
            setPanel(null);
            setDockerRun(null);
          }}
        />
      );
    if (panel === "done" && lastRun)
      content = (
        <Done
          run={lastRun}
          volume={scanVolume}
          busy={busy}
          progress={deleted}
          home={home}
          onRetry={(item) => remove(lastRun.mode, [item], true)}
          onReveal={(path) => run(reveal(path))}
          onOpenTrash={() => run(openPath(`${home}/.Trash`))}
          onClose={() => {
            setPanel(null);
            setLastRun(null);
          }}
        />
      );
  }

  const menuItem = menu?.item;
  const menuCover = menuItem ? covered(menuItem.path) : undefined;
  const menuUser = menuItem && inUse.get(menuItem.id);
  const menuLock =
    menuItem && locked(menuItem.path) ? lockNote(menuItem.path, home) : menuUser ? `In use by ${menuUser}` : null;
  const warn = (phase === "results" && unreadableCount > 0) || fda === "denied";

  return (
    <div className="win" ref={winRef}>
      <TitleBar
        source={scan && phase !== "start" ? { name: scan.name, free: scanVolume?.available ?? null } : null}
        sourceOpen={sourceOpen}
        onSource={() => setSourceOpen((o) => !o)}
        crumbs={crumbs}
        query={query}
        onQuery={typeQuery}
        searchRef={searchRef}
        searchable={!!results$}
        warn={warn}
        onWarn={() => setFdaOpen((o) => !o)}
        update={update}
        onDownload={startDownload}
        onRestart={askRestart}
      />
      {head}
      {ribbon}
      <main className="content">
        {dragging && phase !== "start" ? <div className="drop-over">Drop to scan this folder</div> : null}
        {notice && phase !== "start" ? (
          <div className="notice neg" role="alert">
            <Icon name="warn" size={14} />
            <p>{notice}</p>
            <button className="btn sm" onClick={() => setNotice(null)}>
              Dismiss
            </button>
          </div>
        ) : null}
        {content}
      </main>
      <Footer
        status={status}
        count={basketCount}
        size={basketSize + total(dockerItems)}
        freeAfter={scanVolume && basket.size > 0 ? scanVolume.available + basketSize : null}
        reviewing={panel === "review"}
        onReview={() => setPanel(panel === "review" ? null : "review")}
        onSettings={() => {
          setPalette(null);
          setSettingsOpen(true);
        }}
      />

      {sourceOpen ? (
        <SourceMenu
          volumes={volumes}
          places={places}
          home={home}
          current={scan?.path ?? null}
          kept={keptTimes}
          canRescan={!!scan && phase !== "scanning"}
          onPick={pick}
          onChoose={scanFolder}
          onRescan={() => scan && scanOrWarn(scan.path)}
          onClose={() => setSourceOpen(false)}
        />
      ) : null}
      {palette ? <Palette actions={palette} onClose={() => setPalette(null)} /> : null}
      {hover?.x !== undefined && hover.y !== undefined && !menu ? (
        <Tip item={hover.item} x={hover.x} y={hover.y} home={home} />
      ) : null}
      {menu && menuItem ? (
        <Menu
          item={menuItem}
          x={menu.x}
          y={menu.y}
          locked={menuLock}
          shared={menuItem.kind === "shared"}
          inBasket={!!menuCover}
          coveredByParent={menuCover !== undefined && menuCover.id !== menuItem.id}
          onOpen={() => {
            setMenu(null);
            run(openPath(menuItem.path));
          }}
          onReveal={() => {
            setMenu(null);
            run(reveal(menuItem.path));
          }}
          onToggle={() => {
            setMenu(null);
            toggle(menuItem);
          }}
          onCopy={() => {
            setMenu(null);
            run(navigator.clipboard.writeText(menuItem.path));
          }}
        />
      ) : null}
      {settingsOpen ? (
        <SettingsSheet
          theme={theme}
          onTheme={setTheme}
          menubar={menubar ?? "freeSpace"}
          onMenubar={chooseMenubar}
          checking={update.phase === "checking"}
          onCheck={() => run(checkForUpdates())}
          fda={fda}
          onFda={openFda}
          onClose={() => setSettingsOpen(false)}
          fail={fail}
        />
      ) : null}
      {confirming === "docker" ? (
        <ConfirmDocker
          items={dockerItems}
          busy={busy}
          step={dockerStep}
          onCancel={() => !busy && setConfirming(null)}
          onDelete={() => removeDocker(dockerItems)}
        />
      ) : null}
      {confirming === "files" ? (
        <ConfirmDelete
          items={basketItems}
          total={basketSize}
          busy={busy}
          progress={deleted}
          onCancel={() => !busy && setConfirming(null)}
          onDelete={() => remove("delete", basketItems)}
        />
      ) : null}
      {restartAsk && update.phase === "ready" ? (
        <ConfirmRestart
          version={update.version}
          busy={restarting}
          onCancel={() => setRestartAsk(restarting)}
          onRestart={restart}
        />
      ) : null}
      {answer ? (
        <UpdateAnswer
          status={answer}
          onClose={() => setAnswer(null)}
          onDownload={startDownload}
          onRestart={askRestart}
          onReleasePage={(url) => run(openPath(url))}
        />
      ) : null}
      {fdaOpen ? (
        <FdaPop
          count={unreadableCount}
          unreadable={unreadable}
          fda={fda}
          scanName={scan?.name ?? "the disk"}
          home={home}
          onClose={() => setFdaOpen(false)}
          onOpen={() => {
            setFdaOpen(false);
            openFda();
          }}
        />
      ) : null}
    </div>
  );
}
