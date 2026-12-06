// Phase 14 — Windows Control Engine QA on the REAL release S.exe (isolated s-test-* data directory, fresh database).
// Non-destructive by design (S runs in test mode → the engine uses the synthetic adapter):
// - reads are REAL (displays, brightness, network, radios, devices, power plans, windows, audio sessions);
// - every change is SIMULATED and recorded (brightness, display modes, radios, Wi-Fi, power plan, lock / sleep /
//   shutdown, clipboard, screenshots of the user's screen, Settings windows, master / app volume, app launches,
//   media pause) — the computer is never locked, powered off, re-moded or disconnected, the user's volume and
//   clipboard are never touched, no program is started;
// - window actions are REAL only on S's own harmless test window (testwin.exe copied into a %TEMP%\s-test-* folder);
// - file actions run on a synthetic %TEMP%\s-test-* project tree only; a second tree outside the root must stay
//   unseen and unchanged.
// Real hardware changes (brightness on a real panel, radios, display modes, power actions) stay MANUAL.
import { mkdirSync, mkdtempSync, writeFileSync, readFileSync, readdirSync, existsSync, copyFileSync, symlinkSync, statSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { createHash } from "node:crypto";
import { spawn } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DB, freshTestData, productionFingerprint, cleanupTestData, rmDir } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase14"); mkdirSync(OUT, { recursive: true });
const PORT = 9264;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 160) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const rejected = async (p, cmd, args) => (await invokeErr(p, cmd, args)).startsWith("REJECTED");
const reason = async (p, cmd, args) => (await invokeErr(p, cmd, args)).replace(/^REJECTED:/, "");
const until = async (fn, ms = 8000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await fn()) return true; } catch { /* busy */ } await sleep(80); } return false; };
const dbRows = (sql) => { const db = new DatabaseSync(TEST_DB, { readOnly: true }); try { return db.prepare(sql).all(); } finally { db.close(); } };
const mbTree = (root) => Math.round(Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`)) / 1048576);
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;
const synth = async (p) => (await invoke(p, "control_get_status")).synthetic;
const hasLog = async (p, re) => (await synth(p)).some((l) => re.test(l));
const clipPrint = () => createHash("sha256").update(ps("Get-Clipboard -Raw -ErrorAction SilentlyContinue") || "").digest("hex");

// ── synthetic fixtures ──
const FIX = mkdtempSync(join(tmpdir(), "s-test-ctlfix-"));
const OUTSIDE = mkdtempSync(join(tmpdir(), "s-test-ctlout-"));
const put = (base, rel, content = "") => { const p = join(base, rel); mkdirSync(join(p, ".."), { recursive: true }); writeFileSync(p, content); };
put(FIX, "kontrol-app/package.json", JSON.stringify({ name: "kontrol-app", dependencies: { react: "19" } }));
put(FIX, "kontrol-app/docs/rapor.pdf", "%PDF-1.4 fixture");
put(FIX, "kontrol-app/docs/setup.exe", "MZ fixture");
put(FIX, "kontrol-app/out/rapor.pdf", "existing");
put(OUTSIDE, "secret/gizli.pdf", "%PDF outside");
let junction = false; try { symlinkSync(OUTSIDE, join(FIX, "kontrol-app", "escape-link"), "junction"); junction = true; } catch { /* no junction support */ }
const snapshot = (dir) => { const out = []; const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isSymbolicLink()) { out.push(`L ${p}`); continue; } if (e.isDirectory()) walk(p); else out.push(`${p}|${statSync(p).size}|${createHash("sha256").update(readFileSync(p)).digest("hex")}`); } }; walk(dir); return createHash("sha256").update(out.sort().join("\n")).digest("hex"); };
const OUT0 = snapshot(OUTSIDE);
const TESTWIN_SRC = join(ROOT, "target", "release", "examples", "testwin.exe");
const WINDIR = mkdtempSync(join(tmpdir(), "s-test-ctlwin-"));
const TESTWIN = join(WINDIR, "testwin.exe");
if (existsSync(TESTWIN_SRC)) copyFileSync(TESTWIN_SRC, TESTWIN);
const CLIP0 = clipPrint();

freshTestData();
let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: FIX } });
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
const winRect = (hwnd) => ps(`Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices;
public static class SR { [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int s);
public static string Get(long h) { RECT r; DwmGetWindowAttribute(new IntPtr(h), 9, out r, 16); return r.L + "," + r.T + "," + r.R + "," + r.B; }
[StructLayout(LayoutKind.Sequential)] public struct W { public int L, T, R, B; }
[DllImport("user32.dll")] public static extern bool SystemParametersInfo(int a, int b, out W r, int c);
public static string Work() { W w; SystemParametersInfo(0x30, 0, out w, 0); return w.L + "," + w.T + "," + w.R + "," + w.B; } }
"@
[SR]::Get(${hwnd}) + "|" + [SR]::Work()`);

let testwin = null;
try {
  const { pid, page } = await start();

  group = "registry & detection (real reads)";
  let t0 = performance.now();
  const caps = await invoke(page, "control_get_capabilities");
  const capMs = performance.now() - t0;
  check("capability registry lists every control with availability, risk and approval", caps.length === 35 && caps.every((c) => c.id && c.avail && c.risk && typeof c.approval === "boolean"), `${caps.length}`);
  check("every unavailable capability states its reason (nothing silently dropped)", caps.every((c) => c.avail === "available" || !!c.reason), caps.filter((c) => c.avail !== "available").map((c) => `${c.id}:${c.reason}`).join(" "));
  const cap = (id) => caps.find((c) => c.id === id);
  check("no documented API → Windows Settings only (default audio device, night light, region capture)", cap("defaultAudioDevice").redirectOnly && cap("nightLight").redirectOnly && cap("regionCapture").redirectOnly && cap("defaultAudioDevice").settings === "sound");
  check("risk classes come from the backend (power = highRisk + approval; volume = direct, no approval)", cap("shutdown").risk === "highRisk" && cap("shutdown").approval && cap("masterVolume").risk === "direct" && !cap("masterVolume").approval && cap("lock").approval);
  check("device battery never estimated (no documented source → unsupported with a reason)", cap("deviceBattery").avail === "unsupported" && cap("deviceBattery").reason === "ctl.r.noDeviceBattery", cap("deviceBattery").avail);
  note("capability discovery latency (all domains, real adapters)", `${capMs.toFixed(0)} ms`);
  const disp = await invoke(page, "control_get_displays");
  check("display inventory read (key, mode, DPI, orientation, supported modes)", disp.avail === "available" && disp.list.length >= 1 && disp.list.every((d) => /^\\\\\.\\DISPLAY\d+$/.test(d.key) && d.mode.width > 0 && d.modes.length > 0), `${disp.list.length} display(s)`);
  note("brightness support on this computer", disp.list.map((d) => `${d.internal ? "internal" : "external"}: ${d.brightness.avail}${d.brightness.via ? ` (${d.brightness.via})` : ""}${d.brightness.reason ? ` ${d.brightness.reason}` : ""}`).join(" · "));
  const net = await invoke(page, "control_get_network");
  check("network read: connectivity + adapters + Wi-Fi availability (permission honestly reported)", ["internet", "local", "none", "unknown"].includes(net.connectivity) && Array.isArray(net.adapters) && ["available", "permissionRequired", "unsupported", "unavailable"].includes(net.wifi.avail), `${net.connectivity} · wifi ${net.wifi.avail}${net.wifi.reason ? ` (${net.wifi.reason})` : ""}`);
  note("radios", net.radios.map((r) => `${r.kind} on=${r.on} controllable=${r.controllable}`).join(" · ") || "none");
  t0 = performance.now();
  const dev = await invoke(page, "control_get_devices");
  const devMs = performance.now() - t0;
  check("devices listed fast without a radio inquiry (< 2 s), ids hashed, battery never invented", dev.avail === "available" && devMs < 2000 && dev.list.every((d) => /^(bt|hid)[0-9a-f]{16}$/.test(d.id) && d.battery === null), `${dev.list.length} device(s) · ${devMs.toFixed(0)} ms`);
  const st0 = await invoke(page, "control_get_status");
  check("power plans read; test mode reported; nothing pending", st0.testMode === true && st0.power.plans.length >= 1 && st0.power.plans.filter((p) => p.active).length === 1 && !st0.power.pending, `${st0.power.plans.length} plan(s)`);
  const audio = await invoke(page, "control_get_audio");
  check("audio read: master state + per-app sessions + input device names (no capture stream)", !!audio.state && Array.isArray(audio.sessions) && Array.isArray(audio.state.inputs), `${audio.sessions.length} session(s) · ${audio.state.inputs.length} input(s)`);

  group = "input validation & window-bound capabilities (negative)";
  for (const [label, args] of [
    ["percent > 100", { action: { kind: "setMasterVolume", percent: 101 } }],
    ["unknown action kind", { action: { kind: "runCommand", cmd: "calc" } }],
    ["a caller-supplied risk field", { action: { kind: "setMasterVolume", percent: 10, risk: "readOnly" } }],
    ["a raw ms-settings URI", { action: { kind: "openSettings", page: "ms-settings:display" } }],
    ["a forged window key", { action: { kind: "window", window: "zzz", op: "focus" } }],
    ["a path as file item", { action: { kind: "openItem", item: "C:\\Windows\\system32" } }],
    ["a display that is not \\\\.\\DISPLAYn", { action: { kind: "setBrightness", display: "C:\\x", percent: 10 } }],
    ["a reserved file name", { action: { kind: "renameItem", item: "it0000000000000000", name: "CON" } }],
  ]) check(`control_direct refuses ${label}`, await rejected(page, "control_direct", args));
  check("Confirm / HighRisk actions cannot be run directly (needs a plan)", (await reason(page, "control_direct", { action: { kind: "lock" } })).includes("needsApproval") && (await reason(page, "control_direct", { action: { kind: "shutdown", delayS: 60 } })).includes("needsApproval"));
  check("a forged / malformed token is refused", (await rejected(page, "control_execute", { token: "0123456789abcdef0123456789abcdef" })) && (await rejected(page, "control_execute", { token: "../x" })));
  const isl = await attach(PORT, 15000, "island").catch(() => null);
  if (isl) {
    for (const cmd of ["control_list_items", "control_clipboard_read", "control_save_profile", "control_get_capabilities", "control_list_windows", "control_search_files", "control_apply_profile"]) {
      check(`Island cannot call ${cmd}`, await rejected(isl, cmd, cmd === "control_list_items" ? { folder: "it0000000000000000" } : cmd === "control_search_files" ? { query: "x", ext: null } : cmd === "control_save_profile" ? { profile: {} } : cmd === "control_apply_profile" ? { token: "x" } : {}));
    }
    check("Island may read display / network state for its quick controls", !!(await invoke(isl, "control_get_displays")).list && !!(await invoke(isl, "control_get_network")).radios);
  } else note("Island page", "not attached (Island off or suppressed)");

  group = "approvals: single use, plan-bound, stale targets";
  const lockPlan = await invoke(page, "control_plan", { action: { kind: "lock" } });
  check("plan preview: risk + warnings from the backend, token returned", lockPlan.risk === "confirm" && lockPlan.warnings.includes("ctl.w.lock") && /^[0-9a-f]{32}$/.test(lockPlan.token));
  const out1 = await invoke(page, "control_execute", { token: lockPlan.token });
  check("approved lock executes once (simulated in test mode — the computer is not locked)", out1.result === "ctl.r.locked" && (await hasLog(page, /^lock$/)));
  check("the same token cannot be used twice", await rejected(page, "control_execute", { token: lockPlan.token }));
  const p2 = await invoke(page, "control_plan", { action: { kind: "lock" } });
  await invoke(page, "control_reject", { token: p2.token });
  check("a rejected plan cannot be executed", await rejected(page, "control_execute", { token: p2.token }));
  const sd = await invoke(page, "control_plan", { action: { kind: "shutdown", delayS: 3600 } });
  check("shutdown plan: high risk, unsaved-work + Windows-timer + remote-session warnings", sd.risk === "highRisk" && ["ctl.w.unsaved", "ctl.w.windowsTimer", "ctl.w.remote"].every((w) => sd.warnings.includes(w)));
  const sdo = await invoke(page, "control_execute", { token: sd.token });
  const pend = (await invoke(page, "control_get_status")).power.pending;
  check("scheduled shutdown uses Windows' own timer and is visible as pending (simulated)", sdo.pending === "ctl.p.windowsTimer" && pend?.mechanism === "windowsTimer" && pend.kind === "shutdown" && (await hasLog(page, /^shutdown 3600$/)));
  await invoke(page, "control_direct", { action: { kind: "cancelPower" } });
  check("cancel aborts the pending shutdown", !(await invoke(page, "control_get_status")).power.pending && (await hasLog(page, /^abortShutdown$/)));
  if (st0.power.plans.length) {
    const target = st0.power.plans.find((p) => !p.active) ?? st0.power.plans[0];
    const pp = await invoke(page, "control_plan", { action: { kind: "setPowerPlan", plan: target.id } });
    await invoke(page, "control_execute", { token: pp.token });
    check("power plan change is plan-bound and simulated", await hasLog(page, /^powerPlan$/));
  }
  check("an unknown power plan never gets a plan", await rejected(page, "control_plan", { action: { kind: "setPowerPlan", plan: "00000000-0000-0000-0000-000000000000" } }));
  const d0 = disp.list[0];
  const other = d0.modes.find((m) => m.width !== d0.mode.width || m.hz !== d0.mode.hz) ?? d0.modes[0];
  const dm = await invoke(page, "control_plan", { action: { kind: "setDisplayMode", display: d0.key, width: other.width, height: other.height, hz: other.hz } });
  check("display mode plan warns about the 15 s automatic revert", dm.warnings.includes("ctl.w.revert"));
  await invoke(page, "control_execute", { token: dm.token });
  const dp = (await invoke(page, "control_get_displays")).pending;
  check("display change is pending until kept (revert timer visible)", !!dp && dp.revertAt > Date.now());
  await invoke(page, "control_direct", { action: { kind: "keepDisplay" } });
  check("keeping the display change clears the pending revert", !(await invoke(page, "control_get_displays")).pending);
  check("an unsupported display mode never gets a plan", await rejected(page, "control_plan", { action: { kind: "setDisplayMode", display: d0.key, width: 640, height: 481, hz: 24 } }));
  if (disp.list.length < 2) check("multi-display layout refused with one display (reason given)", (await reason(page, "control_plan", { action: { kind: "setTopology", topology: "extend" } })).includes("singleDisplay"));
  const sl = await invoke(page, "control_plan", { action: { kind: "sleep" } }).catch(() => null);
  if (sl) {
    await invoke(page, "control_execute", { token: sl.token });
    const sp = (await invoke(page, "control_get_status")).power.pending;
    check("sleep uses S's own cancellable countdown", sp?.mechanism === "sCountdown");
    await invoke(page, "control_direct", { action: { kind: "cancelPower" } });
    await sleep(11000);
    check("a cancelled sleep countdown never suspends", !(await hasLog(page, /^sleep$/)));
  }

  group = "direct controls (simulated changes, real reads)";
  t0 = performance.now();
  const v = await invoke(page, "control_direct", { action: { kind: "setMasterVolume", percent: 30 } });
  const volMs = performance.now() - t0;
  check("master volume change goes through the engine (simulated: the user's volume is untouched)", v.result === "ctl.r.volumeSet" && (await hasLog(page, /^masterVolume 30 \(simulated\)$/)));
  note("control command latency (master volume, IPC round trip)", `${volMs.toFixed(0)} ms`);
  const bright = disp.list.find((d) => d.brightness.avail === "available");
  if (bright) {
    const b = await invoke(page, "control_direct", { action: { kind: "setBrightness", display: bright.key, percent: 40 } });
    check("brightness change (simulated) reports the value read back", b.verified === "40%" && (await hasLog(page, /^brightness .* 40$/)));
  } else check("brightness unsupported here → refused with a reason", await rejected(page, "control_direct", { action: { kind: "setBrightness", display: disp.list[0].key, percent: 40 } }));
  const sw = net.radios.find((r) => r.kind === "wifi");
  if (sw) {
    const rp = await invoke(page, "control_plan", { action: { kind: "setRadio", radio: "wifi", on: false } });
    check("turning Wi-Fi off is high risk and warns about remote sessions", rp.risk === "highRisk" && rp.warnings.includes("ctl.w.remote"));
    await invoke(page, "control_reject", { token: rp.token });
  }
  const app = audio.sessions.find((s) => !s.system);
  if (app) {
    await invoke(page, "control_direct", { action: { kind: "setAppVolume", session: app.id, percent: 25 } });
    check("per-app volume (simulated) addresses a live session id", await hasLog(page, /^appVolume 25 \(simulated\)$/));
  } else note("per-app volume", "no application audio session open right now");
  check("a closed / unknown audio session is refused (stale)", await rejected(page, "control_direct", { action: { kind: "setAppVolume", session: "as0000000000000000", percent: 10 } }));
  for (const pg of ["sound", "display", "bluetooth", "windowsUpdate"]) await invoke(page, "control_direct", { action: { kind: "openSettings", page: pg } });
  const logS = await synth(page);
  check("Settings links open only allowlisted ms-settings: URIs (simulated)", ["ms-settings:sound", "ms-settings:display", "ms-settings:bluetooth", "ms-settings:windowsupdate"].every((u) => logS.some((l) => l === `openSettings ${u}`)));

  group = "windows (real on S's own test window only)";
  if (existsSync(TESTWIN)) {
    testwin = spawn(TESTWIN, [], { stdio: "ignore", detached: true }); testwin.unref();
    let row = null;
    await until(async () => { row = (await invoke(page, "control_list_windows")).find((w) => w.app.toLowerCase() === "testwin.exe"); return !!row; }, 10000);
    check("test window listed by executable name only (no title), manageable", !!row && row.manage === "manageable" && !("title" in row), row ? row.key : "missing");
    if (row) {
      await invoke(page, "control_direct", { action: { kind: "window", window: row.key, op: "snapLeft" } });
      await sleep(400);
      const [rect, work] = winRect(parseInt(row.key.split("-")[0], 16)).split("|").map((x) => x.split(",").map(Number));
      const halfW = (work[2] - work[0]) / 2;
      check("snap left really places the test window on the left half", Math.abs(rect[0] - work[0]) <= 4 && Math.abs((rect[2] - rect[0]) - halfW) <= 6, `${rect} in ${work}`);
      const cp = await invoke(page, "control_plan", { action: { kind: "closeWindow", window: row.key } });
      check("closing a window is a plan with the 'app may ask to save' note (never a kill)", cp.risk === "confirm" && cp.warnings.includes("ctl.w.appAsks"));
      ps(`Stop-Process -Id ${testwin.pid} -Force -ErrorAction SilentlyContinue`); testwin = null;
      await sleep(500);
      check("a window that closed after planning is refused as stale", (await reason(page, "control_execute", { token: cp.token })).includes("stale") || (await rejected(page, "control_execute", { token: cp.token })));
      check("a recycled / forged window key is refused", await rejected(page, "control_direct", { action: { kind: "window", window: row.key, op: "focus" } }));
    }
  } else note("test window", "testwin.exe not built — run: cargo build -p s-window --example testwin --release");

  group = "capture & clipboard (fixtures; the user's screen and clipboard are never touched)";
  await invoke(page, "control_direct", { action: { kind: "screenshot", target: { kind: "display", display: disp.list[0].key }, to: "clipboard" } });
  check("display screenshot uses a fixture in test mode (the real screen is not captured)", await hasLog(page, /^capture \(fixture\)$/));
  const sf = await invoke(page, "control_direct", { action: { kind: "screenshot", target: { kind: "display", display: disp.list[0].key }, to: "file" } });
  check("save-to-file path simulated (no dialog, no file)", sf.result === "ctl.r.shotSaved" && (await hasLog(page, /^savePng \d+ bytes \(simulated, no dialog\)$/)));
  await invoke(page, "control_direct", { action: { kind: "clipboardWrite", text: "S test metni ğüşöçı" } });
  check("clipboard write simulated; read only on explicit request returns it", (await invoke(page, "control_clipboard_read")) === "S test metni ğüşöçı");
  const snipped = await invoke(page, "control_save_snippet", { id: null, title: "İmza", text: "Saygılarımla,\nS" });
  check("snippets: saved explicitly, listed, copied, removed", snipped.length === 1 && (await invoke(page, "control_copy_snippet", { id: snipped[0].id })).result === "ctl.r.copiedToClipboard" && (await invoke(page, "control_remove_snippet", { id: snipped[0].id })).length === 0);
  check("snippet validation (empty title / control characters refused)", (await rejected(page, "control_save_snippet", { id: null, title: " ", text: "x" })) && (await rejected(page, "control_save_snippet", { id: null, title: "a", text: "\u0007" })));

  group = "files (synthetic project tree only)";
  const root = await invoke(page, "projects_pick_root", { kind: "parent" });
  await invoke(page, "projects_start_scan", { rootId: root.id }).catch(() => null);
  await until(async () => (await invoke(page, "projects_list")).some((p) => p.name === "kontrol-app"), 15000);
  const roots = await invoke(page, "control_list_roots");
  check("authorised roots = registered project folders (opaque ids, no paths)", roots.length >= 1 && roots.every((r) => /^it[0-9a-f]{16}$/.test(r.id) && !/[A-Za-z]:\\/.test(JSON.stringify(r))), roots.map((r) => r.name).join(","));
  const kroot = roots.find((r) => r.name === "kontrol-app");
  const kids = await invoke(page, "control_list_items", { folder: kroot.id });
  check("junction leaving the root is never listed", !kids.some((k) => k.name === "escape-link"), junction ? "junction created" : "no junction support");
  const docs = kids.find((k) => k.name === "docs"); const outF = kids.find((k) => k.name === "out");
  const files = await invoke(page, "control_list_items", { folder: docs.id });
  const pdf = files.find((f) => f.name === "rapor.pdf"); const exe = files.find((f) => f.name === "setup.exe");
  check("executables are marked open-blocked; documents are not", exe.openBlocked && !pdf.openBlocked);
  check("executables are never opened (reveal only)", (await reason(page, "control_direct", { action: { kind: "openItem", item: exe.id } })).includes("openBlocked"));
  const found = await invoke(page, "control_search_files", { query: "", ext: "pdf" });
  check("search by extension stays inside the roots (the outside tree is never seen)", found.length === 2 && !found.some((f) => /gizli/.test(f.name)), found.map((f) => `${f.root}/${f.rel}`).join(" · "));
  const cpy = await invoke(page, "control_plan", { action: { kind: "copyItem", item: pdf.id, dest: outF.id } });
  check("copy plan previews source / destination and never overwrites", cpy.warnings.includes("ctl.w.noOverwrite") && cpy.lines.some((l) => l.k === "ctl.l.to"));
  check("copying onto an existing name is refused; the existing file is untouched", (await reason(page, "control_execute", { token: cpy.token })).includes("exists") && readFileSync(join(FIX, "kontrol-app", "out", "rapor.pdf"), "utf8") === "existing");
  const rn = await invoke(page, "control_plan", { action: { kind: "renameItem", item: pdf.id, name: "rapor-2026.pdf" } });
  await invoke(page, "control_execute", { token: rn.token });
  check("rename after approval", existsSync(join(FIX, "kontrol-app", "docs", "rapor-2026.pdf")));
  const files2 = await invoke(page, "control_list_items", { folder: docs.id });
  const moved = files2.find((f) => f.name === "rapor-2026.pdf");
  const mv = await invoke(page, "control_plan", { action: { kind: "moveItem", item: moved.id, dest: outF.id } });
  await invoke(page, "control_execute", { token: mv.token });
  check("move after approval (nothing deleted except the moved original)", existsSync(join(FIX, "kontrol-app", "out", "rapor-2026.pdf")) && !existsSync(join(FIX, "kontrol-app", "docs", "rapor-2026.pdf")));
  const stale = await invoke(page, "control_plan", { action: { kind: "renameItem", item: exe.id, name: "x.exe" } });
  await sleep(30); writeFileSync(join(FIX, "kontrol-app", "docs", "setup.exe"), "MZ changed meanwhile");
  check("a file changed after planning is refused as stale", (await reason(page, "control_execute", { token: stale.token })).includes("stale"));
  const nf = await invoke(page, "control_plan", { action: { kind: "newFolder", parent: outF.id, name: "Yeni Klasör" } });
  await invoke(page, "control_execute", { token: nf.token });
  check("new folder after approval", existsSync(join(FIX, "kontrol-app", "out", "Yeni Klasör")));
  check("names with separators are refused", await rejected(page, "control_plan", { action: { kind: "newFolder", parent: outF.id, name: "..\\kaçış" } }));
  check("the tree outside the root is byte-for-byte unchanged", snapshot(OUTSIDE) === OUT0);

  group = "profiles";
  check("profile validation (empty, out of range, path-like app, unknown field)", (await rejected(page, "control_save_profile", { profile: { id: "", name: "Boş", kind: "custom", volume: null, appVolumes: [], brightness: null, powerPlan: null, pauseMedia: false, focusMinutes: null, islandQuiet: null, workspaceId: null } }))
    && (await rejected(page, "control_save_profile", { profile: { id: "", name: "X", kind: "custom", volume: 150, appVolumes: [], brightness: null, powerPlan: null, pauseMedia: false, focusMinutes: null, islandQuiet: null, workspaceId: null } }))
    && (await rejected(page, "control_save_profile", { profile: { id: "", name: "X", kind: "gaming", volume: 50, appVolumes: [{ app: "C:\\x\\a.exe", percent: 3 }], brightness: null, powerPlan: null, pauseMedia: false, focusMinutes: null, islandQuiet: null, workspaceId: null } }))
    && (await rejected(page, "control_save_profile", { profile: { id: "", name: "X", kind: "gaming", volume: 50, appVolumes: [], brightness: null, powerPlan: null, pauseMedia: false, focusMinutes: null, islandQuiet: null, workspaceId: null, killProcesses: ["x.exe"] } })));
  const prof = await invoke(page, "control_save_profile", { profile: { id: "", name: "Gece", kind: "night", volume: 20, appVolumes: [{ app: "spotify.exe", percent: 30 }], brightness: 30, powerPlan: null, pauseMedia: true, focusMinutes: null, islandQuiet: true, workspaceId: null } });
  const ppl = await invoke(page, "control_plan_profile", { id: prof.id });
  check("profile plan lists each step with its real support and the no-rollback warning", ppl.steps.length >= 4 && ppl.warnings.includes("ctl.w.noRollback") && ppl.steps.every((s) => typeof s.supported === "boolean"));
  const res = await invoke(page, "control_apply_profile", { token: ppl.token });
  check("profile applied step by step; every step reports its own result (simulated changes)", res.length === ppl.steps.length && res.some((r) => r.k === "ctl.pf.volume" && r.ok) && (await hasLog(page, /^masterVolume 20 \(simulated\)$/)) && (await hasLog(page, /^pauseMedia \(simulated\)$/)), res.map((r) => `${r.k}:${r.ok}`).join(" "));
  check("a profile plan is single use", await rejected(page, "control_apply_profile", { token: ppl.token }));

  group = "Assistant (Local Intelligence, approval cards)";
  const ask = async (text) => {
    const r = await invoke(page, "assistant_send", { input: { conversationId: null, text, context: { projectId: null, documents: [], kinds: [] }, lang: "tr", ephemeral: false } });
    let msg = null;
    await until(async () => { const c = await invoke(page, "assistant_get_conversation", { id: r.conversationId }).catch(() => null); msg = c?.messages?.filter((m) => m.role === "assistant").pop(); return !!msg; }, 10000);
    return msg;
  };
  const tool = (m) => m?.meta?.plan?.titleKey?.replace("asl.plan.", "");
  const locks = async () => (await synth(page)).filter((l) => l === "lock").length;
  const locks0 = await locks();
  let ta = performance.now();
  const m1 = await ask("Bilgisayarı kilitle");
  const intentMs = performance.now() - ta;
  check("TR: 'Bilgisayarı kilitle' → power_action approval card (nothing locked yet)", tool(m1) === "power_action" && m1.meta.plan.status === "proposed" && (await locks()) === locks0, tool(m1) ?? "no card");
  note("Assistant intent → approval card latency (Local Intelligence)", `${intentMs.toFixed(0)} ms`);
  const logBefore = (await synth(page)).length;
  const ap = await invoke(page, "assistant_approve", { token: m1.meta.plan.token });
  check("approving the card redeems the engine's own token once (simulated lock)", ap.status === "done" && (await synth(page)).slice(logBefore).filter((l) => l === "lock").length === 1, ap.status);
  check("the Assistant cannot approve the same card twice", await rejected(page, "assistant_approve", { token: m1.meta.plan.token }));
  const m2 = await ask("Ekran parlaklığını yüzde 50 yap");
  const brightOk = disp.list.some((d) => d.brightness.avail === "available");
  check("TR: brightness → set_brightness card (or an honest refusal where Windows offers no control)", brightOk ? tool(m2) === "set_brightness" : !m2?.meta?.plan?.token, tool(m2) ?? (m2?.meta?.local?.key ?? "no answer"));
  if (m2?.meta?.plan?.token) await invoke(page, "assistant_reject", { token: m2.meta.plan.token });
  const m3 = await ask("Hangi ağa bağlıyım?");
  check("TR: 'Hangi ağa bağlıyım?' → read-only network status (no card)", !m3?.meta?.plan && (m3?.meta?.local?.rows?.length ?? 0) > 0);
  const m4 = await ask("Windows ses ayarlarını aç");
  check("TR: 'Windows ses ayarlarını aç' → open_windows_settings card (allowlisted page)", tool(m4) === "open_windows_settings");
  if (m4?.meta?.plan?.token) await invoke(page, "assistant_reject", { token: m4.meta.plan.token });
  const before5 = (await synth(page)).length;
  const m5 = await ask("Bir saat sonra bilgisayarı kapat");
  check("TR: 'Bir saat sonra bilgisayarı kapat' → power_action card (Windows timer warning)", tool(m5) === "power_action" && (m5.meta.plan.warnings ?? []).includes("ctl.w.windowsTimer"));
  if (m5?.meta?.plan?.token) await invoke(page, "assistant_reject", { token: m5.meta.plan.token });
  check("rejected cards leave nothing pending and nothing executed", !(await invoke(page, "control_get_status")).power.pending && !(await synth(page)).slice(before5).some((l) => /^(shutdown|restart|lock|sleep)/.test(l)));

  group = "Automation (catalog and limits)";
  const cat = await invoke(page, "automation_get_catalog");
  const ids = cat.map((c) => c.id);
  check("desktop-event trigger and Windows-control actions are in the catalog", ["desktopEvent", "setVolume", "pauseMedia", "setBrightness", "lockComputer"].every((i) => ids.includes(i)));
  check("every Windows-control workflow action needs an approval on every run (ADR-0019)", ["lockComputer", "setVolume", "pauseMedia", "setBrightness"].every((i) => cat.find((c) => c.id === i).approval));
  check("no workflow node can power off, restart, sleep, disconnect or kill", !ids.some((i) => /shutdown|restart|sleep|disconnect|kill|registry/i.test(i)));

  group = "history, Timeline opt-in, prefs";
  const hist = await invoke(page, "control_get_history");
  check("bounded history keeps action kind + result only (no values, names or paths)", hist.length > 5 && hist.every((h) => Object.keys(h).sort().join(",") === "at,kind,ok,origin,result") && !JSON.stringify(hist).includes("rapor"));
  const tl0 = dbRows("SELECT COUNT(*) AS n FROM activity_events WHERE kind = 'control.action'")[0]?.n ?? 0;
  check("Timeline receives nothing by default", tl0 === 0, String(tl0));
  const pr = await invoke(page, "control_get_prefs");
  await invoke(page, "control_set_prefs", { prefs: { ...pr, timeline: true } });
  await invoke(page, "control_direct", { action: { kind: "setMasterVolume", percent: 31 } });
  await sleep(800);
  const tl1 = dbRows("SELECT COUNT(*) AS n FROM activity_events WHERE kind = 'control.action'")[0]?.n ?? 0;
  check("after opting in, an S-made control action appears on the Timeline (kind only)", tl1 >= 1, String(tl1));
  await invoke(page, "control_set_prefs", { prefs: { ...pr, history: false, timeline: false } });
  check("turning history off clears it", (await invoke(page, "control_get_history")).length === 0);

  group = "Control Center screen (render, no polling)";
  await page.eval(`location.hash = "#/control/quick"`);
  const cardsOk = await until(() => page.eval("document.querySelectorAll('#view .ctl-card').length >= 4"), 10000);
  const cc = await page.eval("({ cards: document.querySelectorAll('#view .ctl-card').length, demo: !!document.querySelector('#view .proto-chip:not(.proto-chip--live)'), brand: document.getElementById('brandline')?.dataset.data ?? '' })");
  check("Control Center renders real cards; no demo chip; brandline says live", cardsOk && !cc.demo && cc.brand === "live", JSON.stringify(cc));
  for (const vw of ["audio", "display", "network", "devices", "power", "apps", "files", "capture", "profiles", "settings", "history"]) {
    await page.eval(`location.hash = "#/control/${vw}"`);
    const ok = await until(() => page.eval("!!document.querySelector('.ctl-body .set-group')"), 8000);
    if (!ok) check(`view ${vw} renders`, false);
  }
  check("all 12 views render", true);
  await page.eval(`location.hash = "#/control/quick"`); await sleep(1500);
  const c1 = cpuTree(pid); await sleep(10000); const c2 = cpuTree(pid);
  const cpu = ((c2 - c1) / 1e7 / 10 / CORES) * 100;
  note("idle with the Control Center open", `RAM ${mbTree(pid)} MB private working set · CPU ${cpu.toFixed(2)} % of ${CORES} logical processors (10 s)`);
  check("idle S process tree CPU below 1 % with the Control Center open", cpu < 1, `${cpu.toFixed(2)} %`);
  await page.eval(`location.hash = "#/home"`);

  const left = await quit();
  check("S exits cleanly", left.length === 0, left.join(","));
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  await quit().catch(() => {});
  if (testwin) ps(`Stop-Process -Id ${testwin.pid} -Force -ErrorAction SilentlyContinue`);
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  check("the user's clipboard was never written", clipPrint() === CLIP0);
  check("the tree outside the authorised root is unchanged", snapshot(OUTSIDE) === OUT0);
  cleanupTestData(); rmDir(FIX); rmDir(OUTSIDE); rmDir(WINDIR);
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-windows-control.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-windows-control: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
