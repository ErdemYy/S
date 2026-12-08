// Phase 20A memory / CPU measurement of the whole S process tree (real release S.exe, isolated s-test-* database).
// Private working set per process kind (browser, main/Island renderer, GPU, utility) so a number can be explained.
// The debugging port is open for this run; it does not change the process model. Values are INFO, not PASS/FAIL.
// usage: node apps/desktop/tests/perf-tree.mjs [--quick]
import { mkdirSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ps, mb, ROOT, freshTestData, cleanupTestData } from "./native.mjs";

const QUICK = process.argv.includes("--quick"), PORT = 9283, IDLE = QUICK ? 15000 : 60000;
const OUT = join(ROOT, "apps", "desktop", "tests", "out"); mkdirSync(OUT, { recursive: true });
const rows = [];
const kinds = (pids) => { const o = ps(`$ids=@(${pids.join(",")}); Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { "$($_.ProcessId)|" + $(if ($_.CommandLine -match '--type=([a-z-]+)') { $Matches[1] } else { 'main' }) }`); return Object.fromEntries(o.split(/\r?\n/).map((l) => l.split("|"))); };
const snap = (pid) => { const t = tree(pid), k = kinds(t.map((p) => p.pid)), by = {}; for (const p of t) { const n = p.name === "S.exe" ? "S" : k[p.pid] === "main" ? "browser" : k[p.pid] ?? p.name; by[n] = (by[n] ?? 0) + p.priv; } return { total: mb(t.reduce((a, p) => a + p.priv, 0)), by: Object.fromEntries(Object.entries(by).map(([a, b]) => [a, mb(b)])), n: t.length, cpu: t.reduce((a, p) => a + p.cpu100ns, 0) }; };
async function measure(pid, name, ms, page) {
  const a = snap(pid), t0 = performance.now(); await sleep(ms); const b = snap(pid), dt = performance.now() - t0;
  const js = page ? await page.eval(`(() => ({ heap: Math.round((performance.memory?.usedJSHeapSize ?? 0) / 104857.6) / 10, dom: document.querySelectorAll("*").length, gl: document.querySelectorAll("canvas").length }))()`) : null;
  const r = { name, mb: b.total, by: b.by, processes: b.n, cpuPct: Math.round(((b.cpu - a.cpu) / 1e4 / dt / cpus().length) * 1e5) / 1e3, js };
  rows.push(r); console.log(`${name.padEnd(44)} ${String(r.mb).padStart(6)} MB  ${String(r.cpuPct).padStart(6)} % CPU  ${JSON.stringify(r.by)}${js ? `  heap ${js.heap} MB, DOM ${js.dom}, canvas ${js.gl}` : ""}`);
}
let pid = 0;
try {
  for (let i = 0; i < 3; i++) {
    freshTestData(); ({ pid } = launch({ debugPort: PORT })); const w = await waitTitle(pid, "S · ", 20000);
    console.log(`start ${i + 1}: first screen after ${w.ms} ms${w.bounded ? " (bounded by the watcher)" : ""}`); rows.push({ name: `start ${i + 1}`, ms: w.ms, bounded: w.bounded });
    if (i < 2) { const p = await attach(PORT); p.eval(`window.__TAURI_INTERNALS__.invoke("app_close_main", { action: "quit", remember: false })`, true).catch(() => {}); for (let k = 0; k < 40 && alive([pid]).length; k++) await sleep(250); p.close(); }
  }
  const page = await attach(PORT); await sleep(6000);
  const go = async (h) => { await page.eval(`location.hash = "#/${h}"`); await sleep(3500); };
  await measure(pid, "Home, fresh start", IDLE, page);
  for (const [n, h] of [["System hardware (3D)", "system/hardware"], ["AI Center office (3D)", "ai/office"], ["Atlas (3D)", "atlas"], ["Workspaces (3D room)", "workspaces/development"], ["Knowledge graph", "knowledge/graph"], ["Automations editor", "automations/editor"], ["Windows control audio", "control/audio"], ["Assistant", "assistant"], ["Settings", "settings/general"]]) { await go(h); await measure(pid, n, QUICK ? 4000 : 10000, page); }
  await go("home"); await measure(pid, "Home after every screen", IDLE / 2, page);
  const tour = ["system/hardware", "ai/office", "atlas", "workspaces/gaming", "workspaces/study", "storage/map", "knowledge/graph", "home"];
  for (let r = 1; r <= (QUICK ? 2 : 5); r++) { for (const h of tour) { await page.eval(`location.hash = "#/${h}"`); await sleep(1500); } await sleep(4000); await measure(pid, `Home after tour ${r}`, 4000, page); }
  await page.send("HeapProfiler.enable"); await page.send("HeapProfiler.collectGarbage"); await sleep(3000); await measure(pid, "Home after forced GC (diagnostic only)", 4000, page);
  await sleep(QUICK ? 5000 : 60000); await measure(pid, "Home, one minute later", 10000, page);
  page.eval(`window.__TAURI_INTERNALS__.invoke("app_close_main", { action: "tray", remember: false })`, true).catch(() => {}); await sleep(6000); page.close();
  await measure(pid, "tray with the Island", IDLE / 2);
} catch (e) { console.log(`ERROR ${e.message}`); process.exitCode = 1; } finally {
  const left = pid ? tree(pid).map((p) => p.pid) : [];
  if (pid) { try { ps(`Stop-Process -Id ${pid} -Force -ErrorAction SilentlyContinue; exit 0`); } catch { /* gone */ } await sleep(3000); console.log(`processes left after the test instance ended: ${alive(left).length}`); }
  writeFileSync(join(OUT, "perf-tree.json"), JSON.stringify(rows, null, 1)); cleanupTestData();
}
