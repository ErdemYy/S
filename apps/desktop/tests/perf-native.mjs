// Phase 02E — native performance of the REAL release S.exe (PERFORMANCE_BUDGET PB-01…PB-06, PB-11).
// CPU: process-tree CPU time delta (Win32_Process Kernel+User) / wall time / logical cores (= Task Manager %).
// RAM: Private Working Set, sum over S.exe + all msedgewebview2 children (PERFORMANCE_BUDGET §3).
// GPU: Windows "GPU Engine" counters (Utilization Percentage) of the tree's PIDs, max engine per sample.
// Frame times: requestAnimationFrame deltas inside the WebView while the 3D scene is being orbited.
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { cpus } from "node:os";
import { launch, waitTitle, attach, tree, alive, sleep, ps, mb, ROOT } from "./native.mjs";

const OUT = join(ROOT, "apps", "desktop", "tests", "out"); mkdirSync(OUT, { recursive: true });
const PORT = 9246; const CORES = cpus().length;
const R = { when: new Date().toISOString(), build: "release (LTO, strip)", cores: CORES, method: "see header" };
const log = (k, v) => { R[k] = v; console.log(k.padEnd(28), typeof v === "object" ? JSON.stringify(v) : v); };
const invoke = (p, c, a = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(c)}, ${JSON.stringify(a)})`, true);
const until = async (p, expr, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr)) return true; } catch { /* busy */ } await sleep(60); } return false; };

// GPU: Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine (class names are not localised; the
// "\GPU Engine" counter path is, on this Turkish Windows). Per sample: busiest engine summed over the tree's PIDs.
function gpuSample(pids, seconds) {
  const rx = pids.map((p) => `pid_${p}_`).join("|");
  const out = ps(`$r = @(); for ($i = 0; $i -le ${seconds}; $i++) { $g = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine | Where-Object { $_.Name -match '${rx}' } | Group-Object { ($_.Name -split '_eng_')[1] } | ForEach-Object { ($_.Group | Measure-Object UtilizationPercentage -Sum).Sum } | Measure-Object -Maximum; if ($i -gt 0) { $r += [double]$g.Maximum }; Start-Sleep -Milliseconds 1000 }; $r -join ' '`);
  const v = out.split(/\s+/).filter(Boolean).map(Number); return { avgPct: +(v.reduce((a, b) => a + b, 0) / (v.length || 1)).toFixed(1), maxPct: Math.max(0, ...v), samples: v.length };
}
async function window_(pid, seconds) {
  const a = tree(pid); const t0 = performance.now(); await sleep(seconds * 1000); const b = tree(pid); const dt = (performance.now() - t0) / 1000;
  const cpu = b.reduce((s, p) => s + p.cpu100ns, 0) - a.filter((p) => b.some((x) => x.pid === p.pid)).reduce((s, p) => s + p.cpu100ns, 0);
  return { cpuPct: +((cpu / 1e7 / dt / CORES) * 100).toFixed(3), privMB: mb(b.reduce((s, p) => s + p.priv, 0)), procs: b.length, byName: Object.entries(b.reduce((m, p) => { m[p.name] = (m[p.name] || 0) + p.priv; return m; }, {})).map(([n, v]) => `${n} ${mb(v)}`).join(", ") };
}

// ── PB-01 start-up (5 process starts; OS file cache warm — not a post-reboot cold start) ──
const starts = [];
for (let i = 0; i < 5; i++) {
  const t = performance.now(); const { pid } = launch({ debugPort: PORT });
  let win = 0; while (!win) { const h = ps(`(Get-Process -Id ${pid} -ErrorAction SilentlyContinue).MainWindowHandle`); if (h && h !== "0") win = performance.now() - t; else await sleep(10); }
  const w = await waitTitle(pid, "S · ", 20000); const first = performance.now() - t;
  const p = await attach(PORT); await until(p, "!!document.querySelector('.home')");
  const nav = await p.eval("(() => { const n = performance.getEntriesByType('navigation')[0]; return { domContentLoaded: Math.round(n.domContentLoadedEventEnd), load: Math.round(n.loadEventEnd) }; })()");
  starts.push({ windowMs: Math.round(win), firstScreenMs: Math.round(first), ...nav });
  const pids = tree(pid).map((x) => x.pid); p.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {}); p.close();
  for (let k = 0; k < 40 && alive(pids).length; k++) await sleep(100); await sleep(400); void w;
}
const med = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
log("PB-01 start (5 runs)", { runs: starts, medianFirstScreenMs: med(starts.map((s) => s.firstScreenMs)), medianWindowMs: med(starts.map((s) => s.windowMs)) });

// ── main session ──
const { pid } = launch({ debugPort: PORT }); await waitTitle(pid); let page = await attach(PORT);
await until(page, "!!document.querySelector('.home')");
log("webgl renderer", await page.eval("(() => { const c = document.createElement('canvas').getContext('webgl2'); const e = c.getExtension('WEBGL_debug_renderer_info'); return c.getParameter(e.UNMASKED_RENDERER_WEBGL); })()"));
await sleep(10000);
log("PB-03/05 Home idle 120 s", await window_(pid, 120));
log("GPU Home idle (10 s)", gpuSample(tree(pid).map((x) => x.pid), 10));

// 3D scenes
const scenes = [["Workspaces 3D", "#/workspaces/development", "room:development"], ["System 3D", "#/system/hardware", "hardware"], ["AI Center 3D", "#/ai/office", "office"]];
const s3 = {};
for (const [name, hash, scene] of scenes) {
  const t = performance.now(); await page.eval(`location.hash = ${JSON.stringify(hash)}`);
  await until(page, `window.__s3d && window.__s3d.stats().scene === ${JSON.stringify(scene)} && window.__s3d.stats().frames > 0`);
  const readyMs = Math.round(performance.now() - t); await sleep(1500);
  await page.eval(`window.__orbit = new Promise((res) => { const c = document.querySelector('canvas'); const d = []; let last = performance.now(); let on = true; const f0 = window.__s3d.stats().frames;
    const tick = (n) => { d.push(n - last); last = n; if (on) requestAnimationFrame(tick); }; requestAnimationFrame(tick);
    const keys = ['ArrowRight', 'ArrowLeft', 'ArrowUp', 'ArrowDown']; let i = 0; const k = setInterval(() => c.dispatchEvent(new KeyboardEvent('keydown', { key: keys[i++ % 4], bubbles: true })), 120);
    setTimeout(() => { on = false; clearInterval(k); const x = d.slice(3).sort((a, b) => a - b); const q = (p) => +x[Math.min(x.length - 1, Math.floor(p * x.length))].toFixed(2);
      res({ fps: +(1000 / (x.reduce((a, b) => a + b, 0) / x.length)).toFixed(0), p50: q(.5), p95: q(.95), p99: q(.99), over50: x.filter((v) => v > 50).length, sceneFrames: window.__s3d.stats().frames - f0 }); }, 4500); }); true`);
  const gpuBusy = gpuSample(tree(pid).map((x) => x.pid), 3);
  const fr = await page.eval("window.__orbit", true);
  const st = await page.eval("window.__s3d.stats()"); const f1 = st.frames; await sleep(6000); const idleRenders = (await page.eval("window.__s3d.stats().frames")) - f1;
  const idle = await window_(pid, 6);
  s3[name] = { readyMs, ...fr, drawCalls: st.drawCalls, triangles: st.triangles, idleRenders6s: idleRenders, idleCpuPct: idle.cpuPct, privMB: idle.privMB, gpuDuringOrbit: gpuBusy };
}
log("PB-11 3D scenes", s3);

// scene switching: resource clean-up
const cyc = [];
for (let c = 0; c < 6; c++) {
  for (const [, hash, scene] of scenes) { await page.eval(`location.hash = ${JSON.stringify(hash)}`); await until(page, `window.__s3d && window.__s3d.stats().scene === ${JSON.stringify(scene)} && window.__s3d.stats().frames > 0 && document.querySelectorAll('canvas').length === 1`); await sleep(150); }
  await page.eval("location.hash = '#/home'"); await until(page, "!!document.querySelector('.home') && !document.querySelector('canvas')"); await sleep(400);
  await page.send("HeapProfiler.collectGarbage").catch(() => {});
  const hu = await page.send("Runtime.getHeapUsage");
  cyc.push({ cycle: c + 1, heapMB: mb(hu.usedSize), domNodes: await page.eval("document.getElementsByTagName('*').length"), canvases: await page.eval("document.querySelectorAll('canvas').length"), treeMB: mb(tree(pid).reduce((s, p) => s + p.priv, 0)) });
}
log("3D scene cycling (×6, back on Home)", cyc);
await sleep(8000);
log("Home idle after 3D cycling 60 s", await window_(pid, 60));

// Focus running
await page.eval("location.hash = '#/focus'"); await until(page, "!!document.querySelector('.fo-ctl')");
await page.eval("window.__sqa.focus.reset(); window.__sqa.focus.start({ preset: '25/5' })"); await sleep(2000);
log("Focus running 20 s", { ...(await window_(pid, 20)), gpu: gpuSample(tree(pid).map((x) => x.pid), 5) });

// minimised (on Workspaces 3D, Focus still running)
await page.eval("location.hash = '#/workspaces/development'"); await until(page, "window.__s3d && window.__s3d.stats().frames > 0"); await sleep(1500);
await invoke(page, "plugin:window|minimize", { label: "main" }); await sleep(3000);
const f0 = await page.eval("window.__s3d.stats().frames");
const minimised = await window_(pid, 30);
log("PB-04 minimised 30 s (3D + Focus)", { ...minimised, renders: (await page.eval("window.__s3d.stats().frames")) - f0, gpu: gpuSample(tree(pid).map((x) => x.pid), 5) });
await page.eval("window.__sqa.focus.reset()");

// tray (WebView destroyed)
await invoke(page, "app_close_main", { action: "tray", remember: false }).catch(() => {}); page.close(); await sleep(5000);
log("PB-04/06 tray 60 s", await window_(pid, 60));

// PB-02 warm show from tray (second launch → single instance → show_main → first screen)
const t = performance.now(); launch({}); await waitTitle(pid, "S · ", 15000);
log("PB-02 tray → window (incl. 2nd process start)", { ms: Math.round(performance.now() - t) });
page = await attach(PORT); await until(page, "!!window.__sqa");
const all = tree(pid).map((x) => x.pid);
page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {}); page.close();
let left = all; for (let i = 0; i < 40 && left.length; i++) { await sleep(150); left = alive(all); }
log("exit: processes left", { before: all.length, after: left.length });
log("exe size MB", +(ps(`(Get-Item '${join(ROOT, "target", "release", "S.exe")}').Length`) / 1048576).toFixed(2));
writeFileSync(join(OUT, "perf-native.json"), JSON.stringify(R, null, 2));
