// Renders design/mockup.html at 1280x800 in headless Chrome into design/screens/<theme>/<nn>-<state>.png:
// every state in leandisk-light and leandisk-dark, and the chart views in every other theme.
// Usage: node design/tools/shoot.mjs [state ...]
import { execFile } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);
const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const CHROME = process.env.CHROME || "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const STATES = ["start", "scanning", "sunburst", "treemap", "list", "largest", "search", "searchEmpty", "basket", "confirm", "doneTrash", "doneDelete", "fda", "updAvailable", "updDownloading", "updReady", "updRestart", "ansCurrent", "ansAvailable", "ansUnsupported", "ansFailed"];
const FULL = ["leandisk-light", "leandisk-dark"];
const CHART_STATES = ["sunburst", "treemap", "list"];
const POOL = 6;
const themes = JSON.parse(readFileSync(join(dir, "themes", "index.json"), "utf8")).map((t) => t.id);
const only = process.argv.slice(2);
const page = pathToFileURL(join(dir, "mockup.html")).href;

const jobs = [];
for (const theme of themes) {
  mkdirSync(join(dir, "screens", theme), { recursive: true });
  STATES.forEach((state, i) => {
    if (only.length && !only.includes(state)) return;
    if (!FULL.includes(theme) && !CHART_STATES.includes(state)) return;
    const out = join(dir, "screens", theme, `${String(i + 1).padStart(2, "0")}-${state}.png`);
    jobs.push(() => run(CHROME, ["--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
      "--window-size=1280,800", `--user-data-dir=${join(tmpdir(), `leandisk-shoot-${theme}-${state}`)}`, `--screenshot=${out}`,
      `${page}?state=${state}&theme=${theme}&shot=1`]).then(() => console.log(out)));
  });
}
let next = 0;
await Promise.all(Array.from({ length: POOL }, async () => { while (next < jobs.length) await jobs[next++](); }));
