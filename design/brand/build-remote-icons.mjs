// Phase 17: home-screen icons for the S Remote mobile client (official logo A, unchanged glyph). Full-bleed square
// background: iOS and Android apply their own corner mask, so the master's rounded corners are not baked in.
// Usage: node design/brand/build-remote-icons.mjs   (no dependencies; headless Edge as in build-ico.mjs)
// Outputs: apps/desktop/public/remote-icon-192.png, remote-icon-512.png, remote-apple-touch-icon.png (180 px)
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage } from "../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, "..", "..", "apps", "desktop", "public");
const master = readFileSync(join(here, "final", "s-appicon.svg"), "utf8");
const glyph = master.match(/<path d="([^"]+)"/)[1];
// glyph sits in the inner 62.5% (maskable safe zone is the centre 80%)
const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><rect width="256" height="256" fill="#151517"/><g transform="translate(48 48) scale(6.666666666666667)"><path d="${glyph}" fill="#F5F5F7"/></g></svg>`;

const edge = await launchEdge({ port: 9337 });
const page = await openPage(edge.port);
await page.goto("about:blank", { settle: 50 });
await page.eval(`window.raster = async (svgText, size) => {
  const img = new Image(); img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svgText); await img.decode();
  const c = document.createElement('canvas'); c.width = size; c.height = size;
  c.getContext('2d').drawImage(img, 0, 0, size, size);
  return c.toDataURL('image/png').split(',')[1];
}`);
for (const [name, size] of [["remote-icon-192.png", 192], ["remote-icon-512.png", 512], ["remote-apple-touch-icon.png", 180]]) {
  const b64 = await page.eval(`window.raster(${JSON.stringify(svg)}, ${size})`, true);
  writeFileSync(join(out, name), Buffer.from(b64, "base64"));
  console.log(name, size);
}
await edge.close();
