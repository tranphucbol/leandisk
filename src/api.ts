// Typed wrappers for the Rust commands and events. Shapes mirror src-tauri/src (camelCase JSON).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

export type Kind = "dir" | "file" | "link" | "other";

export interface Volume {
  name: string;
  mountPoint: string;
  fileSystem: string;
  total: number;
  available: number;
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

export interface ScanProgress {
  generation: number;
  files: number;
  dirs: number;
  bytes: number;
  errors: number;
  current: string;
}

export interface ScanDone {
  generation: number;
  path: string;
  files: number;
  dirs: number;
  bytes: number;
  errors: number;
  errorSamples: string[];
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

/** Moves the basket to the Trash, or deletes it for good when `permanent`. */
export const deleteItems = (ids: number[], permanent: boolean) =>
  invoke<DeleteReport>("delete_items", { ids, permanent });

export const onScanProgress = (handler: (p: ScanProgress) => void): Promise<UnlistenFn> =>
  listen<ScanProgress>("scan-progress", (e) => handler(e.payload));
export const onScanDone = (handler: (d: ScanDone) => void): Promise<UnlistenFn> =>
  listen<ScanDone>("scan-done", (e) => handler(e.payload));
