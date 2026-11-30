// Phase 01C/D — real-GPU measurements of the browser prototype (headless Edge, ANGLE/D3D11 = hardware GPU).
// Not a native measurement: the numbers describe Edge + this prototype on this computer, nothing else.
// Process tree CPU/RAM: CDP SystemInfo.getProcessInfo (pids, CPU time) + `tasklist` per pid (working set; read-only).
// Usage: node tests/perf-gpu.mjs [baseUrl] → screenshots/perf-gpu.json
import { writeFileSync, mkdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage } from "../../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url)); const out = join(here, "..", "screenshots"); mkdirSync(out, { recursive: true });
const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const R = { base: BASE, at: new Date().toISOString(), method: "headless Edge, --use-angle=d3d11 (hardware), 1920×1080 @1, dev server (unminified)", screens: {}, transitions: {}, growth: [], idle: {} };
const q = (a, p) => { const s = [...a].sort((x, y) => x - y); return s.length ? +s[Math.min(s.length - 1, Math.floor(p * s.length))].toFixed(2) : null; };

const edge = await launchEdge({ port: 9350, gpu: "hardware" }); R.browser = edge.version.Browser;
const browserWs = new WebSocket(edge.version.webSocketDebuggerUrl); await new Promise((r) => (browserWs.onopen = r));
let bid = 0; const bpend = new Map(); browserWs.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id && bpend.has(m.id)) { bpend.get(m.id)(m.result ?? m.error); bpend.delete(m.id); } };
const bsend = (method, params = {}) => new Promise((r) => { const id = ++bid; bpend.set(id, r); browserWs.send(JSON.stringify({ id, method, params })); });
async function procTree() {
  const info = await bsend("SystemInfo.getProcessInfo"); const list = info.processInfo ?? [];
  let ws = 0; for (const p of list) { const t = spawnSync("tasklist", ["/FO", "CSV", "/NH", "/FI", `PID eq ${p.id}`], { encoding: "utf8" }).stdout; const m = /"([\d.,\s]+) K"/.exec(t); if (m) ws += parseInt(m[1].replace(/[^\d]/g, ""), 10); }
  return { processes: list.length, cpuTime: list.reduce((a, p) => a + p.cpuTime, 0), workingSetMB: Math.round(ws / 1024), types: list.map((p) => p.type).join(",") };
}
async function cpuOver(ms) { const a = await procTree(); await sleep(ms); const b = await procTree(); return { cpuPctOfOneCore: +(((b.cpuTime - a.cpuTime) / (ms / 1000)) * 100).toFixed(1), workingSetMB: b.workingSetMB, processes: b.processes }; }

const p = await openPage(edge.port); await p.setViewport(1920, 1080, 1); await p.send("Performance.enable");
const heap = async () => { await p.send("HeapProfiler.collectGarbage"); const m = (await p.send("Performance.getMetrics")).metrics; const g = (n) => m.find((x) => x.name === n)?.value; return { jsHeapMB: +(g("JSHeapUsedSize") / 1048576).toFixed(1), nodes: g("Nodes"), listeners: g("JSEventListeners") }; };
const until = async (js, ms = 20000) => { const t0 = Date.now(); while (Date.now() - t0 < ms) { try { const v = await p.eval(js); if (v) return Date.now() - t0; } catch { /* */ } await sleep(10); } return null; };

// 1. first open (cold): navigation → first contentful content
const t0 = Date.now(); await p.goto(`${BASE}?fresh#/home`, { settle: 0 });
R.firstOpen = { loadEventMs: Date.now() - t0, ...(await p.eval("(() => { const n = performance.getEntriesByType('navigation')[0]; const f = performance.getEntriesByName('first-contentful-paint')[0]; return { domContentLoaded: Math.round(n.domContentLoadedEventEnd), fcp: f ? Math.round(f.startTime) : null }; })()")) };
R.webgl = await p.eval("(() => { const c = document.createElement('canvas'); const g = c.getContext('webgl2') || c.getContext('webgl'); if (!g) return { available: false }; const d = g.getExtension('WEBGL_debug_renderer_info'); return { available: true, vendor: d ? g.getParameter(d.UNMASKED_VENDOR_WEBGL) : g.getParameter(g.VENDOR), renderer: d ? g.getParameter(d.UNMASKED_RENDERER_WEBGL) : g.getParameter(g.RENDERER), version: g.getParameter(g.VERSION) }; })()");
R.software = /swiftshader|llvmpipe|basic render|microsoft basic/i.test(R.webgl.renderer || "");
console.log("WebGL:", R.webgl.renderer, R.software ? "(SOFTWARE)" : "(hardware)");
R.idle.home = await cpuOver(5000);

// 2. per screen: time to ready, interaction frame times, idle renders
const SCREENS = [["workspaces", "#/workspaces/development", true], ["system", "#/system/hardware", true], ["ai", "#/ai/office", true], ["knowledge", "#/knowledge", false], ["atlas", "#/atlas", false], ["automations", "#/automations", false], ["timeline", "#/timeline/week", false], ["focus", "#/focus", false]];
for (const [name, hash, is3d] of SCREENS) {
  await p.eval(`location.hash = ${JSON.stringify(hash)}`);
  const ready = await until(is3d ? "window.__s3d && window.__s3d.stats().frames > 0 && document.querySelector('canvas')" : "document.querySelector('main h1') && !document.querySelector('[aria-busy=true]')");
  await sleep(400);
  const s = { readyMs: ready };
  // frame-time distribution during interaction (browser rAF deltas) + scene renders
  const rec = await p.eval(`(async () => {
    const deltas = []; let last = performance.now(); let run = true; const f0 = window.__s3d?.stats().frames ?? 0;
    const loop = (t) => { deltas.push(t - last); last = t; if (run) requestAnimationFrame(loop); }; requestAnimationFrame(loop);
    const tgt = document.querySelector('canvas') || document.querySelector('.au-canvas') || document.querySelector('.kn-svg, .at-svg') || document.querySelector('main');
    const t0 = performance.now(); let i = 0;
    while (performance.now() - t0 < 3000) {
      if (${is3d}) tgt.dispatchEvent(new KeyboardEvent('keydown', { key: i % 40 < 20 ? 'ArrowRight' : 'ArrowLeft', bubbles: true }));
      else tgt.dispatchEvent(new WheelEvent('wheel', { deltaY: i % 20 < 10 ? -60 : 60, clientX: innerWidth / 2, clientY: innerHeight / 2, bubbles: true, cancelable: true }));
      i++; await new Promise((r) => setTimeout(r, 16));
    }
    run = false; await new Promise((r) => setTimeout(r, 50));
    return { deltas: deltas.slice(2), sceneFrames: (window.__s3d?.stats().frames ?? 0) - f0 };
  })()`, true);
  const d = rec.deltas; s.interaction = { samples: d.length, fpsAvg: +(1000 / (d.reduce((a, b) => a + b, 0) / d.length)).toFixed(1), p50: q(d, 0.5), p95: q(d, 0.95), p99: q(d, 0.99), max: +Math.max(...d).toFixed(1), longFrames50ms: d.filter((x) => x > 50).length, sceneRenders: is3d ? rec.sceneFrames : null };
  if (is3d) { const st = await p.eval("window.__s3d.stats()"); s.scene = { drawCalls: st.drawCalls, triangles: st.triangles, geometries: st.geometries, textures: st.textures }; const f1 = st.frames; await sleep(3000); s.idleRenders3s = (await p.eval("window.__s3d.stats().frames")) - f1; }
  s.idle = await cpuOver(4000); s.heap = await heap();
  R.screens[name] = s; console.log(name, JSON.stringify(s));
}

// 3. transitions (5× each), incl. AI Center → Knowledge (the slow one under software WebGL)
for (const [a, b, aReady, bReady] of [["#/ai/office", "#/knowledge", "window.__s3d && window.__s3d.stats().frames > 0", "document.querySelector('.kn-svg') && !document.querySelector('canvas')"], ["#/system/hardware", "#/ai/office", "window.__s3d && window.__s3d.stats().scene === 'hardware' && window.__s3d.stats().frames > 0", "window.__s3d && window.__s3d.stats().scene === 'office' && window.__s3d.stats().frames > 0"], ["#/home", "#/automations", "document.querySelector('.home')", "document.querySelector('.au-node')"]]) {
  const times = [], longest = [];
  for (let i = 0; i < 5; i++) {
    await p.eval(`location.hash = ${JSON.stringify(a)}`); await until(aReady); await sleep(500);
    const r = await p.eval(`(async () => { let maxGap = 0, last = performance.now(), run = true; const loop = (t) => { maxGap = Math.max(maxGap, t - last); last = t; if (run) requestAnimationFrame(loop); }; requestAnimationFrame(loop);
      const t0 = performance.now(); location.hash = ${JSON.stringify(b)};
      while (!(${bReady})) await new Promise((r) => setTimeout(r, 5));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); run = false; return { ms: performance.now() - t0, maxFrameGap: maxGap }; })()`, true);
    times.push(+r.ms.toFixed(1)); longest.push(+r.maxFrameGap.toFixed(1));
  }
  R.transitions[`${a} → ${b}`] = { runsMs: times, medianMs: q(times, 0.5), maxFrameGapMs: longest }; console.log(a, "→", b, times, "gap", longest);
}

// 4. repeated scene changes: resource growth (10 cycles workspaces → system → ai)
for (let c = 0; c <= 10; c++) {
  if (c > 0) for (const [h, sc] of [["#/workspaces/development", "dev"], ["#/system/hardware", "hardware"], ["#/ai/office", "office"]]) { await p.eval(`location.hash = ${JSON.stringify(h)}`); await until(`window.__s3d && window.__s3d.stats().frames > 0 && document.querySelectorAll('canvas').length === 1`); await sleep(150); }
  if (c % 5 === 0) { await p.eval("location.hash = '#/home'"); await until("document.querySelector('.home') && !document.querySelector('canvas')"); await sleep(300); R.growth.push({ cycle: c, ...(await heap()), canvases: await p.eval("document.querySelectorAll('canvas').length"), ...(await procTree()) }); console.log("growth", JSON.stringify(R.growth.at(-1))); }
}
// 5. focus timer cost (running, visible) and hidden-tab render stop (simulated visibility)
await p.eval("location.hash = '#/focus'"); await until("document.querySelector('[data-f=start]')"); await p.eval("document.querySelector('[data-f=start]').click()");
R.idle.focusRunning = await cpuOver(5000); await p.eval("window.__sqa.focus.reset()");
await p.eval("location.hash = '#/system/hardware'"); await until("window.__s3d && window.__s3d.stats().frames > 0");
await p.eval("Object.defineProperty(document, 'hidden', { configurable: true, get: () => true }); document.dispatchEvent(new Event('visibilitychange'))");
const fh = await p.eval("window.__s3d.stats().frames"); await p.eval("document.querySelector('canvas').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))"); await sleep(1500);
R.hiddenTab = { simulated: true, rendersWhileHidden: (await p.eval("window.__s3d.stats().frames")) - fh, paused: await p.eval("window.__s3d.stats().paused") };
p.close(); browserWs.close(); await edge.close();
writeFileSync(join(out, "perf-gpu.json"), JSON.stringify(R, null, 2)); console.log("done →", join(out, "perf-gpu.json"));
