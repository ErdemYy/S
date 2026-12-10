// Phase 24 — S Browser standardized benchmark (docs/BROWSER_PERFORMANCE_BUDGET.md §4) and comparison with the other
// Chromium browsers installed on this computer. Everything runs on local fixtures (127.0.0.1), in fresh %TEMP%\s-test-*
// profiles; the user's own browser windows, profiles and running processes are never touched (only process trees this
// script started are measured and ended). Browsers that are not installed are reported as not available — nothing is
// downloaded. Memory = whole process tree (SBrowser.exe + every msedgewebview2 child; for other browsers their own
// tree): private working set (primary), private bytes (commit) and working set are reported separately.
//
//   node apps/browser/tests/bench-browser.mjs [--no-compare]
import { spawn, execFileSync } from "node:child_process";
import { existsSync, readdirSync, statSync, writeFileSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT, testDir, rmTest, launch, chrome, until, closeWindow, kill, ps, sleep, alive } from "./lib.mjs";
import { serve } from "./fixtures/server.mjs";
import { cleanupTestData } from "../../desktop/tests/native.mjs";

const COMPARE = !process.argv.includes("--no-compare");
const SETTLE = 6000;
const { srv, base } = await serve(0);
const out = { when: new Date().toISOString(), machine: {}, scenarios: [], compare: [] };
const dirs = [];
const MB = (b) => Math.round((b / 1048576) * 10) / 10;

/** Whole process tree: per-process private working set, private bytes, working set, CPU time. */
function sample(rootPid) {
  const j = ps(`$all = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,KernelModeTime,UserModeTime,CreationDate,PrivatePageCount,WorkingSetSize
$born = @{}; foreach ($p in $all) { $born[[int]$p.ProcessId] = $p.CreationDate }
$ids = New-Object System.Collections.Generic.HashSet[int]; [void]$ids.Add(${rootPid}); $changed = $true
while ($changed) { $changed = $false; foreach ($p in $all) { if ($ids.Contains([int]$p.ParentProcessId) -and -not $ids.Contains([int]$p.ProcessId) -and $p.CreationDate -ge $born[[int]$p.ParentProcessId]) { [void]$ids.Add([int]$p.ProcessId); $changed = $true } } }
$perf = @{}; Get-CimInstance Win32_PerfRawData_PerfProc_Process | ForEach-Object { $perf[[int]$_.IDProcess] = $_.WorkingSetPrivate }
$all | Where-Object { $ids.Contains([int]$_.ProcessId) } | ForEach-Object { [pscustomobject]@{ pid = [int]$_.ProcessId; name = $_.Name; pws = [int64]$perf[[int]$_.ProcessId]; pb = [int64]$_.PrivatePageCount; ws = [int64]$_.WorkingSetSize; cpu = [int64]$_.KernelModeTime + [int64]$_.UserModeTime } } | ConvertTo-Json -Compress`);
  if (!j) return { procs: [], pws: 0, pb: 0, ws: 0, cpu: 0, n: 0 };
  const procs = [].concat(JSON.parse(j));
  const sum = (k) => procs.reduce((a, p) => a + p[k], 0);
  return { procs, pws: sum("pws"), pb: sum("pb"), ws: sum("ws"), cpu: sum("cpu"), n: procs.length };
}
/** Median of three samples one second apart, plus CPU % of one core over `cpuMs`. */
async function measure(pid, cpuMs = 5000) {
  const s = [];
  for (let i = 0; i < 3; i++) { s.push(sample(pid)); await sleep(1000); }
  s.sort((a, b) => a.pws - b.pws);
  const m = s[1];
  const c0 = sample(pid); const t0 = performance.now();
  await sleep(cpuMs);
  const c1 = sample(pid); const dt = performance.now() - t0;
  const cpu = Math.max(0, ((c1.cpu - c0.cpu) / 1e4 / dt) * 100);
  return { pwsMB: MB(m.pws), privateBytesMB: MB(m.pb), workingSetMB: MB(m.ws), processes: m.n, cpuPct: Math.round(cpu * 10) / 10,
    byKind: Object.entries(m.procs.reduce((a, p) => { a[p.name] = (a[p.name] || 0) + p.pws; return a; }, {})).map(([k, v]) => `${k}:${MB(v)}`).join(" ") };
}
function dirSize(d) {
  let n = 0;
  if (!existsSync(d)) return 0;
  for (const e of readdirSync(d, { withFileTypes: true })) {
    const p = join(d, e.name);
    try { n += e.isDirectory() ? dirSize(p) : statSync(p).size; } catch { /* locked */ }
  }
  return n;
}
const record = (id, name, data, target = null) => { const r = { id, name, ...data, target }; out.scenarios.push(r); console.log(`${String(id).padStart(2)} ${name.padEnd(34)} ${JSON.stringify(data)}`); };

async function startBrowser(dir, env = {}) {
  const t0 = performance.now();
  const b = launch({ dir, env });
  const c = await chrome(b.port);
  await until(() => c.eval("typeof S !== 'undefined' && !!(S.settings && S.st && S.st.tabs.length > 0)").catch(() => false), 20000);
  const ms = Math.round(performance.now() - t0);
  const s = {
    ...b, c, ms,
    st: () => c.eval("S.st"),
    post: (m) => c.eval(`post(${JSON.stringify(m)})`),
    close: async () => { const pids = sample(b.pid).procs.map((p) => p.pid); const t = performance.now(); closeWindow(b.pid); await until(() => alive(pids).length === 0, 20000, 100); return { ms: Math.round(performance.now() - t), left: alive(pids).length }; },
  };
  return s;
}
async function goWait(s, url, title) {
  const t = performance.now();
  await s.post({ t: "go", input: url, newTab: false });
  await until(async () => { const st = await s.st(); return st.tabs.find((x) => x.id === st.active)?.title === title; }, 15000, 25);
  return Math.round(performance.now() - t);
}
async function openTabs(s, n, sleepEach = 400) {
  for (let i = 0; i < n; i++) {
    await s.post({ t: "newTab", url: `${base}/${i % 2 ? "js" : "static"}.html?tab=${i}` });
    await sleep(sleepEach);
  }
}

try {
  out.machine = JSON.parse(ps("$c = Get-CimInstance Win32_Processor | Select-Object -First 1; $o = Get-CimInstance Win32_OperatingSystem; [pscustomobject]@{ cpu = $c.Name.Trim(); cores = $c.NumberOfLogicalProcessors; ramGB = [math]::Round($o.TotalVisibleMemorySize / 1MB, 1); os = $o.Caption + ' ' + $o.BuildNumber } | ConvertTo-Json -Compress"));
  console.log("machine", JSON.stringify(out.machine));

  // 1–3: cold start, warm start, blank new tab
  const d1 = testDir("bench"); dirs.push(d1);
  let s = await startBrowser(d1);
  record(1, "cold startup (new profile)", { ms: s.ms });
  await sleep(SETTLE);
  record(3, "blank new tab page", await measure(s.pid), "100–200 MB");
  const closeT = await s.close();
  await sleep(1500);
  s = await startBrowser(d1);
  record(2, "warm startup (existing profile)", { ms: s.ms });
  // 4–5: static page and moderate JavaScript page (navigation latency)
  const nav1 = await goWait(s, `${base}/static.html`, "Fixture Static");
  await sleep(SETTLE);
  record(4, "one static HTML page", { navMs: nav1, ...(await measure(s.pid)) }, "150–300 MB");
  const nav2 = await goWait(s, `${base}/js.html`, "Fixture JS");
  await sleep(SETTLE);
  record(5, "one moderate JavaScript page", { navMs: nav2, ...(await measure(s.pid)) }, "150–300 MB");
  // 11–12: AI panel closed / opened (no model is run)
  record(11, "AI sidebar closed", { assistantProcesses: sample(s.pid).procs.filter((p) => !/sbrowser|msedgewebview2/i.test(p.name)).length, ...(await measure(s.pid, 2000)) });
  await s.c.eval("document.getElementById('b-ai').click()");
  await sleep(SETTLE);
  record(12, "AI sidebar open, no model run", { panelOpen: await s.c.eval("!document.getElementById('ai').hidden"), ...(await measure(s.pid, 2000)) });
  await s.c.eval("document.getElementById('b-ai').click()");
  await s.close();

  // 6–10: 5 and 10 tabs, sleeping, discard, split view
  const d2 = testDir("bench"); dirs.push(d2);
  s = await startBrowser(d2);
  await goWait(s, `${base}/static.html?tab=first`, "Fixture Static");
  await openTabs(s, 4);
  await sleep(SETTLE);
  record(6, "five tabs (all loaded)", await measure(s.pid), "300–600 MB");
  await openTabs(s, 5);
  // make every tab load once (newTab activates, so all ten have views)
  await sleep(SETTLE);
  const ten = await measure(s.pid);
  record(7, "ten tabs (all loaded)", ten);
  let st = await s.st();
  const bg = st.tabs.filter((x) => x.id !== st.active);
  for (const t of bg) await s.post({ t: "sleep", id: t.id });
  await until(async () => (await s.st()).tabs.filter((x) => x.life === "sleeping").length === bg.length, 10000);
  await sleep(SETTLE);
  record(8, "ten tabs, nine sleeping", { sleeping: (await s.st()).tabs.filter((x) => x.life === "sleeping").length, ...(await measure(s.pid)) }, "400–800 MB");
  for (const t of bg) await s.post({ t: "discard", id: t.id });
  await until(async () => (await s.st()).tabs.filter((x) => x.life === "discarded").length === bg.length, 10000);
  await sleep(SETTLE + 4000);
  record(9, "ten tabs, nine discarded", { discarded: (await s.st()).tabs.filter((x) => x.life === "discarded").length, views: (await s.st()).live.views, ...(await measure(s.pid)) }, "400–800 MB");
  st = await s.st();
  await s.post({ t: "split", a: st.active, b: bg[0].id });
  await until(async () => (await s.st()).panes.length === 2, 10000);
  await sleep(SETTLE);
  record(10, "split view (2 live panes, rest discarded)", await measure(s.pid));
  await s.post({ t: "unsplit" });
  // 13: close all tabs but the active one, then 15: repeated open/close
  st = await s.st();
  for (const t of st.tabs.filter((x) => x.id !== st.active)) await s.post({ t: "close", id: t.id });
  await sleep(SETTLE + 4000);
  record(13, "close all other tabs", { tabs: (await s.st()).tabs.length, views: (await s.st()).live.views, ...(await measure(s.pid)) });
  const before = await measure(s.pid, 1000);
  const h0 = (await s.st()).live.handlers;
  for (let i = 0; i < 30; i++) {
    await s.post({ t: "newTab", url: `${base}/js.html?churn=${i}` });
    await sleep(500);
    const last = (await s.st()).tabs.at(-1).id;
    await s.post({ t: "close", id: last });
    await sleep(150);
  }
  await sleep(SETTLE + 6000);
  const after = await measure(s.pid, 1000);
  record(15, "30× open/close tab", { beforeMB: before.pwsMB, afterMB: after.pwsMB, deltaMB: Math.round((after.pwsMB - before.pwsMB) * 10) / 10, handlers: `${h0}→${(await s.st()).live.handlers}`, views: (await s.st()).live.views });
  // 16: extended idle (60 s) on one static page
  await goWait(s, `${base}/static.html?idle=1`, "Fixture Static");
  await sleep(SETTLE);
  const idle = await measure(s.pid, 60000);
  record(16, "extended idle, 60 s, one static page", idle);
  // 14: shutdown and resource release
  const shut = await s.close();
  record(14, "browser shutdown", { ms: shut.ms, processesLeft: shut.left, diskMB: MB(dirSize(join(d2, "browser"))) });

  // 17: session restore of ten tabs (lazy)
  const d3 = testDir("bench"); dirs.push(d3);
  s = await startBrowser(d3);
  await goWait(s, `${base}/static.html?r=0`, "Fixture Static");
  await openTabs(s, 9, 250);
  await sleep(3000);
  await s.close();
  s = await startBrowser(d3);
  await until(async () => (await s.st()).tabs.length >= 10, 10000);
  await sleep(SETTLE);
  record(17, "session restore, 10 tabs (lazy)", { ms: s.ms, tabs: (await s.st()).tabs.length, views: (await s.st()).live.views, ...(await measure(s.pid)) });
  await s.close();
  out.closeAfterCold = closeT;

  // ── comparison: same fixtures, fresh temporary profiles, same metric ──
  if (COMPARE) {
    const cands = [
      ["Google Chrome", join(process.env.ProgramFiles, "Google/Chrome/Application/chrome.exe")],
      ["Microsoft Edge", join(process.env["ProgramFiles(x86)"], "Microsoft/Edge/Application/msedge.exe")],
      ["Brave", join(process.env.ProgramFiles, "BraveSoftware/Brave-Browser/Application/brave.exe")],
      ["Mozilla Firefox", join(process.env.ProgramFiles, "Mozilla Firefox/firefox.exe")],
    ];
    const urls = (n) => [`${base}/static.html?c=0`, ...Array.from({ length: n - 1 }, (_, i) => `${base}/${i % 2 ? "static" : "js"}.html?c=${i + 1}`)];
    for (const [name, exe] of cands) {
      if (!existsSync(exe)) { out.compare.push({ name, available: false }); console.log(`compare ${name}: not installed (not downloaded)`); continue; }
      const version = ps(`(Get-Item '${exe}').VersionInfo.ProductVersion`);
      const row = { name, version, available: true };
      for (const [label, n] of [["one", 1], ["five", 5], ["ten", 10]]) {
        const prof = testDir("cmp"); dirs.push(prof);
        const ff = /firefox/i.test(exe);
        const args = ff ? ["-profile", prof, "-no-remote", "-new-instance", ...urls(n)] : [`--user-data-dir=${prof}`, "--no-first-run", "--no-default-browser-check", "--new-window", ...urls(n)];
        const p = spawn(exe, args, { stdio: "ignore", detached: false });
        await sleep(SETTLE + 4000);
        const m = await measure(p.pid);
        row[label] = m;
        console.log(`compare ${name} ${label}: ${JSON.stringify(m)}`);
        const pids = sample(p.pid).procs.map((x) => x.pid);
        for (const id of pids) { try { process.kill(id); } catch { /* gone */ } }
        await until(() => alive(pids).length === 0, 10000);
        await sleep(1500);
      }
      out.compare.push(row);
    }
    // S Browser under the same conditions (fresh profile, same pages opened at start, same wait)
    const row = { name: "S Browser", version: `${readFileSync(join(ROOT, "Cargo.toml"), "utf8").match(/^version = "([^"]+)"/m)[1]} (WebView2 runtime)`, available: true };
    for (const [label, n] of [["one", 1], ["five", 5], ["ten", 10]]) {
      const d = testDir("cmp"); dirs.push(d);
      const b = await startBrowser(d);
      const u = urls(n);
      await b.post({ t: "go", input: u[0], newTab: false });
      for (const x of u.slice(1)) { await b.post({ t: "newTab", url: x }); await sleep(150); }
      await sleep(SETTLE + 4000 - 150 * (n - 1));
      row[label] = await measure(b.pid);
      console.log(`compare S Browser ${label}: ${JSON.stringify(row[label])}`);
      await b.close();
    }
    out.compare.push(row);
  }
} catch (e) {
  out.error = e.stack;
  console.error(e);
} finally {
  srv.close();
  await sleep(1500);
  for (const d of dirs) rmTest(d);
  cleanupTestData();
}
mkdirSync(join(ROOT, "target"), { recursive: true });
writeFileSync(join(ROOT, "target", "bench-browser.json"), JSON.stringify(out, null, 1));
console.log("written target/bench-browser.json");
