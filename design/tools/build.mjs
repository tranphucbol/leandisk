// Inlines design/tokens.css and the theme list (themes/index.json) into design/mockup.src.html
// and writes design/mockup.html. Run tools/themes.mjs first when a theme changed.
// Run from anywhere: node design/tools/build.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const tokens = readFileSync(join(dir, "tokens.css"), "utf8");
const themes = JSON.parse(readFileSync(join(dir, "themes", "index.json"), "utf8")).map(({ id, name, variant }) => ({ id, name, variant }));
const src = readFileSync(join(dir, "mockup.src.html"), "utf8");
for (const marker of ["/*TOKENS*/", "/*THEMES*/[]"]) {
  if (!src.includes(marker)) throw new Error(`mockup.src.html has no ${marker} marker`);
}
const out = src
  .replace("/*TOKENS*/", () => `/* TOKENS: design/tokens.css, inlined by tools/build.mjs */\n${tokens}\n/* /TOKENS */`)
  .replace("/*THEMES*/[]", () => JSON.stringify(themes));
writeFileSync(join(dir, "mockup.html"), out);
console.log(`mockup.html written (${out.length} chars, ${themes.length} themes)`);
