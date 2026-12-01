// SPDX-License-Identifier: Apache-2.0
// README screenshots from the REAL release app (isolated s-test-* data dir, English, dark theme, 1920×1080 window).
// Output: docs/assets/screenshots/*.webp. Views that would show device-identifying or personal data are avoided:
// the System view is the CPU datasheet (no laptop model, no process names); Projects/Workspaces/AI/Storage/
// Automations are labelled demo screens by design. Every image must still be reviewed before committing.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, alive, tree, sleep, ps, ROOT, freshTestData, cleanupTestData } from "./native.mjs";

const OUT = join(ROOT, "docs", "assets", "screenshots"); mkdirSync(OUT, { recursive: true });
const until = async (p, e, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(e)) return true; } catch { /* */ } await sleep(100); } return false; };
freshTestData();
const { pid } = launch({ debugPort: 9248 }); await waitTitle(pid); const p = await attach(9248);
try {
  const hw = ps(`(Get-Process -Id ${pid}).MainWindowHandle`);
  ps(`Add-Type -Namespace S -Name P -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);'; [void][S.P]::SetWindowPos([IntPtr]${hw}, [IntPtr]::Zero, 0, 0, 1920, 1080, 0x0014)`);
  await p.eval(`(async () => { const s = await window.__TAURI_INTERNALS__.invoke("settings_get"); const d = s.document; d.theme = "dark"; d.lang = "en"; await window.__TAURI_INTERNALS__.invoke("settings_set", { document: d }); location.reload(); })()`, true).catch(() => {});
  await sleep(2500); await until(p, "!!document.querySelector('#view > *')");
  const shot = async (name, hash, ready, extra = 2500) => {
    await p.eval(`location.hash = ${JSON.stringify(hash)}`); await until(p, ready); await sleep(extra);
    const r = await p.send("Page.captureScreenshot", { format: "webp", quality: 82 });
    writeFileSync(join(OUT, `${name}.webp`), Buffer.from(r.data, "base64")); console.log("shot", name);
  };
  await shot("home", "#/home", "!!document.querySelector('#home-sys .proto-chip--live') && /CPU/.test(document.querySelector('#home-sys').textContent)", 4000);
  await shot("system-hardware", "#/system/hardware/cpu", "!!document.querySelector('.hwlab canvas') && document.querySelectorAll('.pcores__g i').length > 0", 4000);
  await shot("projects", "#/projects", "document.querySelectorAll('.poster').length > 2");
  await shot("workspaces", "#/workspaces/development", "!!document.querySelector('canvas')", 4000);
  await shot("ai-center", "#/ai", "!!document.querySelector('canvas') || !!document.querySelector('.ai')", 4000);
  await shot("storage", "#/storage", "!!document.querySelector('#view .st, #view svg')");
  await shot("automations", "#/automations", "!!document.querySelector('#view [role=application], #view .au-canvas, #view .au')");
  await p.eval(`location.hash = "#/home"`); await sleep(1500);
  await p.eval(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }))`);
  await until(p, "!!document.querySelector('[role=option]')"); await sleep(800);
  const r = await p.send("Page.captureScreenshot", { format: "webp", quality: 82 });
  writeFileSync(join(OUT, "command.webp"), Buffer.from(r.data, "base64")); console.log("shot command");
} finally {
  const pids = tree(pid).map((x) => x.pid); p.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  for (let i = 0; i < 40 && alive(pids).length; i++) await sleep(150); p.close(); await sleep(400); cleanupTestData();
}
