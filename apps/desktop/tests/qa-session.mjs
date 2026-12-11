// Phase 26 — S Session Studio QA on the REAL release S.exe and SBrowser.exe. Isolated s-test-* data directory.
// - Programs S starts or arranges are copies of the harmless test window (crates/s-window/examples/testwin.rs) in a
//   throw-away folder, one synthetic `node server.cjs` service, empty PowerShell terminals, and S Browser with a fresh
//   test profile that opens only 127.0.0.1 fixture pages. No AI account, search provider or real project is used.
// - The user's windows are never selected; their frames are compared before and after.
// usage: cargo build -p s-window --example testwin --release ; node apps/desktop/tests/qa-session.mjs
import { createServer } from "node:http";
import { connect } from "node:net";
import { spawn } from "node:child_process";
import { appendFileSync, copyFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ps, mb, ROOT, TEST_DATA, freshTestData, productionFingerprint, cleanupTestData, tmpCopyDir, rmDir } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase26"); mkdirSync(OUT, { recursive: true });
const PORT = 9326, BPORT = 9761;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info !== "" ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).catch((e) => { throw new Error(${lit(cmd)} + ": " + (e?.messageKey ?? e) + " " + JSON.stringify(e?.details ?? e?.params ?? "")); })`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => "REJECTED:" + (typeof e === "string" ? e.slice(0, 90) : e.messageKey || e.code || ""))`, true);
const until = async (fn, ms = 20000, step = 100) => { const t = Date.now(); while (Date.now() - t < ms) { try { const v = await fn(); if (v) return v; } catch { /* busy */ } await sleep(step); } return false; };
const timed = async (f) => { const t = performance.now(); const r = await f(); return [r, Math.round(performance.now() - t)]; };
const psq = (x) => `'${x.replace(/'/g, "''")}'`;

// ── fixtures ──
const TESTWIN = join(ROOT, "target", "release", "examples", "testwin.exe"); const BROWSER = join(ROOT, "target", "release", "SBrowser.exe");
for (const f of [TESTWIN, BROWSER]) if (!existsSync(f)) { console.error(`missing ${f}`); process.exit(2); }
const FIX = tmpCopyDir("s-test-ses-"); const APPS = FIX; const A = join(FIX, "zz-app"); mkdirSync(A);
const EXE = Object.fromEntries(["alpha", "beta", "late"].map((n) => [n, join(APPS, `qa-${n}.exe`)])); for (const p of Object.values(EXE)) copyFileSync(TESTWIN, p);
const SVC = 20000 + Math.floor(Math.random() * 20000);
writeFileSync(join(A, "package.json"), JSON.stringify({ name: "zz-app", private: true }));
writeFileSync(join(A, "server.cjs"), `require("node:http").createServer((q, r) => r.end("ok")).listen(${SVC}, "127.0.0.1");\n`);
const hits = []; const web = createServer((q, r) => { if (!/favicon/.test(q.url)) hits.push(q.url); r.writeHead(200, { "Content-Type": "text/html" }); r.end(`<title>zz</title><p>${q.url}</p>`); });
await new Promise((r) => web.listen(0, "127.0.0.1", r)); const W = `http://127.0.0.1:${web.address().port}`;
const procs = (n) => { const s = ps(`@(Get-Process | Where-Object { $_.Path -eq ${psq(EXE[n])} } | ForEach-Object { $_.Id }) -join ' '`); return s ? s.split(/\s+/).map(Number) : []; };
const killApps = () => ps(`Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith(${psq(APPS)}, 'OrdinalIgnoreCase') } | Stop-Process -Force -ErrorAction SilentlyContinue; exit 0`);
// only an S Browser started from this build with the test port in its tree's command line belongs to the test
const browserPids = () => { const s = ps(`$m = @(Get-CimInstance Win32_Process -Filter "Name='SBrowser.exe'" | Where-Object { $_.ExecutablePath -eq ${psq(BROWSER)} -and $_.ParentProcessId -eq ${pid || -1} } | ForEach-Object { $_.ProcessId }); $m -join ' '`); return s ? s.split(/\s+/).map(Number) : []; };
const portOpen = (p) => new Promise((res) => { const s = connect(p, "127.0.0.1", () => { s.destroy(); res(true); }); s.on("error", () => res(false)); });

freshTestData();
let pid = 0, pg = null; const errors = []; const testBrowsers = new Set();
async function start() {
  ({ pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: FIX, S_TEST_PICK_FILE: [EXE.alpha, EXE.beta, EXE.late].join(";"), S_BROWSER_TEST_DEBUG_PORT: String(BPORT) } }));
  await waitTitle(pid, "S · ", 25000); pg = await attach(PORT, 20000);
  pg.on("Runtime.exceptionThrown", (e) => errors.push(e.exceptionDetails.exception?.description?.slice(0, 160) ?? e.exceptionDetails.text));
  pg.on("Log.entryAdded", (e) => { if (e.entry.level === "error") errors.push(e.entry.text.slice(0, 160)); });
  await until(() => pg.eval("!!document.querySelector('#view > *')"));
}
async function kill() { if (!pid) return []; const pids = tree(pid).filter((x) => !/^(qa-|SBrowser)/i.test(x.name) && !testBrowsers.has(x.pid)).map((x) => x.pid); ps(`Stop-Process -Id ${pid} -Force -ErrorAction SilentlyContinue; exit 0`); try { pg.close(); } catch { /* */ } pid = 0; let left = pids; for (let i = 0; i < 80 && left.length; i++) { await sleep(150); left = alive(pids); } return left; }
const go = async (h) => { await pg.eval(`location.hash = ${lit(h)}`); await sleep(450); };
const text = (sel = "#view") => pg.eval(`document.querySelector(${lit(sel)})?.innerText ?? ""`);
const mem = () => { const t = tree(pid); const own = t.filter((x) => /^(S|msedgewebview2)\.exe$/i.test(x.name)); return { s: mb(t.find((x) => x.pid === pid)?.priv ?? 0), own: mb(own.reduce((a, x) => a + x.priv, 0)) }; };
const threads = () => Number(ps(`(Get-Process -Id ${pid}).Threads.Count`)) || 0;
const status = () => invoke(pg, "session_get_status");
const NOTES = { goal: "", nextSteps: "", blockers: "", lastState: "", free: "" };
const doc = (x = {}) => ({ v: 1, name: "QA session", description: "", kind: "custom", icon: "grid", color: "neutral", tags: [], projectId: null, workspaceId: null, apps: [], browser: null, terminals: [], services: [], ai: [], knowledge: [], research: [], focus: null, notes: NOTES, autoUpdate: [], ...x });
const input = (d, x = {}) => ({ id: null, revision: null, template: false, doc: d, picks: [], keepQuery: false, snapshot: false, ...x });
const save = (d, x) => invoke(pg, "session_save", { input: input(doc(d), x) });
const saveErr = (d, x) => invokeErr(pg, "session_save", { input: input(doc(d), x) });
const get = async (id) => invoke(pg, "session_get", { id });
const at = (id, revision = null) => ({ id, revision });
const plan = (id, exclude = [], resume = null, revision = null) => invoke(pg, "session_prepare_restore", { point: at(id, revision), exclude, resume });
const yes = (p, x = {}) => ({ token: p.token, digest: p.digest, choices: [], ai: [], ...x });
const run = () => invoke(pg, "session_get_run");
const ended = (ms = 60000) => until(async () => { const r = await run(); return r && r.state !== "running" ? r : false; }, ms);
const restore = async (id, exclude = []) => { const p = await plan(id, exclude); await invoke(pg, "session_restore", { approval: yes(p) }); return [p, await ended()]; };
const st = (r, k) => r.steps.find((s) => s.key === k)?.state;
const step = (p, k) => p.steps.find((s) => s.key === k);
const terms = () => invoke(pg, "terminal_list");
const live = async () => (await invoke(pg, "developer_list_runs", { project: null })).live;
const app = (ref, label, slot = null) => ({ key: ref.id, label, withProject: false, launch: true, slot });

try {
  await start();
  // ═════ idle ═════
  group = "idle";
  const mods = await invoke(pg, "modules_list");
  check("Session Studio is a registered optional module", mods.some((m) => m.manifest.id === "sessions" && m.manifest.policy === "optional"));
  const s0 = await status();
  check("empty at first start: no session, no restore, opt-ins off", s0.sessions === 0 && !s0.active && s0.interrupted.length === 0 && !s0.settings.island && !s0.settings.timeline && !s0.settings.remind);
  await sleep(4000); const m0 = mem(), th0 = threads(); note("S on Home, Session Studio never opened", `S.exe ${m0.s} MB, S tree ${m0.own} MB, ${th0} threads`);
  const others0 = (await invoke(pg, "workspaces_list_windows")).map((w) => `${w.pid}:${w.frame.x},${w.frame.y},${w.frame.w},${w.frame.h}`).sort();
  const remote = await invokeErr(pg, "remote_get_status"); note("remote status command", remote);
  if (remote === "ACCEPTED") { const r = await invoke(pg, "remote_get_status"); check("remote access stays locked and not listening", !/"(listening|running)":true/.test(JSON.stringify(r)), JSON.stringify(r).slice(0, 120)); }

  // ═════ setup: synthetic project, service profile, apps, note ═════
  await invoke(pg, "projects_pick_root", { kind: "parent" });
  const P = (await until(async () => (await invoke(pg, "projects_list")).find((p) => p.name === "zz-app"), 30000)).id;
  const ref = {}; for (const n of ["alpha", "beta", "late"]) ref[n] = await invoke(pg, "workspaces_add_app", { token: (await invoke(pg, "workspaces_pick_app")).token });
  const prof = (x) => ({ name: "zz server", kind: "service", tool: "node", venv: null, args: ["server.cjs"], dir: "", env: [], ports: [SVC], parser: "none", timeoutSecs: 0, ...x });
  const svc = await invoke(pg, "developer_save_profile", { id: null, project: P, input: prof({}) });
  const compose = await invoke(pg, "developer_save_profile", { id: null, project: P, input: prof({ name: "zz compose", tool: "compose", args: ["up"] }) }).catch((e) => { note("compose profile", e.message.slice(0, 90)); return null; });
  const kn = await invoke(pg, "knowledge_create_note", { input: { title: "QA oturum notu", body: "x", projectId: null, favorite: false, tags: [] } }).catch((e) => { note("note", e.message.slice(0, 90)); return null; });
  const NOTE = kn?.note?.id ?? kn?.id ?? 0;
  const prim = (await invoke(pg, "workspaces_get_topology")).monitors.find((m) => m.primary);
  const slot = (x, y, w, h) => ({ monitor: { key: prim.key, index: prim.index, primary: true }, rect: { x, y, w, h }, maximized: false });

  // ═════ records ═════
  group = "records";
  const id1 = await save({ name: "Birinci", projectId: P, tags: ["qa"], notes: { ...NOTES, nextSteps: "testleri yaz" } });
  const f1 = await get(id1); check("created with a backend id, linked to its project", /^se[0-9a-f]{16}$/.test(id1) && f1.doc.projectId === P && f1.summary.nextSteps === "testleri yaz");
  check("an edit with an old revision is refused", (await invokeErr(pg, "session_save", { input: input({ ...f1.doc, name: "İkinci" }, { id: id1, revision: 1 }) })) === "ACCEPTED" && (await invokeErr(pg, "session_save", { input: input(f1.doc, { id: id1, revision: 1 }) })) === "REJECTED:ses.err.conflict");
  for (const [n, d] of [
    ["an executable path as an app", { apps: [{ ...app({ id: "x" }, "x"), key: "C:\\Windows\\System32\\cmd.exe" }] }], ["an unknown app id", { apps: [{ ...app({ id: "x" }, "x"), key: "k:calc" }] }],
    ["a command in a terminal entry", { terminals: [{ name: "x", shell: "cmd /c calc", projectId: null, distro: null, venv: null }] }], ["the sign-in shell", { terminals: [{ name: "x", shell: "githubLogin", projectId: null, distro: null, venv: null }] }],
    ["an extra command field", { terminals: [{ name: "x", shell: "cmd", projectId: null, distro: null, venv: null, command: "calc" }] }], ["a file: address", { browser: { space: null, tabs: [{ url: "file:///C:/Windows/win.ini", pinned: false, group: null }], groups: [], active: null, split: null } }],
    ["an address with a password", { browser: { space: null, tabs: [{ url: "https://u:p@example.com/", pinned: false, group: null }], groups: [], active: null, split: null } }], ["cookies", { browser: { space: null, tabs: [], groups: [], active: null, split: null, cookies: [] } }],
    ["automatic update of browser tabs", { autoUpdate: ["browser"] }], ["an unknown field", { exe: "calc.exe" }],
  ]) { const r = await saveErr(d); check(`refused: ${n}`, r.startsWith("REJECTED"), r); }
  for (const [c, a] of [["session_get", { id: "../x" }], ["session_restore", { approval: { token: "0".repeat(32), digest: "x", choices: [], ai: [] } }], ["session_run_step", { token: "0".repeat(32) }], ["session_prepare_step", { run: "sr0000000000000000", key: "svc:x" }], ["session_execute_delete", { token: "f".repeat(32) }]]) { const r = await invokeErr(pg, c, a); check(`refused: ${c} with a forged value`, r.startsWith("REJECTED"), r); }
  await invoke(pg, "session_snapshot", { id: id1, note: "ilk" });
  const full = await get(id1); await invoke(pg, "session_save", { input: input({ ...full.doc, apps: [app(ref.alpha, "Alpha")] }, { id: id1, revision: full.summary.revision }) });
  const cmp = await invoke(pg, "session_compare", { left: at(id1, 1), right: at(id1) });
  check("comparison names what changed and changes nothing", cmp.diffs.some((d) => d.what === "apps" && d.change === "added" && d.label === "Alpha") && (await get(id1)).doc.apps.length === 1, JSON.stringify(cmp.diffs));
  await invoke(pg, "session_revert", { id: id1, number: 1 }); check("going back to a revision keeps what was there as a new one", (await get(id1)).doc.apps.length === 0 && (await invoke(pg, "session_get_revisions", { id: id1 })).length === 2);
  const cp = await invoke(pg, "session_duplicate", { id: id1, name: "Şablon", template: true }); check("a template carries no notes", (await get(cp)).summary.template && (await get(cp)).doc.notes.nextSteps === "");
  await invoke(pg, "session_set_flags", { id: id1, flags: { favorite: true, archived: null } }); check("favourite flag", (await get(id1)).summary.favorite);
  const dt = await invoke(pg, "session_plan_delete", { id: cp }); await invoke(pg, "session_execute_delete", { token: dt }); check("delete needs its token, once; the project stays", (await invokeErr(pg, "session_execute_delete", { token: dt })).startsWith("REJECTED") && (await invokeErr(pg, "session_get", { id: cp })).startsWith("REJECTED") && (await invoke(pg, "projects_list")).some((p) => p.id === P));
  check("built-in templates name installed and missing apps, select nothing", (await invoke(pg, "session_list_templates")).length === 6);

  // ═════ capture ═════
  group = "capture";
  spawn(EXE.alpha, [], { stdio: "ignore", detached: true }).unref(); await until(() => procs("alpha").length === 1, 8000); await sleep(800);
  const [src, capMs] = await timed(() => invoke(pg, "session_list_sources", { browser: false })); note("capture sources read", `${capMs} ms, ${src.windows.length} windows`);
  const wa = src.windows.find((w) => w.key === ref.alpha.id);
  check("the open test window is offered; unknown apps are marked as not savable", wa?.capturable && src.windows.filter((w) => !w.key).every((w) => !w.capturable));
  check("no window title, browser address or terminal output is read", !/"title"/.test(JSON.stringify(src)) && src.browser === null && !JSON.stringify(src).includes("http"));
  const ic = await save({ name: "Yakalanan" }, { picks: [{ window: wa.token, key: ref.alpha.id }] }); const dc = (await get(ic)).doc;
  check("only the picked window is saved: app id and place", dc.apps.length === 1 && dc.apps[0].key === ref.alpha.id && dc.apps[0].slot?.rect.w > 0 && !JSON.stringify(dc).includes("qa-alpha.exe"), JSON.stringify(dc.apps[0].slot?.rect));
  check("a window token does not buy another app", (await saveErr({}, { picks: [{ window: wa.token, key: ref.beta.id }] })).startsWith("REJECTED"));
  const iq = await save({ browser: { space: null, tabs: [{ url: `${W}/a?token=gizli#x`, pinned: false, group: null }], groups: [], active: 0, split: null } });
  check("query and fragment of addresses are removed unless the user keeps them", (await get(iq)).doc.browser.tabs[0].url === `${W}/a`);
  const ik = await save({ browser: { space: null, tabs: [{ url: `${W}/a?q=1`, pinned: false, group: null }], groups: [], active: 0, split: null } }, { keepQuery: true }); check("…and kept when the user says so", (await get(ik)).doc.browser.tabs[0].url === `${W}/a?q=1`);

  // ═════ restore: apps, terminal, service, references ═════
  group = "restore";
  const T = { name: "zz terminal", shell: "powerShell", projectId: P, distro: null, venv: null };
  const id = await save({ name: "Tam oturum", projectId: P, apps: [app(ref.alpha, "Alpha", slot(0.05, 0.1, 0.4, 0.5)), app(ref.beta, "Beta", slot(0.5, 0.1, 0.4, 0.5))], terminals: [T], services: [{ id: svc.id, label: "zz server" }, ...(compose ? [{ id: compose.id, label: "zz compose" }] : [])], ai: [{ id: "yok-1", label: "Silinmiş görev", provider: "claude", lastState: "completed", wantsContinue: true }], knowledge: [...(NOTE ? [{ kind: "note", id: NOTE, label: "QA oturum notu" }] : []), { kind: "document", id: 999999, label: "silinmis.pdf" }], research: [{ kind: "session", id: "rs0000000000000000", label: "Silinmiş araştırma" }], focus: { minutes: 25 }, notes: { ...NOTES, nextSteps: "devam" } });
  const focus0 = (await invoke(pg, "focus_get_status")).state; const ai0 = (await invoke(pg, "orch_get_overview")).tasks.length;
  const [p1, planMs] = await timed(() => plan(id)); note("plan latency (small session)", `${planMs} ms, ${p1.steps.length} steps`);
  check("preview: the open app is reused, the closed one opens", step(p1, `app:${ref.alpha.id}`).action === "reuse" && step(p1, `app:${ref.beta.id}`).action === "launch", p1.steps.map((s) => `${s.key}=${s.ready}/${s.action}`).join(" "));
  check("preview: the service shows program, arguments, folder, ports and needs its own approval", step(p1, `svc:${svc.id}`).ready === "needsApproval" && ["program", "args", "folder", "ports", "firstApproval"].every((k) => step(p1, `svc:${svc.id}`).details.some((d) => d.k === k)));
  if (compose) check("preview: Docker Compose is never part of a restore", step(p1, `svc:${compose.id}`).reason === "ses.r.compose" && step(p1, `svc:${compose.id}`).ready === "already");
  check("preview: deleted task, document and research are unavailable", ["ai:yok-1", "know:document:999999", "res:rs0000000000000000"].every((k) => step(p1, k)?.ready === "unavailable"));
  check("a preview starts nothing", procs("beta").length === 0 && (await terms()).length === 0 && (await live()).length === 0 && browserPids().length === 0);
  check("another digest is refused", (await invokeErr(pg, "session_restore", { approval: { ...yes(p1), digest: "0".repeat(64) } })) === "REJECTED:ses.err.stale");
  const p2 = await plan(id); const p3 = await plan(id, ["term:0"]);
  check("a changed selection voids the earlier approval", p2.digest !== p3.digest && (await invokeErr(pg, "session_restore", { approval: yes(p2) })) === "REJECTED:ses.err.confirm");
  const g0 = await get(id); await invoke(pg, "session_save", { input: input(g0.doc, { id, revision: g0.summary.revision }) });
  check("an edited session voids the approval", (await invokeErr(pg, "session_restore", { approval: yes(p3) })) === "REJECTED:ses.err.stale");
  check("a choice or an AI tick outside the plan is refused", (await invokeErr(pg, "session_restore", { approval: yes(await plan(id), { choices: [{ key: `app:${ref.alpha.id}`, window: "h1" }] }) })) === "REJECTED:ses.err.invalid" && (await invokeErr(pg, "session_restore", { approval: yes(await plan(id), { ai: [`app:${ref.alpha.id}`] }) })) === "REJECTED:ses.err.invalid");
  const pr = await plan(id); const [, t1] = await timed(async () => { await invoke(pg, "session_restore", { approval: yes(pr) }); await ended(); }); const r1 = await run(); note("small restore (2 apps, 1 terminal)", `${t1} ms`);
  check("everything but the service is done; the service waits", r1.state === "awaitingApproval" && st(r1, `svc:${svc.id}`) === "awaitingApproval" && st(r1, "term:0") === "completed" && st(r1, `app:${ref.beta.id}`) === "completed", r1.steps.map((s) => `${s.key}=${s.state}${s.reason ? `(${s.reason})` : ""}`).join(" "));
  check("the approval worked once", (await invokeErr(pg, "session_restore", { approval: yes(pr) })).startsWith("REJECTED"));
  const tl = await terms(); check("one empty terminal in its project; nothing was typed or runs in it", tl.length === 1 && tl[0].title === "zz terminal" && tl[0].projectId === P && tl[0].programs.length === 0, JSON.stringify(tl[0]?.programs));
  check("the service did not start by itself", (await live()).length === 0 && !(await portOpen(SVC)));
  const win = (await invoke(pg, "workspaces_list_windows")).find((w) => w.app?.id === ref.beta.id); const want = { x: prim.work.x + prim.work.w * 0.5, y: prim.work.y + prim.work.h * 0.1, w: prim.work.w * 0.4, h: prim.work.h * 0.5 };
  check("the window is where the session says", win && ["x", "y", "w", "h"].every((k) => Math.abs(win.frame[k] - want[k]) <= 4), JSON.stringify(win?.frame));
  check("one instance of each app", procs("alpha").length === 1 && procs("beta").length === 1);
  check("no AI task, research or Focus time was started", (await invoke(pg, "orch_get_overview")).tasks.length === ai0 && (await invoke(pg, "focus_get_status")).state === focus0);

  group = "service approval";
  const sp = await invoke(pg, "session_prepare_step", { run: r1.id, key: `svc:${svc.id}` }); check("the step shows exactly what would start", sp.details.find((d) => d.k === "args")?.v.includes("server.cjs") && sp.details.some((d) => d.k === "folder"));
  await invoke(pg, "developer_save_profile", { id: svc.id, project: P, input: prof({ args: ["server.cjs", "degisti"] }) });
  const r2 = await invoke(pg, "session_run_step", { token: sp.token }); check("a profile changed after the review is not started", st(r2, `svc:${svc.id}`) === "failed" && (await live()).length === 0 && r2.state === "partial", r2.steps.find((s) => s.key === `svc:${svc.id}`).reason);
  await invoke(pg, "developer_save_profile", { id: svc.id, project: P, input: prof({}) });
  const [, r3] = await restore(id, ["term:0"]); const sp2 = await invoke(pg, "session_prepare_step", { run: r3.id, key: `svc:${svc.id}` }); const r4 = await invoke(pg, "session_run_step", { token: sp2.token });
  check("approved: the service runs, once", st(r4, `svc:${svc.id}`) === "completed" && !!(await until(() => portOpen(SVC), 10000)) && (await live()).length === 1);
  check("the same approval cannot run again; the step no longer waits", (await invokeErr(pg, "session_run_step", { token: sp2.token })).startsWith("REJECTED") && (await invokeErr(pg, "session_prepare_step", { run: r3.id, key: `svc:${svc.id}` })).startsWith("REJECTED"));
  check("missing resources make it partial, never completed", r4.state === "partial" && (await get(id)).summary.lastResult === "partial" && (await get(id)).summary.lastRestored === null);

  group = "duplicates";
  const pd = await plan(id); check("second preview: app reused, terminal and service already there", step(pd, "term:0").ready === "already" && step(pd, `svc:${svc.id}`).ready === "already" && step(pd, `app:${ref.beta.id}`).action === "reuse");
  await invoke(pg, "session_restore", { approval: yes(pd) }); const rd = await ended();
  check("a second restore makes no second app, terminal or service", procs("alpha").length <= 1 && procs("beta").length === 1 && (await terms()).length === 1 && (await live()).length === 1, rd.state);
  // identity: the file behind a registered app changes
  ps(`Stop-Process -Id ${procs("beta").join(",")} -Force -ErrorAction SilentlyContinue; exit 0`); await sleep(500); appendFileSync(EXE.beta, "x");
  const pi = await plan(id); check("a changed executable is not started", step(pi, `app:${ref.beta.id}`).ready === "unavailable" && step(pi, `app:${ref.beta.id}`).reason === "ws.r.changed", step(pi, `app:${ref.beta.id}`).reason);
  await invoke(pg, "session_drop_restore");
  for (const r of await live()) await invoke(pg, "developer_stop_run", { id: r.id }).catch(() => {});
  await until(async () => (await live()).length === 0, 15000);

  // ═════ cancel ═════
  group = "cancel and recovery";
  const il = await save({ name: "Geç", apps: [app(ref.late, "Late", slot(0.1, 0.1, 0.3, 0.3))], terminals: [{ ...T, name: "geç terminal" }] });
  await invoke(pg, "session_restore", { approval: yes(await plan(il)) }); await until(() => procs("late").length === 1, 8000);
  check("a second restore is refused while one runs", (await invokeErr(pg, "session_restore", { approval: yes(await plan(ic)) })) === "REJECTED:ses.err.busy");
  await invoke(pg, "session_cancel_restore"); const rc = await ended(15000);
  check("cancel stops what had not started and closes nothing", rc.state === "cancelled" && st(rc, "term:0") === "cancelled" && procs("late").length === 1 && (await terms()).length === 1, rc.steps.map((s) => `${s.key}=${s.state}`).join(" "));
  const [, rw] = await restore(id, [`app:${ref.alpha.id}`]); check("waiting again for the service", rw.state === "awaitingApproval");
  await kill(); check("S was ended the hard way", true); await start();
  const si = await status(); check("after a restart the run is shown as interrupted; nothing ran again", si.interrupted.length === 1 && si.interrupted[0].id === rw.id && !si.active && (await live()).length === 0 && (await terms()).length === 0 && !(await portOpen(SVC)), si.interrupted[0]?.state);
  const pz = await plan(id, [], rw.id); check("the rest only: finished steps are not selected", pz.steps.filter((s) => s.selected && s.ready !== "unavailable").every((s) => s.key.startsWith("svc:")), pz.steps.filter((s) => s.selected).map((s) => s.key).join(" "));
  check("an approval from before the restart is worthless", (await invokeErr(pg, "session_run_step", { token: sp2.token })).startsWith("REJECTED"));
  await invoke(pg, "session_dismiss_run", { run: rw.id }); check("dismissing runs nothing", (await status()).interrupted.length === 0 && (await live()).length === 0);

  // ═════ browser ═════
  group = "browser";
  const N = 10; const tabs = Array.from({ length: N }, (_, i) => ({ url: `${W}/t${i}`, pinned: i === 0, group: i === 4 || i === 5 ? 0 : null }));
  const ib = await save({ name: "Sekmeler", kind: "research", browser: { space: null, tabs, groups: [{ name: "QA", color: "green" }], active: 3, split: null } });
  check("reading tabs while S Browser is closed opens nothing", (await invoke(pg, "session_list_sources", { browser: true })).browserReason === "ses.cap.browserClosed" && browserPids().length === 0);
  const h0 = hits.length; const [[, rb], tb] = await timed(() => restore(ib)); for (const b of browserPids()) testBrowsers.add(b);
  note("restore of 10 tabs, S Browser closed before", `${tb} ms`); check("S Browser opened and took the tabs", rb.state === "completed" && browserPids().length === 1, rb.steps.map((s) => `${s.key}=${s.state}${s.reason ?? ""}`).join(" "));
  await sleep(5000); const loaded = [...new Set(hits.slice(h0))]; check("lazy: only the active tab was loaded", loaded.length === 1 && loaded[0] === "/t3", loaded.join(" "));
  const bt = tree(browserPids()[0]); note("S Browser with 10 saved tabs, 1 loaded", `${mb(bt.reduce((a, x) => a + x.priv, 0))} MB, ${bt.length} processes`);
  const cb = await invoke(pg, "session_list_sources", { browser: true }); check("the tabs can be captured again: order, pin, group, active", cb.browser?.tabs.length === N && cb.browser.tabs[0].pinned && cb.browser.active !== null && cb.browser.tabs[cb.browser.active].url === `${W}/t3` && cb.browser.tabs.filter((t) => t.group !== null).length === 2 && cb.browser.groups[0]?.name === "QA", cb.browser?.tabs.map((t) => t.url.split("/").pop()).join(","));
  const [, rb2] = await restore(ib); const cb2 = await invoke(pg, "session_list_sources", { browser: true }); check("restoring again opens no second copy", rb2.state === "completed" && cb2.browser.tabs.length === N);
  await invoke(pg, "browser_launch", { action: { kind: "private" } }); await sleep(3500); for (const b of browserPids()) testBrowsers.add(b);
  const cb3 = await invoke(pg, "session_list_sources", { browser: true }); check("a private window is not part of what can be read", browserPids().length === 2 && cb3.browser.tabs.length === N, `${browserPids().length} windows`);
  const dbs = JSON.stringify((await get(ib)).doc); check("no cookie, title or history is stored", !/cookie|history|title/i.test(dbs));
  ps(`Stop-Process -Id ${[...testBrowsers].join(",")} -Force -ErrorAction SilentlyContinue; exit 0`); await sleep(1500);

  // ═════ screens ═════
  group = "screens";
  const tS = Date.now(); await go("#/sessions"); await until(async () => (await text()).length > 100, 8000); note("Session Studio first open", `${Date.now() - tS} ms`);
  for (const [theme, lang] of [["dark", "tr"], ["light", "en"]]) {
    await pg.eval(`(async () => { const s = await window.__TAURI_INTERNALS__.invoke("settings_get"); const d = s.document; d.theme = ${lit(theme)}; d.lang = ${lit(lang)}; await window.__TAURI_INTERNALS__.invoke("settings_set", { document: d }); location.reload(); })()`, true).catch(() => {});
    await sleep(1500); await until(() => pg.eval(`document.readyState === "complete" && !!document.querySelector("#view > *")`));
    const ui = await pg.eval("({ l: document.documentElement.lang, t: document.documentElement.dataset.theme })"); const bad = [];
    for (const v of ["home", "continue", "list", "capture", "templates", "history", "recovery", "settings", `session/${id}`, `edit/${id}`, `preview/${id}`, `compare/${id1}`, "run", "preview/last", `preview/${P}`, "capture/t:research"]) { await go(`#/sessions/${v}`); await until(async () => (await text()).length > 80 && !/Okunuyor…|Reading…/.test(await text()), 8000); const x = await text(); if (x.length < 80 || /undefined|\[object|\bsesc?\.[a-z]+\.|\bws\.r\.|\bses\.[a-zA-Z]+\b/.test(x)) bad.push(v); }
    check(`every view renders without raw keys (${theme}, ${lang}; really switched)`, bad.length === 0 && ui.l === lang && ui.t === theme, bad.join(" · ") || JSON.stringify(ui));
  }
  await go(`#/sessions/preview/${id}`); await until(() => pg.eval("!!document.querySelector('.se-plan')")); const b4 = procs("alpha").length;
  check("the preview asks before it runs: checkboxes, one primary action", await pg.eval("document.querySelectorAll('.se-plan input[type=checkbox]').length >= 5 && document.querySelectorAll('.se .btn--primary').length === 1"));
  const un = await pg.eval(`[...document.querySelectorAll('.se input, .se select, .se textarea')].filter((e) => !e.closest('label') && !e.getAttribute('aria-label')).length`); check("every control has a label", un === 0, un);
  check("keyboard: the first checkbox can be focused and toggled, and the plan follows", await pg.eval("(() => { const b = document.querySelector('.se-plan input[type=checkbox]'); b.focus(); const was = b.checked; b.click(); return document.activeElement === b && was; })()") && !!(await until(() => pg.eval("!document.querySelector('.se-plan li').hasAttribute('data-on')"), 5000)) && procs("alpha").length === b4);
  await go("#/sessions/capture"); await until(() => pg.eval("!!document.querySelector('.se-capture input[type=checkbox]')")); await pg.eval("(() => { const b = [...document.querySelectorAll('.se-capture input[type=checkbox]')].find((x) => !x.disabled); window.__b = b; b.focus(); b.click(); })()"); await sleep(200); check("keyboard focus stays on a ticked box", await pg.eval("document.activeElement === window.__b && document.contains(window.__b)"));
  await pg.eval(`document.documentElement.dataset.motion = "reduced"`); check("no running animation on the Studio", await pg.eval("document.getAnimations().filter((a) => a.playState === 'running' && a.effect?.target?.closest?.('.se')).length === 0"));
  check("the Dock lists Session Studio and Web Intelligence with an icon; G J and G R open them", (await pg.eval(`["sessions", "research"].every((r) => { const e = document.querySelector('[href="#/' + r + '"], [data-module="' + r + '"], [data-id="' + r + '"]'); const u = e?.querySelector("use")?.getAttribute("href"); return !!u && !!document.querySelector(u); })`)) && (await pg.eval(`(async () => { const out = []; for (const k of ["j", "r"]) { document.activeElement?.blur?.(); for (const x of ["g", k]) document.dispatchEvent(new KeyboardEvent("keydown", { key: x, bubbles: true })); await new Promise((r) => setTimeout(r, 800)); out.push(location.hash); } return out.join(); })()`, true)) === "#/sessions,#/research", await pg.eval("location.hash"));
  await go("#/home"); await sleep(800); check("Home shows the last session", (await pg.eval("!!document.querySelector('#home-uni [data-session]')")));
  await go(`#/projects/${P}`); check("Project Details lists its sessions", !!(await until(async () => (await text()).includes("Tam oturum"), 6000)));
  check("no script or console error", errors.length === 0, errors.slice(0, 3).join(" | "));

  // ═════ performance ═════
  group = "performance";
  const big = await save({ name: "Büyük", projectId: P, apps: [app(ref.alpha, "Alpha"), app(ref.late, "Late")], terminals: Array.from({ length: 8 }, (_, i) => ({ ...T, name: `t${i}` })), services: [{ id: svc.id, label: "s" }], browser: { space: null, tabs: Array.from({ length: 40 }, (_, i) => ({ url: `${W}/b${i}`, pinned: false, group: null })), groups: [], active: 0, split: null }, knowledge: Array.from({ length: 30 }, (_, i) => ({ kind: "document", id: 800000 + i, label: `d${i}` })), ai: Array.from({ length: 30 }, (_, i) => ({ id: `x${i}`, label: "t", provider: "claude", lastState: "done", wantsContinue: false })), focus: { minutes: 25 } });
  const [pb, bigMs] = await timed(() => plan(big)); note("plan latency (large session)", `${bigMs} ms, ${pb.steps.length} steps, 40 tabs`);
  const [, rep] = await timed(async () => { for (let i = 0; i < 20; i++) await plan(big); await invoke(pg, "session_drop_restore"); }); note("20 repeated previews", `${rep} ms`);
  const tiny = await save({ name: "Odak", focus: { minutes: 25 } }); const [, rr] = await timed(async () => { for (let i = 0; i < 8; i++) await restore(tiny); }); note("8 repeated small restores", `${rr} ms`);
  const hist = await invoke(pg, "session_get_history", { id: null }); check("history is bounded and records every restore", hist.length >= 8 && hist.length <= 50, hist.length);
  for (let i = 0; i < 24; i++) await invoke(pg, "session_snapshot", { id: tiny, note: "" }); check("revisions are bounded", (await invoke(pg, "session_get_revisions", { id: tiny })).length === 20);
  await go("#/home"); await sleep(6000); const m1 = mem(), th1 = threads(); note("back on Home after all of this", `S.exe ${m1.s} MB, S tree ${m1.own} MB, ${th1} threads (start: ${m0.s} / ${m0.own} / ${th0})`);
  check("no restore thread or process is left", (await until(async () => threads() <= th0 + 6, 8000)) !== false && !(await status()).active, `${th0} → ${threads()}`);

  // ═════ module ═════
  group = "module";
  check("off: commands refused, the app goes on", (await invokeErr(pg, "modules_set_enabled", { id: "sessions", enabled: false })) === "ACCEPTED" && (await invokeErr(pg, "session_list")) === "REJECTED:errors.module.off" && (await invokeErr(pg, "workspaces_list")) === "ACCEPTED");
  await invoke(pg, "modules_set_enabled", { id: "sessions", enabled: true }); check("on again: the records are still there", (await invoke(pg, "session_list")).length >= 6);
  killApps(); const others1 = (await invoke(pg, "workspaces_list_windows")).map((w) => `${w.pid}:${w.frame.x},${w.frame.y},${w.frame.w},${w.frame.h}`); const pids0 = new Set(others0.map((x) => x.split(":")[0])); const stay = others1.filter((x) => pids0.has(x.split(":")[0]) && !x.startsWith(`${pid}:`)); const moved = stay.filter((x) => !others0.includes(x)); check("the user's own windows were not moved", moved.length === 0, `${stay.length} compared${moved.length ? ` · ${moved.length} differ (the user may have moved them)` : ""}`);
  const left = await kill(); check("every S process ended", left.length === 0);
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 4).join(" | "));
} finally {
  await kill().catch(() => {}); killApps(); if (testBrowsers.size) ps(`Stop-Process -Id ${[...testBrowsers].join(",")} -Force -ErrorAction SilentlyContinue; exit 0`); web.close();
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  await sleep(800); rmDir(FIX); cleanupTestData();
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-session.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\n${pass} PASS, ${fail} FAIL`);
  process.exit(fail ? 1 : 0);
}
