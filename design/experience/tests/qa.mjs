// Core Experience Studio — risk-focused QA (headless Edge via CDP, software WebGL; no dependencies).
// Prerequisite: dev server on http://127.0.0.1:5174/ (see README.md).
// Usage: node tests/qa.mjs [baseUrl]  → screenshots/*.png + screenshots/qa-results.json
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage, KEYS, MOD } from "../../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const shots = join(here, "..", "screenshots"); mkdirSync(shots, { recursive: true });
const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** poll a page expression until truthy (QA-FLAKY-02: condition waits instead of fixed sleeps) */
const waitFor = async (p, js, ms = 6000) => { const t0 = Date.now(); while (Date.now() - t0 < ms) { try { if (await p.eval(js)) return true; } catch { /* page busy */ } await sleep(60); } return false; };
const results = { base: BASE, startedAt: new Date().toISOString(), checks: [], screenshots: [] };
let failures = 0;
const check = (group, name, ok, detail = "") => { results.checks.push({ group, name, ok: !!ok, detail: String(detail).slice(0, 400) }); if (!ok) { failures++; console.log(`  FAIL ${group} · ${name} ${detail}`); } };

const edge = await launchEdge({ port: 9342, gpu: "swiftshader" });
results.browser = edge.version.Browser;

async function newPage(w, h, dpr = 1, media = []) {
  const page = await openPage(edge.port);
  const errors = [];
  page.on("Runtime.exceptionThrown", (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  page.on("Runtime.consoleAPICalled", (p) => { if (p.type === "error") errors.push(p.args.map((a) => a.value ?? a.description).join(" ")); });
  page.on("Network.responseReceived", (p) => { if (p.response.status >= 400) errors.push(`${p.response.status} ${p.response.url}`); });
  page.on("Network.loadingFailed", (p) => { if (!/ERR_ABORTED/.test(p.errorText)) errors.push(`net ${p.errorText}`); });
  await page.setViewport(w, h, dpr);
  if (media.length) await page.emulateMedia(media);
  page.errors = errors;
  page.click = async (x, y) => { for (const type of ["mousePressed", "mouseReleased"]) await page.send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 }); await sleep(120); };
  page.clickSel = async (sel) => { const r = await page.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null; e.scrollIntoView({block:"nearest"}); const b = e.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`); if (!r) throw new Error(`no element ${sel}`); await page.click(r[0], r[1]); };
  page.shot = async (name) => { const f = join(shots, `${name}.png`); const buf = await page.screenshot(); for (let i = 0; ; i++) { try { writeFileSync(f, buf); break; } catch (e) { if (i > 4) throw e; await sleep(300); } } results.screenshots.push(`${name}.png`); }; // retry: Windows may briefly lock files (indexer/AV)
  return page;
}
let nav = 0; // unique query per navigation: hash-only changes are same-document and never fire load
const url = (hash, q = "") => `${BASE}?fresh&n=${++nav}${q}${hash}`;
const overflowX = (p) => p.eval("document.documentElement.scrollWidth - window.innerWidth");
const wait3d = async (p) => { for (let i = 0; i < 80; i++) { const s = await p.eval("window.__s3d ? window.__s3d.stats() : null"); if (s && s.frames > 0) return s; await sleep(150); } return null; };

try {
  // ── 1. Layout matrix: 3 resolutions + Windows 125 % / 150 % scale (CSS px × DPR) ──
  const MATRIX = [
    { id: "1280x720", w: 1280, h: 720, dpr: 1 },
    { id: "1920x1080", w: 1920, h: 1080, dpr: 1 },
    { id: "2560x1440", w: 2560, h: 1440, dpr: 1 },
    { id: "1920x1080@125", w: 1536, h: 864, dpr: 1.25 },
    { id: "1920x1080@150", w: 1280, h: 720, dpr: 1.5 },
  ];
  const SCREENS = [["home", "#/home"], ["projects", "#/projects"], ["project", "#/projects/s"], ["workspaces", "#/workspaces/development"], ["ws-concept", "#/workspaces/study"]];
  for (const m of MATRIX) {
    const page = await newPage(m.w, m.h, m.dpr);
    for (const [name, hash] of SCREENS) {
      await page.goto(url(hash), { settle: 500 });
      await waitFor(page, `!!document.querySelector("#view > *")`);
      if (name === "workspaces") await wait3d(page);
      const ox = await overflowX(page);
      check(`layout ${m.id}`, `${name}: no horizontal overflow`, ox <= 0, `overflow ${ox}px`);
      const clipped = await page.eval(`[...document.querySelectorAll("h1,h2,.btn,.dock__item,.island__cap")].filter(e => { const r = e.getBoundingClientRect(); return r.width && (r.right > innerWidth + 1 || r.left < -1); }).length`);
      check(`layout ${m.id}`, `${name}: key elements inside viewport`, clipped === 0, `${clipped} clipped`);
      const overlap = await page.eval(`(() => { const d = document.querySelector(".dock")?.getBoundingClientRect(); const i = document.querySelector(".island")?.getBoundingClientRect(); return d && i ? !(d.bottom < i.top || i.bottom < d.top || d.right < i.left || i.right < d.left) : false; })()`);
      check(`layout ${m.id}`, `${name}: dock and island do not overlap`, !overlap);
      if (["1280x720", "1920x1080", "2560x1440"].includes(m.id) || name === "home" || name === "workspaces") await page.shot(`${m.id}-${name}`);
    }
    check(`layout ${m.id}`, "no console errors / failed requests", !page.errors.length, page.errors.join(" | "));
    page.close();
  }

  // ── 2. Theme × language (1920×1080) ──
  for (const theme of ["dark", "light"]) for (const lang of ["tr", "en"]) {
    const page = await newPage(1920, 1080);
    for (const [name, hash] of [["home", "#/home"], ["projects", "#/projects"], ["project", "#/projects/afet360"], ["workspaces", "#/workspaces/development"]]) {
      await page.goto(url(hash, `&theme=${theme}&lang=${lang}`), { settle: 500 });
      // QA-FLAKY-02 fix (Phase 03R): the production entry (boot.ts) loads the app module dynamically, which the
      // "load" event does not wait for — wait on the real condition instead of a fixed 500 ms (check unchanged)
      await waitFor(page, `!!document.querySelector("#view > *") && document.documentElement.dataset.theme === ${JSON.stringify(theme)} && document.documentElement.lang === ${JSON.stringify(lang)}`);
      if (name === "workspaces") await wait3d(page);
      const attr = await page.eval("[document.documentElement.dataset.theme, document.documentElement.lang]");
      check(`theme/lang ${theme}-${lang}`, `${name}: attributes applied`, attr[0] === theme && attr[1] === lang, attr.join(","));
      if (theme === "light" || lang === "en") await page.shot(`${theme}-${lang}-${name}`);
    }
    const miss = await page.eval("window.__sqa.missing()");
    check(`theme/lang ${theme}-${lang}`, "no missing i18n keys at runtime", !miss.length, miss.join(","));
    check(`theme/lang ${theme}-${lang}`, "no console errors", !page.errors.length, page.errors.join(" | "));
    page.close();
  }
  {
    const page = await newPage(1280, 720); await page.goto(url("#/home"));
    const par = await page.eval("window.__sqa.parity()");
    check("i18n", "TR/EN dictionaries have the same keys", !par.onlyTr.length && !par.onlyEn.length, JSON.stringify(par));
    // live switch without reload
    await page.eval(`document.querySelector('[data-id="settings"]').click()`); await sleep(200);
    await page.eval(`document.querySelector('[data-k="lang"] [data-v="en"]').click()`); await sleep(200);
    const h = await page.eval(`[document.documentElement.lang, document.querySelector('.home__quick span').textContent]`);
    check("i18n", "live TR→EN switch re-renders Home", h[0] === "en" && /What would you like/.test(h[1]), h.join(" | "));
    await page.eval(`document.querySelector('[data-k="theme"] [data-v="light"]').click()`); await sleep(200);
    const bg = await page.eval(`getComputedStyle(document.body).backgroundColor`);
    check("theme", "live dark→light switch changes background", !/rgb\((\d{1,2}), (\d{1,2}), (\d{1,2})\)/.test(bg), bg);
    page.close();
  }

  // ── 3. Home states ──
  {
    const page = await newPage(1920, 1080);
    for (const st of ["neutral", "development", "gamedev", "study", "focus"]) {
      await page.goto(url("#/home", `&home=${st}`), { settle: 500 });
      await page.shot(`home-${st}`);
      if (st === "focus") {
        const hidden = await page.eval("document.documentElement.dataset.dockHidden");
        check("home", "focus state auto-hides the dock", hidden === "true", hidden);
      }
      if (st === "neutral") {
        const imgs = await page.eval(`[...document.querySelectorAll('.room-mini img')].map(i => i.complete && i.naturalWidth > 0)`);
        check("home", "neutral: six room concept thumbnails load", imgs.length === 6 && imgs.every(Boolean), JSON.stringify(imgs));
      }
    }
    check("home", "no console errors", !page.errors.length, page.errors.join(" | "));
    page.close();
  }

  // ── 4. Keyboard: skip link, Command, G-shortcuts, dock roving, island ──
  {
    const page = await newPage(1920, 1080);
    await page.goto(url("#/home"), { settle: 500 });
    await page.key(KEYS.Tab.key, KEYS.Tab);
    check("keyboard", "first Tab lands on skip link", await page.eval("document.activeElement.classList.contains('skip')"));
    await page.key("k", { ...KEYS.k, modifiers: MOD.Ctrl });
    check("keyboard", "Ctrl+K opens S Command with focus in input", await page.eval("document.activeElement?.id === 'cmd-input'"));
    await page.type("proj");
    const first = await page.eval("document.querySelector('.cmd__opt[aria-selected=true] .t')?.textContent");
    check("keyboard", "typing filters and selects first result", /Proje|Project/.test(first || ""), first);
    await page.shot("command-search");
    await page.key(KEYS.Tab.key, KEYS.Tab); await page.eval("document.querySelector('#cmd-input').value = ''"); await page.type("odak başlat");
    const nl = await page.eval("document.querySelector('.cmd__opt .t')?.textContent");
    check("keyboard", "Tab switches to natural-language mode (local rules)", /Odak|focus/i.test(nl || ""), nl);
    await page.key(KEYS.Escape.key, KEYS.Escape);
    check("keyboard", "Escape closes Command", await page.eval("!document.querySelector('.cmd-scrim')"));
    await page.key("g", { key: "g", code: "KeyG", keyCode: 71, text: "g" }); await page.key("p", { key: "p", code: "KeyP", keyCode: 80, text: "p" }); await sleep(300);
    check("keyboard", "G then P navigates to Projects", await page.eval("location.hash === '#/projects'"));
    await page.eval("document.querySelector('.dock__item[aria-current=page]').focus()");
    await page.key(KEYS.ArrowRight.key, KEYS.ArrowRight);
    const dockFocus = await page.eval("document.activeElement.dataset.id");
    check("keyboard", "dock arrow keys move focus (roving tabindex)", dockFocus && dockFocus !== "projects", dockFocus);
    const tabbable = await page.eval("[...document.querySelectorAll('.dock button')].filter(b => b.tabIndex === 0).length");
    check("keyboard", "dock exposes exactly one tab stop", tabbable === 1, tabbable);
    await page.eval("document.querySelector('.island__cap').focus()"); await page.key(KEYS.Enter.key, KEYS.Enter); await sleep(300);
    check("keyboard", "Enter expands S Island", await page.eval("document.querySelector('.island__cap').getAttribute('aria-expanded') === 'true'"));
    await page.shot("island-expanded");
    await page.key(KEYS.Escape.key, KEYS.Escape); await sleep(200);
    check("keyboard", "Escape collapses S Island and returns focus", await page.eval("document.querySelector('.island__cap').getAttribute('aria-expanded') === 'false' && document.activeElement.classList.contains('island__cap')"));
    // projects gallery keyboard
    await page.goto(url("#/projects"), { settle: 400 });
    const posters = await page.eval("document.querySelectorAll('.poster').length");
    check("projects", "gallery renders all projects", posters >= 6, posters);
    await page.eval("document.querySelector('#pq').focus()"); await page.type("wrong");
    const vis = await page.eval("[...document.querySelectorAll('.posters .poster')].filter(p => p.offsetParent).length");
    check("projects", "search filters gallery", vis >= 1 && vis < posters, vis);
    check("keyboard", "no console errors", !page.errors.length, page.errors.join(" | "));
    page.close();
  }

  // ── 5. 3D scene: render-on-demand, pause when hidden/off-screen, interaction, teardown ──
  {
    const page = await newPage(1920, 1080);
    await page.goto(url("#/workspaces/development"), { settle: 300 });
    const s0 = await wait3d(page);
    check("3d", "Development scene renders (WebGL via SwiftShader)", !!s0, JSON.stringify(s0));
    await sleep(3000); const a = await page.eval("window.__s3d.stats()"); await sleep(3000); const b = await page.eval("window.__s3d.stats()");
    check("3d", "idle scene draws no frames (render-on-demand)", b.frames === a.frames && !b.rendering, `${a.frames}→${b.frames}`);
    results.scene = { drawCalls: b.drawCalls, triangles: b.triangles, framesAfterLoad: a.frames };
    await page.clickSel('.objlist [data-obj="monitorMain"]'); await sleep(300);
    check("3d", "object list selects object (inspector + pressed state)", await page.eval(`document.querySelector('.inspector h3').textContent.length > 0 && document.querySelector('.objlist [data-obj="monitorMain"]').getAttribute('aria-pressed') === 'true'`));
    await page.clickSel('[data-screen="terminal"]'); await sleep(200);
    check("3d", "screen switch updates radio state", await page.eval(`document.querySelector('[data-screen="terminal"]').getAttribute('aria-checked') === 'true'`));
    const f0 = (await page.eval("window.__s3d.stats()")).frames;
    await page.clickSel("[data-focus]"); await sleep(1400);
    const f1 = await page.eval("window.__s3d.stats()");
    check("3d", "Focus animates camera, then stops rendering", f1.frames > f0 && !f1.rendering, `${f0}→${f1.frames}`);
    await page.shot("3d-focus-monitor");
    // click-to-pick in the canvas: the mug sits right of the keyboard; use projected position
    await page.clickSel('[data-cam="reset"]'); await sleep(1200);
    await page.eval("document.querySelector('#stage canvas').focus()");
    const k0 = (await page.eval("window.__s3d.stats()")).frames;
    await page.key(KEYS.ArrowLeft.key, KEYS.ArrowLeft); await sleep(600);
    check("3d", "arrow keys orbit the focused canvas", (await page.eval("window.__s3d.stats()")).frames > k0);
    await page.clickSel('.objlist [data-obj="lamp"]'); await sleep(200); await page.clickSel("[data-lamp]"); await sleep(300);
    check("3d", "lamp toggle works", await page.eval(`document.querySelector('[data-lamp]').getAttribute('aria-pressed') === 'true'`));
    await page.shot("3d-lamp-off");
    // off-screen pause: scroll the stage out of view, then request work
    await page.eval("document.querySelector('#stage').style.marginTop = '3000px'; window.scrollTo(0, 0)"); await sleep(400);
    const off0 = await page.eval("window.__s3d.stats()");
    await page.eval("document.querySelector('[data-cam=\"in\"]').click()"); await sleep(600);
    const off1 = await page.eval("window.__s3d.stats()");
    check("3d", "off-screen canvas does not render", off1.frames === off0.frames && off1.paused === "offscreen", `${off0.frames}→${off1.frames} ${off1.paused}`);
    await page.eval("document.querySelector('#stage').style.marginTop = ''"); await sleep(400);
    // hidden document (simulated: headless tabs are never hidden, so document.hidden is overridden + visibilitychange fired)
    await page.eval("Object.defineProperty(document, 'hidden', { configurable: true, get: () => true }); document.dispatchEvent(new Event('visibilitychange'))");
    const h0 = await page.eval("window.__s3d.stats()");
    await page.eval("document.querySelector('[data-cam=\"out\"]').click()"); await sleep(600);
    const h1 = await page.eval("window.__s3d.stats()");
    check("3d", "hidden document does not render (simulated visibility)", h1.frames === h0.frames && h1.paused === "hidden", `${h0.frames}→${h1.frames} ${h1.paused}`);
    await page.eval("Object.defineProperty(document, 'hidden', { configurable: true, get: () => false }); document.dispatchEvent(new Event('visibilitychange'))"); await sleep(600);
    check("3d", "rendering resumes when visible again", (await page.eval("window.__s3d.stats()")).frames > h1.frames);
    // 2D alternative
    await page.clickSel('[data-mode="2d"]'); await sleep(300);
    check("3d", "2D list alternative replaces the canvas and frees WebGL", await page.eval("!document.querySelector('#stage canvas') && !window.__s3d && document.querySelectorAll('.plan2d button').length === 7"));
    await page.shot("3d-2d-list");
    await page.clickSel('[data-mode="3d"]'); await wait3d(page);
    // teardown when leaving the screen
    await page.eval("location.hash = '#/home'"); await sleep(400);
    check("3d", "leaving Workspaces destroys the scene", await page.eval("!window.__s3d && !document.querySelector('canvas')"));
    check("3d", "no console errors", !page.errors.length, page.errors.join(" | "));
    page.close();
  }

  // ── 6. Reduced motion (OS media query and S setting) ──
  for (const mode of ["os", "setting"]) {
    const page = await newPage(1920, 1080, 1, mode === "os" ? [{ name: "prefers-reduced-motion", value: "reduce" }] : []);
    await page.goto(url("#/workspaces/development", mode === "setting" ? "&motion=reduced" : ""), { settle: 300 });
    await wait3d(page);
    const scale = await page.eval("getComputedStyle(document.documentElement).getPropertyValue('--s-motion-scale').trim()");
    check(`reduced-motion ${mode}`, "--s-motion-scale is 0", scale === "0", scale);
    await page.clickSel('.objlist [data-obj="pc"]');
    // condition wait (01C/D, QA-FLAKY-01): the selection's own frame must have landed before counting the focus frames
    for (let i = 0, prev = -1; i < 40; i++) { const f = (await page.eval("window.__s3d.stats()")).frames; if (f === prev) break; prev = f; await sleep(60); }
    const f0 = (await page.eval("window.__s3d.stats()")).frames;
    await page.clickSel("[data-focus]"); await sleep(400);
    const f1 = (await page.eval("window.__s3d.stats()")).frames;
    check(`reduced-motion ${mode}`, "camera focus jumps (≤ 2 frames, no tween)", f1 - f0 <= 2 && f1 > f0, `${f1 - f0} frames`);
    await page.goto(url("#/home", mode === "setting" ? "&motion=reduced" : ""), { settle: 300 });
    const anims = await page.eval(`(() => { const s = [...document.querySelectorAll("*")].map(e => getComputedStyle(e)).filter(c => c.animationName !== "none" && parseFloat(c.animationDuration) > 0.11 && c.animationIterationCount === "infinite"); return s.length; })()`);
    check(`reduced-motion ${mode}`, "no infinite CSS animations on Home", anims === 0, anims);
    page.close();
  }
} finally {
  await edge.close();
}
results.finishedAt = new Date().toISOString();
results.summary = { total: results.checks.length, failed: failures };
writeFileSync(join(shots, "qa-results.json"), JSON.stringify(results, null, 2));
console.log(`QA: ${results.checks.length - failures}/${results.checks.length} passed · ${results.screenshots.length} screenshots`);
process.exit(failures ? 1 : 0);
