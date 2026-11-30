// Phase 01C/D — automated accessibility audit (NOT a screen-reader test).
// · Accessibility tree (CDP Accessibility.getFullAXTree): interactive nodes without an accessible name
// · Text contrast scan (computed colour vs nearest opaque background; gradients/images skipped → reported)
// · 200 % zoom = 960×540 CSS viewport @ DPR 2: horizontal overflow + clipped controls
// · Simulations: forced-colors (CDP media emulation), colour-vision deficiencies (CDP setEmulatedVisionDeficiency)
// Usage: node tests/a11y.mjs [baseUrl] → screenshots/a11y-*.png + screenshots/a11y-results.json
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage } from "../../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url)); const shots = join(here, "..", "screenshots"); mkdirSync(shots, { recursive: true });
const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const R = { at: new Date().toISOString(), screens: {}, zoom200: {}, forced: {}, vision: [] };
const SCREENS = [["home", "#/home"], ["projects", "#/projects"], ["project", "#/projects/afet360"], ["workspaces", "#/workspaces/development?2d"], ["system", "#/system/processes"], ["storage", "#/storage/map"], ["ai", "#/ai/sessions"], ["knowledge", "#/knowledge"], ["atlas", "#/atlas"], ["automations", "#/automations"], ["timeline", "#/timeline/week"], ["focus", "#/focus"], ["assistant", "#/assistant"], ["settings", "#/settings/dock"]];
const edge = await launchEdge({ port: 9351, gpu: "swiftshader" }); let n = 0;
const url = (hash, q = "") => `${BASE}?fresh&n=${++n}${q}${hash}`;
const until = async (p, js, ms = 8000) => { const t0 = Date.now(); while (Date.now() - t0 < ms) { try { if (await p.eval(js)) return true; } catch { /* */ } await sleep(80); } return false; };
const CONTRAST = `(() => {
  const lum = (c) => { const [r, g, b] = c.map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const parse = (s) => { const m = s.match(/rgba?\\(([^)]+)\\)/); if (!m) return null; const p = m[1].split(/[ ,\\/]+/).filter(Boolean).map(Number); return { c: p.slice(0, 3), a: p[3] ?? 1 }; };
  const bgOf = (el) => { let acc = null; for (let e = el; e; e = e.parentElement) { const cs = getComputedStyle(e); if (cs.backgroundImage !== 'none' && !/gradient\\(.*transparent/.test(cs.backgroundImage)) return { img: true }; const b = parse(cs.backgroundColor); if (b && b.a > 0) { if (!acc) acc = b; else acc = { c: acc.c.map((v, i) => v * acc.a + b.c[i] * (1 - acc.a)), a: acc.a + b.a * (1 - acc.a) }; if (acc.a >= 0.98) return acc; } } const root = parse(getComputedStyle(document.body).backgroundColor) || { c: [255, 255, 255], a: 1 }; return acc ? { c: acc.c.map((v, i) => v * acc.a + root.c[i] * (1 - acc.a)), a: 1 } : root; };
  const out = { checked: 0, fails: [], skippedOnImage: 0 };
  for (const el of document.querySelectorAll('main *, .dock *, .island *')) {
    if (!el.childNodes.length || ![...el.childNodes].some((x) => x.nodeType === 3 && x.textContent.trim())) continue;
    const cs = getComputedStyle(el); if (cs.visibility === 'hidden' || cs.display === 'none' || +cs.opacity < 0.3 || !el.offsetParent && cs.position !== 'fixed') continue;
    if (el.closest('[aria-hidden=true], .sr-only, [disabled], .is-dim, svg, .tl-wcol.is-future, .tl-mcell:disabled')) continue;
    const fg = parse(cs.color); const bg = bgOf(el); if (!fg) continue; if (bg.img) { out.skippedOnImage++; continue; }
    const f = { c: fg.c.map((v, i) => v * fg.a + bg.c[i] * (1 - fg.a)) };
    const L1 = lum(f.c), L2 = lum(bg.c); const ratio = (Math.max(L1, L2) + 0.05) / (Math.min(L1, L2) + 0.05);
    const size = parseFloat(cs.fontSize), bold = +cs.fontWeight >= 700; const large = size >= 24 || (size >= 18.66 && bold);
    out.checked++; if (ratio < (large ? 3 : 4.5)) out.fails.push({ text: el.textContent.trim().slice(0, 40), cls: (el.className?.baseVal ?? el.className ?? '').toString().slice(0, 40), ratio: +ratio.toFixed(2), size });
  }
  return out; })()`;
const OVERFLOW = "(() => { const sw = document.documentElement.scrollWidth, cw = document.documentElement.clientWidth; const clipped = [...document.querySelectorAll('main h1, main h2, .btn, .seg button, .in-tab, .se-navitem, .chip')].filter(e => e.offsetParent && !e.classList.contains('sr-only') && e.scrollWidth > e.clientWidth + 2).map(e => e.textContent.trim().slice(0, 24)); return { overflowPx: Math.max(0, sw - cw), clipped }; })()";

try {
  for (const theme of ["dark", "light"]) {
    const p = await openPage(edge.port); await p.setViewport(1920, 1080, 1); await p.send("Accessibility.enable");
    for (const [name, h] of SCREENS) {
      const [hash, extra] = h.split("?"); await p.goto(url(hash, `&theme=${theme}`), { settle: 400 }); await until(p, "document.querySelector('main h1') && !document.querySelector('[aria-busy=true]')");
      if (extra === "2d") { await p.eval("document.querySelector('[data-mode=\"2d\"], [data-wsmode=\"2d\"], [data-view2d]')?.click()"); await sleep(300); }
      const ax = await p.send("Accessibility.getFullAXTree");
      const ROLES = new Set(["button", "link", "textbox", "searchbox", "combobox", "checkbox", "radio", "switch", "slider", "tab", "menuitem", "option", "spinbutton"]);
      const nameless = ax.nodes.filter((x) => !x.ignored && ROLES.has(x.role?.value) && !(x.name?.value || "").trim()).map((x) => x.role.value);
      const c = await p.eval(CONTRAST);
      const ids = await p.eval("(() => { const s = new Map(); document.querySelectorAll('[id]').forEach(e => s.set(e.id, (s.get(e.id) || 0) + 1)); return [...s].filter(([, k]) => k > 1).map(([k]) => k); })()");
      R.screens[`${theme}:${name}`] = { namelessInteractive: nameless.length, namelessRoles: [...new Set(nameless)], contrastChecked: c.checked, contrastFails: c.fails.slice(0, 12), contrastFailCount: c.fails.length, skippedOnImage: c.skippedOnImage, duplicateIds: ids };
      console.log(theme, name, "nameless", nameless.length, "contrast fails", c.fails.length, "/", c.checked, "dupIds", ids.length);
    }
    p.close();
  }
  // 200 % zoom (960×540 CSS px at DPR 2)
  { const p = await openPage(edge.port); await p.setViewport(960, 540, 2);
    for (const [name, h] of SCREENS) { await p.goto(url(h.split("?")[0]), { settle: 400 }); await until(p, "document.querySelector('main h1')"); await sleep(250); const o = await p.eval(OVERFLOW); R.zoom200[name] = o; await (async () => { const buf = await p.screenshot(); writeFileSync(join(shots, `a11y-zoom200-${name}.png`), buf); })(); console.log("200%", name, JSON.stringify(o)); }
    p.close(); }
  // forced colors (simulation) + focus visibility
  { const p = await openPage(edge.port); await p.setViewport(1920, 1080, 1); await p.emulateMedia([{ name: "forced-colors", value: "active" }, { name: "prefers-color-scheme", value: "dark" }]);
    for (const [name, h] of [["home", "#/home"], ["automations", "#/automations"], ["timeline", "#/timeline/day"], ["settings", "#/settings/appearance"], ["storage", "#/storage/map"]]) {
      await p.goto(url(h), { settle: 500 }); await until(p, "document.querySelector('main h1')");
      // real keyboard focus (Tab) so :focus-visible applies as it does for users
      for (let i = 0; i < 12; i++) { await p.key("Tab", { code: "Tab", keyCode: 9 }); if (await p.eval("!!document.activeElement?.closest('main') && document.activeElement.matches('button, a, input, select')")) break; }
      const f = await p.eval("(() => { const e = document.activeElement; const cs = getComputedStyle(e); return { tag: e.tagName, outline: cs.outlineStyle + ' ' + cs.outlineWidth, forced: matchMedia('(forced-colors: active)').matches }; })()");
      const sel = await p.eval("(() => { const s = document.querySelector('[aria-checked=true], [aria-current=page], [aria-pressed=true]'); if (!s) return null; const cs = getComputedStyle(s); return { el: s.tagName + '.' + s.className.toString().slice(0, 30), outline: cs.outlineStyle, border: cs.borderStyle, bg: cs.backgroundColor, fg: cs.color }; })()");
      R.forced[name] = { focus: f, selected: sel }; writeFileSync(join(shots, `a11y-forced-${name}.png`), await p.screenshot());
    }
    p.close(); }
  // colour-vision deficiencies (simulation)
  { const p = await openPage(edge.port); await p.setViewport(1600, 900, 1);
    for (const [name, h] of [["storage", "#/storage/map"], ["timeline", "#/timeline/day"], ["automations", "#/automations"], ["ai", "#/ai/sessions"]]) {
      for (const t of ["protanopia", "deuteranopia", "tritanopia", "achromatopsia"]) {
        await p.send("Emulation.setEmulatedVisionDeficiency", { type: t }); await p.goto(url(h), { settle: 500 }); await until(p, "document.querySelector('main h1')"); await sleep(200);
        writeFileSync(join(shots, `a11y-cvd-${name}-${t}.png`), await p.screenshot()); R.vision.push(`${name}-${t}`);
      }
    }
    await p.send("Emulation.setEmulatedVisionDeficiency", { type: "none" }); p.close(); }
} finally { await edge.close(); }
writeFileSync(join(shots, "a11y-results.json"), JSON.stringify(R, null, 2)); console.log("done");
