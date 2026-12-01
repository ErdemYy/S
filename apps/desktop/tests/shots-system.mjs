// Phase 03 visual evidence: live System screens at an exact 1920×1080 client, dark + light, TR + EN.
// The user's S database is backed up and restored. Output: tests/out/phase03/*.png (git-ignored).
import { copyFileSync, existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, alive, tree, sleep, ps, ROOT } from "./native.mjs";

const APPDATA = join(process.env.APPDATA, "app.s.desktop"); const DBF = ["s.db", "s.db-wal", "s.db-shm"];
const OUT = join(ROOT, "apps", "desktop", "tests", "out"); const SH = join(OUT, "phase03"); const BK = join(OUT, "db-backup-shots");
mkdirSync(SH, { recursive: true }); mkdirSync(BK, { recursive: true });
for (const f of DBF) { rmSync(join(BK, f), { force: true }); if (existsSync(join(APPDATA, f))) copyFileSync(join(APPDATA, f), join(BK, f)); }
const hadDb = existsSync(join(BK, "s.db")); for (const f of DBF) rmSync(join(APPDATA, f), { force: true });
const until = async (p, e, ms = 12000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(e)) return true; } catch { /* */ } await sleep(100); } return false; };
let pid = 0, p = null;
try {
  ({ pid } = launch({ debugPort: 9246 })); await waitTitle(pid); p = await attach(9246);
  const hw = ps(`(Get-Process -Id ${pid}).MainWindowHandle`);
  ps(`Add-Type -Namespace S -Name P -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);'; [void][S.P]::SetWindowPos([IntPtr]${hw}, [IntPtr]::Zero, 0, 0, 1920, 1080, 0x0014)`);
  await sleep(800);
  const size = await p.eval("[innerWidth, innerHeight]"); console.log("client", size);
  const set = async (theme, lang) => { await p.eval(`(async () => { const s = await window.__TAURI_INTERNALS__.invoke("settings_get"); const d = s.document; d.theme = "${theme}"; d.lang = "${lang}"; await window.__TAURI_INTERNALS__.invoke("settings_set", { document: d }); location.reload(); })()`, true).catch(() => {}); await sleep(2500); await until(p, "!!document.querySelector('#view > *')"); };
  const shot = async (name, hash, ready) => { await p.eval(`location.hash = ${JSON.stringify(hash)}`); await until(p, ready); await sleep(2500); writeFileSync(join(SH, `${name}.png`), Buffer.from((await p.send("Page.captureScreenshot", { format: "png" })).data, "base64")); console.log("shot", name); };
  for (const [theme, lang] of [["dark", "tr"], ["light", "tr"], ["dark", "en"]]) {
    await set(theme, lang);
    const k = `${theme}-${lang}`;
    await shot(`sys-hw-${k}`, "#/system/hardware", "!!document.querySelector('.hwlab canvas') && !!document.querySelector('.sheet [data-status=\"AVAILABLE\"]')");
    if (k === "dark-tr") {
      await shot(`sys-hw-gpu-${k}`, "#/system/hardware/gpu", "!!document.querySelector('.sheet [data-metric=\"temp\"]')");
      await shot(`sys-proc-${k}`, "#/system/processes", "document.querySelectorAll('.procview tbody tr').length > 10");
      await shot(`sys-docker-${k}`, "#/system/docker", "!!document.querySelector('.dockview .state')");
      await shot(`sys-ports-${k}`, "#/system/ports", "document.querySelectorAll('.dtable tbody tr').length > 3");
      await shot(`home-${k}`, "#/home", "!!document.querySelector('#home-sys .proto-chip--live')");
      await shot(`settings-system-${k}`, "#/settings/system", "document.querySelectorAll('#sys-perm tr[data-src]').length === 8");
      await shot(`atlas-live-${k}`, "#/atlas/live", "document.querySelectorAll('.at-live__list li').length > 3");
    }
    if (k === "light-tr") await shot(`sys-proc-${k}`, "#/system/processes", "document.querySelectorAll('.procview tbody tr').length > 10");
  }
} finally {
  if (pid) { const pids = tree(pid).map((x) => x.pid); p?.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {}); for (let i = 0; i < 40 && alive(pids).length; i++) await sleep(150); p?.close(); }
  await sleep(500); for (const f of DBF) rmSync(join(APPDATA, f), { force: true });
  if (hadDb) for (const f of DBF) if (existsSync(join(BK, f))) copyFileSync(join(BK, f), join(APPDATA, f));
}
