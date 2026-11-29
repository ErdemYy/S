// Copies a curated set of QA screenshots into a committed evidence folder as optimised WebP (1600 px wide).
// Prerequisite: dev server running. Usage: node tests/evidence.mjs <outDir> <name> [name…]   (names = screenshots/<name>.png)
import { mkdirSync, writeFileSync, existsSync, readFileSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage } from "../../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const [outDir, ...names] = process.argv.slice(2);
const BASE = process.env.S_BASE || "http://127.0.0.1:5174/"; // dev server serves screenshots/
if (!outDir || !names.length) { console.error("usage: node tests/evidence.mjs <outDir> <name>…"); process.exit(2); }
const out = resolve(outDir); mkdirSync(out, { recursive: true });
const edge = await launchEdge({ port: 9343 });
try {
  const page = await openPage(edge.port);
  for (const n of names) {
    const src = join(here, "..", "screenshots", `${n}.png`);
    if (!existsSync(src)) { console.error(`missing ${n}`); continue; }
    const png = readFileSync(src); const w = png.readUInt32BE(16), h = png.readUInt32BE(20); // PNG IHDR
    await page.setViewport(w, h, 1600 / w); // CSS size = natural size, output scaled to 1600 px
    await page.goto(`${BASE}screenshots/${n}.png`, { settle: 150 });
    await page.eval("document.body.style.margin = 0; const i = document.querySelector('img'); i.style.cssText = 'display:block;width:100vw;height:auto'; true");
    const r = await page.send("Page.captureScreenshot", { format: "webp", quality: 80 });
    const buf = Buffer.from(r.data, "base64"); writeFileSync(join(out, `${n}.webp`), buf);
    console.log(`${n}.webp ${(buf.length / 1024).toFixed(0)} KB`);
  }
  page.close();
} finally { await edge.close(); }
