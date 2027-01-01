// Typed wrappers for the Rust commands and events. Shapes mirror src-tauri/src (camelCase JSON).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview, type DragDropEvent } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";

/** "shared" is the blocks a clone family shares, not a path: it cannot be revealed, opened or deleted. */
export type Kind = "dir" | "file" | "link" | "other" | "shared";

export interface Volume {
  name: string;
  mountPoint: string;
  fileSystem: string;
  total: number;
  /** Free space; on APFS the container's, shared with its other volumes. */
  available: number;
  /** Space the volume uses itself (for "/" System plus Data), what a full scan comes close to. */
  used: number;
  isRemovable: boolean;
  isReadOnly: boolean;
  /** Another program's files: scanned and shown, never deleted (decision 015). */
  browseOnly: boolean;
}

export interface Place {
  name: string;
  path: string;
}

export interface Rest {
  size: number;
  count: number;
}

export interface NodeView {
  id: number;
  name: string;
  size: number;
  files: number;
  kind: Kind;
  childCount: number;
  children?: NodeView[];
  rest?: Rest;
}

export interface Crumb {
  id: number;
  name: string;
}

export interface NodeInfo {
  id: number;
  name: string;
  path: string;
  size: number;
  files: number;
  kind: Kind;
  childCount: number;
  /** From the scan root down to the node itself. */
  ancestors: Crumb[];
}

export interface FileRow {
  id: number;
  name: string;
  path: string;
  size: number;
  files: number;
  kind: Kind;
}

export interface SearchResult {
  total: number;
  rows: FileRow[];
}

export interface DeleteFailure {
  id: number;
  path: string;
  error: string;
}

export interface DeleteReport {
  deleted: number[];
  failed: DeleteFailure[];
  freed: number;
}

/** Files removed so far, of those the scan counted in the basket. */
export interface DeleteProgress {
  files: number;
  total: number;
}

/** A subfolder of the scan root and the bytes found in it so far. */
export interface TopLevel {
  name: string;
  bytes: number;
  /** Its walk has finished, so `bytes` is final; false means still reading. */
  done: boolean;
}

/** A path the scan could not read, with the OS message ("Operation not permitted"). */
export interface Unreadable {
  path: string;
  error: string;
}

export interface ScanProgress {
  generation: number;
  files: number;
  dirs: number;
  bytes: number;
  errors: number;
  current: string;
  /** Biggest first, at most 32; empty until the root is listed. */
  topLevel: TopLevel[];
  /** Only the paths met since the previous event; append them. `scan-done` has the whole list. */
  unreadable: Unreadable[];
}

export interface ScanDone {
  generation: number;
  path: string;
  files: number;
  dirs: number;
  bytes: number;
  errors: number;
  errorSamples: string[];
  /** In the order met, at most 1000; `errors` is the full count. */
  unreadable: Unreadable[];
  elapsedMs: number;
  cancelled: boolean;
  /** Generations of the earlier scans `showScan` can still show. */
  kept: number[];
  error?: string;
}

/** The scan root's id. */
export const ROOT = 0;

export const listVolumes = () => invoke<Volume[]>("list_volumes");
export const quickPlaces = () => invoke<Place[]>("quick_places");

/** The folder the user picked, or null when they closed the panel. */
export const chooseFolder = () => open({ directory: true, multiple: false });

/** Files and folders dragged from Finder over the window; `drop` carries the paths to scan. */
export const onDragDrop = (handler: (e: DragDropEvent) => void): Promise<UnlistenFn> =>
  getCurrentWebview().onDragDropEvent((e) => handler(e.payload));

/** Returns the scan's generation; events from older scans carry a smaller one. */
export const startScan = (path: string) => invoke<number>("start_scan", { path });
export const cancelScan = () => invoke<void>("cancel_scan");
/**
 * Goes back to an earlier scan by the generation its `scan-done` carried, and stops one that runs.
 * Rejects when that scan is no longer kept. Returns a generation as `startScan` does.
 */
export const showScan = (generation: number) => invoke<number>("show_scan", { generation });

/** Children smaller than `minFraction` of the node, or past `cap`, fold into `rest`. */
export const nodeView = (id: number, depth: number, minFraction: number, cap: number) =>
  invoke<NodeView>("node_view", { id, depth, minFraction, cap });
export const nodeInfo = (id: number) => invoke<NodeInfo>("node_info", { id });
export const largestFiles = (under: number, limit: number) => invoke<FileRow[]>("largest_files", { under, limit });
/** `.mp4` or `*.mp4` matches the name's end; anything else is a case-insensitive substring. */
export const search = (under: number, query: string, limit: number) =>
  invoke<SearchResult>("search", { under, query, limit });

export const reveal = (path: string) => invoke<void>("reveal", { path });
export const openPath = (path: string) => invoke<void>("open_path", { path });
export const openFullDiskAccessSettings = () => invoke<void>("open_full_disk_access_settings");

/** "unknown" when no protected file could be tried. In `tauri dev` it reflects the terminal's access. */
export type FullDiskAccess = "granted" | "denied" | "unknown";
/** Checks now, so call it at start and when the window regains focus after System Settings. */
export const fullDiskAccess = () => invoke<FullDiskAccess>("full_disk_access");

/** Why a cache is left out of its group's button. Mirrors `Caution` in src-tauri/src/builds.rs. */
export type Caution = "mavenLocal" | "browsers";

/** Mirrors `BuildFile` in src-tauri/src/builds.rs: a folder a tool made and can make again. */
export interface BuildFile {
  row: FileRow;
  /** The project's folder name, after its repository's when it is not the repository; or the cache's. */
  title: string;
  /** Milliseconds since 1970 of the project's last activity; caches have none. */
  activeAt: number | null;
  idle: boolean;
  /** The program running from this folder now, which locks it. */
  usedBy: string | null;
  caution: Caution | null;
  /** Versions in the Maven repository that were installed on this Mac. */
  localOnly: number | null;
}

/** Mirrors `Worktree` in src-tauri/src/builds/worktrees.rs: a git worktree nobody used for a week. */
export interface Worktree {
  row: FileRow;
  /** The folder's name, after its repository's unless it already starts with that. */
  title: string;
  /** Milliseconds since 1970 of its last activity. */
  activeAt: number;
  usedBy: string | null;
  /** What is lost with it, ready to show; empty when git has everything but build folders. */
  notInGit: string[];
}

export interface BuildFiles {
  projects: BuildFile[];
  caches: BuildFile[];
  worktrees: Worktree[];
  /** False when macOS has no git, without which no project folder can be confirmed. */
  git: boolean;
}

export type DockerKind = "buildCache" | "image" | "volume" | "container";

/** Mirrors `DockerItem` in src-tauri/src/docker.rs; sent back whole to remove it. */
export interface DockerItem {
  kind: DockerKind;
  id: string;
  title: string;
  tags: string[];
  /** Seconds for an image, a date for a volume, Docker's status text for a container. */
  created: string;
  /** What removing it alone frees. */
  size: number;
  /** A volume Docker named itself. */
  unnamed: boolean;
  /** The database whose files a volume holds, when they could be read. */
  database: string | null;
}

export type DockerUsage = { state: "absent" } | { state: "stopped" } | { state: "ready"; items: DockerItem[] };

/** Items dealt with so far, deleted or refused; the one after them is being deleted. */
export interface DockerStep {
  done: number;
  total: number;
}

export interface DockerReport {
  deleted: DockerItem[];
  failed: { item: DockerItem; error: string }[];
  freed: number;
}

/** Folders checked so far, of those whose names suggest a tool made them. */
export interface CheckStep {
  done: number;
  total: number;
}

/** What tools can make again in the whole scan; it runs git, so it takes a few seconds. */
export const buildFiles = () => invoke<BuildFiles>("build_files");
/** What Docker holds that no container uses. Changes nothing. */
export const dockerUsage = () => invoke<DockerUsage>("docker_usage");
/** Deletes through Docker, for good: Docker has no Trash. */
export const dockerRemove = (items: DockerItem[]) => invoke<DockerReport>("docker_remove", { items });
/** Arrives before each item `dockerRemove` deletes, and once after the last. */
export const onDockerProgress = (handler: (s: DockerStep) => void): Promise<UnlistenFn> =>
  listen<DockerStep>("docker-progress", (e) => handler(e.payload));

/** Moves the basket of the scan shown to the Trash, or deletes it for good when `permanent`. */
export const deleteItems = (generation: number, ids: number[], permanent: boolean) =>
  invoke<DeleteReport>("delete_items", { generation, ids, permanent });
/** Arrives while `deleteItems` runs; a delete that ends quickly sends none. */
export const onDeleteProgress = (handler: (p: DeleteProgress) => void): Promise<UnlistenFn> =>
  listen<DeleteProgress>("delete-progress", (e) => handler(e.payload));

/** Arrives while `buildFiles` runs. */
export const onBuildFilesProgress = (handler: (s: CheckStep) => void): Promise<UnlistenFn> =>
  listen<CheckStep>("build-files-progress", (e) => handler(e.payload));

export const onScanProgress = (handler: (p: ScanProgress) => void): Promise<UnlistenFn> =>
  listen<ScanProgress>("scan-progress", (e) => handler(e.payload));
export const onScanDone = (handler: (d: ScanDone) => void): Promise<UnlistenFn> =>
  listen<ScanDone>("scan-done", (e) => handler(e.payload));

/** Why this copy cannot update itself; checked before any request is made. */
export type Ineligibility = "unpackaged" | "translocated" | "diskImage" | "notWritable";

/** Mirrors `UpdateStatus` in src-tauri/src/update.rs. `releasePage` is the GitHub release to link. */
export type UpdateStatus =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "current"; version: string }
  | { phase: "unsupported"; reason: Ineligibility }
  | { phase: "available"; version: string; releasePage: string }
  | { phase: "downloading"; version: string; received: number; total: number | null }
  | { phase: "ready"; version: string; releasePage: string }
  | { phase: "failed"; message: string; detail: string };

export const updateStatus = () => invoke<UpdateStatus>("update_status");
/** A manual check: the result also arrives as `update-answer`, like the menu's Check for Updates…. */
export const checkForUpdates = () => invoke<UpdateStatus>("check_for_updates");
/** Downloads the offered update; progress and the result arrive as `update-state`, a failure also as `update-answer`. */
export const downloadUpdate = () => invoke<void>("download_update");
/** Installs the downloaded update and relaunches; it only settles, by rejecting, when installing failed. */
export const restartToUpdate = () => invoke<void>("restart_to_update");

/** Every status change: drives the title-bar chip. */
export const onUpdateState = (handler: (s: UpdateStatus) => void): Promise<UnlistenFn> =>
  listen<UpdateStatus>("update-state", (e) => handler(e.payload));
/** Mirrors `Display` in src-tauri/src/menubar.rs: what the menu bar item shows. */
export type MenubarDisplay = "freeSpace" | "iconOnly" | "hidden";

/** Mirrors `MenubarAction` in src-tauri/src/menubar.rs: a menu bar menu item that needs the window. */
export interface MenubarAction {
  action: "open" | "scan" | "chooseFolder";
  path?: string | null;
}

export const menubarPreference = () => invoke<MenubarDisplay>("menubar_preference");
export const setMenubarPreference = (display: MenubarDisplay) => invoke<void>("set_menubar_preference", { display });
export const onMenubarChanged = (handler: (d: MenubarDisplay) => void): Promise<UnlistenFn> =>
  listen<MenubarDisplay>("menubar-changed", (e) => handler(e.payload));
export const onMenubarAction = (handler: (a: MenubarAction) => void): Promise<UnlistenFn> =>
  listen<MenubarAction>("menubar-action", (e) => handler(e.payload));

/** Mirrors `Snapshot` in src-tauri/src/settings.rs: what the Settings panel shows. */
export interface Settings {
  menubar: MenubarDisplay;
  keepRunning: boolean;
  openAtLogin: boolean;
  checkAutomatically: boolean;
  version: string;
}
/** Mirrors `Switch` in src-tauri/src/settings.rs. */
export type SettingSwitch = "keepRunning" | "openAtLogin" | "checkAutomatically";
export const settings = () => invoke<Settings>("settings");
export const setSetting = (name: SettingSwitch, on: boolean) => invoke<void>("set_setting", { switch: name, on });
/** Settings… from the app menu or the menu bar item. */
export const onOpenSettings = (handler: () => void): Promise<UnlistenFn> => listen("open-settings", () => handler());

/** A result the user is owed a dialog for: a manual check's outcome, or a failed download or install. */
export const onUpdateAnswer = (handler: (s: UpdateStatus) => void): Promise<UnlistenFn> =>
  listen<UpdateStatus>("update-answer", (e) => handler(e.payload));
