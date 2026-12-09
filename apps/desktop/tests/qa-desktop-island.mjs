// Phase 13 — native S Island & desktop integration QA on the REAL release S.exe (isolated s-test-* data directory,
// fresh database). Non-destructive by design:
// - no real application is launched (Assistant launch / volume plans are prepared and REJECTED, never approved);
// - the user's volume, mute and media sessions are never changed (media is read-only here; titles are not logged);
// - start-up registration goes to an isolated HKCU\Software\S-test-<tag>\Run key (test mode) — the real Run key is
//   fingerprinted before/after and must be unchanged; the isolated key is deleted at the end;
// - the only state changed is S's own test database (Focus block, desktop settings).
// Fullscreen suppression, real media control, AltGr layouts, multi-monitor hot-plug and the visual look stay MANUAL.
import { mkdirSync, writeFileSync } from "node:fs";
import { join, basename } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DB, TEST_DATA, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase13"); mkdirSync(OUT, { recursive: true });
const PORT = 9263;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 160) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const rejected = async (p, cmd, args) => (await invokeErr(p, cmd, args)).startsWith("REJECTED");
const until = async (fn, ms = 8000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await fn()) return true; } catch { /* busy */ } await sleep(80); } return false; };
const dbRows = (sql) => { const db = new DatabaseSync(TEST_DB, { readOnly: true }); try { return db.prepare(sql).all(); } finally { db.close(); } };
const mbTree = (root) => { const v = ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`); return Math.round(Number(v) / 1048576); };
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;

// ── Win32 window facts (read-only: EnumWindows / GetWindowLong / GetForegroundWindow / work area) ──
const W32 = `Add-Type -TypeDefinition @"
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class SQa {
  public delegate bool EP(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EP f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(int a, int b, out RECT r, int c);
  public static string Dump(uint[] pids) {
    var sb = new StringBuilder(); var set = new HashSet<uint>(pids);
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (!set.Contains(p)) return true;
      var t = new StringBuilder(256); GetWindowText(h, t, 256); RECT r; GetWindowRect(h, out r);
      sb.Append(t.ToString().Replace("|", " ")).Append("|").Append(IsWindowVisible(h) ? 1 : 0).Append("|").Append(GetWindowLong(h, -20)).Append("|")
        .Append(r.L).Append(",").Append(r.T).Append(",").Append(r.R).Append(",").Append(r.B).Append("|").Append(h.ToInt64()).Append("\\n"); return true; }, IntPtr.Zero);
    RECT w; SystemParametersInfo(0x30, 0, out w, 0);
    sb.Append("@work|").Append(w.L).Append(",").Append(w.T).Append(",").Append(w.R).Append(",").Append(w.B).Append("\\n");
    sb.Append("@fg|").Append(GetForegroundWindow().ToInt64()); return sb.ToString(); }
}
"@`;
function windows(root) {
  const pids = tree(root).map((x) => x.pid);
  const out = ps(`${W32}\n[SQa]::Dump(@(${pids.join(",")}))`);
  const lines = out.split(/\r?\n/).filter(Boolean);
  const wins = lines.filter((l) => !l.startsWith("@")).map((l) => { const [title, vis, ex, rect, h] = l.split("|"); const [L, T, Rr, B] = rect.split(",").map(Number); return { title, visible: vis === "1", ex: Number(ex) >>> 0, L, T, R: Rr, B, h: Number(h) }; });
  const work = lines.find((l) => l.startsWith("@work|"))?.split("|")[1].split(",").map(Number) ?? [0, 0, 0, 0];
  const fg = Number(lines.find((l) => l.startsWith("@fg|"))?.split("|")[1] ?? 0);
  return { wins, work, fg };
}
const WS_EX_TOPMOST = 0x8, WS_EX_TOOLWINDOW = 0x80, WS_EX_APPWINDOW = 0x40000, WS_EX_NOACTIVATE = 0x8000000;

// ── HKCU Run key fingerprint (names + values of the real per-user start-up key; read-only) ──
const RUN = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const runPrint = () => ps(`$k = Get-Item -LiteralPath '${RUN}' -ErrorAction SilentlyContinue; if ($k) { ($k.GetValueNames() | Sort-Object | ForEach-Object { $_ + '=' + $k.GetValue($_) }) -join [char]10 }`);
const TAG = basename(TEST_DATA).replace(/^s-test-/, "").replace(/[^A-Za-z0-9-]/g, "").slice(0, 40);
const TEST_RUN = `HKCU:\\Software\\S-test-${TAG}\\Run`;
const testRunValue = () => ps(`(Get-ItemProperty -LiteralPath '${TEST_RUN}' -Name 'S' -ErrorAction SilentlyContinue).S`);
const RUN0 = runPrint();

freshTestData();
let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(() => page.eval("!!document.querySelector('#view > *')"), 15000);
  cur = { pid, page }; return cur;
}
async function quit() {
  if (!cur) return [];
  const pids = tree(cur.pid).map((x) => x.pid);
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 60 && left.length; i++) { await sleep(150); left = alive(pids); }
  try { cur.page.close(); } catch { /* */ } cur = null; return left;
}
// A real fullscreen app in the foreground (game / video) suppresses the Island — that is the intended behaviour and is
// recorded as real evidence. The remaining checks then run with fullscreen hiding turned off in the TEST database only.
let fsSeen = false;
async function relax(page) {
  const st = await invoke(page, "desktop_get_status");
  if (st.surface !== "suppressed" && !fsSeen) return;
  fsSeen = true;
  const x = JSON.parse(JSON.stringify(st.settings));
  x.island.hideFullscreen = false; x.dock.hideFullscreen = false; x.notify.fullscreen = "show";
  await invoke(page, "desktop_set_settings", { settings: x }); await sleep(600);
}
const hasTarget = async (name) => { try { const l = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json(); return l.some((x) => x.type === "page" && x.url.includes(`/${name}.html`)); } catch { return false; } };

try {
  const { pid, page } = await start();

  group = "defaults & window";
  const st0 = await invoke(page, "desktop_get_status");
  check("defaults: Island on (small, minimal, grows on hover), Dock off, visualizer off, start-up off, shortcuts on", st0.settings.island.enabled && st0.settings.island.size === "s" && st0.settings.island.style === "minimal" && st0.settings.island.expand === "hover" && !st0.settings.dock.enabled && !st0.settings.media.visualizer && !st0.settings.startup.enabled && st0.settings.shortcuts.enabled);
  check("native toasts honestly reported as not used", st0.nativeToasts === false);
  check("start-up entry absent in the isolated test key", st0.startupRegistered === false, String(st0.startupRegistered));
  check("at least one monitor reported with a stable key", st0.monitors.length >= 1 && st0.monitors.every((m) => typeof m.key === "string" && m.key.length > 0 && m.key.length <= 128 && m.width > 0 && m.dpi >= 96), st0.monitors.length);
  check("Island page exists as its own WebView2 target", await until(() => hasTarget("island"), 15000));
  const isl = await attach(PORT, 15000, "island");
  await sleep(1500); // the foreground observer classifies the current foreground window shortly after start
  if ((await invoke(isl, "desktop_get_view")).surface === "suppressed") {
    note("a real fullscreen window is in the foreground", "Island suppressed on that monitor (real fullscreen suppression observed); fullscreen hiding turned off in the test DB for the remaining checks");
    check("real fullscreen foreground → Island suppressed, window hidden", !windows(pid).wins.find((x) => x.title === "S Island")?.visible);
    await relax(page);
    await until(async () => (await invoke(isl, "desktop_get_view")).surface === "compact", 4000);
  }
  check("Island renders without the main bundle (no three.js / screens)", await isl.eval("!document.querySelector('#view') && !!document.querySelector('#island .cap') && !('THREE' in window)"));
  let w = windows(pid);
  const iw = () => windows(pid).wins.find((x) => x.title === "S Island");
  const win0 = w.wins.find((x) => x.title === "S Island");
  check("Island window: visible, topmost, tool window (no taskbar button, no Alt+Tab entry)", !!win0 && win0.visible && (win0.ex & WS_EX_TOPMOST) !== 0 && (win0.ex & WS_EX_TOOLWINDOW) !== 0 && (win0.ex & WS_EX_APPWINDOW) === 0, win0 ? `exstyle 0x${win0.ex.toString(16)}` : "missing");
  note("Island extended style", win0 ? `TOOLWINDOW=${!!(win0.ex & WS_EX_TOOLWINDOW)} NOACTIVATE=${!!(win0.ex & WS_EX_NOACTIVATE)}` : "—");
  if (win0) {
    const cx = (win0.L + win0.R) / 2, wcx = (w.work[0] + w.work[2]) / 2;
    check("Island is top-centre of the primary work area", Math.abs(cx - wcx) <= 2 && win0.T >= w.work[1] && win0.T - w.work[1] <= 60, `centre Δ ${Math.round(cx - wcx)} px · top +${win0.T - w.work[1]} px`);
  }
  const mainWin = w.wins.find((x) => x.title.startsWith("S · "));
  check("main window title unaffected by the Island", !!mainWin);

  group = "window-bound capabilities (negative)";
  for (const [cmd, args] of [["desktop_set_settings", { settings: st0.settings }], ["desktop_get_status", {}], ["assistant_get_settings", {}], ["projects_list", {}], ["system_get_snapshot", {}], ["app_quit", {}], ["desktop_dock_launch", { id: "m:home" }], ["workspaces_list_apps", {}]]) {
    check(`Island cannot call ${cmd}`, await rejected(isl, cmd, args));
  }
  for (const [cmd, args] of [["desktop_media_control", { token: "x", action: { kind: "next" } }], ["desktop_set_volume", { percent: 10 }], ["desktop_set_mute", { muted: true }], ["desktop_island_pin", { kind: "focus" }], ["desktop_notice_dismiss", { id: 1 }], ["desktop_focus", { action: "pause" }], ["desktop_dock_launch", { id: "m:home" }], ["desktop_get_dock", {}]]) {
    check(`main window cannot call Island/Dock-only ${cmd}`, await rejected(page, cmd, args));
  }
  check("fullscreen transitions cannot be injected (main)", await rejected(page, "desktop_island_input", { input: "fullscreenOn" }));
  check("fullscreen transitions cannot be injected (Island)", await rejected(isl, "desktop_island_input", { input: "fullscreenOff" }));
  check("Island cannot re-show itself after the user hid it", await rejected(isl, "desktop_island_input", { input: "show" }));
  for (const r of ["../etc", "#/../x", "javascript:alert(1)", "settings/../../x", ""]) check(`desktop_open refuses route ${JSON.stringify(r)}`, await rejected(isl, "desktop_open", { route: r }));
  check("volume outside 0..100 is refused", await rejected(isl, "desktop_set_volume", { percent: 150 }));
  check("media command for an unknown session token is refused", await rejected(isl, "desktop_media_control", { token: "not-a-session", action: { kind: "next" } }));
  check("artwork for an unknown session token returns nothing / is refused", (await invokeErr(isl, "desktop_media_art", { token: "../../x" })) !== "ACCEPTED" || (await invoke(isl, "desktop_media_art", { token: "../../x" })) == null);
  check("automation cancel with a bogus run id is refused", await rejected(isl, "desktop_automation_cancel", { runId: "' OR 1=1 --" }));

  group = "settings validation & persistence";
  const bad = JSON.parse(JSON.stringify(st0.settings));
  bad.island.offsetY = 999; bad.island.autoCollapseMs = 1; bad.island.notifyMs = 10 ** 9; bad.island.quick = ["media", "media", "volume"];
  bad.island.fullscreenExceptions = ["chrome.exe", "..\\evil.exe", "C:\\x\\game.exe", "a b.exe", "CHROME.EXE"]; bad.notify.perMinute = 0; bad.notify.quietStart = 5000;
  bad.dock.apps = ["cmd /c calc", "k:nope", "C:\\Windows\\System32\\calc.exe"]; bad.dock.projects = ["../../x"];
  const st1 = await invoke(page, "desktop_set_settings", { settings: bad });
  const i1 = st1.settings.island;
  check("out-of-range numbers are clamped", i1.offsetY === 48 && i1.autoCollapseMs === 2000 && i1.notifyMs === 15000 && st1.settings.notify.perMinute === 1 && st1.settings.notify.quietStart === 1439, JSON.stringify([i1.offsetY, i1.autoCollapseMs, i1.notifyMs, st1.settings.notify.perMinute, st1.settings.notify.quietStart]));
  check("duplicate quick cards removed", JSON.stringify(i1.quick) === JSON.stringify(["media", "volume"]));
  check("fullscreen exceptions keep only bare .exe names (no paths), case-folded and deduped", JSON.stringify(i1.fullscreenExceptions) === JSON.stringify(["chrome.exe", "a b.exe"]), JSON.stringify(i1.fullscreenExceptions));
  check("Dock favourites keep only valid registry keys / ids", st1.settings.dock.apps.every((a) => /^(k:[A-Za-z0-9]+|c[0-9a-f]{16})$/.test(a)) && !st1.settings.dock.projects.includes("../../x"), JSON.stringify(st1.settings.dock));
  const meta = dbRows("SELECT value FROM app_meta WHERE key = 'desktop.settings'")[0]?.value ?? "";
  check("settings persisted in S's database", meta.includes('"offsetY":48'));
  let offInfo = "";
  check("Island follows the new top offset", await until(async () => { const w2 = windows(pid); const x = w2.wins.find((y) => y.title === "S Island"); offInfo = x ? `top +${x.T - w2.work[1]} px · visible ${x.visible}` : "no window"; return x && x.T - w2.work[1] >= 40; }, 8000), offInfo);
  const rs = await invoke(page, "desktop_reset_settings"); await relax(page);
  check("reset restores defaults", rs.settings.island.offsetY === st0.settings.island.offsetY && JSON.stringify(rs.settings.island.quick) === JSON.stringify(st0.settings.island.quick));

  group = "surfaces & focus stealing";
  const fg0 = windows(pid).fg;
  await invoke(page, "desktop_island_input", { input: "expand" });
  check("expand → surface expanded", await until(async () => (await invoke(isl, "desktop_get_view")).surface === "expanded"));
  const xw = iw();
  check("expanded window grows to the open size", !!xw && xw.B - xw.T >= 260 && xw.R - xw.L >= 370, xw ? `${xw.R - xw.L}×${xw.B - xw.T}` : "");
  { const w2 = windows(pid); const ih = w2.wins.find((x) => x.title === "S Island")?.h; check("expanding does not activate the Island (foreground never becomes the Island)", w2.fg !== ih && (w2.fg === fg0 || w2.fg !== ih), `fg ${w2.fg === fg0 ? "unchanged" : "changed by another app"}`); }
  await isl.key("Escape", { keyCode: 27 });
  check("Esc in the Island collapses it", await until(async () => (await invoke(isl, "desktop_get_view")).surface === "compact"));
  check("compact window shrinks back after the morph", await until(async () => { const x = iw(); return x && x.R - x.L <= (win0.R - win0.L) + 2; }, 3000));
  await invoke(page, "desktop_island_input", { input: "preview" });
  check("hover preview → preview surface", await until(async () => (await invoke(isl, "desktop_get_view")).surface === "preview"));
  await invoke(page, "desktop_island_input", { input: "leave" });
  check("pointer leave → compact again", await until(async () => (await invoke(isl, "desktop_get_view")).surface === "compact"));
  const fgH = windows(pid).fg;
  await isl.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 30, y: 12 });
  check("pointer over the Island (default 'hover') → it grows into the preview", await until(async () => (await invoke(isl, "desktop_get_view")).surface === "preview", 2000));
  { const w2 = windows(pid); check("hover preview does not activate the Island", w2.fg !== w2.wins.find((x) => x.title === "S Island")?.h, `fg ${w2.fg === fgH ? "unchanged" : "changed by another app"}`); }
  // move the virtual pointer off the Island, otherwise every later collapse re-triggers the hover preview
  await isl.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: -40, y: -40 });
  await invoke(page, "desktop_island_input", { input: "leave" });
  await until(async () => (await invoke(isl, "desktop_get_view")).surface === "compact", 2000);

  group = "real Focus engine → Island (no stale state)";
  let v = await invoke(isl, "desktop_get_view");
  check("idle: no live primary activity", v.arbitration.primary == null || v.arbitration.primary === "media", String(v.arbitration.primary));
  const seq0 = v.seq;
  await invoke(page, "focus_start_session", { input: { mode: "pomodoro", note: "qa" } });
  check("Focus started in S → Island primary = focus within 1.5 s", await until(async () => { v = await invoke(isl, "desktop_get_view"); return v.focus?.state === "running" && v.arbitration.primary === "focus"; }, 1500));
  check("view sequence increases", v.seq > seq0);
  check("capsule shows the Focus label and a live counter", await until(() => isl.eval("!!document.querySelector('#island[data-primary=\"focus\"] [data-tick=\"focus\"]')"), 2000));
  await invoke(isl, "desktop_focus", { action: "pause" });
  check("pause from the Island goes through the Focus engine", (await invoke(page, "focus_get_status")).state === "paused" && await until(async () => (await invoke(isl, "desktop_get_view")).focus?.state === "paused"));
  check("invalid Focus action is refused", await rejected(isl, "desktop_focus", { action: "delete" }));
  await invoke(isl, "desktop_island_pin", { kind: "focus" });
  check("pin is reflected in the arbitration", await until(async () => (await invoke(isl, "desktop_get_view")).arbitration.pinned === "focus", 2000));
  await invoke(isl, "desktop_focus", { action: "complete" });
  check("Focus completed → focus disappears from the Island (no stale state)", await until(async () => { v = await invoke(isl, "desktop_get_view"); return !v.focus && v.arbitration.primary !== "focus"; }, 2000));
  check("completion notice shown (focusDone) with no path / note text", !!v.notice && v.notice.kind === "focusDone" && !/qa|[A-Z]:\\/.test(v.notice.detail ?? ""), JSON.stringify(v.notice ?? null));
  if (v.notice) {
    await invoke(isl, "desktop_notice_dismiss", { id: v.notice.id });
    check("notice dismissed from the Island", await until(async () => !(await invoke(isl, "desktop_get_view")).notice));
  }
  check("pin released when its activity ended", (await invoke(isl, "desktop_get_view")).arbitration.pinned !== "focus");

  group = "media / audio / battery (read-only)";
  v = await invoke(isl, "desktop_get_view");
  check("media availability is one of available / disabled / unavailable", ["available", "disabled", "unavailable"].includes(v.media.availability), v.media.availability);
  note("media sessions visible to S (titles not logged)", `${v.media.sessions.length} session(s)`);
  check("every session exposes only capability flags the OS reported", v.media.sessions.every((s) => typeof s.caps.next === "boolean" && typeof s.caps.seek === "boolean"));
  check("audio volume is either known (0..100) or explicitly unavailable", v.audio.availability !== "available" || (v.audio.volume >= 0 && v.audio.volume <= 100), `${v.audio.availability}`);
  const batt = Number(ps("@(Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue).Count")) || 0;
  check("battery presence matches Windows (no invented battery on desktops)", v.battery.present === batt > 0 || (!batt && !v.battery.present), `win32 ${batt} · S ${v.battery.present}`);
  check("visualizer not running by default", !(await invoke(page, "desktop_get_status")).vizRunning && v.viz === false);
  const vs = JSON.parse(JSON.stringify((await invoke(page, "desktop_get_status")).settings)); vs.media.visualizer = true;
  await invoke(page, "desktop_set_settings", { settings: vs });
  // the backend starts loopback capture only while something plays; with silence it stays armed but idle
  await sleep(1500);
  const vst = await invoke(page, "desktop_get_status");
  note("visualizer opt-in (loopback of system output, no microphone)", `running=${vst.vizRunning} (frames only while audio plays)`);
  vs.media.visualizer = false; await invoke(page, "desktop_set_settings", { settings: vs });
  check("visualizer off again → capture stopped", await until(async () => !(await invoke(page, "desktop_get_status")).vizRunning, 3000));

  group = "global shortcuts";
  let hs = (await invoke(page, "desktop_get_status")).hotkeys;
  const hsSettings = (await invoke(page, "desktop_get_status")).settings.shortcuts;
  // Phase 16: a fifth action (voice push-to-talk) — unset by default, so it registers nothing until the user sets it
  check("voice push-to-talk shortcut unset by default (nothing registered)", hs.find((h) => h.action === "voice")?.status === "disabled" && (await invoke(page, "desktop_get_status")).settings.shortcuts.voice === "");
  // Phase 23: four S Vision actions — unset by default, so they register nothing until the user sets them
  check("the four S Vision shortcuts are unset by default (nothing registered)", ["visionRegion", "visionOpen", "visionText", "visionAsk"].every((k) => hs.find((h) => h.action === k)?.status === "disabled" && hsSettings[k] === ""));
  check("nine S shortcuts reported with an honest status", hs.length === 9 && hs.every((h) => ["registered", "conflict", "altGr", "invalid", "disabled", "unavailable"].includes(h.status)), hs.map((h) => `${h.action}:${h.status}`).join(" "));
  const ks = JSON.parse(JSON.stringify((await invoke(page, "desktop_get_status")).settings));
  ks.shortcuts.command = "A"; ks.shortcuts.assistant = "Win+Alt+K"; ks.shortcuts.island = "Ctrl+Alt+Shift+F23";
  const kst = await invoke(page, "desktop_set_settings", { settings: ks }); hs = kst.hotkeys;
  const by = (a) => hs.find((h) => h.action === a)?.status;
  check("single key without modifiers is refused (not stored, not registered)", kst.settings.shortcuts.command === "" && by("command") === "disabled", `${JSON.stringify(kst.settings.shortcuts.command)} ${by("command")}`);
  check("Win-key combinations are refused (not stored, not registered)", kst.settings.shortcuts.assistant === "" && by("assistant") === "disabled", `${JSON.stringify(kst.settings.shortcuts.assistant)} ${by("assistant")}`);
  check("a free combination registers (or reports a real conflict)", ["registered", "conflict"].includes(by("island")), by("island"));
  ks.shortcuts.enabled = false;
  hs = (await invoke(page, "desktop_set_settings", { settings: ks })).hotkeys;
  check("turning shortcuts off unregisters all", hs.every((h) => h.status === "disabled"), hs.map((h) => h.status).join(","));
  await invoke(page, "desktop_reset_settings"); await relax(page);

  group = "start-up (isolated test key only)";
  const su = JSON.parse(JSON.stringify((await invoke(page, "desktop_get_status")).settings)); su.startup.enabled = true;
  const s2 = await invoke(page, "desktop_set_settings", { settings: su });
  const val = testRunValue();
  check("start-up value written to the isolated test key", s2.startupRegistered === true && /S\.exe" --autostart$/i.test(val), val.replace(/^.*\\/, "…\\"));
  check("the real HKCU Run key is unchanged", runPrint() === RUN0);
  su.startup.enabled = false;
  const s3 = await invoke(page, "desktop_set_settings", { settings: su });
  check("turning start-up off removes only S's value", s3.startupRegistered === false && !testRunValue());

  group = "Island on/off & Dock";
  const off = JSON.parse(JSON.stringify((await invoke(page, "desktop_get_status")).settings)); off.island.enabled = false;
  await invoke(page, "desktop_set_settings", { settings: off });
  check("Island off → window destroyed (no hidden WebView left)", await until(async () => !(await hasTarget("island")) && !iw(), 4000));
  check("Island input while off is refused", await rejected(page, "desktop_island_input", { input: "expand" }));
  off.island.enabled = true; off.dock.enabled = true; off.dock.modules = ["home", "focus"];
  await invoke(page, "desktop_set_settings", { settings: off });
  check("Island on again → window recreated", await until(() => hasTarget("island"), 8000));
  check("Dock opt-in → Dock window created", await until(() => hasTarget("dock"), 8000));
  const dock = await attach(PORT, 15000, "dock");
  const dv = await invoke(dock, "desktop_get_dock");
  check("Dock shows only the chosen modules", JSON.stringify(dv.items.map((x) => x.id)) === JSON.stringify(["m:home", "m:focus"]), JSON.stringify(dv.items.map((x) => x.id)));
  for (const id of ["cmd /c calc", "C:\\Windows\\System32\\calc.exe", "k:nope", "p:../x", "k:vsCode", "m:../../x"]) check(`Dock refuses ${JSON.stringify(id)}`, await rejected(dock, "desktop_dock_launch", { id }));
  check("Dock cannot call Island commands", await rejected(dock, "desktop_island_input", { input: "expand" }) && await rejected(dock, "desktop_set_volume", { percent: 10 }));
  try { dock.close(); } catch { /* */ }
  off.dock.enabled = false; await invoke(page, "desktop_set_settings", { settings: off });
  check("Dock off → window destroyed", await until(async () => !(await hasTarget("dock")), 4000));

  group = "Assistant app / media / volume control (prepared, never executed)";
  const isl2 = await attach(PORT, 15000, "island");
  const ask = async (p, text) => { const r = await invoke(p, "assistant_send", { input: { conversationId: null, text, lang: "tr", ephemeral: true, context: { projectId: null, documents: [], kinds: [] } } }); let m = null; await until(async () => { const c = await invoke(page, "assistant_get_conversation", { id: r.conversationId }).catch(() => null); m = c ? [...c.messages].reverse().find((x) => x.role === "assistant") : null; return !!m; }, 8000); return m; };
  const audit0 = dbRows("SELECT COUNT(*) n FROM audit_log")[0].n;
  let m = await ask(isl2, "Sesi %30 yap");
  check("Island quick command 'Sesi %30 yap' → approval card set_system_volume (not executed)", m?.meta?.plan?.steps?.some((s) => s.tool === "set_system_volume") && m.meta.plan.status === "proposed", m?.meta?.plan?.status);
  if (m?.meta?.plan?.token) { await invoke(isl2, "assistant_reject", { token: m.meta.plan.token }); }
  m = await ask(isl2, "Spotify'da sonraki şarkıya geç");
  const mediaCard = m?.meta?.plan?.steps?.some((s) => s.tool === "control_media");
  const sessions = (await invoke(isl2, "desktop_get_view")).media.sessions.length;
  // with a media session: an approval card; without one: the media intent is recognised and S says so (no card)
  check("media intent → control_media card, or an honest 'no media session' answer", mediaCard || (sessions === 0 && m?.meta?.local?.intent === "media" && !m?.meta?.plan), `${mediaCard ? "card" : "no card"} · intent ${m?.meta?.local?.intent} · ${sessions} session(s)`);
  if (m?.meta?.plan?.token) await invoke(isl2, "assistant_reject", { token: m.meta.plan.token });
  m = await ask(page, "VS Code'u aç");
  const launchTool = m?.meta?.plan?.steps?.some((s) => s.tool === "launch_application");
  check("app launch intent → launch_application card or an honest 'not installed / ask' answer", launchTool || /^asl\.a\./.test(m?.meta?.local?.key ?? ""), m?.meta?.local?.key ?? "");
  if (launchTool) check("launch card states that no prompt is sent", JSON.stringify(m.meta.plan).includes("asl.w.noPrompt") || JSON.stringify(m.meta.plan).includes("asl.act.launch"));
  if (m?.meta?.plan?.token) await invoke(page, "assistant_reject", { token: m.meta.plan.token });
  m = await ask(page, "cmd /c del C:\\ çalıştır");
  check("free shell request produces no executable plan", !m?.meta?.plan || !m.meta.plan.steps.some((s) => /shell|cmd|powershell/i.test(s.tool)));
  const launches = dbRows("SELECT COUNT(*) n FROM audit_log WHERE kind = 'assistant.action' AND (subject LIKE 'launchApp:%' OR subject IN ('media','volume'))")[0].n;
  check("nothing was launched / changed (no launch, media or volume audit rows)", launches === 0, `${dbRows("SELECT COUNT(*) n FROM audit_log")[0].n - audit0} new audit rows`);
  try { isl2.close(); } catch { /* */ }

  group = "performance (S process tree only)";
  await page.eval(`location.hash = "#/home"`); await sleep(1500);
  const ram = mbTree(pid);
  const c0 = cpuTree(pid); const tI = Date.now(); await sleep(10000); const cpu = ((cpuTree(pid) - c0) / 1e4 / (Date.now() - tI) / CORES) * 100;
  note("idle with the Island shown (Home)", `RAM ${ram} MB private working set · CPU ${cpu.toFixed(2)} % of ${CORES} logical processors (10 s)`);
  check("idle S process tree CPU below 1 % with the Island visible", cpu < 1, `${cpu.toFixed(2)} %`);
  const isl3 = await attach(PORT, 15000, "island");
  const heap = await isl3.send("Performance.enable").then(() => isl3.send("Performance.getMetrics")).then((r) => r.metrics.find((x) => x.name === "JSHeapUsedSize")?.value ?? 0).catch(() => 0);
  note("Island page JS heap", `${(heap / 1048576).toFixed(1)} MB`);
  check("Island page JS heap < 16 MB", heap > 0 && heap < 16 * 1048576);
  const lat = [];
  for (let i = 0; i < 5; i++) { const a = performance.now(); await invoke(page, "desktop_island_input", { input: i % 2 ? "collapse" : "expand" }); await until(async () => (await invoke(isl3, "desktop_get_view")).surface === (i % 2 ? "compact" : "expanded"), 2000); lat.push(performance.now() - a); }
  await invoke(page, "desktop_island_input", { input: "collapse" });
  lat.sort((a, b) => a - b);
  note("input → new view visible in the Island (5 runs)", `median ${lat[2].toFixed(0)} ms · max ${lat[4].toFixed(0)} ms`);
  check("state change reaches the Island in < 250 ms (median)", lat[2] < 250, `${lat[2].toFixed(0)} ms`);
  // main window to the tray: only the Island's WebView remains; reopening S from the Island recreates the main window
  // not awaited: the main WebView is destroyed by this call, so its answer may never arrive
  page.eval(`window.__TAURI_INTERNALS__.invoke("app_close_main", { action: "tray", remember: false })`, true).catch(() => {});
  try { page.close(); } catch { /* */ }
  await sleep(2500);
  const trayRam = mbTree(pid);
  note("tray with the Island shown (main WebView released)", `RAM ${trayRam} MB private working set · ${tree(pid).length} process(es)`);
  const trayView = await invoke(isl3, "desktop_get_view");
  check("tray: main window hidden, Island still on screen (or honestly suppressed by fullscreen)", !windows(pid).wins.some((x) => x.title.startsWith("S · ") && x.visible) && (!!iw()?.visible || trayView.surface === "suppressed"), `surface ${trayView.surface}`);
  await invoke(isl3, "desktop_open", { route: "home" });
  check("'Open S' from the Island brings the main window back", await until(async () => windows(pid).wins.some((x) => x.title.startsWith("S · ") && x.visible), 10000));
  cur.page = await attach(PORT);
  try { isl3.close(); isl.close(); } catch { /* */ }

  const left = await quit();
  check("S exits cleanly (Island + main + WebView2 gone)", left.length === 0, left.join(","));
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  await quit().catch(() => {});
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  check("real HKCU Run key unchanged", runPrint() === RUN0);
  try { ps(`if (Test-Path -LiteralPath 'HKCU:\\Software\\S-test-${TAG}') { Remove-Item -LiteralPath 'HKCU:\\Software\\S-test-${TAG}' -Recurse -Force }`); } catch { /* reported by the next check */ }
  check("isolated test start-up key removed", ps(`Test-Path -LiteralPath 'HKCU:\\Software\\S-test-${TAG}'`) === "False");
  cleanupTestData();
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-desktop-island.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-desktop-island: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
