import { joinPath } from "./tree";

/** What a scan without Full Disk Access runs into (decision 025). */
export interface AccessGap {
  /** Folders macOS asks about one at a time, by the name its popup uses. */
  asked: string[];
  /** Holds folders macOS refuses without asking. */
  closed: boolean;
}

/** Under the home folder. Seen on macOS 27.0 by scanning from an app that had no permissions. */
const ASKED: Record<string, string> = {
  Desktop: "Desktop",
  Documents: "Documents",
  Downloads: "Downloads",
  Pictures: "Photos",
  Music: "Music",
};
const CLOSED = ["Library", ".Trash"];

function holds(outer: string, inner: string): boolean {
  return outer === "/" || inner === outer || inner.startsWith(`${outer}/`);
}

/** Null when a scan of `path` reaches nothing macOS guards. */
export function accessGap(path: string, home: string): AccessGap | null {
  if (!home) return null;
  const reaches = (name: string) => holds(path, joinPath(home, name));
  const asked = Object.keys(ASKED)
    .filter(reaches)
    .map((name) => ASKED[name]);
  const closed = CLOSED.some(reaches);
  return asked.length > 0 || closed ? { asked, closed } : null;
}
