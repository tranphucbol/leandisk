import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  ROOT,
  cancelScan,
  chooseFolder,
  deleteItems,
  downloadUpdate,
  fullDiskAccess,
  largestFiles,
  listVolumes,
  nodeInfo,
  nodeView,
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
  startScan,
  updateStatus,
  type FileRow,
  type FullDiskAccess,
  type NodeInfo,
  type Place,
  type ScanDone,
  type ScanProgress,
  type SearchResult,
  type Unreadable,
  type UpdateStatus,
  type Volume,
} from "./api";
import { Crumbs, Head, Sidebar, Tabs, TitleBar } from "./chrome";
import { assignHues, forgetScanSizes, readPalette } from "./colour";
import {
  ConfirmDelete,
  ConfirmRestart,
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
import { formatCount, plural, sizeText } from "./format";
import { Ready, Scanning, Start } from "./screens";
import type { Ctx, ViewName } from "./store";
import { useTheme } from "./theme";
import { baseName, coveredBy, isProtected, link, toItem, type Item, type VNode } from "./tree";
import { Icon } from "./ui";
import { FileTable, ListView, SunburstView, TreemapView, type ListRow } from "./views";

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
  tree: VNode;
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

const GROUPS = {
  all: { label: "All files", ext: null },
  video: { label: "Videos", ext: ["mov", "mp4", "m4v", "mkv", "avi"] },
  disk: { label: "Disk images", ext: ["iso", "dmg", "raw", "sparseimage", "img"] },
  archive: { label: "Archives", ext: ["zip", "xip", "gz", "tar", "7z", "rar"] },
} as const;
type Group = keyof typeof GROUPS;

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
  /** A disk or place picked in the sidebar; it scans only when the user says so. */
  const [ready, setReady] = useState<string | null>(null);

  const [rootId, setRootId] = useState(ROOT);
  const [back, setBack] = useState<number[]>([]);
  const [fwd, setFwd] = useState<number[]>([]);
  const [view, setView] = useState<ViewName>("sunburst");
  const [chartView, setChartView] = useState<ViewName>("sunburst");
  const [query, setQuery] = useState("");
  const [version, setVersion] = useState(0);
  const [group, setGroup] = useState<Group>("all");

  const [main, setMain] = useState<Main | null>(null);
  const [overview, setOverview] = useState<{ version: number; tree: VNode } | null>(null);
  const [listState, setListState] = useState<{ key: string; tree: VNode } | null>(null);
  const [opened, setOpened] = useState<{ key: string; nodes: Map<number, VNode> }>({ key: "", nodes: new Map() });
  const [largest, setLargest] = useState<{ key: string; rows: FileRow[] } | null>(null);
  const [found, setFound] = useState<{ key: string; result: SearchResult } | null>(null);

  const [sel, setSel] = useState<Item | null>(null);
  const [hover, setHover] = useState<{ item: Item; x?: number; y?: number } | null>(null);
  const [menu, setMenu] = useState<{ item: Item; x: number; y: number } | null>(null);
  const [basket, setBasket] = useState<Map<number, Item>>(new Map());
  const [drawer, setDrawer] = useState<"review" | "done" | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [fdaOpen, setFdaOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [lastRun, setLastRun] = useState<LastRun | null>(null);
  const [update, setUpdate] = useState<UpdateStatus>({ phase: "idle" });
  const [answer, setAnswer] = useState<UpdateAnswerStatus | null>(null);
  const [restartAsk, setRestartAsk] = useState(false);
  const [restarting, setRestarting] = useState(false);

  const searchRef = useRef<HTMLInputElement>(null);
  /** Events from scans older than this are dropped; generations only grow. */
  const minGeneration = useRef(0);

  const fail = useCallback((e: unknown) => setNotice(String(e)), []);
  const run = useCallback(
    (p: Promise<unknown>) => {
      p.catch(fail);
    },
    [fail],
  );

  /** A stuck System Settings makes the first try wait two seconds before a fresh one starts. */
  const [openingFda, setOpeningFda] = useState(false);
  const openFda = useCallback(() => {
    setOpeningFda(true);
    openFullDiskAccessSettings()
      .catch(fail)
      .finally(() => setOpeningFda(false));
  }, [fail]);

  const home = places.find((p) => p.name === "Home")?.path ?? "";
  const key = `${rootId}:${version}`;
  const info = main?.key === key ? main.info : null;
  const tree = main?.key === key ? main.tree : null;
  const hues = useMemo(() => (tree ? assignHues(tree, pal) : null), [tree, pal]);
  const scanVolume = scan ? volumeOf(scan.path, volumes) : null;
  const basketItems = useMemo(() => [...basket.values()], [basket]);
  const basketSize = basketItems.reduce((s, b) => s + b.size, 0);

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
      setDone(d);
      setUnreadable(d.unreadable);
      if (d.cancelled || d.error) {
        setPhase("start");
        setNotice(d.error ? `The scan stopped. ${d.error}` : null);
        return;
      }
      forgetScanSizes();
      setScannedAt(new Date());
      setVersion((v) => v + 1);
      setPhase("results");
      refreshVolumes();
    });
    return () => {
      window.removeEventListener("focus", refreshVolumes);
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

  const beginScan = useCallback(
    (path: string) => {
      setScan({
        path,
        name: nameOf(path),
        started: Date.now(),
        used: wholeVolume(path)?.used ?? null,
      });
      setReady(null);
      setPhase("scanning");
      setProgress(null);
      setUnreadable([]);
      setDone(null);
      setNotice(null);
      setRootId(ROOT);
      setBack([]);
      setFwd([]);
      setView("sunburst");
      setChartView("sunburst");
      setQuery("");
      setSel(null);
      setHover(null);
      setMenu(null);
      setBasket(new Map());
      setDrawer(null);
      setLastRun(null);
      setFdaOpen(false);
      startScan(path).then((g) => {
        minGeneration.current = Math.max(minGeneration.current, g);
      }, fail);
    },
    [nameOf, wholeVolume, fail],
  );

  const scanFolder = useCallback(() => {
    chooseFolder().then((path) => {
      if (path) beginScan(path);
    }, fail);
  }, [beginScan, fail]);

  /* ---------- data for the views ---------- */

  useEffect(() => {
    if (phase !== "results") return;
    let live = true;
    Promise.all([nodeInfo(rootId), nodeView(rootId, CHART_DEPTH, CHART_MIN_FRACTION, CHART_CAP)]).then(([i, v]) => {
      if (!live) return;
      // A deleted folder resolves to its closest remaining parent.
      if (i.id !== rootId) setRootId(i.id);
      else setMain({ key: `${rootId}:${version}`, info: i, tree: link(v, i.path) });
    }, fail);
    return () => {
      live = false;
    };
  }, [phase, rootId, version, fail]);

  useEffect(() => {
    if (phase !== "results") return;
    Promise.all([nodeInfo(ROOT), nodeView(ROOT, OVERVIEW_DEPTH, OVERVIEW_MIN_FRACTION, LIST_CAP)]).then(
      ([i, v]) => setOverview({ version, tree: link(v, i.path) }),
      fail,
    );
  }, [phase, version, fail]);

  useEffect(() => {
    if (view !== "list" || !info) return;
    const k = `${info.id}:${version}`;
    nodeView(info.id, 1, 0, LIST_CAP).then((v) => setListState({ key: k, tree: link(v, info.path) }), fail);
  }, [view, info, version, fail]);

  useEffect(() => {
    if (view !== "largest" || phase !== "results") return;
    const k = `${rootId}:${version}`;
    largestFiles(rootId, FILES_LIMIT).then((rows) => setLargest({ key: k, rows }), fail);
  }, [view, phase, rootId, version, fail]);

  const q = query.trim();
  useEffect(() => {
    if (!q || phase !== "results") return;
    const k = `${rootId}:${version}:${q}`;
    const t = setTimeout(() => {
      search(rootId, q, FILES_LIMIT).then((result) => setFound({ key: k, result }), fail);
    }, SEARCH_DELAY_MS);
    return () => clearTimeout(t);
  }, [q, phase, rootId, version, fail]);

  const listTree = listState?.key === key ? listState.tree : null;
  const openNodes = useMemo(() => (opened.key === key ? opened.nodes : new Map<number, VNode>()), [opened, key]);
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
        setOpened({ key, nodes: next });
        return;
      }
      nodeView(n.id, 1, 0, LIST_CAP).then((v) => {
        const node = link(v, n.path, n.parent);
        setOpened((o) => {
          const next = new Map(o.key === key ? o.nodes : []);
          next.set(n.id, node);
          return { key, nodes: next };
        });
      }, fail);
    },
    [openNodes, key, fail],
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
        if (coveredBy(item.path, b.values())) return b;
        for (const [id, x] of b) if (x.path.startsWith(`${item.path}/`)) next.delete(id);
        next.set(item.id, item);
        return next;
      });
    },
    [locked],
  );

  const zoom = useCallback(
    (id: number) => {
      if (id === rootId) return;
      setBack((b) => [...b, rootId]);
      setFwd([]);
      setRootId(id);
      setSel(null);
      setHover(null);
      if (view === "search") {
        setQuery("");
        setView(chartView);
      }
    },
    [rootId, view, chartView],
  );

  const up = useCallback(() => {
    const parent = info?.ancestors[info.ancestors.length - 2];
    if (parent) zoom(parent.id);
  }, [info, zoom]);

  const goBack = useCallback(() => {
    const to = back[back.length - 1];
    if (to === undefined) return;
    setBack(back.slice(0, -1));
    setFwd([rootId, ...fwd]);
    setRootId(to);
    setSel(null);
  }, [back, fwd, rootId]);

  const goFwd = useCallback(() => {
    const to = fwd[0];
    if (to === undefined) return;
    setFwd(fwd.slice(1));
    setBack([...back, rootId]);
    setRootId(to);
    setSel(null);
  }, [back, fwd, rootId]);

  const chooseView = useCallback((v: ViewName) => {
    setView(v);
    if (v !== "search") setChartView(v);
    setSel(null);
  }, []);

  const typeQuery = useCallback(
    (text: string) => {
      setQuery(text);
      if (text.trim() && view !== "search") setView("search");
      if (!text.trim() && view === "search") setView(chartView);
    },
    [view, chartView],
  );

  const openPathAt = useCallback(
    (path: string) => {
      const node = findPath(overview?.tree ?? null, path);
      setReady(node ? null : path);
      if (node) zoom(node.id);
    },
    [overview, zoom],
  );

  const pick = useCallback(
    (path: string) => setReady(phase === "scanning" && scan?.path === path ? null : path),
    [phase, scan],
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

  const remove = useCallback(
    (mode: LastRun["mode"], items: Item[], retry = false) => {
      if (!items.length || busy) return;
      const before = scanVolume?.available ?? null;
      setBusy(true);
      deleteItems(
        items.map((b) => b.id),
        mode === "delete",
      )
        .then((report) => {
          const gone = new Set(report.deleted);
          const errors = new Map(report.failed.map((f) => [f.id, f.error]));
          const failed = items
            .filter((b) => errors.has(b.id))
            .map((item) => ({ item, error: errors.get(item.id) ?? "" }));
          const done = items.filter((b) => gone.has(b.id));
          setLastRun((prev) =>
            retry && prev
              ? {
                  ...prev,
                  done: [...prev.done, ...done],
                  failed: [...prev.failed.filter((f) => !items.some((b) => b.id === f.item.id)), ...failed],
                  freed: prev.freed + report.freed,
                }
              : { mode, items, done, failed, freed: report.freed, before },
          );
          setBasket((prev) => new Map([...prev].filter(([id]) => !gone.has(id))));
          setDrawer("done");
          setConfirming(false);
          setSel(null);
          setHover(null);
          setVersion((v) => v + 1);
          refreshVolumes();
        }, fail)
        .finally(() => setBusy(false));
    },
    [busy, scanVolume, fail, refreshVolumes],
  );

  /* ---------- keyboard ---------- */

  const navItems = useMemo((): Item[] => {
    if (view === "list") return listRows.map((r) => toItem(r.node));
    if (view === "largest") return (largestRows ?? []).map(toItem);
    if (view === "search") return (results?.rows ?? []).map(toItem);
    return (tree?.children ?? []).map(toItem);
  }, [view, listRows, largestRows, results, tree]);

  const onKey = (e: KeyboardEvent) => {
    const cmd = e.metaKey;
    const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
    const k = e.key;
    const target = sel;
    const stop = () => e.preventDefault();
    if (k === "Escape") {
      if (answer) setAnswer(null);
      else if (restartAsk) setRestartAsk(restarting);
      else if (confirming) setConfirming(false);
      else if (menu) setMenu(null);
      else if (fdaOpen) setFdaOpen(false);
      else if (drawer) setDrawer(null);
      else if (ready) setReady(null);
      else if (query) typeQuery("");
      else setSel(null);
      return;
    }
    if (confirming || answer || restartAsk) return;
    if (cmd && k === "f") return (stop(), searchRef.current?.focus());
    if (cmd && e.shiftKey && k.toLowerCase() === "o") return (stop(), scanFolder());
    if (cmd && e.shiftKey && k.toLowerCase() === "b") return (stop(), setDrawer(drawer ? null : "review"));
    if (cmd && k === ".") return (stop(), phase === "scanning" && run(cancelScan()));
    if (cmd && k === "r" && !e.shiftKey) return (stop(), scan && phase !== "scanning" && beginScan(scan.path));
    if (cmd && k === "Enter" && drawer === "review") return (stop(), remove("trash", basketItems));
    if (cmd && e.altKey && k === "Backspace" && drawer === "review" && basketItems.length)
      return (stop(), setConfirming(true));
    if (ready) {
      // A focused Scan or Cancel answers Enter itself; stopping the default here keeps Enter from
      // clicking the sidebar row that kept focus after the pick.
      const onSheet = e.target instanceof Element && e.target.closest(".sheet");
      if (k === "Enter" && !cmd && !typing && !drawer && !onSheet) return (stop(), beginScan(ready));
      return;
    }
    if (phase !== "results") return;
    if (cmd && ["1", "2", "3", "4"].includes(k)) {
      stop();
      return chooseView((["sunburst", "treemap", "list", "largest"] as const)[Number(k) - 1]);
    }
    if (cmd && k === "[") return (stop(), goBack());
    if (cmd && k === "]") return (stop(), goFwd());
    if (cmd && k === "ArrowUp") return (stop(), up());
    if (cmd && !typing && k === "Backspace" && target) return (stop(), toggle(target));
    const real = target && target.kind !== "shared" ? target : null;
    if (cmd && !typing && k === "o" && real) return (stop(), run(openPath(real.path)));
    if (cmd && !typing && e.shiftKey && k.toLowerCase() === "r" && real) return (stop(), run(reveal(real.path)));
    if (cmd && !typing && e.altKey && (k === "c" || k === "ç") && real)
      return (stop(), run(navigator.clipboard.writeText(real.path)));
    if (typing || cmd) return;
    if (k === "Backspace") return (stop(), up());
    if (k === "ArrowDown" || k === "ArrowUp") {
      stop();
      const i = navItems.findIndex((n) => n.id === target?.id);
      const next = k === "ArrowDown" ? Math.min(i + 1, navItems.length - 1) : Math.max(i - 1, 0);
      if (navItems[next]) setSel(navItems[next]);
      return;
    }
    if ((k === "ArrowRight" || k === "ArrowLeft") && view === "list" && target) {
      const row = listRows.find((r) => r.node.id === target.id);
      if (row && row.node.kind === "dir" && row.node.childCount > 0 && row.open === (k === "ArrowLeft"))
        toggleOpen(row.node);
      return;
    }
    if (k === "Enter" && target?.kind === "dir") return (stop(), zoom(target.id));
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

  /* ---------- the sheet ---------- */

  const rootName = (i: NodeInfo) => (i.id === ROOT && scan ? scan.name : i.name);
  const named = (i: NodeInfo): NodeInfo => ({
    ...i,
    name: rootName(i),
    ancestors: i.ancestors.map((c) => (c.id === ROOT && scan ? { ...c, name: scan.name } : c)),
  });

  let sheet: ReactNode = null;
  if (ready) {
    const name = nameOf(ready);
    const note =
      phase === "scanning" && scan
        ? `Scanning ${name} stops the scan of ${scan.name}.`
        : phase === "results" && scan
          ? `Scanning ${name} replaces the results for ${scan.name}${basket.size > 0 ? ` and empties the basket of ${plural(basket.size, "item")}` : ""}.`
          : null;
    sheet = (
      <Ready
        name={name}
        path={ready}
        volume={wholeVolume(ready)}
        note={note}
        home={home}
        onScan={() => beginScan(ready)}
        onCancel={() => setReady(null)}
      />
    );
  } else if (phase === "start") {
    sheet = (
      <Start
        volumes={volumes}
        places={places}
        fda={fda}
        error={notice}
        home={home}
        onScan={beginScan}
        onScanFolder={scanFolder}
        openingFda={openingFda}
        onOpenFda={openFda}
      />
    );
  } else if (phase === "scanning" && scan) {
    sheet = (
      <Scanning
        name={scan.name}
        used={scan.used}
        started={scan.started}
        progress={progress}
        unreadable={unreadable}
        pal={pal}
        home={home}
        onStop={() => run(cancelScan())}
        onWhy={() => setFdaOpen(true)}
      />
    );
  } else if (info && tree) {
    const shown = named(info);
    const tabs = <Tabs view={view} searching={!!q} onView={chooseView} scannedAt={scannedAt} />;
    const crumbs = <Crumbs info={shown} self={view === "largest" || view === "search"} onZoom={zoom} />;
    const rootItem = toItem({ ...shown, name: shown.name });
    const by = covered(info.path);
    if (view === "search") {
      const rows = results?.rows ?? [];
      const addable = rows.filter((r) => !locked(r.path) && !covered(r.path));
      sheet = (
        <>
          {crumbs}
          <Head
            title={`“${q}”`}
            size={results && results.total === rows.length ? rows.reduce((s, r) => s + r.size, 0) : undefined}
            sub={
              results
                ? results.total > 0
                  ? `${plural(results.total, "match", "matches")} in ${shown.name}`
                  : `No matches in ${shown.name}`
                : "Searching…"
            }
            acts={
              <button
                className="btn"
                disabled={addable.length === 0}
                onClick={() =>
                  setBasket((b) => {
                    const next = new Map(b);
                    for (const r of addable) if (!coveredBy(r.path, next.values())) next.set(r.id, toItem(r));
                    return next;
                  })
                }
              >
                {addable.length === 0 && (results?.rows.length ?? 0) > 0 ? (
                  <>
                    <Icon name="check" />
                    All in basket
                  </>
                ) : (
                  <>
                    <Icon name="plus" />
                    Add {formatCount(addable.length)} to basket
                  </>
                )}
              </button>
            }
          />
          {tabs}
          <div className="body col">
            {results && results.total === 0 ? (
              <div className="empty">
                <p>
                  Nothing in {shown.name} is named “{q}”. Search matches names and extensions, not file contents.
                </p>
                <button className="btn" onClick={() => typeQuery("")}>
                  Clear search
                </button>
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
            )}
          </div>
        </>
      );
    } else {
      const outside = info.id === ROOT && scan?.used ? Math.max(scan.used - info.size, 0) : 0;
      const sub = (
        <>
          {plural(info.files, "file")}
          {scan?.used && outside > scan.used * OUTSIDE_NOTE_SHARE
            ? `. ${sizeText(outside)} of the ${sizeText(scan.used)} in use sits outside the scan, in APFS snapshots, purgeable space and other volumes.`
            : null}
        </>
      );
      const acts =
        info.id === ROOT ? null : (
          <>
            <button className="btn" onClick={() => run(reveal(info.path))}>
              <Icon name="reveal" />
              Reveal in Finder
            </button>
            {locked(info.path) ? null : (
              <button className="btn" disabled={by !== undefined && by.id !== info.id} onClick={() => toggle(rootItem)}>
                <Icon name={by ? "check" : "plus"} />
                {by ? "In basket" : "Add folder to basket"}
              </button>
            )}
          </>
        );
      sheet = (
        <>
          {crumbs}
          {view === "largest" ? (
            <Head title="Largest files" />
          ) : (
            <Head title={shown.name} size={info.size} sub={sub} acts={acts} />
          )}
          {tabs}
          {view === "sunburst" ? <SunburstView ctx={ctx} tree={{ ...tree, name: shown.name }} info={shown} /> : null}
          {view === "treemap" ? <TreemapView ctx={ctx} tree={tree} /> : null}
          {view === "list" && listTree ? (
            <ListView ctx={ctx} tree={listTree} rows={listRows} onToggle={toggleOpen} />
          ) : null}
          {view === "largest" ? (
            <div className="body col">
              <div className="toolbar">
                <div className="seg" role="group" aria-label="File kind">
                  {(Object.keys(GROUPS) as Group[]).map((g) => (
                    <button key={g} aria-pressed={group === g} onClick={() => setGroup(g)}>
                      {GROUPS[g].label}
                    </button>
                  ))}
                </div>
                <span className="r">
                  {largestRows
                    ? `${formatCount(largestRows.length)} largest of ${plural(info.files, "file")}, ${sizeText(largestRows.reduce((s, r) => s + r.size, 0))}`
                    : ""}
                </span>
              </div>
              <FileTable ctx={ctx} rows={largestRows ?? []} />
            </div>
          ) : null}
        </>
      );
    }
  }

  const unreadableCount = done?.errors ?? progress?.errors ?? 0;
  const menuItem = menu?.item;
  const menuCover = menuItem ? covered(menuItem.path) : undefined;

  return (
    <div className="win">
      <div className="drag" data-tauri-drag-region />
      <Sidebar
        volumes={volumes}
        places={places}
        current={ready ?? (phase === "results" ? (info?.path ?? null) : null)}
        scanning={phase === "scanning" ? (scan?.path ?? null) : null}
        basketVolume={scanVolume?.mountPoint ?? null}
        basketSize={basketSize}
        placeSize={(path) => (overview ? findPath(overview.tree, path)?.size : undefined)}
        onPick={pick}
        onOpen={openPathAt}
        onScanFolder={scanFolder}
        unreadable={phase === "results" ? unreadableCount : 0}
        fda={fda}
        onWhy={() => setFdaOpen(true)}
        theme={theme}
        onTheme={setTheme}
      />
      <TitleBar
        canBack={back.length > 0}
        canFwd={fwd.length > 0}
        onBack={goBack}
        onFwd={goFwd}
        query={query}
        onQuery={typeQuery}
        searchRef={searchRef}
        searchable={phase === "results" && !ready}
        canRescan={!!scan && phase !== "scanning"}
        onRescan={() => scan && beginScan(scan.path)}
        basketCount={basket.size}
        basketSize={basketSize}
        onBasket={() => setDrawer(drawer ? null : "review")}
        update={update}
        onDownload={startDownload}
        onRestart={askRestart}
      />
      <main className="sheet">
        {notice && phase !== "start" ? (
          <div className="notice neg" role="alert" style={{ marginBottom: "var(--s3)" }}>
            <Icon name="warn" size={14} />
            <p>{notice}</p>
            <button className="btn sm" onClick={() => setNotice(null)}>
              Dismiss
            </button>
          </div>
        ) : null}
        {sheet}
      </main>

      {hover?.x !== undefined && hover.y !== undefined && !menu ? (
        <Tip item={hover.item} x={hover.x} y={hover.y} home={home} />
      ) : null}
      {menu && menuItem ? (
        <Menu
          item={menuItem}
          x={menu.x}
          y={menu.y}
          locked={locked(menuItem.path)}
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
      {drawer === "review" ? (
        <Review
          items={basketItems}
          total={basketSize}
          volume={scanVolume}
          busy={busy}
          home={home}
          onRemove={toggle}
          onClose={() => setDrawer(null)}
          onTrash={() => remove("trash", basketItems)}
          onDelete={() => setConfirming(true)}
        />
      ) : null}
      {drawer === "done" && lastRun ? (
        <Done
          run={lastRun}
          volume={scanVolume}
          busy={busy}
          home={home}
          onRetry={(item) => remove(lastRun.mode, [item], true)}
          onReveal={(path) => run(reveal(path))}
          onOpenTrash={() => run(openPath(`${home}/.Trash`))}
          onClose={() => {
            setDrawer(null);
            setLastRun(null);
          }}
        />
      ) : null}
      {confirming ? (
        <ConfirmDelete
          items={basketItems}
          total={basketSize}
          onCancel={() => setConfirming(false)}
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
