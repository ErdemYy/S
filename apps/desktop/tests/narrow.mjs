// A11Y-05 in the real app: Automations at the native minimum client size (1024×640).
import { writeFileSync, copyFileSync, existsSync, rmSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT } from "./native.mjs";
const OUT = join(ROOT, "apps", "desktop", "tests", "out"); const A = join(process.env.APPDATA, "app.s.desktop"); const BK = join(OUT, "db-backup-narrow"); mkdirSync(BK, { recursive: true });
const F = ["s.db", "s.db-wal", "s.db-shm"]; for (const f of F) { rmSync(join(BK, f), { force: true }); if (existsSync(join(A, f))) copyFileSync(join(A, f), join(BK, f)); }
const W32 = `Add-Type -Namespace S -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f); [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, int[] r); [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, int[] r);';`;
try {
  const { pid } = launch({ debugPort: 9249 }); await waitTitle(pid); const p = await attach(9249); await sleep(500);
  const h = ps(`(Get-Process -Id ${pid}).MainWindowHandle`);
  const b = ps(`${W32} $w = New-Object int[] 4; $c = New-Object int[] 4; [void][S.W]::GetWindowRect([IntPtr]${h}, $w); [void][S.W]::GetClientRect([IntPtr]${h}, $c); "$($w[2]-$w[0]-$c[2]),$($w[3]-$w[1]-$c[3])"`).split(",").map(Number);
  ps(`${W32} [void][S.W]::SetWindowPos([IntPtr]${h}, [IntPtr]::Zero, 40, 40, ${1024 + b[0]}, ${640 + b[1]}, 0x0014)`); await sleep(800);
  for (const v of ["editor", "list"]) {
    await p.eval(`location.hash = '#/automations/${v}'`); await sleep(1500);
    const m = await p.eval(`(() => { const c = document.querySelector('.au-canvas, .au-board, [role=application]'); const r = c ? c.getBoundingClientRect() : null; return { inner: innerWidth + '×' + innerHeight, hOverflow: document.documentElement.scrollWidth > innerWidth, canvasW: r ? Math.round(r.width) : null, clipped: [...document.querySelectorAll('button, a, input, select')].filter((e) => { const q = e.getBoundingClientRect(); return q.width > 0 && (q.right > innerWidth + 1 || q.left < -1); }).length }; })()`);
    console.log(v, JSON.stringify(m));
    writeFileSync(join(OUT, `native-automations-${v}-1024.png`), await p.screenshot());
  }
  const pids = tree(pid).map((x) => x.pid); p.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {}); p.close(); for (let i = 0; i < 30 && alive(pids).length; i++) await sleep(150);
} finally { await sleep(400); for (const f of F) rmSync(join(A, f), { force: true }); for (const f of F) if (existsSync(join(BK, f))) copyFileSync(join(BK, f), join(A, f)); }
