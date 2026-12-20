// Draws the menu bar glyphs into src-tauri/icons as template PNGs: black on transparent, since
// macOS recolours a template image for light and dark menu bars and only its alpha counts.
// menubar: a ring with a 60° gap from 12 to 2 o'clock, the free space on a disk.
// menubar-low: the ring closed around a filled centre, a full disk (decision 14: the shape
// changes, never the colour).
// Run from anywhere: node design/tools/menubar.mjs
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";

const out = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "src-tauri", "icons");

// Geometry in units of an 18pt glyph.
const GRID = 18;
const OUTER = 8;
const INNER = 4.5;
const DOT = 2.5;
const GAP_FROM = 0;
const GAP_TO = 60;
const SAMPLES = 8;

function inside(x, y, low) {
  const r = Math.hypot(x, y);
  if (low && r <= DOT) return true;
  if (r < INNER || r > OUTER) return false;
  if (low) return true;
  // Degrees clockwise from 12 o'clock, y pointing down.
  const angle = ((Math.atan2(x, -y) * 180) / Math.PI + 360) % 360;
  return !(angle >= GAP_FROM && angle < GAP_TO);
}

function draw(size, low) {
  const scale = GRID / size;
  const rgba = Buffer.alloc(size * size * 4);
  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      let hits = 0;
      for (let sy = 0; sy < SAMPLES; sy++) {
        for (let sx = 0; sx < SAMPLES; sx++) {
          const x = (px + (sx + 0.5) / SAMPLES) * scale - GRID / 2;
          const y = (py + (sy + 0.5) / SAMPLES) * scale - GRID / 2;
          if (inside(x, y, low)) hits++;
        }
      }
      rgba[(py * size + px) * 4 + 3] = Math.round((255 * hits) / (SAMPLES * SAMPLES));
    }
  }
  return png(size, size, rgba);
}

const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(bytes) {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC_TABLE[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
  return Buffer.concat([head, data, crc]);
}

function png(width, height, rgba) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8; // bit depth
  header[9] = 6; // RGBA
  const rows = Buffer.alloc(height * (width * 4 + 1));
  for (let y = 0; y < height; y++) {
    rgba.copy(rows, y * (width * 4 + 1) + 1, y * width * 4, (y + 1) * width * 4);
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

for (const [name, low] of [
  ["menubar", false],
  ["menubar-low", true],
]) {
  writeFileSync(join(out, `${name}.png`), draw(GRID, low));
  writeFileSync(join(out, `${name}@2x.png`), draw(GRID * 2, low));
  console.log(`wrote ${name}.png and ${name}@2x.png`);
}
