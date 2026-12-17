// Typed wrappers for the Rust commands and events. Shapes mirror src-tauri/src (camelCase JSON).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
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
  error?: string;
}

/** The scan root's id. */
export const ROOT = 0;

export const listVolumes = () => invoke<Volume[]>("list_volumes");
export const quickPlaces = () => invoke<Place[]>("quick_places");

/** The folder the user picked, or null when they closed the panel. */
export const chooseFolder = () => open({ directory: true, multiple: false });

/** Returns the scan's generation; events from older scans carry a smaller one. */
export const startScan = (path: string) => invoke<number>("start_scan", { path });
export const cancelScan = () => invoke<void>("cancel_scan");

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

/** Moves the basket to the Trash, or deletes it for good when `permanent`. */
export const deleteItems = (ids: number[], permanent: boolean) =>
  invoke<DeleteReport>("delete_items", { ids, permanent });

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
/** A result the user is owed a dialog for: a manual check's outcome, or a failed download or install. */
export const onUpdateAnswer = (handler: (s: UpdateStatus) => void): Promise<UnlistenFn> =>
  listen<UpdateStatus>("update-answer", (e) => handler(e.payload));
