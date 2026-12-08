// Phase 09 — Automation Engine QA on the REAL release S.exe. S runs against an isolated s-test-* data directory; the
// only project is a synthetic %TEMP%\s-test-* folder. In test mode S never spawns a process for a launch action (the
// step records evidence "test"), AI hook events are synthetic and must never start a workflow, and the user's own S
// data folder is fingerprinted before and after. Nothing on this computer is opened, closed, moved or deleted.
import { mkdirSync, writeFileSync, readFileSync, rmSync, mkdtempSync, existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DATA, TEST_DB, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase09"); mkdirSync(OUT, { recursive: true });
const PORT = 9249;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 80) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const until = async (p, expr, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${lit(h)}`);

// ── synthetic project (never a user folder) ──
const FIX = mkdtempSync(join(tmpdir(), "s-test-auto-"));
mkdirSync(join(FIX, "demo-app"), { recursive: true });
writeFileSync(join(FIX, "demo-app", "package.json"), JSON.stringify({ name: "demo-app", version: "1.0.0", scripts: { dev: "vite" } }));
writeFileSync(join(FIX, "demo-app", "README.md"), "# demo-app\nsynthetic fixture\n");
const snapshot = (d) => readdirSync(d, { recursive: true }).sort().join("|");
const SNAP0 = snapshot(FIX);

let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: FIX } });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(page, "!!document.querySelector('#view > *')");
  cur = { pid, page }; return cur;
}
async function quit() {
  if (!cur) return [];
  const pids = tree(cur.pid).map((x) => x.pid);
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 40 && left.length; i++) { await sleep(150); left = alive(pids); }
  cur.page.close(); cur = null; return left;
}
const mbTree = (root) => { const v = ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`); return Math.round(Number(v) / 1048576 * 10) / 10; };
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;

// ── graph helpers ──
const N = (id, spec, x = 0, y = 0) => ({ id, x, y, spec });
const E = (from, to, port = "next") => ({ id: `e-${from}-${to}-${port}`, from, to, port });
const POL = { cooldownS: 60, timeoutS: 900 };
const draft = (name, nodes, edges, extra = {}) => ({ id: null, baseVersion: null, name, description: "qa", enabled: false, graph: { nodes, edges }, policy: POL, ...extra });
const save = async (p, d) => (await invoke(p, "automation_save", { draft: d })).workflow;
const runOf = (p, id) => invoke(p, "automation_get_run", { id });
const waitRun = async (p, id, pred, ms = 15000) => { const t = Date.now(); let r; while (Date.now() - t < ms) { r = await runOf(p, id); if (pred(r)) return r; await sleep(100); } return r; };
const TERMINAL = ["completed", "partiallyCompleted", "failed", "cancelled", "interrupted"];
const codes = (is) => is.filter((i) => i.severity === "error").map((i) => i.code);

try {
  let { pid, page } = await start();

  group = "setup";
  const root = await invoke(page, "projects_pick_root", { kind: "parent" });
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_get_scan_status").then((s) => s.phase === "idle")`, 30000);
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_list").then((l) => l.length > 0)`, 30000);
  const proj = (await invoke(page, "projects_list")).find((x) => x.name === "demo-app");
  check("synthetic project registered (test-answered dialog)", !!root && !!proj, proj ? "demo-app" : "none");
  const PID = proj?.id ?? "p0000000000000000";

  group = "catalog";
  const cat = await invoke(page, "automation_get_catalog");
  const ids = cat.map((c) => c.id);
  check("closed node catalog (39 types incl. 13 triggers, 8 flow kinds; Phase 14: +desktopEvent, setVolume, pauseMedia, setBrightness, lockComputer; Phase 15: +aiTaskEvent; Phase 22: +runProfile)", cat.length === 39 && cat.filter((c) => c.kind === "trigger").length === 13, `${cat.length} types`);
  check("no forbidden node type (shell, delete, kill, service, registry, git write, docker, prompt, http)", !ids.some((x) => /shell|cmd|powershell|script|delete|remove|kill|terminate|service|registry|git|docker|prompt|http|url|exec/i.test(x)), ids.join(","));
  const confirm = cat.filter((c) => c.risk === "confirm").map((c) => c.id).sort();
  check("every action with an effect outside S needs approval", JSON.stringify(confirm) === JSON.stringify(["lockComputer", "openApp", "openIde", "openKnowledgeDoc", "openProjectFolder", "pauseMedia", "runProfile", "setBrightness", "setVolume", "storageScan", "workspaceApply"]) && cat.filter((c) => c.risk === "confirm").every((c) => c.approval), confirm.join(","));
  check("no step with an effect outside S is ever retried", cat.filter((c) => c.idempotent).every((c) => c.risk !== "confirm" && !c.approval), cat.filter((c) => c.idempotent).map((c) => c.id).join(","));

  group = "templates";
  const tpls = await invoke(page, "automation_list_templates");
  check("six templates", tpls.length === 6, tpls.map((x) => x.id).join(","));
  const made = [];
  for (const tp of tpls) made.push(await invoke(page, "automation_create_from_template", { template: tp.id, lang: "tr" }));
  check("templates are created disabled", made.every((w) => w.enabled === false), made.map((w) => `${w.template}:${w.enabled}`).join(" "));
  check("templates never carry a target (user picks project/workspace)", made.every((w) => !JSON.stringify(w.graph).match(/"(projectId|workspaceId)":"p|"workspaceId":"w/)));
  check("unknown template rejected", (await invokeErr(page, "automation_create_from_template", { template: "rm-rf", lang: "tr" })).startsWith("REJECTED"));

  group = "validation";
  const val = (nodes, edges, pol = POL) => invoke(page, "automation_validate", { graph: { nodes, edges }, policy: pol });
  const T = N("t", { type: "manual" }), A = N("a", { type: "notify", text: "hi" }), B = N("b", { type: "activityLog", text: "x" });
  check("valid minimal flow has no errors", codes(await val([T, A], [E("t", "a")])).length === 0);
  check("no trigger rejected", codes(await val([A], [])).includes("noTrigger"));
  check("two triggers rejected", codes(await val([T, N("t2", { type: "manual" }), A], [E("t", "a"), E("t2", "a")])).includes("manyTriggers"));
  check("cycle rejected", codes(await val([T, A, B], [E("t", "a"), E("a", "b"), E("b", "a")])).includes("cycle"));
  check("unreachable node rejected", codes(await val([T, A, B], [E("t", "a")])).includes("unreachable"));
  check("edge to a missing node rejected", codes(await val([T, A], [E("t", "a"), E("a", "zz")])).includes("badEdge"));
  check("invalid node id rejected", codes(await val([T, N("BAD ID!", { type: "notify", text: "x" })], [E("t", "BAD ID!")])).includes("badId"));
  check("port the node does not have rejected", codes(await val([T, A], [E("t", "a", "true")])).includes("badPort"));
  check("type mismatch in a condition rejected", codes(await val([T, N("c", { type: "condition", expr: { kind: "test", field: "cpuPct", cmp: { op: "contains", text: "x" }, subject: null }, waitS: 0, onUnknown: "skip" }), A], [E("t", "c"), E("c", "a", "true")])).includes("exprType"));
  check("out-of-range parameter rejected", codes(await val([N("t", { type: "interval", minutes: 1, maxPerDay: 999 }), A], [E("t", "a")])).includes("badRange"));
  const unreg = await invoke(page, "automation_dry_run", { graph: { nodes: [T, N("o", { type: "openProjectFolder", projectId: "p0123456789abcdef" })], edges: [E("t", "o")] }, policy: POL });
  check("unregistered project reference is never resolved (dry run: missing)", unreg.steps.find((x) => x.nodeId === "o")?.readiness === "missing", unreg.steps.map((x) => `${x.nodeId}:${x.readiness}`).join(" "));
  check("AI tools can never be launched", codes(await val([T, N("o", { type: "openApp", appKey: "k:claudeCli" })], [E("t", "o")])).includes("aiApp"));
  check("AI-triggered flow cannot contain approval/launch steps", codes(await val([N("t", { type: "aiEvent", event: "completed", provider: null }), N("o", { type: "openProjectFolder", projectId: PID })], [E("t", "o")])).includes("aiRisky"));
  check("bidi / control characters in text rejected", codes(await val([T, N("a", { type: "notify", text: "ok\u202Eevil" })], [E("t", "a")])).includes("badText"));
  check("unknown node type rejected at the IPC boundary", (await invokeErr(page, "automation_validate", { graph: { nodes: [T, N("x", { type: "shell", command: "calc" })], edges: [] }, policy: POL })).startsWith("REJECTED"));
  check("unknown field in a node rejected at the IPC boundary", (await invokeErr(page, "automation_validate", { graph: { nodes: [N("t", { type: "manual", run: "calc.exe" })], edges: [] }, policy: POL })).startsWith("REJECTED"));
  const big = [T, ...Array.from({ length: 49 }, (_, i) => N(`n${i}`, { type: "notify", text: "x" }))];
  const bigR = await invokeErr(page, "automation_validate", { graph: { nodes: big, edges: big.slice(1).map((n) => E("t", n.id)) }, policy: POL });
  check("oversized graph (50 nodes) rejected at the IPC boundary", bigR.startsWith("REJECTED"), bigR);
  const n48 = [T, ...Array.from({ length: 47 }, (_, i) => N(`n${i}`, { type: "notify", text: "x" }))]; const e48 = n48.slice(1).map((n) => E("t", n.id));
  const lat = []; for (let i = 0; i < 20; i++) { const t0 = performance.now(); await val(n48, e48); lat.push(performance.now() - t0); } lat.sort((a, b) => a - b);
  note("validation round trip (48 nodes, IPC incl.)", `p50 ${lat[10].toFixed(1)} ms · p95 ${lat[18].toFixed(1)} ms`);
  check("validation of a 48-node graph under 50 ms (IPC round trip p95)", lat[18] < 50, `${lat[18].toFixed(1)} ms`);

  group = "save";
  const bad = await invoke(page, "automation_save", { draft: { ...draft("qa invalid", [A], []), enabled: true } });
  check("invalid flow is stored but kept disabled", bad.workflow.enabled === false && codes(bad.issues).includes("noTrigger"));
  check("enabling an invalid flow is refused", (await invokeErr(page, "automation_set_enabled", { id: bad.workflow.id, enabled: true })).startsWith("REJECTED"));
  check("running an invalid flow is refused", (await invokeErr(page, "automation_run", { id: bad.workflow.id })).startsWith("REJECTED"));
  const w1 = await save(page, draft("qa notify", [T, A, B, N("s", { type: "success" })], [E("t", "a"), E("a", "b"), E("b", "s")]));
  const w1b = await save(page, { ...draft("qa notify v2", w1.graph.nodes, w1.graph.edges), id: w1.id, baseVersion: w1.version });
  check("save bumps the version", w1b.version === w1.version + 1, `v${w1.version} → v${w1b.version}`);
  check("stale base version → conflict (optimistic locking)", (await invokeErr(page, "automation_save", { draft: { ...draft("x", w1.graph.nodes, w1.graph.edges), id: w1.id, baseVersion: w1.version } })).includes("conflict"));
  check("revisions kept", (await invoke(page, "automation_list_revisions", { id: w1.id })).length >= 2);

  group = "dry-run";
  const runs0 = (await invoke(page, "automation_list_runs", { workflowId: null, limit: 200 })).length;
  const dl = []; let dr;
  for (let i = 0; i < 10; i++) { const t0 = performance.now(); dr = await invoke(page, "automation_dry_run", { graph: { nodes: [T, N("o", { type: "openProjectFolder", projectId: PID }), A], edges: [E("t", "o"), E("o", "a")] }, policy: POL }); dl.push(performance.now() - t0); }
  dl.sort((a, b) => a - b);
  check("dry run reports the approval and the resolved target", dr.simulated === true && dr.approvals === 1 && dr.steps.find((s) => s.nodeId === "o")?.readiness === "ready", `${dr.steps.map((s) => `${s.nodeId}:${s.readiness}`).join(" ")}`);
  check("dry run has no side effects (no run recorded, nothing pending)", (await invoke(page, "automation_list_runs", { workflowId: null, limit: 200 })).length === runs0 && (await invoke(page, "automation_get_overview")).pending.length === 0);
  note("dry-run round trip (planning, IPC incl.)", `p50 ${dl[5].toFixed(1)} ms · max ${dl[9].toFixed(1)} ms`);

  group = "run";
  const t0 = Date.now(); const r1id = await invoke(page, "automation_run", { id: w1.id });
  const r1 = await waitRun(page, r1id, (r) => TERMINAL.includes(r.status));
  check("manual run completes", r1.status === "completed" && r1.origin === "manual" && r1.workflowVersion === w1b.version, `${r1.status} in ${Date.now() - t0} ms`);
  check("every step recorded with result and evidence", r1.steps.length === 4 && r1.steps.every((s) => s.result === "ok"), r1.steps.map((s) => `${s.nodeId}:${s.result}:${s.evidence ?? "-"}`).join(" "));

  group = "approval";
  const wA = await save(page, draft("qa approval", [T, N("o", { type: "openProjectFolder", projectId: PID }), N("s", { type: "success" })], [E("t", "o"), E("o", "s")]));
  const rA = await invoke(page, "automation_run", { id: wA.id });
  await waitRun(page, rA, (r) => r.status === "waitingForApproval");
  const ov = await invoke(page, "automation_get_overview"); const pend = ov.pending.find((x) => x.runId === rA);
  check("run waits for a single-use approval bound to run, node and version", !!pend && pend.nodeId === "o" && pend.workflowVersion === wA.version && /^[0-9a-f]{32}$/.test(pend.token) && pend.target === "demo-app", pend ? `${pend.effect} · ${pend.target}` : "none");
  check("approval token never stored in SQLite", !readFileSync(TEST_DB).includes(Buffer.from(pend?.token ?? "zz")) && !(existsSync(TEST_DB + "-wal") && readFileSync(TEST_DB + "-wal").includes(Buffer.from(pend?.token ?? "zz"))));
  check("frontend-made token rejected", (await invokeErr(page, "automation_approve", { token: "0".repeat(32) })).startsWith("REJECTED"));
  check("malformed token rejected", (await invokeErr(page, "automation_approve", { token: "../../x" })).startsWith("REJECTED"));
  await invoke(page, "automation_approve", { token: pend.token });
  const rAd = await waitRun(page, rA, (r) => TERMINAL.includes(r.status));
  const so = rAd.steps.find((s) => s.nodeId === "o");
  check("approved step runs once (test mode: nothing spawned, evidence 'test')", rAd.status === "completed" && so?.approval === "approved" && so?.evidence === "test", `${rAd.status} · ${so?.approval} · ${so?.evidence}`);
  check("approval token is single-use", (await invokeErr(page, "automation_approve", { token: pend.token })).startsWith("REJECTED"));
  const rD = await invoke(page, "automation_run", { id: wA.id }); await waitRun(page, rD, (r) => r.status === "waitingForApproval");
  const pD = (await invoke(page, "automation_get_overview")).pending.find((x) => x.runId === rD);
  await invoke(page, "automation_deny", { token: pD.token });
  const rDd = await waitRun(page, rD, (r) => TERMINAL.includes(r.status));
  check("denied step does not run; run ends without it", rDd.steps.find((s) => s.nodeId === "o")?.result === "denied" && rDd.status !== "completed", `${rDd.status}`);
  const rC = await invoke(page, "automation_run", { id: wA.id }); await waitRun(page, rC, (r) => r.status === "waitingForApproval");
  const pC = (await invoke(page, "automation_get_overview")).pending.find((x) => x.runId === rC);
  await save(page, { ...draft("qa approval edited", wA.graph.nodes, wA.graph.edges), id: wA.id, baseVersion: wA.version });
  const chg = await invokeErr(page, "automation_approve", { token: pC.token });
  check("editing the flow invalidates its outstanding approval", chg.startsWith("REJECTED"), chg);
  const rCd = await waitRun(page, rC, (r) => TERMINAL.includes(r.status));
  check("run of the old version does not execute the step after the edit", rCd.steps.find((s) => s.nodeId === "o")?.result !== "ok", `${rCd.status}`);

  group = "cancel";
  const wC = await save(page, draft("qa delay", [T, N("d", { type: "delay", seconds: 300 }), A], [E("t", "d"), E("d", "a")]));
  const rX = await invoke(page, "automation_run", { id: wC.id }); await waitRun(page, rX, (r) => r.status === "waitingForDelay");
  const tc = performance.now(); await invoke(page, "automation_cancel", { runId: rX });
  const rXd = await waitRun(page, rX, (r) => TERMINAL.includes(r.status), 5000); const cancelMs = performance.now() - tc;
  check("cancel stops a waiting run; later steps never run", rXd.status === "cancelled" && !rXd.steps.some((s) => s.nodeId === "a" && s.result === "ok"), `${rXd.status}`);
  check("cancellation latency under 500 ms (IPC + poll)", cancelMs < 500, `${cancelMs.toFixed(0)} ms`);
  check("cancel of an unknown run rejected", (await invokeErr(page, "automation_cancel", { runId: "run0000000000000000" })).startsWith("REJECTED"));

  group = "triggers";
  const wF = await save(page, { ...draft("qa focus", [N("t", { type: "focusEvent", event: "started" }), A], [E("t", "a")]), enabled: true });
  const before = (await invoke(page, "automation_list_runs", { workflowId: wF.id, limit: 50 })).length;
  // Phase 10: Focus triggers come from the native Focus engine (no UI-reported state any more)
  await invoke(page, "focus_start_session", { input: { mode: "pomodoro" } });
  const fired = await until(page, `window.__TAURI_INTERNALS__.invoke("automation_list_runs", { workflowId: ${lit(wF.id)}, limit: 50 }).then((l) => l.length > ${before} && l[0].origin === "trigger")`, 8000);
  check("Focus started → enabled workflow fires once (origin trigger)", fired);
  await invoke(page, "focus_cancel_session"); await invoke(page, "focus_start_session", { input: { mode: "pomodoro" } }); await sleep(2500);
  const afterCool = (await invoke(page, "automation_list_runs", { workflowId: wF.id, limit: 50 })).length;
  check("cooldown suppresses an immediate repeat", afterCool === before + 1, `${afterCool - before} runs`);
  await invoke(page, "automation_set_paused", { paused: true });
  const wF2 = await save(page, { ...draft("qa focus paused", [N("t", { type: "focusEvent", event: "cancelled" }), A], [E("t", "a")]), enabled: true });
  await invoke(page, "focus_cancel_session"); await sleep(2500);
  check("paused: triggers do not fire", (await invoke(page, "automation_list_runs", { workflowId: wF2.id, limit: 10 })).length === 0);
  check("paused: manual runs still possible", TERMINAL.includes((await waitRun(page, await invoke(page, "automation_run", { id: w1.id }), (r) => TERMINAL.includes(r.status))).status));
  await invoke(page, "automation_set_paused", { paused: false });
  const ovT = await invoke(page, "automation_get_overview");
  note("scheduler status", JSON.stringify(ovT.scheduler));
  check("removed UI focus-state command is gone", (await invokeErr(page, "automation_focus_state", { run: "running" })).startsWith("REJECTED"));
  check("invalid Focus mode rejected", (await invokeErr(page, "focus_start_session", { input: { mode: "explode" } })).startsWith("REJECTED"));
  const wAi = await save(page, { ...draft("qa ai", [N("t", { type: "aiEvent", event: "completed", provider: null }), A], [E("t", "a")]), enabled: true });
  note("AI trigger", "test mode marks every hook event synthetic; the engine test suite proves synthetic events never fire (s-automation tests)");
  check("AI-triggered workflow saved enabled (read-only actions only)", wAi.enabled === true);

  group = "ipc";
  check("bad workflow id rejected", (await invokeErr(page, "automation_get", { id: "../etc" })).startsWith("REJECTED"));
  check("run of unknown workflow rejected", (await invokeErr(page, "automation_run", { id: "wf0000000000000000" })).startsWith("REJECTED"));
  check("list_runs limit 0 rejected", (await invokeErr(page, "automation_list_runs", { workflowId: null, limit: 0 })).startsWith("REJECTED"));
  check("list_runs limit 1000 rejected", (await invokeErr(page, "automation_list_runs", { workflowId: null, limit: 1000 })).startsWith("REJECTED"));
  check("oversized name rejected", (await invokeErr(page, "automation_save", { draft: draft("x".repeat(500), [T, A], [E("t", "a")]) })).startsWith("REJECTED"));

  group = "ui";
  await go(page, "#/automations");
  const ui = await until(page, `!!document.querySelector('.au[data-live] .au-flow') && !!document.querySelector('#au-canvas .au-node')`, 15000);
  check("Automation Studio shows the engine's flows (no demo data)", ui && !(await page.eval(`/MOCK|demo|simülasyon \\(|simulated\\)/i.test(document.querySelector('.au__side').textContent)`)));
  await go(page, `#/automations/list/${w1.id}`);
  check("keyboard list alternative renders the same flow", await until(page, `document.querySelectorAll('.au-list tbody tr').length === 4`, 8000));
  await go(page, `#/automations/runs/${w1.id}`);
  check("runs view lists real runs with steps", await until(page, `document.querySelectorAll('.au-runcard').length >= 1`, 8000));
  writeFileSync(join(OUT, "runs.png"), await page.screenshot());
  await go(page, `#/automations/editor/${wA.id}`); await sleep(1200);
  writeFileSync(join(OUT, "editor.png"), await page.screenshot());
  const ram = mbTree(pid);
  const c0 = cpuTree(pid); const tI = Date.now(); await sleep(10000); const idleCpu = ((cpuTree(pid) - c0) / 1e4 / (Date.now() - tI) / CORES) * 100;
  note("S process tree, Studio open + 3 enabled workflows", `RAM ${ram} MB · idle CPU ${idleCpu.toFixed(2)} % of ${CORES} logical processors (10 s)`);
  check("scheduler idle CPU below 1 % (S process tree)", idleCpu < 1, `${idleCpu.toFixed(2)} %`);

  group = "restart";
  const rI = await invoke(page, "automation_run", { id: wC.id }); await waitRun(page, rI, (r) => r.status === "waitingForDelay");
  const left = await quit();
  check("S exits with a run in progress", left.length === 0);
  ({ pid, page } = await start());
  const rIa = await runOf(page, rI);
  check("run in progress at exit is marked interrupted, not re-run", rIa.status === "interrupted" && !rIa.steps.some((s) => s.nodeId === "a" && s.result === "ok"), rIa.status);
  check("definitions survive restart", (await invoke(page, "automation_list")).some((w) => w.id === w1.id));
  check("history retention: clear history keeps definitions", (await invoke(page, "automation_clear_history", { workflowId: w1.id })) >= 1 && (await invoke(page, "automation_list_runs", { workflowId: w1.id, limit: 10 })).length === 0);
  await quit();
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  await quit().catch(() => {});
  group = "isolation";
  check("synthetic project folder unchanged", snapshot(FIX) === SNAP0);
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  try { rmSync(FIX, { recursive: true, force: true }); } catch { /* */ }
  cleanupTestData();
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-automation.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-automation: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
