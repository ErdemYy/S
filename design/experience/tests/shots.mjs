// Quick targeted screenshots (software WebGL). Usage:
//   node tests/shots.mjs <w>x<h>[@dpr] name=#/hash[?query] [name=...]   → screenshots/<name>.png
// A step after the hash, separated by "|", is evaluated in the page before the shot (e.g. a click).
import { writeFileSync, mkdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage } from "../../studio/tests/cdp.mjs";
const here = dirname(fileURLToPath(import.meta.url)); const out = join(here, "..", "screenshots"); mkdirSync(out, { recursive: true });
const [size, ...specs] = process.argv.slice(2); const [, w, h, dpr = "1"] = size.match(/(\d+)x(\d+)(?:@([\d.]+))?/);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const edge = await launchEdge({ port: 9344, gpu: "swiftshader" }); let n = 0;
try {
  for (const spec of specs) {
    const [name, rest] = spec.split(/=(.*)/s); const [target, step] = rest.split("|");
    const [hash, q = ""] = target.split("?");
    const page = await openPage(edge.port); const errs = [];
    page.on("Runtime.exceptionThrown", (p) => errs.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
    await page.setViewport(+w, +h, +dpr);
    await page.goto(`http://127.0.0.1:5174/?fresh&n=${++n}${q ? "&" + q : ""}${hash}`, { settle: 2200 });
    if (step) { await page.eval(step); await sleep(1500); }
    writeFileSync(join(out, `${name}.png`), await page.screenshot());
    console.log(`${name}.png${errs.length ? "  ERRORS: " + errs.join(" | ").slice(0, 400) : ""}`); page.close();
  }
} finally { await edge.close(); }
