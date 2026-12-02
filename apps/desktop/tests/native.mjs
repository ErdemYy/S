// Native QA driver: starts the REAL release S.exe and attaches to its WebView2 over the DevTools protocol.
// The debugging port exists only for this test run (WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS is set on the child
// process environment); the shipped app has no remote debugging. No dependencies; Node >= 22.
// Process tree, memory and CPU come from Windows (CIM) — read-only.
import { spawn, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

export const ROOT = resolve(import.meta.dirname, "../../..");
export const EXE = join(ROOT, "target", "release", "S.exe");
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export function ps(script) {
  // force UTF-8 output: with the console code page "S · Home" arrives as "S � Home" and title checks fail at random
  return execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", `[Console]::OutputEncoding = [Text.Encoding]::UTF8; ${script}`], { encoding: "utf8" }).trim();
}

/** All processes of the S tree (S.exe + msedgewebview2 children), with private working set and CPU time. */
export function tree(rootPid) {
  const out = ps(`$all = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,KernelModeTime,UserModeTime;
$ids = New-Object System.Collections.Generic.HashSet[int]; [void]$ids.Add(${rootPid}); $changed = $true
while ($changed) { $changed = $false; foreach ($p in $all) { if ($ids.Contains([int]$p.ParentProcessId) -and -not $ids.Contains([int]$p.ProcessId)) { [void]$ids.Add([int]$p.ProcessId); $changed = $true } } }
$perf = @{}; Get-CimInstance Win32_PerfRawData_PerfProc_Process | ForEach-Object { $perf[[int]$_.IDProcess] = $_.WorkingSetPrivate }
$all | Where-Object { $ids.Contains([int]$_.ProcessId) } | ForEach-Object { [pscustomobject]@{ pid = [int]$_.ProcessId; name = $_.Name; priv = [int64]$perf[[int]$_.ProcessId]; cpu100ns = [int64]$_.KernelModeTime + [int64]$_.UserModeTime } } | ConvertTo-Json -Compress`);
  if (!out) return [];
  const j = JSON.parse(out); return Array.isArray(j) ? j : [j];
}
export const mb = (b) => Math.round((b / 1048576) * 10) / 10;

// ── running-instance guard (Phase 06 closure) ──
// S is single-instance: if any S.exe is already running (the user's app or a leftover), a test launch is handed to
// that instance and runs against the user's real data. Every suite therefore stops before it starts anything.
// The guard never closes or touches the running S — the user decides.
const launched = new Set();
export function foreignS() {
  const out = ps("(@(Get-Process -Name S -ErrorAction SilentlyContinue) | ForEach-Object { $_.Id }) -join ' '; exit 0");
  return out ? out.split(/\s+/).map(Number).filter((id) => id && !launched.has(id)) : [];
}
export function assertNoForeignS() {
  const ids = foreignS();
  if (ids.length) throw new Error(`another S instance is running (PID ${ids.join(", ")}) — close it first; native QA stops so the test cannot reach the user's data`);
}
{ const ids = foreignS(); if (ids.length) { console.error(`native QA stopped: another S instance is running (PID ${ids.join(", ")}). Close it and run again; S was not touched.`); process.exit(2); } }

// ── test data isolation (Phase 03R) ──
// Every S started by a test gets S_TEST_DATA_DIR = a fresh `s-test-*` directory directly in the temp folder.
// S accepts nothing else (apps/desktop/src-tauri/src/datadir.rs), so tests never open, change or delete the
// user's %APPDATA%\app.s.desktop or the WebView2 profile in %LOCALAPPDATA%.
export const PRODUCTION_DIR = join(process.env.APPDATA ?? "", "app.s.desktop");
export const TEST_DATA = mkdtempSync(join(tmpdir(), "s-test-"));
export const TEST_DB = join(TEST_DATA, "s.db");
export function assertTestDir(dir = TEST_DATA) {
  const r = resolve(dir);
  if (!r.toLowerCase().startsWith(resolve(tmpdir()).toLowerCase() + "\\s-test-") || r.toLowerCase().startsWith(resolve(PRODUCTION_DIR).toLowerCase()))
    throw new Error(`refusing to use ${r}: not an isolated s-test-* directory`);
  return r;
}
/** Delete S's files inside the isolated test directory only (fresh database for the next start). */
export function freshTestData() {
  const d = assertTestDir();
  for (const f of readdirSync(d)) if (f !== "EBWebView") rmSync(join(d, f), { recursive: true, force: true });
}
/** SHA-256 + size + mtime of every file in the user's production S folder (read-only) — proof tests changed nothing. */
export function productionFingerprint() {
  if (!existsSync(PRODUCTION_DIR)) return {};
  const out = {};
  for (const f of readdirSync(PRODUCTION_DIR)) { const p = join(PRODUCTION_DIR, f); const s = statSync(p); if (s.isFile()) out[f] = `${s.size}:${s.mtimeMs}:${createHash("sha256").update(readFileSync(p)).digest("hex").slice(0, 16)}`; }
  return out;
}
export function cleanupTestData() { try { rmSync(assertTestDir(), { recursive: true, force: true }); } catch { /* WebView2 may still hold a file; temp is cleaned by Windows */ } }

/** Launch S.exe against the isolated test data directory. `debugPort` enables CDP for this run only. */
export function launch({ debugPort = 0, env = {} } = {}) {
  if (!existsSync(EXE)) throw new Error(`release build missing: ${EXE}`);
  assertNoForeignS();
  mkdirSync(assertTestDir(), { recursive: true });
  const e = { ...process.env, ...env, S_TEST_DATA_DIR: TEST_DATA };
  if (debugPort) e.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${debugPort} --remote-debugging-address=127.0.0.1`;
  const t0 = performance.now();
  const proc = spawn(EXE, [], { env: e, stdio: "ignore", detached: false });
  launched.add(proc.pid);
  return { proc, pid: proc.pid, t0 };
}

/** Wait until the main window title starts with "S · " (set by the frontend after the first screen rendered). */
export async function waitTitle(pid, prefix = "S · ", timeoutMs = 15000) {
  const t = performance.now();
  while (performance.now() - t < timeoutMs) {
    const title = ps(`(Get-Process -Id ${pid} -ErrorAction SilentlyContinue).MainWindowTitle`);
    if (title.startsWith(prefix)) return { title, ms: performance.now() - t };
    await sleep(25);
  }
  throw new Error("main window title did not appear");
}

export async function attach(port, timeoutMs = 15000) {
  let target; const t = performance.now();
  while (!target && performance.now() - t < timeoutMs) {
    try { target = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((x) => x.type === "page" && /tauri\.localhost|127\.0\.0\.1:1420/.test(x.url)); } catch { /* not up yet */ }
    if (!target) await sleep(100);
  }
  if (!target) throw new Error("WebView2 DevTools target not found");
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let id = 0; const pending = new Map(); const listeners = new Map();
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) { const { resolve, reject } = pending.get(msg.id); pending.delete(msg.id); msg.error ? reject(new Error(msg.error.message)) : resolve(msg.result); }
    else if (msg.method && listeners.has(msg.method)) for (const fn of listeners.get(msg.method)) fn(msg.params);
  };
  ws.onclose = () => { for (const { reject } of pending.values()) reject(new Error("CDP connection closed")); pending.clear(); };
  const send = (method, params = {}) => new Promise((resolve, reject) => { const i = ++id; pending.set(i, { resolve, reject }); ws.send(JSON.stringify({ id: i, method, params })); });
  const on = (m, fn) => { if (!listeners.has(m)) listeners.set(m, []); listeners.get(m).push(fn); };
  await send("Runtime.enable"); await send("Page.enable"); await send("Log.enable");
  const page = {
    url: target.url, send, on,
    async eval(expression, awaitPromise = false) {
      const r = await send("Runtime.evaluate", { expression, awaitPromise, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
      return r.result.value;
    },
    async screenshot() { const r = await send("Page.captureScreenshot", { format: "png" }); return Buffer.from(r.data, "base64"); },
    async key(key, { code = key, modifiers = 0, keyCode = 0, text } = {}) {
      const base = { key, code, modifiers, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode };
      await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", ...base, ...(text ? { text } : {}) });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...base }); await sleep(60);
    },
    async click(x, y) {
      for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
      await sleep(80);
    },
    close() { try { ws.close(); } catch { /* ignore */ } },
  };
  return page;
}

export function alive(pids) { const s = ps(`$ids = @(${pids.join(",")}); Get-Process | Where-Object { $ids -contains $_.Id } | Select-Object -ExpandProperty Id`); return s ? s.split(/\s+/).map(Number) : []; }

export function tmpCopyDir(prefix) { return mkdtempSync(join(tmpdir(), prefix)); }
export function rmDir(d) { try { rmSync(d, { recursive: true, force: true }); } catch { /* ignore */ } }
