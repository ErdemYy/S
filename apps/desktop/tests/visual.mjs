// Phase 02E — visual regression: REAL native S.exe window vs the approved prototype (design/experience).
// Native: the window is sized with Win32 so the WebView client area is exactly W×H (real WebView2 rendering).
// Prototype: headless Edge (hardware GPU) at the same viewport, served by the prototype dev server on :5174.
// Diff: per-pixel comparison done in a headless Edge page (canvas), threshold 24/255 per channel.
// Expected, intentional differences: native caption buttons, brand line text, "Demo verisi" labels, clock/time.
import { writeFileSync, mkdirSync, existsSync, copyFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT } from "./native.mjs";
import { launchEdge, openPage } from "../../../design/studio/tests/cdp.mjs";

const OUT = join(ROOT, "apps", "desktop", "tests", "out", "visual"); mkdirSync(OUT, { recursive: true });
const PROTO = process.env.S_PROTO_URL || "http://127.0.0.1:5174/";
const APPDATA = join(process.env.APPDATA, "app.s.desktop"); const DBF = ["s.db", "s.db-wal", "s.db-shm"]; const BK = join(OUT, "..", "db-backup-visual"); mkdirSync(BK, { recursive: true });
const SIZES = [[1280, 720], [1920, 1080], [2560, 1440]];
const SCREENS = [["home", "#/home"], ["projects", "#/projects"], ["workspaces", "#/workspaces/development"], ["system", "#/system"], ["ai", "#/ai"], ["automations", "#/automations"], ["focus", "#/focus"], ["settings", "#/settings"]];
const EXTRA = [["command", "#/home", "cmd"], ["island", "#/home", "island"], ["dock-left", "#/home", "dockleft"]];
const W32 = `Add-Type -Namespace S -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f); [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, int[] r); [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, int[] r);';`;
const settle = (name) => (["workspaces", "system", "ai"].includes(name) ? 2600 : 1300);
const until = async (p, expr, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr)) return true; } catch { /* busy */ } await sleep(80); } return false; };
// freeze what legitimately differs between two runs (clock, relative times) so the diff shows layout/visual drift
const FREEZE = `(() => { const s = document.createElement('style'); s.textContent = '*{animation-duration:0s!important;animation-delay:0s!important;transition:none!important;caret-color:transparent!important}'; document.head.append(s); })()`;
async function prep(p, extra) {
  if (extra === "cmd") { await p.eval("document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }))"); await until(p, "!!document.querySelector('.cmd-scrim')"); }
  if (extra === "island") { await p.eval("document.querySelector('.island button, .island [role=button], .island')?.click()"); }
  if (extra === "dockleft") { await p.eval("document.documentElement.dataset.dock = 'left'"); }
}

// ── native ── (skipped with --proto-only: reuse the native captures already on disk)
const PROTO_ONLY = process.argv.includes("--proto-only");
const shots = [];
if (PROTO_ONLY) {
  for (const [w, h] of SIZES) for (const [name] of [...SCREENS, ...(w === 1920 ? EXTRA : [])]) shots.push({ name, w, h, native: join(OUT, `native-${name}-${w}.png`) });
  for (const name of ["home", "settings"]) shots.push({ name: `${name}-light`, w: 1920, h: 1080, native: join(OUT, `native-${name}-light-1920.png`), theme: "light" });
} else {
for (const f of DBF) { rmSync(join(BK, f), { force: true }); if (existsSync(join(APPDATA, f))) copyFileSync(join(APPDATA, f), join(BK, f)); }
for (const f of DBF) rmSync(join(APPDATA, f), { force: true });
try {
  const { pid } = launch({ debugPort: 9247 }); await waitTitle(pid); const p = await attach(9247); await sleep(600);
  const hwnd = ps(`(Get-Process -Id ${pid}).MainWindowHandle`);
  for (const [w, h] of SIZES) {
    // outer = client + non-client border (measured once per size)
    const r = ps(`${W32} $h=[IntPtr]${hwnd}; $w = New-Object int[] 4; $c = New-Object int[] 4; [void][S.W]::GetWindowRect($h, $w); [void][S.W]::GetClientRect($h, $c); "$($w[2]-$w[0]-$c[2]),$($w[3]-$w[1]-$c[3])"`).split(",").map(Number);
    ps(`${W32} [void][S.W]::SetWindowPos([IntPtr]${hwnd}, [IntPtr]::Zero, 0, 0, ${w + r[0]}, ${h + r[1]}, 0x0014)`); await sleep(900);
    const real = await p.eval("[innerWidth, innerHeight, devicePixelRatio]");
    for (const [name, hash, extra] of [...SCREENS, ...(w === 1920 ? EXTRA : [])]) {
      await p.eval(`location.hash = ${JSON.stringify(hash)}`); await until(p, "!document.querySelector('#view [aria-busy=true]')"); await sleep(settle(name));
      if (extra) await prep(p, extra);
      await p.eval(FREEZE); await sleep(250);
      const file = join(OUT, `native-${name}-${w}.png`); writeFileSync(file, await p.screenshot());
      shots.push({ name, w, h, real, native: file });
      if (extra === "cmd") await p.eval("document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))");
      if (extra) { await p.eval("location.reload()"); await sleep(1500); }
    }
  }
  // light theme sample
  await p.eval(`document.documentElement.dataset.theme = 'light'`);
  for (const [name, hash] of [["home", "#/home"], ["settings", "#/settings"]]) { await p.eval(`location.hash = ${JSON.stringify(hash)}`); await sleep(1300); await p.eval(FREEZE); writeFileSync(join(OUT, `native-${name}-light-1920.png`), await p.screenshot()); shots.push({ name: `${name}-light`, w: 1920, h: 1080, native: join(OUT, `native-${name}-light-1920.png`), theme: "light" }); }
  const all = tree(pid).map((x) => x.pid); p.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {}); p.close();
  for (let i = 0; i < 40 && alive(all).length; i++) await sleep(150);
} finally {
  await sleep(500); for (const f of DBF) rmSync(join(APPDATA, f), { force: true });
  for (const f of DBF) if (existsSync(join(BK, f))) copyFileSync(join(BK, f), join(APPDATA, f));
}
}

// ── prototype + diff ──
const edge = await launchEdge({ port: 9348, gpu: "hardware" });
const res = [];
try {
  const p = await openPage(edge.port);
  for (const s of shots) {
    const [hash, extra] = (() => { const e = [...SCREENS, ...EXTRA].find((x) => x[0] === s.name.replace("-light", "")); return [e[1], e[2]]; })();
    await p.setViewport(s.w, s.h, 1);
    await p.goto(`${PROTO}?fresh&n=${shots.indexOf(s)}${s.theme === "light" ? "&theme=light" : ""}${hash}`, { settle: settle(s.name) });
    if (extra) await prep(p, extra);
    await p.eval(FREEZE); await sleep(250);
    const proto = join(OUT, `proto-${s.name}-${s.w}.png`); const buf = await p.screenshot(); writeFileSync(proto, buf);
    s.proto = proto;
  }
  // diff in a page (canvas)
  const { readFileSync } = await import("node:fs");
  await p.goto("about:blank", { settle: 50 });
  for (const s of shots) {
    const a = readFileSync(s.native).toString("base64"), b = readFileSync(s.proto).toString("base64");
    const d = await p.eval(`(async () => { const ld = (u) => new Promise((r) => { const i = new Image(); i.onload = () => r(i); i.src = u; });
      const A = await ld('data:image/png;base64,${a}'), B = await ld('data:image/png;base64,${b}'); const w = Math.min(A.width, B.width), h = Math.min(A.height, B.height);
      const c = (img) => { const k = new OffscreenCanvas(w, h).getContext('2d'); k.drawImage(img, 0, 0); return k.getImageData(0, 0, w, h).data; };
      const x = c(A), y = c(B); let diff = 0, top = 0; for (let i = 0; i < x.length; i += 4) { if (Math.abs(x[i] - y[i]) > 24 || Math.abs(x[i + 1] - y[i + 1]) > 24 || Math.abs(x[i + 2] - y[i + 2]) > 24) { diff++; if (i / 4 < w * 40) top++; } }
      return { nativeSize: A.width + '×' + A.height, protoSize: B.width + '×' + B.height, diffPct: +(100 * diff / (w * h)).toFixed(2), diffPctExclTitleStrip: +(100 * (diff - top) / (w * (h - 40))).toFixed(2) }; })()`, true);
    res.push({ screen: s.name, size: `${s.w}×${s.h}`, client: s.real?.join("×@"), ...d });
    console.log(`${s.name.padEnd(16)} ${s.w}×${s.h}  native ${d.nativeSize}  diff ${d.diffPct}%  (excl. 40px title strip ${d.diffPctExclTitleStrip}%)`);
  }
} finally { await edge.close(); }
writeFileSync(join(OUT, "visual.json"), JSON.stringify(res, null, 2));
