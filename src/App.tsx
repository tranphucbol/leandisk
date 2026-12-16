// Bare wiring to exercise the backend; the real interface comes later.
import { useEffect, useRef, useState } from "react";
import {
  ROOT,
  cancelScan,
  deleteItems,
  listVolumes,
  nodeView,
  onScanDone,
  onScanProgress,
  quickPlaces,
  startScan,
  type NodeView,
  type Place,
  type ScanDone,
  type ScanProgress,
  type Volume,
} from "./api";
import { formatBytes, formatCount, plural } from "./format";

export default function App() {
  const [volumes, setVolumes] = useState<Volume[]>([]);
  const [places, setPlaces] = useState<Place[]>([]);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [done, setDone] = useState<ScanDone | null>(null);
  const [view, setView] = useState<NodeView | null>(null);
  const [message, setMessage] = useState("");
  const generation = useRef(0);
  // A small folder can finish before startScan returns its generation.
  const lastDone = useRef<ScanDone | null>(null);

  useEffect(() => {
    listVolumes().then(setVolumes, (e) => setMessage(String(e)));
    quickPlaces().then(setPlaces, (e) => setMessage(String(e)));
    const progressOff = onScanProgress((p) => {
      if (p.generation === generation.current) setProgress(p);
    });
    const doneOff = onScanDone((d) => {
      lastDone.current = d;
      if (d.generation === generation.current) finish(d);
    });
    return () => {
      progressOff.then((off) => off());
      doneOff.then((off) => off());
    };
  }, []);

  function finish(d: ScanDone) {
    setDone(d);
    if (!d.cancelled && !d.error) refresh();
  }

  function refresh() {
    nodeView(ROOT, 1, 0, 200).then(setView, (e) => setMessage(String(e)));
  }

  async function scan(path: string) {
    setProgress(null);
    setDone(null);
    setView(null);
    setMessage("");
    generation.current = await startScan(path);
    if (lastDone.current?.generation === generation.current) finish(lastDone.current);
  }

  async function trash(item: NodeView) {
    if (!confirm(`Move ${item.name} to the Trash?`)) return;
    const report = await deleteItems([item.id], false);
    setMessage(
      report.failed.length
        ? report.failed.map((f) => `${f.path}: ${f.error}`).join("\n")
        : `Freed ${formatBytes(report.freed)}`,
    );
    refresh();
  }

  const scanning = progress !== null && done === null;

  return (
    <main style={{ padding: "36px 16px 16px", fontFamily: "system-ui", fontSize: 13 }}>
      <h3>Volumes</h3>
      {volumes.map((v) => (
        <div key={v.mountPoint}>
          <button onClick={() => scan(v.mountPoint)} disabled={scanning}>
            Scan
          </button>{" "}
          {v.name} ({v.mountPoint}) {formatBytes(v.total - v.available)} used of {formatBytes(v.total)}
        </div>
      ))}
      <h3>Places</h3>
      {places.map((p) => (
        <button key={p.path} onClick={() => scan(p.path)} disabled={scanning}>
          {p.name}
        </button>
      ))}

      {scanning && (
        <p>
          {plural(progress.files, "file")}, {formatBytes(progress.bytes)}, {plural(progress.errors, "error")}{" "}
          <button onClick={() => cancelScan()}>Cancel</button>
          <br />
          <small>{progress.current}</small>
        </p>
      )}
      {done && (
        <p>
          {done.path}: {plural(done.files, "file")}, {formatBytes(done.bytes)} in {formatCount(done.elapsedMs)} ms
          {done.cancelled && " (cancelled)"}
          {done.error && ` (${done.error})`}
          {done.errors > 0 && `, ${plural(done.errors, "folder")} not readable`}
        </p>
      )}
      {message && <pre>{message}</pre>}

      {view && (
        <table>
          <tbody>
            {view.children?.map((c) => (
              <tr key={c.id}>
                <td>{c.kind === "dir" ? "📁" : ""}</td>
                <td>{c.name}</td>
                <td style={{ textAlign: "right" }}>{formatBytes(c.size)}</td>
                <td>
                  <button onClick={() => trash(c)}>Trash</button>
                </td>
              </tr>
            ))}
            {view.rest && (
              <tr>
                <td />
                <td>{plural(view.rest.count, "smaller item")}</td>
                <td style={{ textAlign: "right" }}>{formatBytes(view.rest.size)}</td>
                <td />
              </tr>
            )}
          </tbody>
        </table>
      )}
    </main>
  );
}
