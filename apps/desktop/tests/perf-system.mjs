// Phase 03 — real native performance of the System Engine (release S.exe, WebView2, real hardware).
// CPU = process-tree CPU time delta / wall time / logical CPUs. Memory per process: private working set
// (Task Manager "Memory"), working set and commit (private bytes) — so a trimmed working set in the tray is
// not mistaken for freed memory. The user's S database is backed up and restored.
import { copyFileSync, existsSync, mkdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { cpus } from "node:os";
import { launch, waitTitle, attach, alive, sleep, ps, ROOT } from "./native.mjs";

const CORES = cpus().length; const PORT = 9245;
const APPDATA = join(process.env.APPDATA, "app.s.desktop");
const OUT = join(ROOT, "apps", "desktop", "tests", "out"); const BK = join(OUT, "db-backup-perf"); mkdirSync(BK, { recursive: true });
const DBF = ["s.db", "s.db-wal", "s.db-shm"];
const RES = {}; const log = (k, v) => { RES[k] = v; console.log(k, JSON.stringify(v)); };
const until = async (p, expr, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${JSON.stringify(h)}`);
const mb = (b) => Math.round((b / 1048576) * 10) / 10;

/** S tree with per-process CPU time, private WS, WS and commit. */
function procs(root) {
  const out = ps(`$all = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,KernelModeTime,UserModeTime,WorkingSetSize,PrivatePageCount;
$ids = New-Object System.Collections.Generic.HashSet[int]; [void]$ids.Add(${root}); $c = $true
while ($c) { $c = $false; foreach ($p in $all) { if ($ids.Contains([int]$p.ParentProcessId) -and -not $ids.Contains([int]$p.ProcessId)) { [void]$ids.Add([int]$p.ProcessId); $c = $true } } }
$perf = @{}; Get-CimInstance Win32_PerfRawData_PerfProc_Process | ForEach-Object { $perf[[int]$_.IDProcess] = $_.WorkingSetPrivate }
$all | Where-Object { $ids.Contains([int]$_.ProcessId) } | ForEach-Object { [pscustomobject]@{ pid = [int]$_.ProcessId; name = $_.Name; cpu = [int64]$_.KernelModeTime + [int64]$_.UserModeTime; pws = [int64]$perf[[int]$_.ProcessId]; ws = [int64]$_.WorkingSetSize; commit = [int64]$_.PrivatePageCount } } | ConvertTo-Json -Compress`);
  if (!out) return []; const j = JSON.parse(out); return Array.isArray(j) ? j : [j];
}
async function measure(root, seconds) {
  const a = procs(root); const t0 = performance.now(); await sleep(seconds * 1000); const b = procs(root); const dt = (performance.now() - t0) / 1000;
  const cpuOf = (pred) => { const bs = b.filter(pred); return (bs.reduce((s, p) => s + p.cpu, 0) - a.filter((p) => bs.some((x) => x.pid === p.pid)).reduce((s, p) => s + p.cpu, 0)) / 1e7 / dt / CORES * 100; };
  const s = b.find((p) => p.pid === root) ?? { pws: 0, ws: 0, commit: 0 };
  const wv = b.filter((p) => p.pid !== root);
  return {
    seconds, cpuTreePct: +cpuOf(() => true).toFixed(3), cpuSexePct: +cpuOf((p) => p.pid === root).toFixed(3),
    privWsTreeMB: mb(b.reduce((q, p) => q + p.pws, 0)), sExe: { privWsMB: mb(s.pws), wsMB: mb(s.ws), commitMB: mb(s.commit) },
    webview: { procs: wv.length, privWsMB: mb(wv.reduce((q, p) => q + p.pws, 0)), commitMB: mb(wv.reduce((q, p) => q + p.commit, 0)) },
  };
}
const status = (p) => p.eval(`window.__TAURI_INTERNALS__.invoke("system_get_status")`, true);
const setSys = (p, patch) => p.eval(`(async () => { const st = await window.__TAURI_INTERNALS__.invoke("settings_get"); const d = st.document; Object.assign(d.prefs.system, ${JSON.stringify(patch)}); await window.__TAURI_INTERNALS__.invoke("settings_set", { document: d }); return true; })()`, true);

for (const f of DBF) { rmSync(join(BK, f), { force: true }); if (existsSync(join(APPDATA, f))) copyFileSync(join(APPDATA, f), join(BK, f)); }
const hadDb = existsSync(join(BK, "s.db"));
for (const f of DBF) rmSync(join(APPDATA, f), { force: true });
let pid = 0, page = null;
try {
  // ── warm start (5 runs; OS cache warm — not a post-reboot cold start) ──
  const starts = [];
  for (let i = 0; i < 5; i++) {
    const t = performance.now(); const r = launch({ debugPort: PORT });
    await waitTitle(r.pid, "S · ", 20000); const first = performance.now() - t;
    const p = await attach(PORT); await until(p, "!!document.querySelector('#home-sys')");
    starts.push(Math.round(first));
    const pids = procs(r.pid).map((x) => x.pid); p.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {}); p.close();
    for (let k = 0; k < 40 && alive(pids).length; k++) await sleep(100); await sleep(400);
  }
  log("start warm first screen ms (5 runs)", { runs: starts, median: [...starts].sort((a, b) => a - b)[2] });

  ({ pid } = launch({ debugPort: PORT })); await waitTitle(pid); page = await attach(PORT);
  await until(page, "!!document.querySelector('#home-sys')"); await sleep(10_000);
  log("Home idle, live telemetry (120 s)", await measure(pid, 120));
  log("engine on Home", await status(page));

  await go(page, "#/system/hardware"); await until(page, "!!document.querySelector('.hwlab canvas')"); await sleep(5000);
  const f0 = await page.eval("window.__s3d ? window.__s3d.stats().frames : -1");
  log("System Hardware (3D idle + 1 s telemetry, 60 s)", await measure(pid, 60));
  const f1 = await page.eval("window.__s3d ? window.__s3d.stats().frames : -1");
  log("3D frames rendered while idle during those 60 s (labels/datasheet update only)", f1 - f0);
  log("engine on System", await status(page));

  await go(page, "#/system/processes"); await until(page, "document.querySelectorAll('.procview tbody tr').length > 5"); await sleep(5000);
  log("Processes view (2 s list, 60 s)", await measure(pid, 60));
  await go(page, "#/system/network"); await sleep(3000);
  log("Network view (60 s)", await measure(pid, 60));

  await go(page, "#/projects"); await sleep(3000);
  log("no UI subscriber, history baseline 5 s (60 s)", await measure(pid, 60));
  await setSys(page, { history: false, alerts: false }); await sleep(2000);
  log("history + alerts off, no UI subscriber (60 s)", await measure(pid, 60));
  log("engine idle", await status(page));
  await setSys(page, { history: true, alerts: true });

  await go(page, "#/home"); await setSys(page, { enabled: false }); await sleep(3000);
  log("telemetry off, Home (60 s)", await measure(pid, 60));
  await setSys(page, { enabled: true }); await sleep(2000);

  // minimised on System hardware: UI sampling + 3D paused
  await go(page, "#/system/hardware"); await until(page, "!!document.querySelector('.hwlab canvas')"); await sleep(3000);
  const hw = ps(`(Get-Process -Id ${pid}).MainWindowHandle`);
  await page.eval(`document.querySelector('[data-win=min]').click()`); await sleep(2000);
  const g0 = await page.eval("window.__s3d ? window.__s3d.stats().frames : -1");
  log("minimised on System (30 s)", await measure(pid, 30));
  log("3D frames while minimised", (await page.eval("window.__s3d ? window.__s3d.stats().frames : -1")) - g0);
  ps(`Add-Type -Namespace S -Name R -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);'; [void][S.R]::ShowWindow([IntPtr]${hw}, 9)`); await sleep(1500);

  // React mount/unmount cycles: heap, DOM, canvases, S.exe handles/threads
  const snap = async () => ({ heapMB: mb(await page.eval("performance.memory ? performance.memory.usedJSHeapSize : 0")), dom: await page.eval("document.getElementsByTagName('*').length"), canvases: await page.eval("document.querySelectorAll('canvas').length"), sExe: JSON.parse(ps(`Get-Process -Id ${pid} | Select-Object HandleCount, @{n='Threads';e={$_.Threads.Count}} | ConvertTo-Json -Compress`)) });
  await go(page, "#/projects"); await sleep(2000); const c0 = await snap();
  for (let i = 0; i < 10; i++) { await go(page, "#/system/hardware"); await until(page, "!!document.querySelector('.hwlab canvas')"); await sleep(600); await go(page, "#/system/processes"); await sleep(800); await go(page, "#/projects"); await sleep(400); }
  await sleep(3000); const c1 = await snap();
  log("10 System mount/unmount cycles", { before: c0, after: c1, subsAfter: (await status(page)).subscriptions });

  // long run on Home (history on): growth of S.exe memory and database
  await go(page, "#/home"); await sleep(5000);
  const l0 = procs(pid).find((p) => p.pid === pid); const db0 = statSync(join(APPDATA, "s.db")).size + (existsSync(join(APPDATA, "s.db-wal")) ? statSync(join(APPDATA, "s.db-wal")).size : 0);
  const long = await measure(pid, 300);
  const l1 = procs(pid).find((p) => p.pid === pid); const db1 = statSync(join(APPDATA, "s.db")).size + (existsSync(join(APPDATA, "s.db-wal")) ? statSync(join(APPDATA, "s.db-wal")).size : 0);
  log("Home 5 min (long run)", { ...long, sExeCommitDeltaMB: mb(l1.commit - l0.commit), dbBytesDelta: db1 - db0, historyRows: (await page.eval(`window.__TAURI_INTERNALS__.invoke("system_get_history_stats")`, true)).rows });

  // tray (WebView destroyed), background sampling off (default) then on
  await page.eval(`window.__TAURI_INTERNALS__.invoke("app_close_main", { action: "tray", remember: false })`, true).catch(() => {}); page.close(); page = null;
  await sleep(4000);
  log("tray, background off (60 s)", await measure(pid, 60));
} catch (e) {
  log("aborted", String(e.stack ?? e).split("\n").slice(0, 3).join(" | "));
} finally {
  if (pid) { try { const pids = procs(pid).map((x) => x.pid); ps(`Stop-Process -Id ${pid} -ErrorAction SilentlyContinue`); for (let k = 0; k < 40 && alive(pids).length; k++) await sleep(100); } catch { /* ignore */ } }
  await sleep(500);
  for (const f of DBF) rmSync(join(APPDATA, f), { force: true });
  if (hadDb) for (const f of DBF) if (existsSync(join(BK, f))) copyFileSync(join(BK, f), join(APPDATA, f));
  writeFileSync(join(OUT, "perf-system.json"), JSON.stringify(RES, null, 2));
  console.log(hadDb ? "user database restored" : "test database removed");
}
