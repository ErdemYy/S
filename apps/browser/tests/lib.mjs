// S Browser QA helpers. Starts the REAL SBrowser.exe in isolated test mode (%TEMP%\s-test-* data folder) and attaches to
// its interface and tabs over the DevTools protocol. The debugging port exists only because the test variables are set
// on the child process (S_BROWSER_TEST_DATA_DIR + S_BROWSER_TEST_DEBUG_PORT); outside test mode SBrowser strips every
// WEBVIEW2_* variable and opens no port. Node >= 22, no dependencies.
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { ps, tree, mb, sleep, alive } from "../../desktop/tests/native.mjs";
export { ps, tree, mb, sleep, alive };

export const ROOT = resolve(import.meta.dirname, "../../..");
export const BROWSER = process.env.S_QA_BROWSER || join(ROOT, "target", "release", "SBrowser.exe");

export function testDir(tag = "brw") {
  const d = mkdtempSync(join(tmpdir(), `s-test-${tag}-`));
  if (!/[\\/]s-test-[^\\/]+$/.test(d)) throw new Error("unsafe test dir");
  return d;
}
export function rmTest(d) {
  if (!/[\\/]s-test-[^\\/]+$/.test(d)) throw new Error("refusing to delete " + d);
  for (let i = 0; i < 5; i++) { try { rmSync(d, { recursive: true, force: true }); return true; } catch { /* WebView2 may still hold files */ } }
  return !existsSync(d);
}

let nextPort = 9400 + Math.floor(Math.random() * 300);
/** Starts SBrowser in test mode. Returns {pid, port, dir, child}. */
export function launch({ dir, args = [], env = {}, port = nextPort++, exe = BROWSER } = {}) {
  if (!existsSync(exe)) throw new Error("SBrowser.exe not built: " + exe);
  const child = spawn(exe, args, {
    env: { ...process.env, S_BROWSER_TEST_DATA_DIR: dir, S_BROWSER_TEST_DEBUG_PORT: String(port), ...env },
    stdio: "ignore", detached: false,
  });
  return { pid: child.pid, port, dir, child, t0: performance.now() };
}

/** DevTools targets of a running SBrowser. */
export async function targets(port, timeoutMs = 15000) {
  const t = performance.now();
  for (;;) {
    try { return await (await fetch(`http://127.0.0.1:${port}/json/list`)).json(); } catch { /* not up */ }
    if (performance.now() - t > timeoutMs) throw new Error("DevTools port did not open");
    await sleep(100);
  }
}

/** Attaches to the first page target whose url matches `want`. */
export async function attach(port, want, timeoutMs = 15000, skip = new Set()) {
  let target; const t = performance.now();
  while (!target && performance.now() - t < timeoutMs) {
    try { target = (await targets(port, 2000)).find((x) => x.type === "page" && !skip.has(x.id) && want(x.url)); } catch { /* retry */ }
    if (!target) await sleep(100);
  }
  if (!target) throw new Error("target not found");
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let id = 0; const pending = new Map(); const listeners = new Map();
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) { const { resolve, reject } = pending.get(msg.id); pending.delete(msg.id); msg.error ? reject(new Error(msg.error.message)) : resolve(msg.result); }
    else if (msg.method && listeners.has(msg.method)) for (const fn of listeners.get(msg.method)) fn(msg.params);
  };
  ws.onclose = () => { for (const { reject } of pending.values()) reject(new Error("closed")); pending.clear(); };
  const send = (method, params = {}) => new Promise((resolve, reject) => { const i = ++id; pending.set(i, { resolve, reject }); ws.send(JSON.stringify({ id: i, method, params })); });
  await send("Runtime.enable");
  return {
    url: target.url, id: target.id, send,
    on(m, fn) { if (!listeners.has(m)) listeners.set(m, []); listeners.get(m).push(fn); },
    async eval(expression, awaitPromise = true) {
      const r = await send("Runtime.evaluate", { expression, awaitPromise, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
      return r.result.value;
    },
    async screenshot() { const r = await send("Page.captureScreenshot", { format: "png" }); return Buffer.from(r.data, "base64"); },
    close() { try { ws.close(); } catch { /* ignore */ } },
  };
}

export const CHROME = (u) => u.startsWith("https://sbrowser.invalid/");
export async function chrome(port, skip) { return attach(port, CHROME, 15000, skip); }

/** Waits for `fn` to return a truthy value. */
export async function until(fn, timeoutMs = 10000, step = 100) {
  const t = performance.now();
  for (;;) {
    const v = await fn();
    if (v) return v;
    if (performance.now() - t > timeoutMs) return v;
    await sleep(step);
  }
}

/** SBrowser process tree with private working set (bytes). */
export function browserTree(pid) { return tree(pid); }

export function kill(pid) { try { process.kill(pid); } catch { /* gone */ } }

/** Closes the window politely (WM_CLOSE) so the session is written; falls back to kill. */
export function closeWindow(pid) {
  ps(`Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);'; $p = Get-Process -Id ${pid} -ErrorAction SilentlyContinue; if ($p -and $p.MainWindowHandle -ne 0) { [void][W.U]::PostMessage($p.MainWindowHandle, 0x10, 0, 0) }`);
}
