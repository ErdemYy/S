// Minimal Chrome DevTools Protocol driver for headless Microsoft Edge (no dependencies).
// Node >= 22 (global WebSocket + fetch).
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const EDGE_CANDIDATES = [
  process.env.S_EDGE_PATH,
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
].filter(Boolean);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// gpu: "off" (default, studio QA), "swiftshader" (software WebGL for 3D screens) or "hardware" (real GPU via ANGLE/D3D11; perf measurements).
export async function launchEdge({ port = 9333, gpu = "off", args = [] } = {}) {
  const exe = EDGE_CANDIDATES.find((p) => existsSync(p));
  if (!exe) throw new Error("Microsoft Edge not found; set S_EDGE_PATH");
  const profile = mkdtempSync(join(tmpdir(), "s-studio-qa-"));
  const proc = spawn(exe, [
    "--headless=new", ...(gpu === "swiftshader" ? ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] : gpu === "hardware" ? ["--use-angle=d3d11", "--ignore-gpu-blocklist"] : ["--disable-gpu"]), "--hide-scrollbars", "--no-first-run", "--no-default-browser-check",
    "--disable-extensions", "--disable-background-networking", `--remote-debugging-port=${port}`,
    "--remote-debugging-address=127.0.0.1", `--user-data-dir=${profile}`, ...args, "about:blank",
  ], { stdio: "ignore" });
  let version;
  for (let i = 0; i < 100; i++) {
    try { version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json(); break; } catch { await sleep(100); }
  }
  if (!version) throw new Error("Edge DevTools endpoint did not come up");
  const close = async () => { try { proc.kill(); } catch {} await sleep(500); try { rmSync(profile, { recursive: true, force: true }); } catch {} };
  return { port, version, close };
}

export async function openPage(port) {
  const target = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: "PUT" })).json();
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let id = 0; const pending = new Map(); const listeners = new Map();
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id); pending.delete(msg.id);
      msg.error ? reject(new Error(`${msg.error.message}`)) : resolve(msg.result);
    } else if (msg.method && listeners.has(msg.method)) {
      for (const fn of listeners.get(msg.method)) fn(msg.params);
    }
  };
  const send = (method, params = {}) => new Promise((resolve, reject) => { const i = ++id; pending.set(i, { resolve, reject }); ws.send(JSON.stringify({ id: i, method, params })); });
  const on = (method, fn) => { if (!listeners.has(method)) listeners.set(method, []); listeners.get(method).push(fn); };
  await send("Page.enable"); await send("Runtime.enable"); await send("Network.enable"); await send("Log.enable");

  const page = {
    send, on,
    async setViewport(width, height, dpr = 1) {
      await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: dpr, mobile: false });
    },
    async emulateMedia(features) { await send("Emulation.setEmulatedMedia", { features }); },
    async goto(url, { settle = 400 } = {}) {
      const loaded = new Promise((r) => on("Page.loadEventFired", r));
      await send("Page.navigate", { url }); await loaded;
      await page.eval("document.fonts ? document.fonts.ready.then(() => true) : true", true);
      await sleep(settle);
    },
    async eval(expression, awaitPromise = false) {
      const r = await send("Runtime.evaluate", { expression, awaitPromise, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
      return r.result.value;
    },
    async screenshot({ fullPage = false } = {}) {
      let clip;
      if (fullPage) {
        const m = await send("Page.getLayoutMetrics");
        const { width, height } = m.cssContentSize || m.contentSize;
        clip = { x: 0, y: 0, width: Math.ceil(width), height: Math.ceil(height), scale: 1 };
      }
      const r = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: fullPage, ...(clip ? { clip } : {}) });
      return Buffer.from(r.data, "base64");
    },
    async key(key, { code = key, modifiers = 0, keyCode = 0, text } = {}) {
      const base = { key, code, modifiers, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode };
      await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", ...base, ...(text ? { text } : {}) });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
      await sleep(60);
    },
    async type(text) { for (const ch of text) { await send("Input.insertText", { text: ch }); await sleep(15); } },
    close() { try { ws.close(); } catch {} },
  };
  return page;
}

export const KEYS = {
  Tab: { key: "Tab", code: "Tab", keyCode: 9 },
  Enter: { key: "Enter", code: "Enter", keyCode: 13, text: "\r" },
  Escape: { key: "Escape", code: "Escape", keyCode: 27 },
  ArrowDown: { key: "ArrowDown", code: "ArrowDown", keyCode: 40 },
  ArrowUp: { key: "ArrowUp", code: "ArrowUp", keyCode: 38 },
  ArrowRight: { key: "ArrowRight", code: "ArrowRight", keyCode: 39 },
  ArrowLeft: { key: "ArrowLeft", code: "ArrowLeft", keyCode: 37 },
  k: { key: "k", code: "KeyK", keyCode: 75 },
};
export const MOD = { Alt: 1, Ctrl: 2, Meta: 4, Shift: 8 };
