// Rasterise the official logo frames with headless Edge and assemble Windows .ico files.
// Usage: node design/brand/build-ico.mjs   (after build-final-logo.mjs). No dependencies (Node >= 22).
// Outputs: design/brand/final/png/*.png, s-app.ico, s-tray-white.ico, s-tray-black.ico, raster-report.json
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage } from "../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const fin = join(here, "final");
const pngDir = join(fin, "png");
mkdirSync(pngDir, { recursive: true });
const read = (p) => readFileSync(p, "utf8").replace(/<!--[\s\S]*?-->\n?/, "");

const edge = await launchEdge({ port: 9336 });
const page = await openPage(edge.port);
await page.goto("about:blank", { settle: 50 });
// in-page rasteriser: returns PNG base64 + alpha statistics
await page.eval(`window.raster = async (svgText, size, color) => {
  const src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(color ? svgText.replace(/currentColor/g, color) : svgText);
  const img = new Image(); img.src = src; await img.decode();
  const c = document.createElement('canvas'); c.width = size; c.height = size;
  const x = c.getContext('2d'); x.drawImage(img, 0, 0, size, size);
  const d = x.getImageData(0, 0, size, size).data;
  let on = 0, partial = 0;
  for (let i = 3; i < d.length; i += 4) { if (d[i] > 0) on++; if (d[i] > 15 && d[i] < 240) partial++; }
  return { png: c.toDataURL('image/png').split(',')[1], on, partial, rgba: Array.from(d) };
}`);
const raster = async (svgText, size, color) => page.eval(`window.raster(${JSON.stringify(svgText)}, ${size}, ${JSON.stringify(color || "")})`, true);

const report = { frames: {}, checks: {} };

// 1) fidelity: filled master outline vs the approved stroke concept (archive s-a.svg) at 256 px
{
  const stroke = await raster(read(join(here, "logos", "s-a.svg")), 256, "#000");
  const fill = await raster(read(join(fin, "s-logo.svg")), 256, "#000");
  let diff = 0;
  for (let i = 3; i < stroke.rgba.length; i += 4) if (Math.abs(stroke.rgba[i] - fill.rgba[i]) > 32) diff++;
  report.checks.masterMatchesApprovedConcept = { pixelsDifferingAt256: diff, totalPixels: 256 * 256, pass: diff <= 64 };
}

// 2) small-size crispness: hinted vs master, share of anti-aliased (partially covered) pixels
for (const size of [16, 24]) {
  const hinted = await raster(read(join(fin, `s-logo-${size}.svg`)), size, "#000");
  const master = await raster(read(join(fin, "s-logo.svg")), size, "#000");
  report.checks[`crispness${size}`] = {
    hintedPartialPixels: hinted.partial, hintedInkPixels: hinted.on, hintedPartialShare: +(hinted.partial / hinted.on).toFixed(3),
    masterPartialPixels: master.partial, masterInkPixels: master.on, masterPartialShare: +(master.partial / master.on).toFixed(3),
  };
  writeFileSync(join(pngDir, `s-logo-${size}-black.png`), Buffer.from(hinted.png, "base64"));
}

// ICO image entry as a classic DIB: BITMAPINFOHEADER + 32-bpp BGRA (bottom-up) + 1-bpp AND mask.
// Used for every size < 256 because legacy Win32/GDI+ loaders (tray, window icons) reject small PNG entries.
function dib(size, rgba) {
  const hdr = Buffer.alloc(40);
  hdr.writeUInt32LE(40, 0); hdr.writeInt32LE(size, 4); hdr.writeInt32LE(size * 2, 8);
  hdr.writeUInt16LE(1, 12); hdr.writeUInt16LE(32, 14); hdr.writeUInt32LE(0, 16);
  hdr.writeUInt32LE(size * size * 4, 20);
  const px = Buffer.alloc(size * size * 4);
  const maskRow = Math.ceil(size / 32) * 4;
  const mask = Buffer.alloc(maskRow * size);
  for (let y = 0; y < size; y++) {
    const row = size - 1 - y; // bottom-up
    for (let x = 0; x < size; x++) {
      const i = (y * size + x) * 4; const o = (row * size + x) * 4;
      px[o] = rgba[i + 2]; px[o + 1] = rgba[i + 1]; px[o + 2] = rgba[i]; px[o + 3] = rgba[i + 3];
      if (rgba[i + 3] === 0) mask[row * maskRow + (x >> 3)] |= 0x80 >> (x & 7);
    }
  }
  return Buffer.concat([hdr, px, mask]);
}

// 3) frames → PNG
async function frames(prefix, sizes) {
  const out = [];
  for (const s of sizes) {
    const r = await raster(read(join(fin, `${prefix}-${s}.svg`)), s);
    const buf = Buffer.from(r.png, "base64");
    writeFileSync(join(pngDir, `${prefix}-${s}.png`), buf);
    report.frames[`${prefix}-${s}`] = { bytes: buf.length, partialShare: +(r.partial / Math.max(1, r.on)).toFixed(3) };
    out.push([s, s >= 256 ? buf : dib(s, r.rgba)]);
  }
  return out;
}
const app = await frames("s-appicon", [16, 20, 24, 32, 40, 48, 64, 256]);
const trayW = await frames("s-tray-white", [16, 20, 24, 32]);
const trayB = await frames("s-tray-black", [16, 20, 24, 32]);
page.close();
await edge.close();

// 4) ICO assembly (PNG-compressed entries; supported by Windows Vista and later)
function ico(entries) {
  const header = Buffer.alloc(6); header.writeUInt16LE(0, 0); header.writeUInt16LE(1, 2); header.writeUInt16LE(entries.length, 4);
  const dir = Buffer.alloc(16 * entries.length);
  let offset = 6 + dir.length;
  entries.forEach(([size, png], i) => {
    const o = i * 16;
    dir.writeUInt8(size >= 256 ? 0 : size, o); dir.writeUInt8(size >= 256 ? 0 : size, o + 1);
    dir.writeUInt8(0, o + 2); dir.writeUInt8(0, o + 3); dir.writeUInt16LE(1, o + 4); dir.writeUInt16LE(32, o + 6);
    dir.writeUInt32LE(png.length, o + 8); dir.writeUInt32LE(offset, o + 12);
    offset += png.length;
  });
  return Buffer.concat([header, dir, ...entries.map(([, p]) => p)]);
}
for (const [name, entries] of [["s-app.ico", app], ["s-tray-white.ico", trayW], ["s-tray-black.ico", trayB]]) {
  const buf = ico(entries);
  writeFileSync(join(fin, name), buf);
  report.frames[name] = { bytes: buf.length, sizes: entries.map(([s]) => s) };
}
writeFileSync(join(fin, "raster-report.json"), JSON.stringify(report, null, 2) + "\n");
console.log(JSON.stringify(report.checks, null, 2));
console.log("ico:", ["s-app.ico", "s-tray-white.ico", "s-tray-black.ico"].map((n) => `${n} ${report.frames[n].bytes} B [${report.frames[n].sizes}]`).join(" | "));
