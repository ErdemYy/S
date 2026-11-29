// Quick single screenshot: node design/studio/tests/snap.mjs <url> <out.png> [width] [height] [dpr] [fullPage]
import { writeFileSync } from "node:fs";
import { launchEdge, openPage } from "./cdp.mjs";

const [url, out, w = "1280", h = "720", dpr = "1", full = "0"] = process.argv.slice(2);
const edge = await launchEdge({ port: 9334 });
try {
  const page = await openPage(edge.port);
  await page.setViewport(+w, +h, +dpr);
  await page.goto(url, { settle: 800 });
  writeFileSync(out, await page.screenshot({ fullPage: full === "1" }));
  console.log(`saved ${out}`);
  page.close();
} finally {
  await edge.close();
}
