// Renders one still per workspace room into public/concepts/<room>.webp (transparent background).
// Prerequisite: the studio dev server is running (http://127.0.0.1:5174/).
// Usage: node tests/render-concepts.mjs [baseUrl]
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage } from "../../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, "..", "public", "concepts");
mkdirSync(out, { recursive: true });
const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const ROOMS = ["development", "gamedev", "study", "creative", "gaming", "personal"];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const edge = await launchEdge({ port: 9341, gpu: "swiftshader" });
let failed = 0;
try {
  for (const room of ROOMS) {
    const page = await openPage(edge.port);
    await page.setViewport(1600, 1000, 1);
    await page.send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
    await page.goto(`${BASE}concepts.html?room=${room}`, { settle: 200 });
    for (let i = 0; i < 100 && !(await page.eval("!!window.__ready")); i++) await sleep(100);
    const err = await page.eval("window.__error || ''");
    if (err) { console.error(`${room}: ${err}`); failed++; page.close(); continue; }
    const r = await page.send("Page.captureScreenshot", { format: "webp", quality: 86 });
    writeFileSync(join(out, `${room}.webp`), Buffer.from(r.data, "base64"));
    console.log(`${room}.webp  ${(Buffer.from(r.data, "base64").length / 1024).toFixed(0)} KB`);
    page.close();
  }
} finally { await edge.close(); }
process.exit(failed ? 1 : 0);
