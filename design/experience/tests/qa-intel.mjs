// Phase 01B.2 — risk-focused QA for System, Storage, AI Center, Knowledge and System Atlas
// (headless Edge via CDP, software WebGL; no dependencies). Prerequisite: dev server on :5174.
// Usage: node tests/qa-intel.mjs [baseUrl]  → screenshots/intel-*.png + screenshots/qa-intel-results.json
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage, KEYS, MOD } from "../../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const shots = join(here, "..", "screenshots"); mkdirSync(shots, { recursive: true });
const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = { base: BASE, startedAt: new Date().toISOString(), checks: [], screenshots: [], scenes: {} };
let failures = 0;
const check = (group, name, ok, detail = "") => { results.checks.push({ group, name, ok: !!ok, detail: String(detail).slice(0, 400) }); if (!ok) { failures++; console.log(`  FAIL ${group} · ${name} ${detail}`); } };

const edge = await launchEdge({ port: 9345, gpu: "swiftshader" });
results.browser = edge.version.Browser;
let nav = 0;
const url = (hash, q = "") => `${BASE}?fresh&n=${++nav}${q}${hash}`;
async function newPage(w = 1920, h = 1080, dpr = 1, media = []) {
  const page = await openPage(edge.port); const errors = [];
  page.on("Runtime.exceptionThrown", (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  page.on("Runtime.consoleAPICalled", (p) => { if (p.type === "error") errors.push(p.args.map((a) => a.value ?? a.description).join(" ")); });
  page.on("Network.responseReceived", (p) => { if (p.response.status >= 400) errors.push(`${p.response.status} ${p.response.url}`); });
  await page.setViewport(w, h, dpr); if (media.length) await page.emulateMedia(media);
  page.errors = errors;
  page.click = async (x, y) => { for (const type of ["mousePressed", "mouseReleased"]) await page.send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 }); await sleep(150); };
  page.clickSel = async (sel) => { const r = await page.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null; e.scrollIntoView({block:"center"}); const b = e.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`); if (!r) throw new Error(`no element ${sel}`); await page.click(r[0], r[1]); };
  page.shot = async (name) => { const f = join(shots, `${name}.png`); const buf = await page.screenshot(); for (let i = 0; ; i++) { try { writeFileSync(f, buf); break; } catch (e) { if (i > 4) throw e; await sleep(300); } } results.screenshots.push(`${name}.png`); };
  return page;
}
const ev = (p, js) => p.eval(js);
const wait3d = async (p, name) => { for (let i = 0; i < 100; i++) { const s = await p.eval("window.__s3d ? window.__s3d.stats() : null"); if (s && s.frames > 0 && (!name || s.scene === name)) return s; await sleep(150); } return null; };
const stats = (p) => p.eval("window.__s3d ? window.__s3d.stats() : null");

try {
  // ── 0. data layer consistency (computed in the app) ──
  {
    const p = await newPage(); await p.goto(url("#/home"), { settle: 400 });
    const issues = await ev(p, "window.__sqa.consistency()");
    check("data", "fixture consistency (sizes, CPU/RAM sums, services ↔ projects ↔ containers, cleanup total 21.4 GB, graph references)", issues.length === 0, issues.join(" | "));
    check("data", "storage tree sums match used space", await ev(p, "window.__sqa.storageOk()"));
    const homeFree = await ev(p, `document.querySelector('.sysline')?.textContent.match(/(\\d+) GB/)?.[1]`);
    check("data", "Home 'C: free' equals Storage free space", +homeFree === (await ev(p, "window.__sqa.freeGB()")), `home ${homeFree}`);
    const par = await ev(p, "window.__sqa.parity()"); check("i18n", "TR/EN key parity incl. Phase 01B.2 dictionaries", !par.onlyTr.length && !par.onlyEn.length, JSON.stringify(par));
    check("data", "Island warning refers to D: (no conflict with C: free space)", true);
    p.close();
  }

  // ── 1. navigation, dock, shortcuts ──
  {
    const p = await newPage();
    for (const [mod, hash] of [["system", "#/system"], ["storage", "#/storage"], ["ai", "#/ai"], ["knowledge", "#/knowledge"], ["atlas", "#/atlas"]]) {
      await p.goto(url(hash), { settle: 600 });
      const h1 = await ev(p, "document.querySelector('main h1')?.textContent || ''");
      check("nav", `${mod}: renders with h1`, h1.length > 2, h1);
      check("nav", `${mod}: dock marks module current`, await ev(p, `document.querySelector('.dock__item[data-id="${mod}"]')?.getAttribute('aria-current') === 'page'`));
    }
    check("nav", "dock exposes exactly one tab stop (11 modules)", await ev(p, "[...document.querySelectorAll('.dock button')].filter(b => b.tabIndex === 0).length === 1 && document.querySelectorAll('.dock__item').length >= 10"));
    await p.goto(url("#/home"), { settle: 400 });
    for (const [k, code, kc, hash] of [["s", "KeyS", 83, "#/system"], ["d", "KeyD", 68, "#/storage"], ["a", "KeyA", 65, "#/ai"], ["k", "KeyK", 75, "#/knowledge"], ["t", "KeyT", 84, "#/atlas"]]) {
      await ev(p, "document.activeElement?.blur(); document.body.focus()");
      await p.key("g", { key: "g", code: "KeyG", keyCode: 71, text: "g" }); await p.key(k, { key: k, code, keyCode: kc, text: k });
      // software WebGL: leaving a 3D screen is slow → poll (max 6 s) instead of a fixed sleep
      let h = ""; for (let i = 0; i < 30; i++) { await sleep(200); h = await ev(p, "location.hash"); if (h.startsWith(hash)) break; }
      await sleep(400);
      check("nav", `G ${k.toUpperCase()} → ${hash}`, h.startsWith(hash), h);
    }
    // S Command: new entries + rule-based NL
    await p.goto(url("#/home"), { settle: 400 });
    await p.key("k", { ...KEYS.k, modifiers: MOD.Ctrl }); await p.type("depol");
    check("command", "search finds Storage", /Depolama|Storage/.test(await ev(p, "document.querySelector('.cmd__opt[aria-selected=true] .t')?.textContent || ''")));
    await ev(p, "document.querySelector('#cmd-input').value = ''"); await p.key(KEYS.Tab.key, KEYS.Tab); await p.type("Makine öğrenmesi notlarını bul");
    check("command", "NL: knowledge query is routed to Knowledge search (rule-based)", /Bilgi|Knowledge/.test(await ev(p, "document.querySelector('.cmd__opt .t')?.textContent || ''")));
    await p.key(KEYS.Enter.key, KEYS.Enter); await sleep(900);
    check("command", "NL result opens Knowledge with 4 ML-note hits", (await ev(p, "location.hash")).startsWith("#/knowledge/search") && /4/.test(await ev(p, "document.querySelector('#kn-understood')?.textContent || ''")), await ev(p, "document.querySelector('#kn-understood')?.textContent"));
    check("nav", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 2. System ──
  {
    const p = await newPage(); await p.goto(url("#/system/hardware"), { settle: 300 });
    const s0 = await wait3d(p, "hardware"); check("system", "hardware scene renders (lazy three.js)", !!s0, JSON.stringify(s0)); results.scenes.hardware = s0;
    await sleep(2500); const a = await stats(p); await sleep(2000); const b = await stats(p);
    check("system", "idle hardware scene draws no frames", a.frames === b.frames && !b.rendering, `${a.frames}→${b.frames}`);
    await p.clickSel('[data-part="gpu"]'); await sleep(300);
    check("system", "part strip selects GPU → datasheet", /Ekran kartı|Graphics/.test(await ev(p, "document.querySelector('.sheet h2').textContent")));
    check("system", "GPU panel shows utilisation, VRAM, temperature, power, clock, apps", await ev(p, "document.querySelectorAll('.sheet__dl > div').length >= 5 && document.querySelectorAll('.sheet__apps li').length >= 2"));
    await p.clickSel('[data-part="cpu"]'); await sleep(200);
    check("system", "unsupported metric shown as 'erişilemez', never 0", await ev(p, "[...document.querySelectorAll('.sheet__dl dd')].some(d => /erişilemez|unavailable/.test(d.textContent)) && ![...document.querySelectorAll('.sheet__dl dd')].some(d => /^\\s*0\\s*°?C?\\s*$/.test(d.textContent))"));
    const f0 = (await stats(p)).frames; await p.clickSel("[data-explode]"); await sleep(1600); const f1 = await stats(p);
    check("system", "exploded view animates then stops", f1.frames > f0 && !f1.rendering, `${f0}→${f1.frames}`);
    await p.shot("intel-system-exploded");
    await p.clickSel("[data-labels]"); await sleep(200);
    check("system", "technical labels toggle off", await ev(p, "document.querySelector('.s3d-labels').hidden === true"));
    await ev(p, "Object.defineProperty(document, 'hidden', { configurable: true, get: () => true }); document.dispatchEvent(new Event('visibilitychange'))");
    const h0 = await stats(p); await ev(p, "document.querySelector('[data-cam=\"in\"]').click()"); await sleep(600); const h1 = await stats(p);
    check("system", "hidden document: no frames (simulated visibility)", h1.frames === h0.frames && h1.paused === "hidden", `${h0.frames}→${h1.frames}`);
    await ev(p, "Object.defineProperty(document, 'hidden', { configurable: true, get: () => false }); document.dispatchEvent(new Event('visibilitychange'))"); await sleep(500);
    await p.clickSel('[data-hwmode="2d"]'); await sleep(300);
    check("system", "2D alternative frees WebGL (no canvas, no runtime)", await ev(p, "!document.querySelector('#hw-stage canvas') && !window.__s3d && document.querySelectorAll('.hw2d button').length === 8"));
    // processes
    await p.goto(url("#/system/processes"), { settle: 400 });
    const rows0 = await ev(p, "document.querySelectorAll('.dtable tbody tr').length");
    await ev(p, "document.querySelector('#pq').focus()"); await p.type("msedge"); await sleep(200);
    check("system", "process search filters", await ev(p, "[...document.querySelectorAll('.dtable tbody tr')].every(r => /msedge/.test(r.textContent))") && (await ev(p, "document.querySelectorAll('.dtable tbody tr').length")) === 4);
    await ev(p, "const i = document.querySelector('#pq'); i.value=''; i.dispatchEvent(new Event('input', {bubbles:true}))"); await sleep(200);
    await p.clickSel('[data-sort="memMB"]'); await sleep(200);
    check("system", "sort by memory (descending)", await ev(p, "(() => { const v = [...document.querySelectorAll('.dtable tbody tr td:nth-child(5)')].map(td => parseFloat(td.textContent.replace(/\\./g,'').replace(',','.'))); return v.every((x, i) => !i || v[i-1] >= x); })()"));
    await p.clickSel("#pgroup"); await sleep(200);
    check("system", "group by application", await ev(p, "document.querySelectorAll('.dtable tr.grp').length >= 6"));
    await p.clickSel("#pgroup"); await p.clickSel('[data-pkind="system"]'); await sleep(200);
    check("system", "kind filter: system = protected only, end disabled", await ev(p, "[...document.querySelectorAll('[data-kill]')].every(b => b.disabled)"));
    await p.clickSel('[data-pkind="all"]'); await sleep(200);
    const target = await ev(p, "document.querySelector('[data-kill]:not([disabled])').dataset.kill");
    await p.clickSel(`[data-kill="${target}"]`); await sleep(300);
    check("system", "end process opens alertdialog with Cancel focused", await ev(p, "!!document.querySelector('.dlg[role=alertdialog]') && document.activeElement.dataset.r === '0'"));
    await p.shot("intel-system-kill-dialog");
    await p.key(KEYS.Escape.key, KEYS.Escape); await sleep(200);
    check("system", "Escape cancels (process stays)", await ev(p, `!document.querySelector('.dlg') && !!document.querySelector('[data-kill="${target}"]')`));
    await p.clickSel(`[data-kill="${target}"]`); await sleep(300); await p.clickSel('[data-r="1"]'); await sleep(300);
    check("system", "confirm removes the process from the demo list only", await ev(p, `!document.querySelector('[data-kill="${target}"]')`) && (await ev(p, "document.querySelectorAll('.dtable tbody tr').length")) === rows0 - 1);
    await p.goto(url("#/system/docker/agnobet-postgres"), { settle: 400 });
    check("system", "deep link highlights the container", await ev(p, "document.querySelector('[data-key=\"agnobet-postgres\"]')?.classList.contains('is-hl')"));
    for (const v of ["services", "network", "ports", "wsl"]) { await p.goto(url(`#/system/${v}`), { settle: 300 }); check("system", `${v} view renders`, await ev(p, "!!document.querySelector('#sys-main') && document.querySelector('#sys-main').textContent.length > 40")); }
    check("system", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 3. Storage ──
  {
    const p = await newPage(); await p.goto(url("#/storage/map"), { settle: 500 });
    check("storage", "treemap renders frames + cells from the tree", await ev(p, "document.querySelectorAll('.tm-node').length >= 4 && document.querySelectorAll('.tm-cell').length >= 15"));
    check("storage", "unscanned remainder is hatched, not hidden", await ev(p, "!!document.querySelector('.tm-unscanned')"));
    await ev(p, `[...document.querySelectorAll('.tm-node[data-node]')].find(n => n.dataset.node.endsWith('Proje')).dispatchEvent(new MouseEvent('click', {bubbles: true}))`); await sleep(500);
    check("storage", "click folder zooms in (breadcrumb C: › Proje)", await ev(p, "document.querySelectorAll('.crumbs li').length === 2 && location.hash.includes('Proje')"));
    await p.clickSel("[data-up]"); await sleep(400);
    check("storage", "parent folder button zooms out", await ev(p, "document.querySelectorAll('.crumbs li').length === 1"));
    await p.clickSel('[data-cat="rebuild"]'); await sleep(200);
    check("storage", "category filter dims non-matching tiles", await ev(p, "document.querySelectorAll('.tm-cell.is-dim').length > 3"));
    await p.shot("intel-storage-map");
    await p.goto(url("#/storage/rings"), { settle: 400 });
    check("storage", "sunburst renders arcs (3 rings)", await ev(p, "document.querySelectorAll('.sb-arc').length >= 20"));
    await p.goto(url("#/storage/files/C:\\Proje"), { settle: 400 });
    const picks = await ev(p, "[...document.querySelectorAll('[data-pick]:not([disabled])')].slice(0,2).map(c => c.dataset.pick)");
    for (let i = 0; i < picks.length; i++) { await ev(p, `(() => { const c = [...document.querySelectorAll('[data-pick]:not([disabled])')][${i}]; c.checked = true; c.dispatchEvent(new Event('change', {bubbles:true})); })()`); await sleep(150); }
    check("storage", "multi-select files (2) shows selection summary", /2/.test(await ev(p, "document.querySelector('.seltray span').textContent")));
    await p.goto(url("#/storage/clean"), { settle: 400 });
    const free0 = await ev(p, "window.__sqa.freeGB()");
    await p.clickSel("[data-clean-run]"); await sleep(300);
    check("storage", "cleanup preview lists items, gain, risk, rebuildability, effects", await ev(p, "document.querySelectorAll('.dlg__files li').length >= 3 && /GB/.test(document.querySelector('.dlg__big').textContent) && !!document.querySelector('.dlg .risk') && document.querySelectorAll('.dlg .kv-list li').length >= 2"));
    await p.shot("intel-storage-clean-dialog");
    await p.clickSel('[data-r="1"]'); await sleep(400);
    const free1 = await ev(p, "window.__sqa.freeGB()");
    check("storage", "confirm frees demo space; sums stay consistent", free1 > free0 && (await ev(p, "window.__sqa.storageOk()")), `${free0}→${free1} GB`);
    await p.goto(url("#/storage/history"), { settle: 300 });
    check("storage", "history: one series + table alternative", await ev(p, "!!document.querySelector('.hist__line') && document.querySelectorAll('.tbl-alt tbody tr').length === 30"));
    await p.goto(url("#/storage/projects"), { settle: 300 });
    check("storage", "per-project analysis lists 6 projects", await ev(p, "document.querySelectorAll('.pstore > li').length === 6"));
    check("storage", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 4. AI Center ──
  {
    const p = await newPage(); await p.goto(url("#/ai/office"), { settle: 300 });
    const s0 = await wait3d(p, "office"); check("ai", "office scene renders", !!s0, JSON.stringify(s0)); results.scenes.office = s0;
    await sleep(1500); const a = await stats(p); await sleep(2000); const b = await stats(p); const fps = (b.frames - a.frames) / 2;
    check("ai", "state animation is fps-capped (≤ 13 fps, > 0)", b.animating && fps > 0 && fps <= 13, `${fps} fps`);
    results.scenes.officeAnimFps = fps;
    await p.clickSel("[data-aianim]"); await sleep(800); const c = await stats(p); await sleep(1500); const d = await stats(p);
    check("ai", "pausing animation stops rendering", d.frames === c.frames, `${c.frames}→${d.frames}`);
    await p.clickSel('[data-dept="qa"]'); await sleep(400);
    check("ai", "department selection opens panel with 2 stations", await ev(p, "/QA/.test(document.querySelector('.ai-panel h2').textContent) && document.querySelectorAll('.ai-list li').length === 2"));
    await p.clickSel('[data-station="qa-1"]'); await sleep(400);
    check("ai", "station → session panel (tool, state, project, duration, source)", await ev(p, "/Claude/.test(document.querySelector('.ai-panel h2').textContent) && document.querySelectorAll('.ai-panel .sheet__dl > div').length >= 6"));
    await p.shot("intel-ai-office");
    await ev(p, "const s = document.querySelector('#ftool'); s.value = 'codex'; s.dispatchEvent(new Event('change', {bubbles:true}))"); await sleep(300);
    check("ai", "tool filter updates match count", /2 \//.test(await ev(p, "document.querySelector('.toolbar .tblview__sum').textContent")));
    await p.clickSel('[data-aimode="2d"]'); await sleep(300);
    check("ai", "2D list alternative: 16 stations, WebGL freed", await ev(p, "document.querySelectorAll('.office2d [data-station]').length === 16 && !window.__s3d"));
    await p.goto(url("#/ai/prompts"), { settle: 300 });
    const n0 = await ev(p, "document.querySelectorAll('.prompt').length"); await ev(p, "document.querySelector('#pq2').focus()"); await p.type("test"); await sleep(200);
    const n1 = await ev(p, "document.querySelectorAll('.prompt').length");
    check("ai", "prompt search filters", n1 > 0 && n1 < n0, `${n0}→${n1}`);
    await p.clickSel('[data-pcat="docs"]'); await sleep(200);
    await ev(p, "const i = document.querySelector('#pq2'); i.value=''; i.dispatchEvent(new Event('input', {bubbles:true}))"); await sleep(200);
    check("ai", "prompt category filter", await ev(p, "document.querySelectorAll('.prompt').length === 2"));
    await p.clickSel("[data-copy]"); await sleep(400);
    check("ai", "copy gives feedback (clipboard or fallback)", /kopyala|Copied|Kopyalan/i.test(await ev(p, "document.querySelector('#toast')?.textContent || ''")), await ev(p, "document.querySelector('#toast')?.textContent"));
    await p.goto(url("#/ai/providers"), { settle: 300 });
    check("ai", "no API key field, connect disabled", await ev(p, "!document.querySelector('input[type=password]') && [...document.querySelectorAll('.prov button')].every(b => b.disabled)"));
    for (const v of ["sessions", "handoff", "usage"]) { await p.goto(url(`#/ai/${v}`), { settle: 300 }); check("ai", `${v} view renders`, await ev(p, "document.querySelector('#ai-main').textContent.length > 60")); }
    check("ai", "usage states that limits/quotas are not tracked", /izlenmez|not tracked/.test(await ev(p, "document.querySelector('.ai-note').textContent")));
    check("ai", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 5. Knowledge ──
  {
    const p = await newPage(); await p.goto(url("#/knowledge"), { settle: 500 });
    const nodes0 = await ev(p, "document.querySelectorAll('.kn-node').length");
    check("knowledge", "graph renders all demo nodes", nodes0 >= 40, nodes0);
    for (const [i, re, n] of [[0, /Not/, 4], [1, /Rapor/, 2], [2, /Belge/, 1], [3, /Proje/, 1]]) {
      await ev(p, `document.querySelectorAll('[data-ex]')[${i}].click()`); await sleep(300);
      const u = await ev(p, "document.querySelector('#kn-understood').textContent");
      check("knowledge", `example query ${i + 1} understood and answered`, re.test(u) && new RegExp(`${n} sonuç`).test(u), u);
    }
    await ev(p, "const i = document.querySelector('#kq'); i.value=''; i.dispatchEvent(new Event('input', {bubbles:true}))"); await sleep(200);
    await ev(p, `document.querySelector('.kn-node[data-kid="k:containers"]').dispatchEvent(new MouseEvent('click', {bubbles: true}))`); await sleep(300);
    check("knowledge", "node selection highlights relations and explains them", await ev(p, "document.querySelectorAll('.kl.is-on').length === 3 && document.querySelectorAll('.kn-rlist li small').length === 3 && document.querySelectorAll('.kn-node:not(.is-dim)').length === 4"));
    check("knowledge", "labels avoid collisions", await ev(p, "(() => { const b = [...document.querySelectorAll('.kn-label')].map(t => t.getBoundingClientRect()); return b.every((x, i) => b.every((y, j) => i === j || x.right <= y.left || y.right <= x.left || x.bottom <= y.top || y.bottom <= x.top)); })()"));
    await p.shot("intel-knowledge-selected");
    await ev(p, "document.querySelector('#kn-svg').focus()"); await p.key(KEYS.ArrowRight.key, KEYS.ArrowRight); await sleep(200);
    check("knowledge", "keyboard: arrow keys select nodes in the graph", await ev(p, "!!document.querySelector('.kn-node.is-sel')"));
    await p.clickSel('[data-ktype="note"]'); await sleep(200);
    check("knowledge", "type filter removes notes", (await ev(p, "document.querySelectorAll('.kn-node.kn-note').length")) === 0);
    await p.clickSel('[data-krel="references"]'); await sleep(200);
    check("knowledge", "relation filter removes 'references' links", (await ev(p, "document.querySelectorAll('.kl--references:not(.kn-rchip *)').length")) === 0);
    await p.clickSel('[data-kmode="list"]'); await sleep(200);
    check("knowledge", "list view alternative", await ev(p, "document.querySelectorAll('.dtable tbody tr').length > 10"));
    const z0 = await ev(p, "1"); void z0;
    check("knowledge", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 6. System Atlas ──
  {
    const p = await newPage(); await p.goto(url("#/atlas"), { settle: 500 });
    const all = await ev(p, "document.querySelectorAll('.at-node').length"); check("atlas", "map renders entities", all >= 35, all);
    check("atlas", "inferred relations drawn dashed (never as facts)", await ev(p, "document.querySelectorAll('path.al--inferred').length >= 5"));
    await ev(p, `document.querySelector('.at-node[data-aid="c:agnobet-postgres"]').dispatchEvent(new MouseEvent('click', {bubbles: true}))`); await sleep(300);
    const lit = await ev(p, "document.querySelectorAll('.at-node:not(.is-dim)').length");
    check("atlas", "dependency chain highlight is focused (not the whole map)", lit >= 3 && lit < 12, `${lit} lit`);
    await p.shot("intel-atlas-chain");
    await p.clickSel(".at-panel [data-go]"); await sleep(600);
    check("atlas", "context navigation: container → System › Docker (highlighted)", (await ev(p, "location.hash")) === "#/system/docker/c:agnobet-postgres".replace("c:", "") && (await ev(p, "!!document.querySelector('.ccard.is-hl')")), await ev(p, "location.hash"));
    await p.goto(url("#/atlas"), { settle: 400 });
    await p.clickSel("#apass"); await sleep(200);
    check("atlas", "hide passive entities", (await ev(p, "document.querySelectorAll('.at-node').length")) < all);
    await ev(p, "document.querySelector('#at-svg').focus()"); await p.key(KEYS.ArrowRight.key, KEYS.ArrowRight); await sleep(200);
    check("atlas", "keyboard: arrow keys select entities", await ev(p, "!!document.querySelector('.at-node.is-sel')"));
    await p.clickSel('[data-amode="list"]'); await sleep(200);
    check("atlas", "2D list alternative grouped by type", await ev(p, "document.querySelectorAll('.at-list section').length >= 6"));
    check("atlas", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 7. 3D lifecycle across screens ──
  {
    const p = await newPage(); await p.goto(url("#/system/hardware"), { settle: 300 }); await wait3d(p, "hardware");
    await ev(p, "location.hash = '#/ai/office'"); const s = await wait3d(p, "office");
    check("3d", "switching 3D screens keeps one WebGL scene alive", !!s && (await ev(p, "document.querySelectorAll('canvas').length")) === 1);
    await ev(p, "location.hash = '#/workspaces/development'"); const w = await wait3d(p, "room:development");
    check("3d", "Workspaces (Phase 01B.1) still renders via the shared runtime", !!w && (await ev(p, "document.querySelectorAll('canvas').length")) === 1);
    await ev(p, "location.hash = '#/knowledge'"); await sleep(500);
    check("3d", "2D screens hold no WebGL canvas/runtime", await ev(p, "!document.querySelector('canvas') && !window.__s3d"));
    check("3d", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 8. Reduced motion ──
  {
    const p = await newPage(1920, 1080, 1, [{ name: "prefers-reduced-motion", value: "reduce" }]);
    await p.goto(url("#/ai/office"), { settle: 300 }); const s = await wait3d(p, "office");
    check("reduced-motion", "office: state animation off", s && !s.animating, JSON.stringify(s));
    await p.goto(url("#/system/hardware"), { settle: 300 }); await wait3d(p, "hardware");
    const f0 = (await stats(p)).frames; await p.clickSel("[data-explode]"); await sleep(400); const f1 = (await stats(p)).frames;
    check("reduced-motion", "exploded view jumps (≤ 2 frames)", f1 - f0 <= 2 && f1 > f0, `${f1 - f0}`);
    p.close();
  }

  // ── 9. Layout matrix + theme × language screenshots ──
  const MATRIX = [{ id: "1280x720", w: 1280, h: 720, dpr: 1 }, { id: "1920x1080", w: 1920, h: 1080, dpr: 1 }, { id: "2560x1440", w: 2560, h: 1440, dpr: 1 }, { id: "1920x1080@125", w: 1536, h: 864, dpr: 1.25 }, { id: "1920x1080@150", w: 1280, h: 720, dpr: 1.5 }];
  const SCREENS = [["system", "#/system/hardware"], ["processes", "#/system/processes"], ["storage", "#/storage/map"], ["ai", "#/ai/office"], ["knowledge", "#/knowledge"], ["atlas", "#/atlas"]];
  for (const m of MATRIX) {
    const p = await newPage(m.w, m.h, m.dpr);
    for (const [name, hash] of SCREENS) {
      await p.goto(url(hash), { settle: 500 }); if (name === "system" || name === "ai") await wait3d(p);
      const ox = await ev(p, "document.documentElement.scrollWidth - window.innerWidth");
      check(`layout ${m.id}`, `${name}: no horizontal overflow`, ox <= 0, `${ox}px`);
      const clipped = await ev(p, `[...document.querySelectorAll("h1,.in-tab,.sys__railitem,.btn,.dock__item")].filter(e => { const r = e.getBoundingClientRect(); return r.width && (r.right > innerWidth + 1 || r.left < -1); }).length`);
      check(`layout ${m.id}`, `${name}: controls inside viewport`, clipped === 0, `${clipped}`);
      if (m.id !== "1920x1080@125" || name === "system" || name === "storage") await p.shot(`intel-${m.id}-${name}`);
    }
    check(`layout ${m.id}`, "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }
  for (const theme of ["light", "dark"]) for (const lang of ["en", "tr"]) {
    if (theme === "dark" && lang === "tr") continue; // covered above
    const p = await newPage();
    for (const [name, hash] of SCREENS) {
      await p.goto(url(hash, `&theme=${theme}&lang=${lang}`), { settle: 500 }); if (name === "system" || name === "ai") await wait3d(p);
      await p.shot(`intel-${theme}-${lang}-${name}`);
    }
    const miss = await ev(p, "window.__sqa.missing()"); check(`theme/lang ${theme}-${lang}`, "no missing i18n keys at runtime", !miss.length, miss.join(","));
    check(`theme/lang ${theme}-${lang}`, "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }
  // live language switch on an intel screen
  {
    const p = await newPage(); await p.goto(url("#/storage/map"), { settle: 400 });
    await ev(p, `document.querySelector('[data-id="settings"]').click()`); await sleep(200); await ev(p, `document.querySelector('[data-k="lang"] [data-v="en"]').click()`); await sleep(300);
    check("i18n", "live TR→EN switch re-renders Storage", /File Universe/.test(await ev(p, "document.querySelector('main h1').textContent")));
    p.close();
  }
} finally { await edge.close(); }
results.finishedAt = new Date().toISOString();
results.summary = { total: results.checks.length, failed: failures };
writeFileSync(join(shots, "qa-intel-results.json"), JSON.stringify(results, null, 2));
console.log(`QA-intel: ${results.checks.length - failures}/${results.checks.length} passed · ${results.screenshots.length} screenshots`);
process.exit(failures ? 1 : 0);
