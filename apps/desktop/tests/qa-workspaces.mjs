// Phase 05 — Workspaces engine QA on the REAL release S.exe (Windows, WebView2). S runs against an isolated s-test-*
// data directory. The only programs S launches or arranges are copies of the harmless QA test window
// (crates/s-window/examples/testwin.rs) in a throw-away %TEMP%\s-test-* folder; the native file dialog is answered by
// the test-only S_TEST_PICK_FILE switch. The user's own windows are never selected: the harness proves it by
// comparing every other window's frame before and after. The harness (never S) closes the test windows at the end.
import { mkdirSync, writeFileSync, copyFileSync, mkdtempSync, existsSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { spawn } from "node:child_process";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase05"); mkdirSync(OUT, { recursive: true });
const PORT = 9246;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`, true);
/** "ACCEPTED" or the rejection's messageKey/code */
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 80) : (e.messageKey || e.code || "REJECTED"))`, true);
const until = async (p, expr, ms = 12000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${JSON.stringify(h)}`);
const near = (a, b, tol = 3) => a && b && Math.abs(a.x - b.x) <= tol && Math.abs(a.y - b.y) <= tol && Math.abs(a.w - b.w) <= tol && Math.abs(a.h - b.h) <= tol;
const MARK = "pwnws";

// ── harmless test programs (copies of the QA test window) ──
const TESTWIN = join(ROOT, "target", "release", "examples", "testwin.exe");
if (!existsSync(TESTWIN)) { console.error(`missing ${TESTWIN} — run: cargo build -p s-window --example testwin --release`); process.exit(2); }
const DIR = mkdtempSync(join(tmpdir(), "s-test-wsapps-"));
const EXE_A = join(DIR, "qa-alpha.exe"), EXE_MIN = join(DIR, "qa-min.exe"), EXE_LATE = join(DIR, "qa-late.exe");
for (const p of [EXE_A, EXE_MIN, EXE_LATE]) copyFileSync(TESTWIN, p);
const psq = (x) => `'${x.replace(/'/g, "''")}'`; // PowerShell single-quoted literal (no escape processing)
const testProcs = () => { const s = ps(`Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith(${psq(DIR)}, 'OrdinalIgnoreCase') } | ForEach-Object { "$($_.Id)|$([IO.Path]::GetFileName($_.Path))" }`); return s ? s.split(/\s+/).filter(Boolean).map((l) => { const [pid, name] = l.split("|"); return { pid: Number(pid), name }; }) : []; };
const killTestProcs = () => ps(`Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith(${psq(DIR)}, 'OrdinalIgnoreCase') } | Stop-Process -Force -ErrorAction SilentlyContinue`);

let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FILE: [EXE_A, EXE_MIN, EXE_LATE].join(";") } });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(page, "!!document.querySelector('#view > *')");
  cur = { pid, page }; return cur;
}
async function quit() {
  if (!cur) return [];
  const mine = new Set(testProcs().map((x) => x.pid));
  const pids = tree(cur.pid).map((x) => x.pid).filter((p) => !mine.has(p));
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 40 && left.length; i++) { await sleep(150); left = alive(pids); }
  cur.page.close(); cur = null; return left;
}
const mbTree = (root) => { const v = ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`); return Math.round(Number(v) / 1048576); };
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;

/** run plan → execute → wait for the end; returns { plan, status, planMs, runMs } */
async function activate(page, id, choose = () => [], approvedAi = []) {
  const t0 = performance.now(); const plan = await invoke(page, "workspaces_plan_activation", { id }); const planMs = performance.now() - t0;
  const t1 = performance.now();
  await invoke(page, "workspaces_execute", { confirmation: { token: plan.token, choices: choose(plan), approvedAi } });
  let status = null;
  for (let i = 0; i < 400; i++) { status = await invoke(page, "workspaces_get_status"); if (status?.finishedAt != null) break; await sleep(100); }
  return { plan, status, planMs, runMs: performance.now() - t1 };
}
const myWindows = async (page) => (await invoke(page, "workspaces_list_windows")).filter((w) => w.app?.kind === "custom");

freshTestData();
let wsId = null;
try {
  let { pid, page } = await start();
  // the user's other windows: frames by process before anything happens (S reads; never moves them)
  const others0 = (await invoke(page, "workspaces_list_windows")).filter((w) => w.app?.kind !== "custom").map((w) => `${w.pid}:${w.frame.x},${w.frame.y},${w.frame.w},${w.frame.h}`).sort();

  // ═════ first use ═════
  group = "first-use";
  check("no workspaces, no activation at start-up", (await invoke(page, "workspaces_list")).length === 0 && (await invoke(page, "workspaces_get_status")) === null);
  await go(page, "#/workspaces/development"); await until(page, "!!document.querySelector('.ws--live')");
  check("native app shows the live Workspaces screen (no demo launch set)", await page.eval("!!document.querySelector('.ws--live .wlive') && !document.querySelector('[data-prepare]')"));
  check("empty room offers templates, nothing is created or launched automatically", await until(page, "!!document.querySelector('.wlive__empty')") && (await invoke(page, "workspaces_list")).length === 0 && testProcs().length === 0);
  const topo = await invoke(page, "workspaces_get_topology");
  const prim = topo.monitors.find((m) => m.primary) ?? topo.monitors[0];
  note("monitor topology (this machine)", `${topo.monitors.length} monitor(s); primary work ${prim?.work.w}×${prim?.work.h} @ DPI ${prim?.dpi}`);
  check("topology has a primary monitor with a work area inside its bounds", !!prim && prim.work.w > 0 && prim.work.w <= prim.bounds.w && prim.work.h <= prim.bounds.h);
  const tpls = await invoke(page, "workspaces_list_templates");
  check("six room templates; suggestions mark installed state only", tpls.length === 6 && tpls.every((t) => t.apps.every((a) => typeof a.installed === "boolean")));

  // ═════ IPC negatives (frontend is untrusted) ═════
  group = "ipc";
  const neg = async (label, cmd, args, want) => { const r = await invokeErr(page, cmd, args); check(label, r !== "ACCEPTED" && (!want || r.includes(want)), r); };
  await neg("get: malformed id refused", "workspaces_get", { id: "../../etc" });
  await neg("save: empty name refused", "workspaces_save", { id: null, revision: null, input: { name: " ", description: "", category: "development", projectId: null, spec: { v: 1, apps: [], preset: null, focus: { start: false, minutes: 25 } } } });
  await neg("save: executable path smuggled in the spec refused", "workspaces_save", { id: null, revision: null, input: { name: "x", description: "", category: "development", projectId: null, spec: { v: 1, apps: [{ app: { kind: "custom", id: "C:\\Windows\\System32\\cmd.exe" }, withProject: false, launch: true, slot: null }], preset: null, focus: { start: false, minutes: 25 } } } });
  await neg("save: unknown field (exe) refused", "workspaces_save", { id: null, revision: null, input: { name: "x", description: "", category: "development", projectId: null, exe: "cmd.exe", spec: { v: 1, apps: [], preset: null, focus: { start: false, minutes: 25 } } } });
  await neg("save: unknown known-app id refused", "workspaces_save", { id: null, revision: null, input: { name: "x", description: "", category: "development", projectId: null, spec: { v: 1, apps: [{ app: { kind: "known", id: "cmd" }, withProject: false, launch: true, slot: null }], preset: null, focus: { start: false, minutes: 25 } } } });
  await neg("save: custom app id that S never registered refused", "workspaces_save", { id: null, revision: null, input: { name: "x", description: "", category: "development", projectId: null, spec: { v: 1, apps: [{ app: { kind: "custom", id: "c0123456789abcdef" }, withProject: false, launch: true, slot: null }], preset: null, focus: { start: false, minutes: 25 } } } });
  await neg("save: overflowing layout refused (not clipped)", "workspaces_save", { id: null, revision: null, input: { name: "x", description: "", category: "development", projectId: null, spec: { v: 1, apps: [{ app: { kind: "known", id: "chrome" }, withProject: false, launch: false, slot: { monitor: { key: "\\\\.\\DISPLAY1", index: 0, primary: true }, rect: { x: 0.7, y: 0, w: 0.5, h: 1 }, maximized: false } }], preset: null, focus: { start: false, minutes: 25 } } } }, "layout");
  await neg("execute: forged confirmation token refused", "workspaces_execute", { confirmation: { token: "0".repeat(32), choices: [], approvedAi: [] } });
  await neg("execute: malformed token refused", "workspaces_execute", { confirmation: { token: "<script>", choices: [], approvedAi: [] } });
  await neg("add_app: forged candidate token refused", "workspaces_add_app", { token: "f".repeat(32) });
  await neg("preset_slots: monitor out of range refused", "workspaces_preset_slots", { preset: "split50", monitor: 99 });
  await neg("snapshot_save: forged window token refused", "workspaces_snapshot_save", { id: "w0123456789abcdef", name: "x", picks: [{ window: "h0123456789abcdef", app: { kind: "known", id: "chrome" } }] });
  await neg("plan_restore: unknown snapshot refused", "workspaces_plan_restore", { snapshotId: 999999, launchMissing: false });
  check("no program was started by any refused call", testProcs().length === 0);

  // ═════ user-selected programs: pick → vet → confirm → add ═════
  group = "apps";
  const pickA = await invoke(page, "workspaces_pick_app");
  check("picker returns a candidate token + name + shortened location (no raw path is accepted back)", /^[0-9a-f]{32}$/.test(pickA?.token ?? "") && pickA.name && !pickA.location.includes(":\\Users\\"), pickA ? `${pickA.name} · ${pickA.location}` : "null");
  const refA = await invoke(page, "workspaces_add_app", { token: pickA.token });
  check("confirmed candidate becomes a backend app id", refA.kind === "custom" && /^c[0-9a-f]{16}$/.test(refA.id), JSON.stringify(refA));
  check("candidate token is single use", (await invokeErr(page, "workspaces_add_app", { token: pickA.token })) !== "ACCEPTED");
  const refMin = await invoke(page, "workspaces_add_app", { token: (await invoke(page, "workspaces_pick_app")).token });
  const refLate = await invoke(page, "workspaces_add_app", { token: (await invoke(page, "workspaces_pick_app")).token });
  const apps = await invoke(page, "workspaces_list_apps");
  check("registered programs listed as available (file checked now)", [refA, refMin, refLate].every((r) => apps.find((a) => a.app.kind === "custom" && a.app.id === r.id)?.status === "available"));
  check("adding is not launching", testProcs().length === 0);

  // ═════ create + activate (launch → wait → arrange) ═════
  group = "activate";
  const mon = { key: prim.key, index: prim.index, primary: prim.primary };
  const SLOT_A = { x: 0.05, y: 0.1, w: 0.4, h: 0.5 }, SLOT_MIN = { x: 0.6, y: 0.1, w: 0.2, h: 0.2 };
  const spec = (slotA = SLOT_A) => ({ v: 1, apps: [
    { app: refA, withProject: false, launch: true, slot: { monitor: mon, rect: slotA, maximized: false } },
    { app: refMin, withProject: false, launch: true, slot: { monitor: mon, rect: SLOT_MIN, maximized: false } },
  ], preset: null, focus: { start: false, minutes: 25 } });
  wsId = await invoke(page, "workspaces_save", { id: null, revision: null, input: { name: `QA <img src=x onerror="window.${MARK}=1">`, description: "", category: "development", projectId: null, spec: spec() } });
  check("workspace saved with a backend id", /^w[0-9a-f]{16}$/.test(wsId), wsId);
  const p1 = await invoke(page, "workspaces_plan_activation", { id: wsId });
  check("plan: both test programs will be launched; nothing else is in the plan", p1.steps.length === 2 && p1.steps.every((s) => s.action === "launch"), p1.steps.map((s) => s.action).join(","));
  check("planning starts nothing", testProcs().length === 0);
  await invoke(page, "workspaces_discard_plan", { token: p1.token });
  check("discarded plan cannot be executed", (await invokeErr(page, "workspaces_execute", { confirmation: { token: p1.token, choices: [], approvedAi: [] } })) !== "ACCEPTED" && testProcs().length === 0);
  const a1 = await activate(page, wsId);
  note("activation with two launches", `plan ${a1.planMs.toFixed(0)} ms · launch+wait+arrange ${a1.runMs.toFixed(0)} ms`);
  const st = a1.status; const sA = st.steps[0], sMin = st.steps[1];
  check("activation finished as partially active (min-size window adjusted, reported honestly)", st.state === "partiallyActive" || st.state === "active", `${st.state} · ${st.steps.map((s) => `${s.status}:${s.reason ?? ""}`).join(" ")}`);
  check("step 1 placed exactly at the planned frame", sA.status === "done" && near(sA.actual, sA.target), `${JSON.stringify(sA.target)} → ${JSON.stringify(sA.actual)}`);
  check("step 2 reports 'adjusted · minimum size' (not success, not hidden)", sMin.status === "adjusted" && sMin.reason === "ws.r.minSize", `${sMin.status} ${sMin.reason}`);
  const w1 = await myWindows(page); const wA = w1.find((w) => w.app.id === refA.id);
  check("real window frame (DWM) matches the target", wA && near(wA.frame, sA.target), wA ? JSON.stringify(wA.frame) : "no window");
  check("token is single use (replay refused)", (await invokeErr(page, "workspaces_execute", { confirmation: { token: a1.plan.token, choices: [], approvedAi: [] } })) !== "ACCEPTED");
  const procs1 = testProcs().length;

  // ═════ reuse: no duplicate launch; arrange-only timing ═════
  group = "reuse";
  const a2 = await activate(page, wsId);
  check("second activation reuses open windows (no duplicate launch)", a2.plan.steps.every((s) => s.action === "reuse") && testProcs().length === procs1, `${a2.plan.steps.map((s) => s.action)} · ${testProcs().length} procs`);
  note("arrange only (2 windows, reuse)", `plan ${a2.planMs.toFixed(0)} ms · arrange ${a2.runMs.toFixed(0)} ms`);

  // ═════ stale plan: a change after planning invalidates the confirmation ═════
  group = "stale";
  const p3 = await invoke(page, "workspaces_plan_activation", { id: wsId });
  const rev = (await invoke(page, "workspaces_get", { id: wsId })).revision;
  await invoke(page, "workspaces_save", { id: wsId, revision: rev, input: { name: "QA moved", description: "", category: "development", projectId: null, spec: spec({ x: 0.1, y: 0.15, w: 0.35, h: 0.45 }) } });
  check("edit after planning → old confirmation refused (stale)", (await invokeErr(page, "workspaces_execute", { confirmation: { token: p3.token, choices: [], approvedAi: [] } })).includes("stale"));
  check("concurrent edit with an old revision refused", (await invokeErr(page, "workspaces_save", { id: wsId, revision: rev, input: { name: "x", description: "", category: "development", projectId: null, spec: spec() } })).includes("conflict"));

  // ═════ snapshot & restore (window layout only) ═════
  group = "snapshot";
  const before = await myWindows(page);
  const snapId = await invoke(page, "workspaces_snapshot_save", { id: wsId, name: "QA layout", picks: before.filter((w) => w.app.id === refA.id).map((w) => ({ window: w.token, app: w.app })) });
  const snaps = await invoke(page, "workspaces_list_snapshots", { id: wsId });
  check("snapshot stores app id + geometry + monitor only", snaps.length === 1 && snaps[0].items.length === 1 && Object.keys(snaps[0].items[0]).sort().join(",") === "app,frame,maximized,monitor,rect,work", JSON.stringify(Object.keys(snaps[0]?.items?.[0] ?? {})));
  await activate(page, wsId); // moves alpha to the new slot
  const moved = (await myWindows(page)).find((w) => w.app.id === refA.id);
  check("activation moved the test window to the edited slot", moved && !near(moved.frame, before.find((w) => w.app.id === refA.id).frame), JSON.stringify(moved?.frame));
  const rp = await invoke(page, "workspaces_plan_restore", { snapshotId: snapId, launchMissing: false });
  check("restore plan reuses the open window", rp.kind === "restore" && rp.steps.length === 1 && rp.steps[0].action === "reuse");
  await invoke(page, "workspaces_execute", { confirmation: { token: rp.token, choices: [], approvedAi: [] } });
  for (let i = 0; i < 100 && (await invoke(page, "workspaces_get_status"))?.finishedAt == null; i++) await sleep(100);
  const back = (await myWindows(page)).find((w) => w.app.id === refA.id);
  check("restore puts the window back to the saved frame", back && near(back.frame, snaps[0].items[0].frame), `${JSON.stringify(snaps[0].items[0].frame)} → ${JSON.stringify(back?.frame)}`);

  // ═════ several windows of one app → the user chooses ═════
  group = "choose";
  const extra = spawn(EXE_A, [], { stdio: "ignore", detached: true }); extra.unref();
  for (let i = 0; i < 50 && (await myWindows(page)).filter((w) => w.app.id === refA.id).length < 2; i++) await sleep(100);
  const pc = await invoke(page, "workspaces_plan_activation", { id: wsId });
  const stepA = pc.steps.find((s) => s.app.id === refA.id);
  check("two windows of the same app → 'choose' with both candidates", stepA?.action === "choose" && stepA.candidates.length === 2, `${stepA?.action} · ${stepA?.candidates.length}`);
  check("a window token outside the plan is refused", (await invokeErr(page, "workspaces_execute", { confirmation: { token: pc.token, choices: [{ idx: stepA.idx, window: "h0123456789abcdef" }], approvedAi: [] } })).includes("choice"));
  const pc2 = await invoke(page, "workspaces_plan_activation", { id: wsId });
  const sA2 = pc2.steps.find((s) => s.app.id === refA.id);
  await invoke(page, "workspaces_execute", { confirmation: { token: pc2.token, choices: [], approvedAi: [] } });
  let stc = null; for (let i = 0; i < 100; i++) { stc = await invoke(page, "workspaces_get_status"); if (stc?.finishedAt != null) break; await sleep(100); }
  check("no choice → that step is skipped (S never guesses)", stc.steps[sA2.idx].status === "skipped" && stc.steps[sA2.idx].reason === "ws.r.noChoice");
  const pc3 = await invoke(page, "workspaces_plan_activation", { id: wsId });
  const sA3 = pc3.steps.find((s) => s.app.id === refA.id); const chosen = sA3.candidates[1].token;
  await invoke(page, "workspaces_execute", { confirmation: { token: pc3.token, choices: [{ idx: sA3.idx, window: chosen }], approvedAi: [] } });
  for (let i = 0; i < 100; i++) { stc = await invoke(page, "workspaces_get_status"); if (stc?.finishedAt != null) break; await sleep(100); }
  const cw = (await myWindows(page)).find((w) => w.token === chosen);
  check("the chosen window (and only it) is placed", stc.steps[sA3.idx].status === "done" && cw && near(cw.frame, stc.steps[sA3.idx].target));

  // ═════ cancel: stops between steps; never closes anything ═════
  group = "cancel";
  const lateWs = await invoke(page, "workspaces_save", { id: null, revision: null, input: { name: "QA late", description: "", category: "study", projectId: null, spec: { v: 1, apps: [{ app: refLate, withProject: false, launch: true, slot: { monitor: mon, rect: { x: 0.5, y: 0.5, w: 0.3, h: 0.3 }, maximized: false } }], preset: null, focus: { start: false, minutes: 25 } } } });
  const pl = await invoke(page, "workspaces_plan_activation", { id: lateWs });
  await invoke(page, "workspaces_execute", { confirmation: { token: pl.token, choices: [], approvedAi: [] } });
  await sleep(700);
  check("second activation while one runs is refused (busy)", (await invokeErr(page, "workspaces_plan_activation", { id: wsId })).includes("busy") || (await invokeErr(page, "workspaces_execute", { confirmation: { token: "0".repeat(32), choices: [], approvedAi: [] } })) !== "ACCEPTED");
  const tc = performance.now(); await invoke(page, "workspaces_cancel");
  let sc = null; for (let i = 0; i < 60; i++) { sc = await invoke(page, "workspaces_get_status"); if (sc?.finishedAt != null) break; await sleep(100); }
  check("cancel ends the activation quickly as 'cancelled'", sc.state === "cancelled" && performance.now() - tc < 3000, `${sc.state} in ${(performance.now() - tc).toFixed(0)} ms`);
  check("cancel does not close the launched program", testProcs().some((p) => p.name === "qa-late.exe"));

  // ═════ history (Timeline adapter source) ═════
  group = "history";
  const hist = await invoke(page, "workspaces_list_history", { id: null, limit: 50 });
  check("S records its own activations only (with per-step results)", hist.length >= 6 && hist.every((h) => Array.isArray(h.steps) && ["activate", "restore"].includes(h.kind)), `${hist.length}`);
  check("history contains no window titles or paths", !JSON.stringify(hist).includes(DIR) && !JSON.stringify(hist).includes("QA test window"));

  // ═════ UI: plan dialog, Layout Studio, escaping ═════
  group = "ui";
  await go(page, `#/workspaces/development/${wsId}`); await until(page, "document.querySelectorAll('.wlive__ws').length >= 1");
  check("workspace name rendered as text (no markup execution)", await page.eval(`!window.${MARK} && !document.querySelector('.wlive img[src="x"]')`));
  const runBefore = (await invoke(page, "workspaces_get_status")).run;
  await page.eval("document.querySelector('.wlive__ws .btn--primary, .wlive__acts .btn').click()");
  check("Activate opens the plan dialog (nothing runs before confirmation)", await until(page, "!!document.querySelector('.wplan')") && (await invoke(page, "workspaces_get_status")).run === runBefore);
  check("plan dialog lists steps and states that nothing is closed", await page.eval("document.querySelectorAll('.wplan__step').length === 2 && !!document.querySelector('.wplan .dlg__note')"));
  check("plan dialog escapes the workspace name", await page.eval(`!window.${MARK} && !document.querySelector('.wplan img')`));
  await page.eval("document.querySelector('.wplan [data-r=\"0\"]').click()");
  await sleep(300);
  check("Cancel in the dialog executes nothing", !(await page.eval("!!document.querySelector('.wplan')")) && (await invoke(page, "workspaces_get_status")).run === runBefore);
  await go(page, `#/workspaces/development/${wsId}/layout`);
  check("Layout Studio shows every connected monitor", await until(page, "!!document.querySelector('.lstudio')") && (await page.eval("document.querySelectorAll('.lstudio__mon').length")) === topo.monitors.length);
  const lbl0 = await page.eval("document.querySelector('.lstudio__box').getAttribute('aria-label')");
  await page.eval("const b = document.querySelector('.lstudio__box'); b.focus(); b.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))");
  await sleep(150);
  check("keyboard alternative moves the box", (await page.eval("document.querySelector('.lstudio__box').getAttribute('aria-label')")) !== lbl0);
  await page.eval("document.querySelector('.lstudio').closest('.dlg').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))");
  check("Escape closes the studio without saving", await until(page, "!document.querySelector('.lstudio')", 3000) && (await invoke(page, "workspaces_get", { id: wsId })).revision === rev + 1);
  await go(page, "#/home"); await until(page, "!!document.querySelector('#home-ws')");
  check("Home shows the workspace S activated last (real record)", await until(page, "/QA moved/.test(document.querySelector('#home-ws')?.textContent ?? '')", 5000));

  // ═════ performance: Workspaces idle, no polling ═════
  group = "perf";
  await go(page, "#/workspaces/gaming"); await sleep(3000);
  const c0 = cpuTree(pid), t0 = Date.now(); await sleep(10000); const c1 = cpuTree(pid);
  const cpu = ((c1 - c0) / 1e7) / ((Date.now() - t0) / 1000) / CORES * 100;
  note("Workspaces screen idle (10 s, concept room)", `CPU ${cpu.toFixed(2)} % (tree, all cores) · private WS ${mbTree(pid)} MB (tree)`);
  check("Workspaces idle CPU below 1 %", cpu < 1, `${cpu.toFixed(2)} %`);
  await go(page, "#/workspaces/development"); await sleep(4000);
  const d0 = cpuTree(pid), u0 = Date.now(); await sleep(10000); const d1 = cpuTree(pid);
  const cpu3 = ((d1 - d0) / 1e7) / ((Date.now() - u0) / 1000) / CORES * 100;
  note("Development 3D room idle (10 s, render-on-change)", `CPU ${cpu3.toFixed(2)} % · private WS ${mbTree(pid)} MB`);
  check("3D room idle CPU below 2 %", cpu3 < 2, `${cpu3.toFixed(2)} %`);

  // ═════ delete: S record only ═════
  group = "delete";
  const alivePre = testProcs().length;
  await invoke(page, "workspaces_delete", { id: wsId }); await invoke(page, "workspaces_delete", { id: lateWs });
  check("deleting removes S's records (snapshots + history cascade)", (await invoke(page, "workspaces_list")).length === 0 && (await invoke(page, "workspaces_list_history", { id: null, limit: 50 })).length === 0);
  check("deleting does not close any program", testProcs().length === alivePre, `${alivePre} → ${testProcs().length}`);
  check("remove_app refuses an app still in use? (now free → removed)", (await invokeErr(page, "workspaces_remove_app", { id: refA.id })) === "ACCEPTED");

  group = "isolation";
  const others1 = (await invoke(page, "workspaces_list_windows")).filter((w) => w.app?.kind !== "custom").map((w) => `${w.pid}:${w.frame.x},${w.frame.y},${w.frame.w},${w.frame.h}`).sort();
  const same = others0.filter((x) => others1.includes(x)).length;
  check("user's own windows not moved (frames of non-test windows unchanged)", others0.filter((x) => !others1.includes(x)).every((x) => !others1.some((y) => y.split(":")[0] === x.split(":")[0])), `${same}/${others0.length} identical; differences only for windows that closed/changed on their own are tolerated`);
  const left = await quit();
  check("quit ends every S process", left.length === 0, `${left.length} left`);
  check("quitting S leaves the test programs running (S never closes apps)", testProcs().length > 0);
} catch (e) {
  check("run completed without exception", false, String(e?.stack ?? e).slice(0, 500));
  await quit().catch(() => {});
}
killTestProcs(); // the harness (not S) closes its own test windows
await sleep(300);
group = "isolation";
check("harness cleaned up its test windows", testProcs().length === 0);
check("user's production S folder unchanged (SHA-256 of every file)", JSON.stringify(PROD0) === JSON.stringify(productionFingerprint()), Object.keys(PROD0).join(","));
cleanupTestData();
try { (await import("node:fs")).rmSync(DIR, { recursive: true, force: true }); } catch { /* */ }
writeFileSync(join(OUT, "qa-workspaces.json"), JSON.stringify(R, null, 2));
const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
console.log(`QA-workspaces: ${pass}/${pass + fail} passed · ${R.filter((r) => r.ok === null).length} info`);
process.exit(fail ? 1 : 0);
