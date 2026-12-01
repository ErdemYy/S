// Phase 01B.3 — risk-focused QA for Automations, Timeline, Focus, Assistant and Settings + integration
// (headless Edge via CDP, software WebGL; no dependencies). Prerequisite: dev server on :5174.
// Waits on real conditions (until) instead of fixed sleeps wherever the app exposes one.
// Usage: node tests/qa-prod.mjs [baseUrl]  → screenshots/prod-*.png + screenshots/qa-prod-results.json
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage, KEYS, MOD } from "../../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const shots = join(here, "..", "screenshots"); mkdirSync(shots, { recursive: true });
const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = { base: BASE, startedAt: new Date().toISOString(), checks: [], screenshots: [], sizes: {} };
let failures = 0;
const check = (group, name, ok, detail = "") => { results.checks.push({ group, name, ok: !!ok, detail: String(detail).slice(0, 400) }); if (!ok) { failures++; console.log(`  FAIL ${group} · ${name} ${detail}`); } };
const only = process.env.ONLY ? process.env.ONLY.split(",") : null; const run = (g) => !only || only.includes(g);

const edge = await launchEdge({ port: 9346, gpu: "swiftshader" });
results.browser = edge.version.Browser;
let nav = 0;
const url = (hash, q = "", fresh = true) => `${BASE}?${fresh ? "fresh&" : ""}n=${++nav}${q}${hash}`;
async function newPage(w = 1920, h = 1080, dpr = 1, media = []) {
  const page = await openPage(edge.port); const errors = []; const external = [];
  page.on("Runtime.exceptionThrown", (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  page.on("Runtime.consoleAPICalled", (p) => { if (p.type === "error") errors.push(p.args.map((a) => a.value ?? a.description).join(" ")); });
  page.on("Network.responseReceived", (p) => { if (p.response.status >= 400) errors.push(`${p.response.status} ${p.response.url}`); });
  page.on("Network.requestWillBeSent", (p) => { const u = p.request.url; if (!/^(https?:\/\/127\.0\.0\.1:5174|data:|blob:)/.test(u)) external.push(u); });
  await page.setViewport(w, h, dpr); if (media.length) await page.emulateMedia(media);
  page.errors = errors; page.external = external;
  page.mouse = async (type, x, y) => page.send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  page.click = async (x, y) => { await page.mouse("mousePressed", x, y); await page.mouse("mouseReleased", x, y); await sleep(120); };
  page.center = (sel) => page.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null; const b = e.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
  page.clickSel = async (sel) => { const c = await page.center(sel); if (c) await page.click(...c); return !!c; };
  page.shot = async (name) => { const f = join(shots, `${name}.png`); const buf = await page.screenshot(); for (let i = 0; ; i++) { try { writeFileSync(f, buf); break; } catch (e) { if (i > 4) throw e; await sleep(300); } } results.screenshots.push(`${name}.png`); };
  return page;
}
const ev = (p, js) => p.eval(js);
/** poll a page expression until truthy (or timeout) → returns its last value */
async function until(p, js, ms = 6000) { const t0 = Date.now(); let v; while (Date.now() - t0 < ms) { try { v = await p.eval(js); } catch { v = null; } if (v) return v; await sleep(80); } return v; }
const SPECIAL = { Delete: 46, Backspace: 8, Home: 36, End: 35 };
const press = (p, key, mods = 0) => { const k = KEYS[key] ?? (SPECIAL[key] ? { key, code: key, keyCode: SPECIAL[key] } : { key, code: /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : key, keyCode: key.toUpperCase().charCodeAt(0), text: mods & (MOD.Ctrl | MOD.Alt) ? undefined : key }); return p.key(k.key, { ...k, modifiers: mods }); };
const chord = async (p, k) => { await press(p, "g"); await press(p, k); };
const go = async (p, hash) => { await ev(p, `location.hash = ${JSON.stringify(hash)}`); };

try {
  // ── 1. lazy loading + navigation ──
  if (run("nav")) {
    const p = await newPage(); await p.goto(url("#/home"), { settle: 500 });
    const res = await ev(p, "performance.getEntriesByType('resource').map((r) => r.name).join(' ')");
    check("lazy", "home does not load any productivity screen chunk", !/screens\/(automations|timeline|focus|assistant|settings)/.test(res) && !/(automations|timeline|assistant|settings)-[\w-]+\.js/.test(res));
    for (const [id, k, hash, h1] of [["automations", "o", "#/automations", /Automation Studio/], ["timeline", "l", "#/timeline", /Digital History/], ["focus", "f", "#/focus", /Odak|Focus/], ["assistant", "i", "#/assistant", /S Intelligence/], ["settings", ",", "#/settings", /Ayarlar|Settings/]]) {
      check("nav", `dock has ${id}`, id === "settings" ? await ev(p, `!!document.querySelector('.dock [data-id="settings"]')`) : await ev(p, `!!document.querySelector('.dock__item[data-id="${id}"]')`));
      await go(p, "#/home"); await until(p, "location.hash === '#/home' && document.querySelector('.home')");
      await ev(p, "document.activeElement?.blur()"); await chord(p, k);
      const ok = await until(p, `location.hash.startsWith(${JSON.stringify(hash)}) && document.querySelector('main h1') && ${h1}.test(document.querySelector('main h1').textContent)`);
      check("nav", `G ${k.toUpperCase()} → ${hash} renders`, ok, await ev(p, "location.hash + ' ' + (document.querySelector('main h1')?.textContent || '')"));
      if (id !== "settings") check("nav", `${id}: dock marks current`, await ev(p, `document.querySelector('.dock__item[data-id="${id}"]')?.getAttribute('aria-current') === 'page'`));
    }
    check("nav", "Ctrl+Shift+F opens Focus", await (async () => { await go(p, "#/home"); await until(p, "document.querySelector('.home')"); await press(p, "F", MOD.Ctrl | MOD.Shift); return until(p, "location.hash === '#/focus' && document.querySelector('.fo')"); })());
    // S Command
    await go(p, "#/home"); await until(p, "document.querySelector('.home')");
    await press(p, "k", MOD.Ctrl); await until(p, "document.activeElement?.id === 'cmd-input'"); await p.type("zaman");
    check("command", "search finds Timeline", /Zaman|Timeline/.test(await ev(p, "document.querySelector('.cmd__opt[aria-selected=true] .t')?.textContent || ''")));
    await ev(p, "document.querySelector('#cmd-input').value=''"); await p.type("otomasyon");
    check("command", "search finds Automations", /Otomasyon|Automation/.test(await ev(p, "document.querySelector('.cmd__opt[aria-selected=true] .t')?.textContent || ''")));
    await ev(p, "document.querySelector('#cmd-input').value=''"); await p.type("focus 25");
    check("command", "search finds the Focus 25/5 action", /25\/5/.test(await ev(p, "[...document.querySelectorAll('.cmd__opt .t')].map(e=>e.textContent).join('|')")));
    await press(p, "Tab"); await ev(p, "document.querySelector('#cmd-input').value=''"); await p.type("Bilgisayarım neden fazla RAM kullanıyor?");
    const nlText = await ev(p, "(document.querySelector('.cmd__opt .t')?.textContent || document.querySelector('.cmd__list')?.textContent || '') + ' | mode=' + document.querySelector('.cmd__mode [aria-checked=true]')?.dataset.m + ' | ' + document.querySelector('#cmd-input')?.value");
    check("command", "NL question routes to the Assistant (rule-based)", /Asistan|Assistant/.test(nlText), nlText);
    await press(p, "Enter");
    check("command", "Assistant answers the routed question", await until(p, "location.hash === '#/assistant' && document.querySelectorAll('.as-msg--s').length === 1 && /WSL/.test(document.querySelector('.as-answer')?.textContent || '')", 8000));
    check("nav", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 2. Automations ──
  if (run("automations")) {
    const p = await newPage(); await p.goto(url("#/home"), { settle: 200 }); await ev(p, "localStorage.removeItem('s-automations-v1')"); await p.goto(url("#/automations"), { settle: 300 }); await until(p, "window.__sau && document.querySelector('.au-node')");
    const W = "window.__sau";
    check("automations", "six templates listed", (await ev(p, "document.querySelectorAll('.au-flow').length")) >= 6);
    check("automations", "every template validates (no blocking issues)", await ev(p, "[...document.querySelectorAll('.au-flow')].every(b => !b.querySelector('.au-bad'))"));
    check("automations", "risk classes shown as text", /Düşük risk|Onay gerekir/.test(await ev(p, "document.querySelector('.au-flows').textContent")));
    // edit a COPY so the templates stay valid for the run checks below
    const fc = await ev(p, "document.querySelectorAll('.au-flow').length"); await ev(p, "document.querySelector('[data-act=copy]').click()");
    check("automations", "copy creates a new editable flow", await until(p, `document.querySelectorAll('.au-flow').length === ${fc + 1} && document.querySelector('.au-flow[aria-current=true]').dataset.flow !== 'dev-startup'`));
    const n0 = await ev(p, `${W}.work().nodes.length`);
    await ev(p, `document.querySelector('[data-add="a.notify"]').click()`);
    check("automations", "library click adds a node", await until(p, `${W}.work().nodes.length === ${n0 + 1}`));
    await press(p, "Escape"); await ev(p, "document.querySelector('[data-act=undo]').click()");
    check("automations", "undo removes it", await until(p, `${W}.work().nodes.length === ${n0}`));
    await ev(p, "document.querySelector('[data-act=redo]').click()");
    check("automations", "redo restores it", await until(p, `${W}.work().nodes.length === ${n0 + 1}`));
    const ids = await ev(p, `(() => { const w = ${W}.work(); const tr = w.nodes.find(n => n.spec.startsWith('t.')); const acts = w.nodes.filter(n => n.spec.startsWith('a.')); return { tr: tr.id, a: acts[0].id, b: acts[1].id, last: w.nodes[w.nodes.length-1].id }; })()`);
    const e0 = await ev(p, `${W}.work().edges.length`);
    await ev(p, `${W}.connect("${ids.a}", "${ids.tr}")`);
    check("automations", "connection into a trigger is rejected", (await ev(p, `${W}.work().edges.length`)) === e0 && /Tetikleyiciye|trigger/.test(await ev(p, "document.querySelector('#toast')?.textContent")));
    await ev(p, `${W}.connect("${ids.a}", "${ids.a}")`);
    check("automations", "self loop is rejected", (await ev(p, `${W}.work().edges.length`)) === e0);
    // cycle: tr→a exists in the template; a→b then b→a would loop
    const ab = await ev(p, `${W}.connect("${ids.a}", "${ids.b}")`); const ba = await ev(p, `${W}.connect("${ids.b}", "${ids.a}")`);
    check("automations", "cycle is rejected before it is created", ab === true && ba === false && /Döngü|Cycle/.test(await ev(p, "document.querySelector('#toast')?.textContent")));
    // drag a node with the mouse
    const nsel = `[data-node="${ids.last}"]`; const c = await p.center(`${nsel} .au-node__t`); const x0 = await ev(p, `${W}.work().nodes.find(n=>n.id==="${ids.last}").x`);
    await p.mouse("mousePressed", c[0], c[1]); for (let i = 1; i <= 6; i++) { await p.mouse("mouseMoved", c[0] + i * 15, c[1] + i * 5); await sleep(16); } await p.mouse("mouseReleased", c[0] + 90, c[1] + 30); await sleep(150);
    check("automations", "mouse drag moves a node (snapped to 10)", await ev(p, `(() => { const n = ${W}.work().nodes.find(n=>n.id==="${ids.last}"); return n.x !== ${x0} && n.x % 10 === 0; })()`));
    // drag a wire from an output port onto another node's input port
    const e1 = await ev(p, `${W}.work().edges.length`);
    const o = await p.center(`[data-out="${ids.b}"]`); const i2 = await p.center(`[data-in="${ids.last}"]`);
    await p.mouse("mousePressed", o[0], o[1]); for (let i = 1; i <= 8; i++) { await p.mouse("mouseMoved", o[0] + ((i2[0] - o[0]) * i) / 8, o[1] + ((i2[1] - o[1]) * i) / 8); await sleep(16); } await p.mouse("mouseReleased", i2[0], i2[1]); await sleep(150);
    check("automations", "dragging output → input creates a connection", (await ev(p, `${W}.work().edges.length`)) === e1 + 1);
    // remove a connection from the properties panel (keyboard path)
    await ev(p, `document.querySelector('[data-node="${ids.last}"]').focus()`); await press(p, "Enter");
    await until(p, "document.querySelector('#au-panel [data-unlink]')");
    await ev(p, "document.querySelector('#au-panel [data-unlink]').click()");
    check("automations", "unlink from panel removes the connection", (await ev(p, `${W}.work().edges.length`)) === e1);
    // param edit
    await until(p, "document.querySelector('#au-panel [data-param=text]')");
    await ev(p, `(() => { const i = document.querySelector('#au-panel [data-param=text]'); i.value = 'QA bildirimi'; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    check("automations", "parameter edit updates the node", await until(p, `${W}.work().nodes.find(n=>n.id==="${ids.last}").params.text === 'QA bildirimi' && /QA bildirimi/.test(document.querySelector('[data-node="${ids.last}"]').textContent)`));
    // keyboard move + delete
    await ev(p, `document.querySelector('[data-node="${ids.last}"]').focus()`); const kx = await ev(p, `${W}.work().nodes.find(n=>n.id==="${ids.last}").x`);
    await press(p, "ArrowRight");
    check("automations", "ArrowRight moves the focused node by 10", (await ev(p, `${W}.work().nodes.find(n=>n.id==="${ids.last}").x`)) === kx + 10);
    // privileged node blocks the run
    await ev(p, `document.querySelector('[data-add="a.winSvc"]').click()`); const priv = await ev(p, `${W}.work().nodes[${W}.work().nodes.length-1].id`);
    await ev(p, `${W}.connect("${ids.tr}", "${priv}")`); await press(p, "Escape"); await ev(p, "document.querySelector('[data-act=desel]')?.click()");
    await until(p, "document.querySelector('#au-panel [data-act=run]')");
    check("automations", "privileged node → run disabled with a reason", await ev(p, "document.querySelector('[data-act=run]').disabled && /Çalıştırılamaz|Cannot run/.test(document.querySelector('#au-why')?.textContent || '') && /Yönetici|administrator/.test(document.querySelector('.au-issues')?.textContent || '')"));
    await ev(p, `document.querySelector('[data-node="${priv}"]').focus()`); await press(p, "Delete");
    check("automations", "Delete key removes the focused node", await until(p, `!${W}.work().nodes.some(n=>n.id==="${priv}")`));
    // list view (keyboard / screen-reader alternative)
    await go(p, "#/automations/list"); await until(p, "document.querySelector('.au-list tbody tr')");
    check("automations", "list view shows every node in a table", await ev(p, `document.querySelectorAll('.au-list tbody tr').length === ${W}.work().nodes.length`));
    await go(p, "#/automations/editor"); await until(p, "document.querySelector('.au-node')");
    // save + copy
    await ev(p, `(() => { const i = document.querySelector('#au-name'); i.value = 'QA akışı'; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await until(p, "!document.querySelector('[data-act=save]').disabled"); await ev(p, "document.querySelector('[data-act=save]').click()");
    check("automations", "save persists to this browser", await until(p, "JSON.parse(localStorage.getItem('s-automations-v1')||'[]').some(d => d.name === 'QA akışı')"));
    check("automations", "saved flow is listed under its new name", await until(p, "/QA akışı/.test(document.querySelector('.au-flow[aria-current=true]').textContent)"));
    // dry run (no side effects)
    await ev(p, "document.querySelector('[data-flow=dev-startup]').click()"); await until(p, "document.querySelector('[data-act=dry]') && !document.querySelector('[data-act=dry]').disabled");
    const hs0 = await ev(p, "JSON.parse(localStorage.getItem('s-experience-v1')).homeState");
    await ev(p, "document.querySelector('[data-act=dry]').click()");
    check("automations", "dry run reports every step without side effects", await until(p, `(() => { const r = ${W}.runs().at(-1); return r.mode === 'dry' && r.status === 'succeeded' && r.steps.every(s => s.status !== 'pending'); })()`) && (await ev(p, "JSON.parse(localStorage.getItem('s-experience-v1')).homeState")) === hs0);
    // simulated run with a confirmation step: cancel first, then approve, then stop a second run
    await ev(p, "document.querySelector('[data-flow=end-session]').click()"); await until(p, "document.querySelector('[data-act=run]') && !document.querySelector('[data-act=run]').disabled");
    const r0 = await ev(p, `${W}.runs().length`); await ev(p, "document.querySelector('[data-act=run]').click()");
    check("automations", "confirm-risk step opens a confirmation dialog (Cancel focused)", await until(p, "document.querySelector('.dlg[role=alertdialog]') && document.activeElement?.dataset.r === '0'"));
    await press(p, "Escape");
    check("automations", "Escape cancels: no run is started", await until(p, `!document.querySelector('.dlg') && ${W}.runs().length === ${r0}`));
    await ev(p, "document.querySelector('[data-act=run]').click()"); await until(p, "document.querySelector('.dlg [data-r=\"1\"]')"); await ev(p, "document.querySelector('.dlg [data-r=\"1\"]').click()");
    check("automations", "approved simulation runs step by step", await until(p, `${W}.runs().at(-1).status === 'running'`, 3000));
    check("automations", "S Island follows the running automation", await until(p, "document.querySelector('#island').dataset.scn === 'automation'", 3000));
    check("automations", "simulation finishes (succeeded)", await until(p, `${W}.runs().at(-1).status === 'succeeded'`, 9000), await ev(p, `${W}.runs().at(-1).status`));
    await ev(p, "document.querySelector('[data-act=run]').click()"); await until(p, "document.querySelector('.dlg [data-r=\"1\"]')"); await ev(p, "document.querySelector('.dlg [data-r=\"1\"]').click()");
    await until(p, "document.querySelector('[data-act=stop]')"); await ev(p, "document.querySelector('[data-act=stop]').click()");
    check("automations", "stop ends a running simulation", await until(p, `${W}.runs().at(-1).status === 'stopped'`));
    check("automations", "runs view lists the history", await (async () => { await go(p, "#/automations/runs"); return until(p, "document.querySelectorAll('.au-runcard').length >= 4"); })());
    await go(p, "#/automations/editor"); await until(p, "document.querySelector('.au-node')"); await p.shot("prod-automations");
    check("automations", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 3. Focus (shared session, wall-clock timing) ──
  if (run("focus")) {
    const p = await newPage(); await p.goto(url("#/focus"), { settle: 300 }); await ev(p, "localStorage.removeItem('s-focus-run-v1'); localStorage.removeItem('s-focus-history-v1')"); await p.goto(url("#/focus"), { settle: 300 });
    const F = "window.__sqa.focus";
    await until(p, "document.querySelector('[data-f=start]')"); await ev(p, "document.querySelector('[data-f=start]').click()");
    check("focus", "start → running 25:00 preset", await until(p, `${F}.focusState().status === 'running' && ${F}.focusState().total === 1500`));
    check("focus", "S Island switches to the Focus timer", await until(p, "document.querySelector('#island').dataset.scn === 'focus'"));
    await ev(p, `${F}.__advance(60000)`);
    const l1 = await ev(p, `${F}.focusState().left`);
    check("focus", "1 min of wall-clock time = 60 s less (timestamp based)", l1 >= 1438 && l1 <= 1440, l1);
    check("focus", "screen shows the same value", await until(p, `document.querySelector('#fo-time').textContent === ${F}.fmt()`));
    await ev(p, "document.querySelector('[data-f=pause]').click()"); await ev(p, `${F}.__advance(120000)`);
    check("focus", "paused time does not count", await ev(p, `${F}.focusState().status === 'paused' && Math.abs(${F}.focusState().left - ${l1}) <= 1`));
    await ev(p, "document.querySelector('[data-f=resume]').click()");
    check("focus", "resume continues", await until(p, `${F}.focusState().status === 'running'`));
    // hidden tab: no ticking while hidden, but time is reconciled from the clock on return
    await ev(p, "Object.defineProperty(document, 'hidden', { configurable: true, get: () => true }); document.dispatchEvent(new Event('visibilitychange'))");
    const shown = await ev(p, "document.querySelector('#fo-time').textContent"); await ev(p, `${F}.__advance(300000)`); await sleep(1300);
    check("focus", "hidden tab: display does not tick", (await ev(p, "document.querySelector('#fo-time').textContent")) === shown);
    await ev(p, "Object.defineProperty(document, 'hidden', { configurable: true, get: () => false }); document.dispatchEvent(new Event('visibilitychange'))");
    const l2 = await ev(p, `${F}.focusState().left`);
    check("focus", "visible again: 5 min reconciled from the clock", l2 <= l1 - 299 && l2 >= l1 - 303, `${l1} → ${l2}`);
    check("focus", "display updated immediately on return", await until(p, `document.querySelector('#fo-time').textContent === ${F}.fmt()`, 1500));
    // survives screen changes and Home shows it
    await go(p, "#/home"); await until(p, "document.querySelector('.home')");
    check("focus", "Home shows the active Focus session", await until(p, "document.querySelector('#home-focus') && /\\d\\d:\\d\\d/.test(document.querySelector('#home-focus').textContent)"));
    await go(p, "#/storage"); await sleep(300); await go(p, "#/focus"); await until(p, "document.querySelector('.fo')");
    check("focus", "state kept across screen changes", await ev(p, `${F}.focusState().status === 'running' && document.querySelector('#fo-time').textContent === ${F}.fmt()`));
    // reload keeps the running session (persisted timestamps)
    await p.goto(url("#/focus", "", false), { settle: 600 });
    check("focus", "reload keeps the running session", await until(p, `window.__sqa.focus.focusState().status === 'running' && window.__sqa.focus.focusState().left < ${l2 + 2}`));
    // S Command offers pause while running
    await press(p, "k", MOD.Ctrl); await until(p, "document.activeElement?.id === 'cmd-input'"); await p.type("focus");
    check("focus", "S Command offers Pause while running", /duraklat|Pause/i.test(await ev(p, "[...document.querySelectorAll('.cmd__opt .t')].map(e=>e.textContent).join('|')"))); await press(p, "Escape");
    // complete → recorded → Timeline
    await ev(p, `${F}.__advance(${F}.focusState().left * 1000 + 500)`);
    check("focus", "completion → work done + offered break", await until(p, `${F}.focusState().status === 'workDone' && document.querySelector('[data-f=break]')`));
    check("focus", "completed session recorded once", await ev(p, `${F}.sessions().length === 1 && ${F}.sessions()[0].completed && ${F}.sessions()[0].activeSec === 1500`));
    await ev(p, "document.querySelector('[data-f=break]').click()");
    check("focus", "break runs with the preset length (5 min)", await until(p, `${F}.focusState().phase === 'break' && ${F}.focusState().total === 300`));
    await ev(p, "document.querySelector('[data-f=end]').click()");
    check("focus", "skip break → idle", await until(p, `${F}.focusState().status === 'idle'`));
    await go(p, "#/timeline/day"); await until(p, "document.querySelector('.tl-day, .lstate')");
    check("focus", "Timeline shows the completed prototype Focus session", await until(p, "[...document.querySelectorAll('.tl-ev--focus.tl-ev--live')].length >= 1"));
    // presets + free mode + custom
    await go(p, "#/focus"); await until(p, "document.querySelector('[data-preset]')");
    await ev(p, "document.querySelector('[data-preset=\"50/10\"]').click()"); await ev(p, "document.querySelector('[data-f=start]').click()");
    check("focus", "50/10 preset → 50:00", await until(p, `${F}.focusState().total === 3000`)); await ev(p, "document.querySelector('[data-f=reset]').click()");
    await until(p, "document.querySelector('[data-preset=free]')"); await ev(p, "document.querySelector('[data-preset=free]').click()"); await ev(p, "document.querySelector('[data-f=start]').click()"); await ev(p, `${F}.__advance(90000)`);
    check("focus", "free mode counts up", await until(p, `${F}.focusState().free && ${F}.focusState().elapsed >= 90`)); await ev(p, "document.querySelector('[data-f=reset]').click()");
    await until(p, "document.querySelector('[data-preset=custom]')"); await ev(p, "document.querySelector('[data-preset=custom]').click()"); await until(p, "document.querySelector('#fo-cmin')");
    await ev(p, "(() => { const i = document.querySelector('#fo-cmin'); i.value = '40'; i.dispatchEvent(new Event('change', { bubbles: true })); })()"); await ev(p, "document.querySelector('[data-f=start]').click()");
    check("focus", "custom duration (40 min)", await until(p, `${F}.focusState().total === 2400`)); await ev(p, "document.querySelector('[data-f=reset]').click()");
    check("focus", "sound is labelled unsupported (no autoplay)", await ev(p, "!document.querySelector('audio') && /Ses yok|No sound/.test(document.querySelector('.fo-sound').textContent)"));
    await p.shot("prod-focus");
    check("focus", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 4. Timeline ──
  if (run("timeline")) {
    const p = await newPage(); await p.goto(url("#/timeline/day"), { settle: 300 }); await until(p, "window.__stl");
    const T = "window.__stl";
    check("timeline", "interval union never double counts", await ev(p, `${T}.union([[0,10],[5,15],[20,30]]).reduce((a,[x,y])=>a+y-x,0) === 25`));
    const days = await ev(p, `(() => { const ev = ${T}.allEvents(); const out = []; for (let i = 0; i < 28; i++) { const d = new Date(); d.setHours(0,0,0,0); d.setDate(d.getDate() - i); const a = d.getTime(), b = a + 864e5; const apps = ev.filter(e => e.kind === 'app' && e.start >= a && e.start < b); const sum = apps.reduce((s,e)=>s+e.end-e.start,0); const s = ${T}.summarize(ev, a, b); out.push({ k: d.getFullYear() + '-' + String(d.getMonth()+1).padStart(2,'0') + '-' + String(d.getDate()).padStart(2,'0'), wd: d.getDay(), n: apps.length, sum, active: s.activeMs, gaps: s.gaps }); } return out; })()`);
    check("timeline", "active time = union ≤ sum of app intervals on every day", days.every((d) => d.active <= d.sum));
    check("timeline", "overlapping app sessions exist and are not double counted", days.some((d) => d.active < d.sum && d.n > 1));
    check("timeline", "Sundays are empty days", days.filter((d) => d.wd === 0).every((d) => d.n === 0));
    check("timeline", "a data-gap day exists in the history", days.some((d) => d.gaps > 0));
    check("timeline", "events are consistent (end ≥ start, nothing in the future)", await ev(p, `${T}.allEvents().every(e => e.end >= e.start && e.start <= Date.now() && e.end <= Date.now())`));
    // pick a full weekday in the past for UI checks (yesterday-ish, non-Sunday, no gap)
    const full = days.find((d, i) => i > 0 && d.n > 3 && !d.gaps); const gapDay = days.find((d) => d.gaps); const sunday = days.find((d, i) => i > 0 && d.wd === 0);
    await go(p, `#/timeline/day/${full.k}`); await until(p, "document.querySelector('.tl-lane')");
    check("timeline", "day view renders lanes on a time axis", await ev(p, "document.querySelectorAll('.tl-lane').length >= 6 && document.querySelectorAll('.tl-hour').length >= 12"));
    check("timeline", "kinds are labelled by text in every lane", await ev(p, "[...document.querySelectorAll('.tl-lane .tl-lane__label')].every(l => l.textContent.trim().length > 1)"));
    await ev(p, "document.querySelector('.tl-ev--project').click()");
    check("timeline", "selecting an activity opens the detail panel with duration", await until(p, "document.querySelector('.tl-p h2') && /sa|dk|h|min/.test(document.querySelector('.tl-dl').textContent) && location.hash.split('/').length === 5"));
    check("timeline", "detail offers the related project screen", await ev(p, "!!document.querySelector('.tl-p a[href^=\"#/projects/\"]')"));
    const href = await ev(p, "document.querySelector('.tl-p a[href^=\"#/projects/\"]').getAttribute('href')"); await ev(p, "document.querySelector('.tl-p a[href^=\"#/projects/\"]').click()");
    check("timeline", "contextual navigation to Project Details", await until(p, `location.hash === ${JSON.stringify(href)}`));
    await go(p, `#/timeline/day/${full.k}`); await until(p, "document.querySelector('.tl-lane')");
    await ev(p, "document.querySelector('[data-kind=app]').click()");
    check("timeline", "category filter hides a lane", await until(p, "!document.querySelector('.tl-lane--app') && document.querySelector('[data-kind=app]').getAttribute('aria-pressed') === 'false'"));
    await ev(p, "document.querySelector('[data-kind=app]').click()");
    await ev(p, "(() => { const s = document.querySelector('#tl-proj'); s.value = 'afet360'; s.dispatchEvent(new Event('change', { bubbles: true })); })()");
    check("timeline", "project filter keeps only that project's blocks", await until(p, "[...document.querySelectorAll('.tl-ev--project')].every(b => /AFET360/.test(b.getAttribute('aria-label')))"));
    await ev(p, "(() => { const s = document.querySelector('#tl-proj'); s.value = ''; s.dispatchEvent(new Event('change', { bubbles: true })); })()");
    await ev(p, "document.querySelector('#tl-q').focus()"); await p.type("VS Code");
    check("timeline", "search dims non-matching blocks and counts matches", await until(p, "document.querySelectorAll('.tl-ev.is-dim').length > 0 && /\\d/.test(document.querySelector('#tl-qn').textContent)"));
    await ev(p, "(() => { const i = document.querySelector('#tl-q'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })); })()");
    await ev(p, "document.querySelector('[data-mode=summary]').click()");
    check("timeline", "summary view tells the day as text", await until(p, "/aktif|active/.test(document.querySelector('.tl-sum__lede')?.textContent || '')"));
    await ev(p, "document.querySelector('[data-mode=detail]').click()");
    await ev(p, "document.querySelector('[data-z=\"1\"]').click()");
    check("timeline", "zoom widens the time axis", await until(p, "getComputedStyle(document.querySelector('.tl-day')).getPropertyValue('--zoom').trim() === '2'"));
    await ev(p, "document.querySelector('[data-z=\"-1\"]').click()");
    await go(p, `#/timeline/day/${sunday.k}`);
    check("timeline", "empty day state", await until(p, "/kayıt yok|Nothing recorded/.test(document.querySelector('.lstate h3')?.textContent || '')"));
    await go(p, `#/timeline/day/${gapDay.k}`);
    check("timeline", "missing-data span is shown and excluded", await until(p, "document.querySelector('.tl-gapnote') && document.querySelectorAll('.tl-gapband').length > 0"));
    await ev(p, "document.querySelector('[data-step=\"-1\"]').click()");
    check("timeline", "previous-day navigation", await until(p, `!location.hash.includes(${JSON.stringify(gapDay.k)})`));
    await go(p, "#/timeline/day");
    check("timeline", "next is disabled on today (no future)", await until(p, "document.querySelector('[data-step=\"1\"]').disabled"));
    await ev(p, "(() => { const i = document.querySelector('#tl-pick'); i.value = " + JSON.stringify(full.k) + "; i.dispatchEvent(new Event('change', { bubbles: true })); })()");
    check("timeline", "date picker selects a day", await until(p, `location.hash.includes(${JSON.stringify(full.k)})`));
    await go(p, `#/timeline/week/${full.k}`);
    check("timeline", "week view: 7 day columns + weekly review", await until(p, "document.querySelectorAll('.tl-wcol').length === 7 && document.querySelector('.tl-review')"));
    check("timeline", "weekly review states it is not a productivity score", await ev(p, "/üretkenlik puanı değildir|not a productivity score/.test(document.querySelector('.tl-review').textContent)"));
    await ev(p, "document.querySelector('.tl-whead:not([disabled])').click()");
    check("timeline", "clicking a day header opens the day", await until(p, "location.hash.startsWith('#/timeline/day/')"));
    // QA-FLAKY-03 fix (Phase 03R): the month calendar is checked under fixed clocks, so the result no longer
    // depends on the real date (on the 1st of a month the current month legitimately has no past empty/gap day).
    // Scenarios: mid-month, first day, last day, and a month + year transition.
    const clock = (iso) => `(() => { const fixed = ${Date.parse(iso)}; const t0 = performance.now(); const R = Date;
      class D extends R { constructor(...a) { super(...(a.length ? a : [fixed + (performance.now() - t0)])); } static now() { return fixed + (performance.now() - t0); } }
      D.UTC = R.UTC; D.parse = R.parse; globalThis.Date = D; })();`;
    const monthAt = async (iso, hash) => {
      const q = await newPage(); await q.send("Page.addScriptToEvaluateOnNewDocument", { source: clock(iso) });
      await q.goto(url(hash), { settle: 300 }); await until(q, "document.querySelectorAll('.tl-mcell').length >= 28");
      const r = await ev(q, `({ cells: document.querySelectorAll('.tl-mcell:not(.is-pad)').length, emptyOrGap: document.querySelectorAll('.tl-mcell--empty, .tl-mcell--gap').length,
        ok: document.querySelectorAll('.tl-mcell--ok, .tl-mcell--gap').length, future: document.querySelectorAll('.tl-mcell--future').length,
        futureDisabled: [...document.querySelectorAll('.tl-mcell--future')].every((c) => c.disabled), today: document.querySelector('.tl-mcell.is-today .tl-mday')?.textContent ?? null,
        now: new Date().toISOString() })`);
      const errs = q.errors.slice(); q.close(); return { ...r, errs };
    };
    const mid = await monthAt("2026-11-18T12:00:00", "#/timeline/month");
    check("timeline", "month calendar marks empty and missing-data days (fixed mid-month clock)", mid.cells === 30 && mid.emptyOrGap > 0 && mid.today === "18" && mid.future === 12 && mid.futureDisabled, JSON.stringify(mid));
    const first = await monthAt("2026-12-01T10:00:00", "#/timeline/month");
    check("timeline", "first day of month: only today is past, every other day future + disabled", first.cells === 31 && first.today === "1" && first.future === 30 && first.futureDisabled, JSON.stringify(first));
    const firstPrev = await monthAt("2026-12-01T10:00:00", "#/timeline/month/2026-11-15");
    check("timeline", "first day of month: previous month shows empty and missing-data days", firstPrev.cells === 30 && firstPrev.emptyOrGap > 0 && firstPrev.future === 0 && firstPrev.today === null, JSON.stringify(firstPrev));
    const last = await monthAt("2026-11-30T22:00:00", "#/timeline/month");
    check("timeline", "last day of month: no future days, empty/gap days marked", last.cells === 30 && last.future === 0 && last.today === "30" && last.emptyOrGap > 0, JSON.stringify(last));
    const jan = await monthAt("2027-01-01T00:30:00", "#/timeline/month");
    const dec = await monthAt("2027-01-01T00:30:00", "#/timeline/month/2026-12-15");
    check("timeline", "month + year transition: January 2027 starts on today, December 2026 is fully past with data", jan.cells === 31 && jan.today === "1" && jan.future === 30 && dec.cells === 31 && dec.future === 0 && dec.ok > 0 && dec.emptyOrGap > 0, JSON.stringify({ jan, dec }));
    check("timeline", "fixed-clock month pages: no console errors", [mid, first, firstPrev, last, jan, dec].every((x) => !x.errs.length), [mid, first, firstPrev, last, jan, dec].flatMap((x) => x.errs).join(" | "));
    await go(p, "#/timeline/week"); await until(p, "document.querySelector('.tl-review')"); await p.shot("prod-timeline-week");
    await go(p, `#/timeline/day/${full.k}`); await until(p, "document.querySelector('.tl-lane')"); await p.shot("prod-timeline-day");
    check("timeline", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 5. Assistant ──
  if (run("assistant")) {
    const p = await newPage(); await p.goto(url("#/assistant"), { settle: 300 }); await until(p, "window.__sas && document.querySelector('.as-q')");
    const qs = await ev(p, "[...document.querySelectorAll('.as-q')].map(b => b.dataset.q)");
    check("assistant", "nine suggested queries", qs.length === 9, qs.length);
    for (const q of qs) { await ev(p, `window.__sas.ask(${JSON.stringify(q)})`); }
    const msgs = await ev(p, "window.__sas.messages().filter(m => m.role === 's').map(m => m.intent)");
    check("assistant", "every suggested query is recognised (deterministic)", msgs.length === 9 && !msgs.includes("unknown"), msgs.join(","));
    await ev(p, "window.__sas.ask('Bana bir şiir yaz')");
    check("assistant", "unsupported request is reported, not invented", await until(p, "window.__sas.messages().at(-1).intent === 'unknown' && document.querySelector('.as-msg--unknown')"));
    check("assistant", "answers use the shared fixture (RAM 14,1 / 32,0 GB like System)", await ev(p, "/14,1 GB \\/ 32,0 GB/.test(document.querySelector('.as-answer').textContent)"));
    check("assistant", "every reply names the tools it read with", await ev(p, "[...document.querySelectorAll('.as-msg--s:not(.as-msg--unknown)')].every(m => m.querySelector('.as-tool'))"));
    // prepare AFET360 → plan → approve (needs confirmation)
    await ev(p, "document.querySelector('[data-clear]').click()"); await ev(p, "window.__sas.ask('AFET360 çalışma ortamını hazırla')");
    check("assistant", "workspace request → typed plan with risks and planned changes", await until(p, "document.querySelector('.as-plan--proposed .as-steps li') && document.querySelectorAll('.as-changes li').length >= 3 && /service.start/.test(document.querySelector('.as-steps').textContent)"));
    check("assistant", "no free shell in the plan", await ev(p, "!/(cmd|powershell|bash|shell)\\b/i.test(document.querySelector('.as-steps').textContent)"));
    await ev(p, "document.querySelector('[data-approve]').click()");
    check("assistant", "confirm-risk plan asks for a second approval", await until(p, "document.querySelector('.dlg[role=alertdialog]')"));
    await ev(p, "document.querySelector('.dlg [data-r=\"1\"]').click()");
    check("assistant", "approved plan simulates and reports results", await until(p, "document.querySelector('.as-plan--done .as-result li')", 8000));
    check("assistant", "only demo state changed (workspace → development)", await ev(p, "JSON.parse(localStorage.getItem('s-experience-v1')).homeState === 'development'"));
    // Unity plan → cancel → nothing changes
    await ev(p, "window.__sas.ask('Unity çalışma ortamına geç')"); await until(p, "document.querySelector('.as-plan--proposed')");
    await ev(p, "document.querySelector('.as-plan--proposed [data-cancel]').click()");
    check("assistant", "cancel leaves demo state unchanged", await until(p, "document.querySelector('.as-plan--cancelled')") && await ev(p, "JSON.parse(localStorage.getItem('s-experience-v1')).homeState === 'development'"));
    // focus plan (low risk: no second dialog) → shared timer
    await ev(p, "window.__sas.ask('Bir Focus oturumu başlat')"); await until(p, "document.querySelector('.as-plan--proposed [data-approve]')");
    await ev(p, "document.querySelector('.as-plan--proposed [data-approve]').click()");
    check("assistant", "low-risk plan runs without a second dialog and starts the shared Focus timer", await until(p, "!document.querySelector('.dlg') && window.__sqa.focus.focusState().status === 'running'", 6000));
    await ev(p, "window.__sqa.focus.reset()");
    // handoff draft is copyable, nothing written
    await ev(p, "window.__sas.ask('AI handoff belgesi hazırla')");
    check("assistant", "handoff draft preview is shown before any write", await until(p, "/# Handoff/.test(document.querySelector('.as-doc pre')?.textContent || '')"));
    // contextual navigation
    await ev(p, "window.__sas.ask('Bilgisayarım neden fazla RAM kullanıyor?')"); await until(p, "document.querySelectorAll('.as-link[href=\"#/system/processes\"]').length");
    await ev(p, "[...document.querySelectorAll('.as-link[href=\"#/system/processes\"]')].at(-1).click()");
    check("assistant", "answer links navigate to System › Processes", await until(p, "location.hash === '#/system/processes'"));
    await go(p, "#/assistant"); await until(p, "document.querySelector('.as-msg')");
    check("assistant", "conversation survives screen changes", await ev(p, "document.querySelectorAll('.as-msg').length > 4"));
    // composer
    await ev(p, "document.querySelector('#as-q').focus()"); await p.type("Kullanılmayan geliştirme servislerini göster"); await press(p, "Enter");
    check("assistant", "Enter in the composer asks", await until(p, "window.__sas.messages().at(-1).intent === 'unusedServices'"));
    check("assistant", "no external network requests (no AI provider is called)", !p.external.length, p.external.join(" "));
    await p.shot("prod-assistant");
    check("assistant", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 6. Settings + persistence + validation ──
  if (run("settings")) {
    const p = await newPage(); await p.goto(url("#/settings"), { settle: 300 }); await ev(p, "localStorage.clear()"); await p.goto(url("#/settings", "", false), { settle: 400 });
    await until(p, "document.querySelector('[data-seg=lang]')");
    await ev(p, "document.querySelector('[data-seg=lang] [data-v=en]').click()");
    check("settings", "language switch applies immediately", await until(p, "document.documentElement.lang === 'en' && /Settings/.test(document.querySelector('main h1').textContent)"));
    await ev(p, "document.querySelector('[data-seg=lang] [data-v=tr]').click()");
    await go(p, "#/settings/appearance"); await until(p, "document.querySelector('[data-seg=theme]')");
    for (const [seg, v, attr, want] of [["theme", "light", "theme", "light"], ["density", "compact", "density", "compact"], ["accent", "graphite", "accent", "graphite"], ["motion", "reduced", "motion", "reduced"]]) {
      await ev(p, `document.querySelector('[data-seg=${seg}] [data-v=${v}]').click()`);
      check("settings", `${seg} → ${v} applied`, await until(p, `document.documentElement.dataset.${attr} === '${want}'`));
    }
    await ev(p, "document.querySelector('[data-seg=textScale] [data-v=\"110\"]').click()");
    check("settings", "text size 110% scales the UI", await until(p, "getComputedStyle(document.documentElement).getPropertyValue('--ui-scale').trim() === '1.1'"));
    await ev(p, "document.querySelector('[data-sw=glass]').click()");
    check("settings", "glass off removes backdrop blur from the Dock", await until(p, "getComputedStyle(document.querySelector('.dock')).backdropFilter === 'none'"));
    await go(p, "#/settings/dock"); await until(p, "document.querySelector('[data-seg=dockPos]')");
    await ev(p, "document.querySelector('[data-seg=dockPos] [data-v=left]').click()");
    check("settings", "Dock left applied", await until(p, "document.documentElement.dataset.dock === 'left'"));
    const first = await ev(p, "JSON.parse(localStorage.getItem('s-experience-v1')).dock.order[0]");
    await ev(p, "document.querySelector('[data-down]').click()");
    check("settings", "Dock order changes and is stored", await until(p, `JSON.parse(localStorage.getItem('s-experience-v1')).dock.order[1] === '${first}'`));
    await go(p, "#/settings/island"); await until(p, "document.querySelector('[data-seg=islSize]')");
    await ev(p, "document.querySelector('[data-seg=islSize] [data-v=l]').click()"); await ev(p, "document.querySelector('[data-seg=islExpand] [data-v=hover]').click()");
    check("settings", "Island size applied to the prototype capsule", await until(p, "document.documentElement.dataset.islandSize === 'l'"));
    check("settings", "native Island options are marked as future", await ev(p, "document.querySelectorAll('.se-future').length >= 4"));
    await go(p, "#/focus"); await until(p, "document.querySelector('[data-preset]')"); await ev(p, "document.querySelector('[data-preset=\"50/10\"]').click()");
    // reload WITHOUT ?fresh: everything persists
    await p.goto(url("#/settings/island", "", false), { settle: 600 });
    const st = await ev(p, "({ theme: document.documentElement.dataset.theme, density: document.documentElement.dataset.density, dock: document.documentElement.dataset.dock, motion: document.documentElement.dataset.motion, island: document.documentElement.dataset.islandSize, preset: JSON.parse(localStorage.getItem('s-experience-v1')).prefs.focus.preset, expand: JSON.parse(localStorage.getItem('s-experience-v1')).prefs.island.expand, order1: JSON.parse(localStorage.getItem('s-experience-v1')).dock.order[1] })");
    check("settings", "theme, density, Dock side/order, reduced motion, Island and Focus prefs persist after reload", st.theme === "light" && st.density === "compact" && st.dock === "left" && st.motion === "reduced" && st.island === "l" && st.preset === "50/10" && st.expand === "hover" && st.order1 === first, JSON.stringify(st));
    check("settings", "stored record is versioned (schema 2) and holds no secrets", await ev(p, "(() => { const r = JSON.parse(localStorage.getItem('s-experience-v1')); return r.schema === 2 && !/(api.?key|token|password|secret)/i.test(JSON.stringify(r)); })()"));
    // left dock at 1280x720 → overflow menu
    await p.setViewport(1280, 720, 1); await sleep(400);
    check("settings", "left Dock at 720 px height overflows into a More menu", await until(p, "!!document.querySelector('.dock [data-id=more]')"));
    await ev(p, "document.querySelector('.dock [data-id=more]').click()");
    check("settings", "More menu lists the overflowed modules", await until(p, "document.querySelectorAll('.cmenu [role=menuitem]').length >= 1")); await press(p, "Escape");
    await p.setViewport(1920, 1080, 1);
    // reset to defaults
    await go(p, "#/settings"); await until(p, "document.querySelector('[data-resetall]')");
    await ev(p, "document.querySelector('[data-resetall]').click()"); await until(p, "document.querySelector('.dlg [data-r=\"1\"]')"); await ev(p, "document.querySelector('.dlg [data-r=\"1\"]').click()");
    check("settings", "reset restores defaults", await until(p, "document.documentElement.dataset.dock === 'bottom' && document.documentElement.dataset.density === 'comfortable' && !document.documentElement.dataset.motion"));
    // keyboard shortcuts: conflict detection + custom chord works
    await go(p, "#/settings/keyboard"); await until(p, "document.querySelector('[data-key=timeline]')");
    await ev(p, "(() => { const i = document.querySelector('[data-key=automations]'); i.value = 'S'; i.dispatchEvent(new Event('input', { bubbles: true })); })()");
    check("settings", "conflicting module shortcut is detected", await until(p, "document.querySelector('.se-conflict') && document.querySelectorAll('tr.is-conflict').length === 2"));
    await ev(p, "document.querySelector('[data-resetkeys]').click()");
    check("settings", "restore shortcuts clears the conflict", await until(p, "!document.querySelector('.se-conflict')"));
    await ev(p, "(() => { const i = document.querySelector('[data-key=timeline]'); i.value = 'Y'; i.dispatchEvent(new Event('input', { bubbles: true })); })()");
    await go(p, "#/home"); await until(p, "document.querySelector('.home')"); await ev(p, "document.activeElement?.blur()"); await chord(p, "y");
    check("settings", "custom G-chord (G Y) opens Timeline", await until(p, "location.hash.startsWith('#/timeline')"));
    await go(p, "#/settings/keyboard"); await until(p, "document.querySelector('[data-seg=cmdKey]')"); await ev(p, "document.querySelector('[data-seg=cmdKey] [data-v=\"Ctrl+Space\"]').click()");
    await ev(p, "document.activeElement?.blur()"); await p.key(" ", { key: " ", code: "Space", keyCode: 32, modifiers: MOD.Ctrl });
    check("settings", "S Command shortcut can be changed (Ctrl+Space)", await until(p, "!!document.querySelector('.cmd-scrim')")); await press(p, "Escape");
    // providers + privacy defaults
    await go(p, "#/settings/providers"); await until(p, "document.querySelector('.se-prov')");
    check("settings", "providers: not connected / unavailable, no key input, connect disabled", await ev(p, "document.querySelectorAll('.se-prov').length === 6 && !document.querySelector('input[type=password]') && [...document.querySelectorAll('.se-prov button')].every(b => b.disabled) && /Bağlı değil|Not connected/.test(document.querySelector('.se-provs').textContent)"));
    await go(p, "#/settings/privacy"); await until(p, "document.querySelector('[data-sw=\"privacy.telemetry\"]')");
    check("settings", "telemetry off by default; risky-action confirmation locked on", await ev(p, "!document.querySelector('[data-sw=\"privacy.telemetry\"]').checked && document.querySelector('[data-sw=confirmRisky]').checked && document.querySelector('[data-sw=confirmRisky]').disabled"));
    check("settings", "activity tracking defaults to off", await ev(p, "document.querySelector('[data-seg=activity] [aria-checked=true]').dataset.v === 'off'"));
    // corrupt + invalid + old records: the app still opens
    await ev(p, "localStorage.setItem('s-experience-v1', '{not json')"); await p.goto(url("#/settings", "", false), { settle: 600 });
    check("settings", "corrupt record: app opens with defaults and says so", await until(p, "document.querySelector('.se-status--warn') && /Bozuk|Corrupt/.test(document.querySelector('.se-status').textContent) && document.documentElement.dataset.density === 'comfortable'"));
    await ev(p, "localStorage.setItem('s-experience-v1', JSON.stringify({ schema: 2, theme: 'neon', lang: 'tr', prefs: { density: 'huge', textScale: 300, island: { size: 'xl' }, keys: { go: { timeline: '<script>' } } }, dock: { order: 'x', pinned: [] } }))"); await p.goto(url("#/settings", "", false), { settle: 600 });
    check("settings", "invalid fields are repaired field by field", await until(p, "document.querySelector('.se-status--warn') && document.documentElement.dataset.density === 'comfortable' && document.documentElement.dataset.islandSize === 'm' && !document.documentElement.dataset.theme && getComputedStyle(document.documentElement).getPropertyValue('--ui-scale').trim() === '1'"));
    await ev(p, "localStorage.setItem('s-experience-v1', JSON.stringify({ theme: 'dark', lang: 'en', motion: 'system', homeState: 'study', dock: { position: 'bottom', compact: false, autoHideInFocus: true, order: ['home','projects','workspaces','system','storage','ai','knowledge','atlas','command'], pinned: ['home','projects','system','command'] }, dockV2: true, favorites: ['s'] }))"); await p.goto(url("#/settings", "", false), { settle: 600 });
    check("settings", "Phase 01B.2 record migrates: settings kept, new modules added once", await until(p, "document.documentElement.dataset.theme === 'dark' && document.documentElement.lang === 'en' && !!document.querySelector('.dock__item[data-id=automations]') && !document.querySelector('.dock__item[data-id=storage]') && /migrated/.test(document.querySelector('.se-status').textContent)"));
    // start screen
    await ev(p, "localStorage.clear()"); await p.goto(url("#/settings", "", false), { settle: 400 }); await until(p, "document.querySelector('#startScreen')");
    await ev(p, "(() => { const s = document.querySelector('#startScreen'); s.value = 'timeline'; s.dispatchEvent(new Event('change', { bubbles: true })); })()");
    await p.goto(`${BASE}?n=${++nav}`, { settle: 800 });
    check("settings", "start screen preference applies when S opens without a route", await until(p, "location.hash === '#/timeline'"));
    await ev(p, "localStorage.clear()");
    await p.goto(url("#/settings/performance"), { settle: 400 });
    await ev(p, "document.querySelector('[data-seg=profile] [data-v=low]').click()");
    check("settings", "Low-resource profile sets 1× render scale, low 3D quality, effects off", await until(p, "(() => { const r = JSON.parse(localStorage.getItem('s-experience-v1')).prefs.perf; return r.renderScale === 1 && r.quality === 'low' && !r.effects && document.documentElement.dataset.effects === 'false'; })()"));
    await p.shot("prod-settings");
    await ev(p, "localStorage.clear()");
    check("settings", "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
  }

  // ── 7. 3D lifecycle regression + reduced motion ──
  if (run("lifecycle")) {
    const p = await newPage(); await p.goto(url("#/system/hardware"), { settle: 400 });
    check("3d", "System hardware scene renders", await until(p, "window.__s3d && window.__s3d.stats().frames > 0", 15000));
    for (const h of ["#/automations", "#/timeline", "#/focus", "#/assistant", "#/settings"]) {
      await go(p, h); await until(p, "document.querySelector('main h1')", 8000);
      check("3d", `${h}: no WebGL canvas left running`, await until(p, "document.querySelectorAll('canvas').length === 0", 6000));
    }
    await go(p, "#/ai/office"); check("3d", "AI office scene still mounts after productivity screens", await until(p, "window.__s3d && window.__s3d.stats().scene === 'office' && window.__s3d.stats().frames > 0", 15000)); p.close();
    const r = await newPage(1920, 1080, 1, [{ name: "prefers-reduced-motion", value: "reduce" }]); await r.goto(url("#/focus"), { settle: 400 });
    await until(r, "document.querySelector('[data-amb=space]')"); await ev(r, "document.querySelector('[data-amb=space]').click()");
    check("reduced-motion", "Focus atmosphere does not animate", await until(r, "getComputedStyle(document.querySelector('.fo-atm i')).animationName === 'none'"));
    await go(r, "#/automations"); await until(r, "document.querySelector('.au-node')");
    check("reduced-motion", "Automations renders (no motion required)", await ev(r, "document.querySelectorAll('.au-node').length > 3")); r.close();
  }

  // ── 8. layouts, themes, languages ──
  if (run("layout")) {
    const SCREENS = [["automations", "#/automations"], ["timeline", "#/timeline/week"], ["focus", "#/focus"], ["assistant", "#/assistant"], ["settings", "#/settings/dock"]];
    for (const m of [{ id: "1280", w: 1280, h: 720 }, { id: "1920", w: 1920, h: 1080 }, { id: "2560", w: 2560, h: 1440 }, { id: "125", w: 1536, h: 864, dpr: 1.25 }, { id: "150", w: 1280, h: 720, dpr: 1.5 }]) {
      const p = await newPage(m.w, m.h, m.dpr ?? 1);
      for (const [name, hash] of SCREENS) {
        await p.goto(url(hash), { settle: 300 }); await until(p, "document.querySelector('main h1')", 8000); await sleep(250);
        const o = await ev(p, "(() => { const sw = document.documentElement.scrollWidth, cw = document.documentElement.clientWidth; const clipped = [...document.querySelectorAll('main h1, .btn, .seg button, .in-tab, .se-navitem')].filter(e => e.offsetParent && !e.classList.contains('sr-only') && e.scrollWidth > e.clientWidth + 2).length; return { overflow: sw > cw + 1, clipped }; })()");
        check(`layout ${m.id}`, `${name}: no horizontal overflow, no clipped controls`, !o.overflow && o.clipped === 0, JSON.stringify(o));
        if (m.id === "1280" || m.id === "2560" || m.id === "150") await p.shot(`prod-${m.id}-${name}`);
      }
      check(`layout ${m.id}`, "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
    }
    for (const theme of ["light", "dark"]) for (const lang of ["en", "tr"]) {
      const p = await newPage();
      for (const [name, hash] of SCREENS) { await p.goto(url(hash, `&theme=${theme}&lang=${lang}`), { settle: 300 }); await until(p, "document.querySelector('main h1')", 8000); await sleep(200); await p.shot(`prod-${theme}-${lang}-${name}`); }
      const miss = await ev(p, "window.__sqa.missing()"); check(`theme/lang ${theme}-${lang}`, "no missing i18n keys at runtime", !miss.length, miss.join(","));
      const par = await ev(p, "window.__sqa.parity()"); check(`theme/lang ${theme}-${lang}`, "TR/EN parity after loading all screens", !par.onlyTr.length && !par.onlyEn.length, JSON.stringify(par).slice(0, 300));
      check(`theme/lang ${theme}-${lang}`, "no console errors", !p.errors.length, p.errors.join(" | ")); p.close();
    }
    // keyboard: Tab reaches an automation node; settings segments follow arrows
    const k = await newPage(); await k.goto(url("#/automations"), { settle: 300 }); await until(k, "document.querySelector('.au-node')");
    let reached = false; for (let i = 0; i < 60 && !reached; i++) { await press(k, "Tab"); reached = await ev(k, "document.activeElement?.classList.contains('au-node')"); }
    check("keyboard", "Tab reaches canvas nodes", reached);
    await k.goto(url("#/settings/appearance"), { settle: 300 }); await until(k, "document.querySelector('[data-seg=density]')");
    await ev(k, "document.querySelector('[data-seg=density] [aria-checked=true]').focus()"); await press(k, "ArrowRight");
    check("keyboard", "arrow keys change a settings segment and keep focus", await until(k, "document.documentElement.dataset.density === 'spacious' && document.activeElement?.dataset.v === 'spacious'"));
    check("keyboard", "visible focus ring on segments", await ev(k, "getComputedStyle(document.activeElement).outlineStyle !== 'none' || getComputedStyle(document.activeElement).boxShadow !== 'none'")); k.close();
  }
} finally { await edge.close(); }
results.finishedAt = new Date().toISOString();
results.summary = { total: results.checks.length, failed: failures };
writeFileSync(join(shots, "qa-prod-results.json"), JSON.stringify(results, null, 2));
console.log(`QA-prod: ${results.checks.length - failures}/${results.checks.length} passed · ${results.screenshots.length} screenshots`);
process.exit(failures ? 1 : 0);
