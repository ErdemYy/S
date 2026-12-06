// Phase 15 — AI Task Orchestration QA on the REAL release S.exe (isolated s-test-* data directory, fresh database).
// The AI provider is S's SYNTHETIC FIXTURE (`s-ai-fixture.exe`, test mode only): it is not Claude Code or Codex and
// nothing here verifies a real provider. What is real: S's process supervision (spawn, stdin prompt, typed argv,
// Job Object, console Ctrl+C, termination), the event parser, approvals, the dependency engine, git worktrees on a
// SYNTHETIC repository in %TEMP%\s-test-*, persistence, recovery after restart, the Island / Assistant / Atlas
// surfaces. No AI account, quota, network or real project of the user is used.
import { mkdirSync, mkdtempSync, writeFileSync, readFileSync, readdirSync, existsSync, copyFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { spawnSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DB, TEST_DATA, freshTestData, productionFingerprint, cleanupTestData, rmDir, mainHwnd } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase15"); mkdirSync(OUT, { recursive: true });
const PORT = 9265;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 160) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const rejected = async (p, cmd, args) => (await invokeErr(p, cmd, args)).startsWith("REJECTED");
const reason = async (p, cmd, args) => (await invokeErr(p, cmd, args)).replace(/^REJECTED:/, "");
const until = async (fn, ms = 10000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await fn()) return true; } catch { /* busy */ } await sleep(60); } return false; };
const dbRows = (sql) => { const db = new DatabaseSync(TEST_DB, { readOnly: true }); try { return db.prepare(sql).all(); } finally { db.close(); } };
const mbTree = (root) => Math.round(Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`)) / 1048576);
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
// S's own processes only (the synthetic provider processes S started are children of S; measured separately)
const cpuS = (root) => Number(ps(`$ids=@(${tree(root).filter((x) => !/^(s-ai-fixture|conhost)\.exe$/i.test(x.name)).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const cpuFx = () => Number(ps(`(Get-CimInstance Win32_Process -Filter "Name='s-ai-fixture.exe'" | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`)) || 0;
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;
const fixturePids = () => { const s = ps(`@(Get-CimInstance Win32_Process -Filter "Name='s-ai-fixture.exe'" | ForEach-Object { $_.ProcessId }) -join ' '`); return s ? s.split(/\s+/).map(Number).filter(Boolean) : []; };

// ── synthetic fixtures ──
const FIXSRC = join(ROOT, "target", "release", "s-ai-fixture.exe");
if (!existsSync(FIXSRC)) { console.error(`missing ${FIXSRC} — cargo build -p s-orchestrator --bin s-ai-fixture --release`); process.exit(2); }
const BIN = mkdtempSync(join(tmpdir(), "s-test-orchbin-"));
const FIXTURE = join(BIN, "s-ai-fixture.exe"); copyFileSync(FIXSRC, FIXTURE);
const LOG = mkdtempSync(join(tmpdir(), "s-test-orchlog-"));
const FIX = mkdtempSync(join(tmpdir(), "s-test-orchfix-"));
const put = (base, rel, content = "") => { const p = join(base, rel); mkdirSync(join(p, ".."), { recursive: true }); writeFileSync(p, content); };
const git = (cwd, ...a) => spawnSync("git", ["-c", "user.name=S QA", "-c", "user.email=qa@s.invalid", "-c", "core.hooksPath=NUL", "-c", "commit.gpgsign=false", ...a], { cwd, encoding: "utf8" });
const HAVE_GIT = spawnSync("git", ["--version"], { encoding: "utf8" }).status === 0;
// a clean synthetic repository + a user's uncommitted change that must survive
const REPO = join(FIX, "orch-app");
put(REPO, "package.json", JSON.stringify({ name: "orch-app" }));
put(REPO, "README.md", "# orch-app\n");
put(REPO, "src/index.js", "console.log('hi');\n");
if (HAVE_GIT) { git(REPO, "init", "-q", "-b", "main"); git(REPO, "add", "-A"); git(REPO, "commit", "-q", "-m", "init"); }
put(REPO, "src/index.js", "console.log('user work in progress');\n");
// a hostile repository (fsmonitor in local config) — S must refuse to prepare a worktree
const HOSTILE = join(FIX, "orch-hostile");
put(HOSTILE, "package.json", JSON.stringify({ name: "orch-hostile" }));
if (HAVE_GIT) { git(HOSTILE, "init", "-q", "-b", "main"); git(HOSTILE, "add", "-A"); git(HOSTILE, "commit", "-q", "-m", "init"); git(HOSTILE, "config", "core.fsmonitor", "calc.exe"); }
const repoState = () => HAVE_GIT ? [git(REPO, "rev-parse", "HEAD").stdout.trim(), git(REPO, "status", "--porcelain").stdout.trim(), git(REPO, "branch", "--show-current").stdout.trim(), readFileSync(join(REPO, "src/index.js"), "utf8"), readFileSync(join(REPO, "README.md"), "utf8")].join("|") : "";
const logs = () => readdirSync(LOG).filter((f) => f.endsWith(".json")).map((f) => { try { return JSON.parse(readFileSync(join(LOG, f), "utf8")); } catch { return null; } }).filter(Boolean);

freshTestData();
let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: FIX, S_TEST_AI_FIXTURE: FIXTURE, S_FIXTURE_LOG: LOG } });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(() => page.eval("!!document.querySelector('#view > *')"), 15000);
  cur = { pid, page }; return cur;
}
async function quit() {
  if (!cur) return [];
  const procs = tree(cur.pid), pids = procs.map((x) => x.pid);
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 60 && left.length; i++) { await sleep(150); left = alive(pids); }
  try { cur.page.close(); } catch { /* */ } cur = null;
  return left.map((p) => `${p}:${procs.find((x) => x.pid === p)?.name ?? "?"}`);
}

const draft = (o) => ({ id: null, title: "QA task", objective: "", instructions: "Review the project.", provider: "claude", agentId: null, model: null, projectId: null, dept: null, taskType: "codeReview", scope: "readOnly", deps: [], gate: "auto", maxMinutes: 0, ...o });
const REPO0 = repoState();

try {
  let { pid, page } = await start();
  const task = async (id) => (await invoke(page, "orch_get_overview")).tasks.find((t) => t.id === id);
  const waitState = async (id, pred, ms = 15000) => { let t = null; await until(async () => { t = await task(id); return t && pred(t); }, ms); return t; };
  const runOne = async (d) => { const t = await invoke(page, "orch_set_draft", { draft: d }); const p = await invoke(page, "orch_plan_tasks", { ids: [t.id] }); await invoke(page, "orch_execute_tasks", { token: p.token }); return { t, p }; };

  group = "providers (synthetic fixture, test mode)";
  const ov0 = await invoke(page, "orch_get_overview");
  const cap = (id) => ov0.providers.find((c) => c.provider === id);
  check("Claude Code is dispatchable — through the SYNTHETIC fixture, labelled as such", cap("claude").dispatch && cap("claude").synthetic, cap("claude").level);
  check("Codex is fail-closed (ORC-03): its sandbox cannot be verified from its output → no automatic tasks", !cap("codex").dispatch && cap("codex").reason === "orch.why.sandboxUnverified" && cap("codex").setup.includes("orch.setup.codexInteractive"), `${cap("codex").level} ${cap("codex").reason}`);
  check("Antigravity / Gemini: no dispatch (launch / copy only, reason given)", !cap("antigravity").dispatch && !cap("gemini").dispatch && !!cap("antigravity").reason && !!cap("gemini").reason, `${cap("antigravity").reason} · ${cap("gemini").reason}`);
  check("Ollama: assistant-only, never a task target", !cap("ollama").dispatch && cap("ollama").reason === "orch.why.assistantOnly");
  check("write scope offered only where the provider enforces it", cap("claude").workspaceWrite === "providerClient" && cap("codex").workspaceWrite === "notEnforced" && cap("codex").readOnly === "notEnforced" && cap("gemini").workspaceWrite === "notEnforced");
  check("quota is never claimed (no official interface)", ov0.providers.every((c) => c.quota === false));
  check("nothing ran at start-up (no task, no fixture process)", ov0.tasks.length === 0 && logs().length === 0 && fixturePids().length === 0);

  const set0 = (await invoke(page, "orch_get_overview")).settings;
  await invoke(page, "orch_set_settings", { settings: { ...set0, limits: { ...set0.limits, dailyTasks: 200 } }, timeline: false });

  group = "projects (synthetic repositories)";
  await invoke(page, "projects_pick_root", { kind: "parent" });
  const root = (await invoke(page, "projects_list_roots"))[0];
  await invoke(page, "projects_start_scan", { rootId: root.id }).catch(() => null);
  await until(async () => (await invoke(page, "projects_list")).filter((p) => /^orch-/.test(p.name)).length >= 2, 20000);
  const projs = await invoke(page, "projects_list");
  const P = projs.find((p) => p.name === "orch-app"), H = projs.find((p) => p.name === "orch-hostile");
  check("synthetic projects registered", !!P && !!H, projs.map((p) => p.name).join(","));

  group = "IPC validation & window-bound capabilities (negative)";
  for (const [label, d] of [
    ["an empty title", draft({ title: "" })],
    ["empty instructions", draft({ instructions: "  " })],
    ["a model that is a flag", draft({ model: "--dangerously-skip-permissions" })],
    ["a model with a space", draft({ model: "x y" })],
    ["an unknown project", draft({ projectId: "nope" })],
    ["write scope on a launch-only provider", draft({ provider: "gemini", scope: "workspaceWrite", projectId: P?.id })],
    ["a launch-only provider", draft({ provider: "antigravity" })],
    ["write scope without a project", draft({ scope: "workspaceWrite" })],
    ["a timeout above the user's limit", draft({ maxMinutes: 9999 })],
    ["an unknown dependency", draft({ deps: [{ task: "tk0000000000000000", kind: "afterSuccess" }] })],
  ]) check(`orch_set_draft refuses ${label}`, await rejected(page, "orch_set_draft", { draft: d }));
  check("unknown fields are refused (no hidden flags)", await rejected(page, "orch_set_draft", { draft: { ...draft({}), args: ["--dangerously-bypass-approvals-and-sandbox"] } }));
  check("a forged / malformed plan token is refused", (await rejected(page, "orch_execute_tasks", { token: "0123456789abcdef0123456789abcdef" })) && (await rejected(page, "orch_execute_tasks", { token: "../x" })));
  check("malformed task ids are refused", (await rejected(page, "orch_plan_tasks", { ids: ["../../x"] })) && (await rejected(page, "orch_get_task", { id: "tk' OR 1=1" })) && (await rejected(page, "orch_plan_tasks", { ids: [] })));
  const isl = await attach(PORT, 15000, "island").catch(() => null);
  if (isl) {
    for (const [cmd, a] of [["orch_plan_tasks", { ids: ["tk0000000000000000"] }], ["orch_execute_tasks", { token: "x" }], ["orch_get_task", { id: "tk0000000000000000" }], ["orch_set_draft", { draft: draft({}) }], ["orch_execute_stop", { token: "x" }], ["orch_get_diff", { id: "tk0000000000000000" }], ["orch_get_overview", {}]]) {
      check(`Island cannot call ${cmd}`, await rejected(isl, cmd, a));
    }
    check("Island may read task briefs (states only)", Array.isArray(await invoke(isl, "orch_get_briefs")));
  } else note("Island page", "not attached (Island off or suppressed)");

  group = "read-only Claude task (end to end, fixture)";
  let t0 = performance.now();
  const d1 = await invoke(page, "orch_set_draft", { draft: draft({ title: "Review orch-app", instructions: "Review the code. [fx:claimtests]", projectId: P.id }) });
  const p1 = await invoke(page, "orch_plan_tasks", { ids: [d1.id] });
  const planMs = performance.now() - t0;
  const pt = p1.tasks[0];
  check("plan shows the exact prompt (wrapper + the user's instructions)", pt.prompt.includes("Review the code. [fx:claimtests]") && /READ-ONLY/.test(pt.prompt));
  check("plan argv: -p --restricted, dontAsk, read tools only, no bypass flag, no prompt, no paths", ["-p", "--restricted", "dontAsk", "--strict-mcp-config"].every((a) => pt.argv.includes(a)) && !pt.argv.some((a) => /dangerously|bypass|--add-dir/.test(a)) && !pt.argv.some((a) => a.includes("Review the code")) && !pt.argv.some((a) => /[A-Za-z]:\\/.test(a)), pt.argv.join(" "));
  check("plan: enforcement named honestly; synthetic warning; notes on sharing / cancel / no merge", pt.enforcedBy === "providerClient" && pt.synthetic && pt.warnings.includes("orch.w.synthetic") && ["orch.n.sharing", "orch.n.cancel", "orch.n.noMerge", "orch.n.outputIsData"].every((n) => p1.notes.includes(n)));
  check("task waits for approval; nothing started yet", (await task(d1.id)).state === "awaitingApproval" && logs().length === 0);
  t0 = performance.now();
  await invoke(page, "orch_execute_tasks", { token: p1.token });
  const running1 = await waitState(d1.id, (t) => t.state === "running" || t.state === "completed", 10000);
  const startMs = performance.now() - t0;
  check("approved task starts", !!running1, running1?.state);
  check("the same approval cannot be used twice", await rejected(page, "orch_execute_tasks", { token: p1.token }));
  const done1 = await waitState(d1.id, (t) => ["completed", "failed"].includes(t.state));
  check("task completes only after the provider's success result AND exit code 0", done1.state === "completed" && done1.exitCode === 0 && done1.review === "pending", `${done1.state} exit=${done1.exitCode}`);
  const det1 = await invoke(page, "orch_get_task", { id: d1.id });
  check("AI text is kept apart from evidence; 'all tests passed' is never counted as a verified test", /tests passed/i.test(det1.result.summary) && det1.result.verifiedTests.length === 0 && det1.result.providerSuccess === true);
  check("real token usage parsed from the provider's result (no cost invented by S)", done1.usage?.inputTokens === 120 && done1.usage?.outputTokens === 30, JSON.stringify(done1.usage));
  const L1 = logs().find((l) => l.promptHead && l.promptHead.length && l.argv.includes("--session-id"));
  check("the real process got the typed argv; prompt only on stdin", !!L1 && L1.argv[0] === "-p" && L1.argv.includes("--restricted") && !L1.argv.some((a) => a.includes("Review the code")) && L1.promptLen > 30);
  check("the task ran in the project folder (read-only)", !!L1 && L1.cwd && L1.cwd.toLowerCase().endsWith("orch-app"), L1?.cwd);
  check("S's test environment variables are not passed to the provider", !!L1 && L1.env.S_TEST_DATA_DIR === false);
  note("planning latency (plan IPC incl. executable check)", `${planMs.toFixed(0)} ms`);
  note("approval → running latency", `${startMs.toFixed(0)} ms`);

  group = "Codex fail-closed (ORC-03)";
  const nC = logs().length;
  check("a Codex task cannot be drafted (unverifiable sandbox)", (await reason(page, "orch_set_draft", { draft: draft({ title: "Codex review", provider: "codex", projectId: P.id }) })).length > 0);
  check("nothing was started for Codex", logs().length === nC && fixturePids().length === 0);

  group = "client access verification (ORC-03, fail-closed)";
  const L0 = logs().find((l) => l.argv.includes("--session-id"));
  check("the first read-only run was verified from the client's own init report (tools / mode / cwd / MCP)", done1.state === "completed" && !!L0);
  for (const [m, why] of [["[fx:badinit]", "orch.pv.tool:Bash"], ["[fx:badmode]", "orch.pv.mode"], ["[fx:mcp]", "orch.pv.mcp"], ["[fx:noinit]", "orch.pv.unverified"], ["[fx:badtool]", "orch.pv.tool:Write"]]) {
    const { t: pv } = await runOne(draft({ title: `Policy ${m}`, instructions: `Review. ${m}`, projectId: P.id }));
    const pd = await waitState(pv.id, (t) => t.state === "failed" || t.state === "completed", 15000);
    const det = await invoke(page, "orch_get_task", { id: pv.id });
    check(`${m}: run stopped as policyViolation (${why}), never counted as success`, pd.state === "failed" && pd.error === "policyViolation" && det.events.some((e) => e.kind === "policy" && e.text === why) && det.result?.providerSuccess !== true, `${pd.state} ${pd.error} ${det.events.filter((e) => e.kind === "policy").map((e) => e.text)}`);
  }
  check("no task process left after the safety stops", await until(async () => fixturePids().length === 0, 5000));
  check("the user's repository is untouched", repoState() === REPO0);

  group = "approval binding";
  const e1 = await invoke(page, "orch_set_draft", { draft: draft({ title: "Edit me", instructions: "one" }) });
  const ep = await invoke(page, "orch_plan_tasks", { ids: [e1.id] });
  const n0 = logs().length;
  const edited = await invoke(page, "orch_set_draft", { draft: draft({ id: e1.id, title: "Edit me", instructions: "two" }) });
  check("editing a task after planning invalidates the approval", edited.approval === "invalidated" && edited.version === 2);
  check("the old plan token is refused as stale; nothing ran", (await reason(page, "orch_execute_tasks", { token: ep.token })).includes("stale") && logs().length === n0);
  const rp = await invoke(page, "orch_plan_tasks", { ids: [e1.id] });
  await invoke(page, "orch_reject_plan", { token: rp.token });
  check("a rejected plan leaves a draft and cannot run", (await task(e1.id)).state === "draft" && (await rejected(page, "orch_execute_tasks", { token: rp.token })) && logs().length === n0);

  group = "cancellation & stop";
  const { t: s1 } = await runOne(draft({ title: "Slow", instructions: "[fx:slow]" }));
  await waitState(s1.id, (t) => t.state === "running" && !!t.lastEvent, 10000);
  t0 = performance.now();
  const sc = await invoke(page, "orch_cancel_task", { id: s1.id });
  check("cancel sends Ctrl+C; the task is not called cancelled before the process exits", sc.cancelRequested && sc.state === "running");
  const s1d = await waitState(s1.id, (t) => t.state === "cancelled", 10000);
  const cancelMs = performance.now() - t0;
  check("graceful cancel ends the task (fixture handled Ctrl+C)", s1d?.state === "cancelled", s1d?.state);
  note("cancel latency (Ctrl+C → process exit → Cancelled)", `${cancelMs.toFixed(0)} ms`);
  // ORC-10: S ignores the Ctrl+C it delivers; that attribute is inherited by Windows children, so a task started
  // after an earlier cancel used to ignore its own interrupt. Repeat right away: the new task must still cancel
  // gracefully and S must survive the delivery.
  for (let k = 0; k < 2; k++) {
    const { t: r } = await runOne(draft({ title: `Slow again ${k}`, instructions: "[fx:slow]" }));
    await waitState(r.id, (t) => t.state === "running" && !!t.lastEvent, 10000);
    const tr = performance.now();
    await invoke(page, "orch_cancel_task", { id: r.id });
    const rd = await waitState(r.id, (t) => t.state === "cancelled", 5000);
    check(`task started after an earlier cancel still receives Ctrl+C (#${k + 1}); S stays up`, rd?.state === "cancelled" && alive([pid]).length === 1, `${rd?.state} ${(performance.now() - tr).toFixed(0)} ms`);
  }
  const { t: h1 } = await runOne(draft({ title: "Hang", instructions: "[fx:hang]" }));
  await waitState(h1.id, (t) => t.state === "running", 10000);
  check("Stop is not offered before a graceful cancel", await rejected(page, "orch_plan_stop", { id: h1.id }));
  await invoke(page, "orch_cancel_task", { id: h1.id });
  const hw = await waitState(h1.id, (t) => t.waiting === "orch.w.cancelPending", 12000);
  check("a process ignoring Ctrl+C stays 'running' (never falsely stopped) and Stop becomes available", hw?.state === "running" && hw?.waiting === "orch.w.cancelPending", hw?.waiting);
  const fx0 = fixturePids().length;
  const sp = await invoke(page, "orch_plan_stop", { id: h1.id });
  await invoke(page, "orch_execute_stop", { token: sp.token });
  const hd = await waitState(h1.id, (t) => t.state === "cancelled", 10000);
  check("the user's approved Stop ends only that task's process tree", hd?.state === "cancelled" && fixturePids().length < fx0, `${fx0} → ${fixturePids().length}`);
  check("the stop token is single-use", await rejected(page, "orch_execute_stop", { token: sp.token }));

  group = "failures are categorised, never 'completed'";
  const { t: f1 } = await runOne(draft({ title: "No result", instructions: "[fx:nofinal]" }));
  const f1d = await waitState(f1.id, (t) => ["completed", "failed"].includes(t.state));
  check("exit 0 without a result event → Failed / outputInvalid", f1d.state === "failed" && f1d.error === "outputInvalid", `${f1d.state} ${f1d.error}`);
  const { t: f2 } = await runOne(draft({ title: "Garbage", instructions: "[fx:garbage]" }));
  const f2d = await waitState(f2.id, (t) => ["completed", "failed"].includes(t.state));
  const g = await invoke(page, "orch_get_task", { id: f2.id });
  const all = JSON.stringify(g.events) + (g.task.lastEvent ?? "");
  check("malformed / oversized lines are survived; escapes and markup are neutralised", f2d.state === "completed" && !all.includes("\u001b") && !/evil-title/.test(all) && !all.includes("\u0007"), f2d.state);
  const { t: i1 } = await runOne(draft({ title: "Inject", instructions: "[fx:inject]" }));
  const before = (await invoke(page, "orch_get_overview")).tasks.length;
  await waitState(i1.id, (t) => ["completed", "failed"].includes(t.state));
  check("a result that 'asks' for a new bypass task creates nothing (output is data)", (await invoke(page, "orch_get_overview")).tasks.length === before && /dangerously/.test((await invoke(page, "orch_get_task", { id: i1.id })).result.summary));

  group = "rate limit (no retry, no provider switch)";
  const { t: r1 } = await runOne(draft({ title: "Rate", instructions: "[fx:ratelimit]" }));
  const r1d = await waitState(r1.id, (t) => ["completed", "failed"].includes(t.state));
  const ovr = await invoke(page, "orch_get_overview");
  check("rate-limit → Failed / rateLimited; Claude paused for new tasks", r1d.error === "rateLimited" && ovr.paused.includes("claude"), `${r1d.error} paused=${ovr.paused}`);
  const nR = logs().length;
  const { t: r2 } = await runOne(draft({ title: "After rate", instructions: "x" }));
  const r2w = await waitState(r2.id, (t) => t.waiting === "orch.w.providerPaused", 6000);
  check("a later approved task waits; nothing is retried or sent to another provider", !!r2w && logs().length === nR);
  await invoke(page, "orch_resume_provider", { provider: "claude" });
  check("after the user re-enables the provider the waiting task runs", (await waitState(r2.id, (t) => t.state === "completed")).state === "completed");

  group = "dependencies & gates";
  const A = await invoke(page, "orch_set_draft", { draft: draft({ title: "A fails", instructions: "[fx:fail]" }) });
  const B = await invoke(page, "orch_set_draft", { draft: draft({ title: "B after A", instructions: "x", deps: [{ task: A.id, kind: "afterSuccess" }] }) });
  const C = await invoke(page, "orch_set_draft", { draft: draft({ title: "C if A failed", instructions: "x", deps: [{ task: A.id, kind: "afterFailure" }], gate: "manual" }) });
  check("a dependency cycle is refused", await rejected(page, "orch_set_draft", { draft: draft({ id: A.id, title: "A fails", instructions: "[fx:fail]", deps: [{ task: B.id, kind: "afterSuccess" }] }) }));
  const pd = await invoke(page, "orch_plan_tasks", { ids: [C.id, B.id, A.id] });
  check("plan is in dependency order", pd.tasks[0].id === A.id, pd.tasks.map((x) => x.title).join(" → "));
  await invoke(page, "orch_execute_tasks", { token: pd.token });
  const Bd = await waitState(B.id, (t) => t.state === "cancelled");
  check("after-success dependent is cancelled when A fails (dependencyNotMet)", Bd?.error === "dependencyNotMet");
  const Cw = await waitState(C.id, (t) => t.waiting === "orch.w.manual");
  check("manual gate: C waits for the user's Start", Cw?.state === "waitingForUser");
  await invoke(page, "orch_start_gated", { id: C.id });
  check("after Start, the after-failure task runs", (await waitState(C.id, (t) => t.state === "completed")).state === "completed");

  group = "concurrency limit";
  const q1 = await invoke(page, "orch_set_draft", { draft: draft({ title: "Q1", instructions: "[fx:slow]" }) });
  const q2 = await invoke(page, "orch_set_draft", { draft: draft({ title: "Q2", instructions: "[fx:slow]" }) });
  const qp = await invoke(page, "orch_plan_tasks", { ids: [q1.id, q2.id] });
  await invoke(page, "orch_execute_tasks", { token: qp.token });
  await waitState(q1.id, (t) => t.state === "running");
  await sleep(500);
  const q2s = await task(q2.id);
  check("one Claude task at a time by default; the second waits in the queue", q2s.state === "queued" && q2s.waiting === "orch.w.concurrency", `${q2s.state} ${q2s.waiting}`);
  const briefs = isl ? await invoke(isl, "orch_get_briefs") : await invoke(page, "orch_get_briefs");
  check("Island briefs carry states only (no title, prompt or result)", briefs.length >= 2 && !JSON.stringify(briefs).includes("Q1") && !JSON.stringify(briefs).includes("fx:slow"));
  await invoke(page, "orch_cancel_task", { id: q2.id });
  check("a queued task cancelled before start never runs", (await task(q2.id)).state === "cancelled");

  group = "recovery after restart";
  const fxBefore = fixturePids().length;
  const tq = performance.now();
  let left = await quit();
  const quitMs = performance.now() - tq;
  check("S exits cleanly with a running task", left.length === 0, left.join(","));
  // ORC-10: the task gets Ctrl+C at exit and its end is recorded without waiting for the UI (which is closing);
  // before the fix the monitor thread blocked on UI delivery until the 3 s exit timeout
  check("exit with a running task does not wait for the 3 s timeout (graceful Ctrl+C, no UI delivery while quitting)", quitMs < 3000, `${quitMs.toFixed(0)} ms`);
  await sleep(500);
  check("the S-started provider process ended with S (Job Object)", fixturePids().length < fxBefore || fixturePids().length === 0, `${fxBefore} → ${fixturePids().length}`);
  ({ pid, page } = await start());
  const q1r = (await invoke(page, "orch_get_overview")).tasks.find((t) => t.id === q1.id);
  check("a task running when S closed is Interrupted (never resumed or re-run)", q1r?.state === "interrupted" && q1r?.error === "interrupted", q1r?.state);
  const nRestart = logs().length; await sleep(1500);
  check("nothing runs again on its own after restart", logs().length === nRestart && fixturePids().length === 0);

  group = "task worktree (synthetic git repository)";
  if (!HAVE_GIT) note("git", "not installed → worktree checks NOT_RUN");
  else {
    const w1 = await invoke(page, "orch_set_draft", { draft: draft({ title: "Write task", instructions: "Add a file. [fx:write]", projectId: P.id, scope: "workspaceWrite", taskType: "frontend" }) });
    check("a write task cannot be planned before its workspace exists", (await reason(page, "orch_plan_tasks", { ids: [w1.id] })).includes("workspaceRequired"));
    const wp = await invoke(page, "orch_plan_workspace", { id: w1.id });
    check("workspace plan: new s-task/* branch from HEAD, S's own folder, safety notes", /^s-task\/[a-z0-9-]+$/.test(wp.branch) && git(REPO, "rev-parse", "HEAD").stdout.trim().startsWith(wp.base) && ["orch.ws.userTreeUntouched", "orch.ws.notSandbox", "orch.ws.noMerge"].every((n) => wp.notes.includes(n)), `${wp.branch} @ ${wp.base.slice(0, 8)}`);
    await invoke(page, "orch_execute_workspace", { token: wp.token });
    const w1t = await task(w1.id);
    const wtDir = join(TEST_DATA, "ai-tasks", "worktrees", w1.id);
    check("worktree created inside S's data folder on its own branch", w1t.workspace?.kind === "worktree" && existsSync(join(wtDir, ".git")) && git(wtDir, "branch", "--show-current").stdout.trim() === wp.branch);
    check("the user's working tree, branch and uncommitted change are untouched", repoState() === REPO0);
    const wpl = await invoke(page, "orch_plan_tasks", { ids: [w1.id] });
    check("write plan: acceptEdits + Edit/Write tools; 'worktree is not a sandbox' warning", wpl.tasks[0].argv.includes("acceptEdits") && wpl.tasks[0].warnings.includes("orch.w.worktreeNotSandbox") && wpl.tasks[0].access.includes("orch.a.writeWorktree"));
    await invoke(page, "orch_execute_tasks", { token: wpl.token });
    const w1d = await waitState(w1.id, (t) => ["completed", "failed"].includes(t.state));
    const wdet = await invoke(page, "orch_get_task", { id: w1.id });
    const files = wdet.result?.changedFiles ?? [];
    check("changed files are read from git in the worktree (verified), not from the model", w1d.state === "completed" && files.some((f) => f.path === "fixture-output.txt") && files.some((f) => f.path === "README.md" && f.status === "M"), files.map((f) => `${f.status} ${f.path}`).join(", "));
    check("the user's repository is still untouched (no merge, no checkout, no stash)", repoState() === REPO0);
    const diff = await invoke(page, "orch_get_diff", { id: w1.id });
    check("diff of the task worktree (bounded, read-only git)", diff.patch.includes("fixture line") && diff.untracked.includes("fixture-output.txt"));
    check("opening a changed file needs a valid index (no model path is ever opened)", await rejected(page, "orch_open_file", { id: w1.id, index: 999 }));
    const rc = await invoke(page, "orch_get_review");
    check("Review Center lists the task; accepting is not merging", rc.tasks.some((t) => t.id === w1.id) && wdet.integration.includes("orch.int.neverAutomatic"));
    await invoke(page, "orch_set_review", { id: w1.id, review: "accepted" });
    check("after acceptance the user's repository is unchanged (S never merges / pushes)", repoState() === REPO0 && git(REPO, "branch", "--list", wp.branch).stdout.trim().length > 0);
    // hostile repository: fsmonitor in config → refused
    const hw1 = await invoke(page, "orch_set_draft", { draft: draft({ title: "Hostile", instructions: "x", projectId: H.id, scope: "workspaceWrite" }) }).catch(() => null);
    check("a repository with a dangerous git config is refused for write tasks", !hw1 || (await rejected(page, "orch_plan_workspace", { id: hw1.id })));
    check("no worktree was created for the hostile repository", !hw1 || !existsSync(join(TEST_DATA, "ai-tasks", "worktrees", hw1.id)));
  }

  group = "Assistant (draft only; execution is a separate approval)";
  const ask = async (text) => {
    const r = await invoke(page, "assistant_send", { input: { conversationId: null, text, context: { projectId: null, documents: [], kinds: [] }, lang: "tr", ephemeral: false } });
    let msg = null;
    await until(async () => { const c = await invoke(page, "assistant_get_conversation", { id: r.conversationId }).catch(() => null); msg = c?.messages?.filter((m) => m.role === "assistant").pop(); return !!msg; }, 10000);
    return msg;
  };
  const tool = (m) => m?.meta?.plan?.titleKey?.replace("asl.plan.", "");
  const nA = logs().length, tA = (await invoke(page, "orch_get_overview")).tasks.length;
  const m1 = await ask("Claude'a görev ver: README dosyasını incele");
  check("TR: 'Claude'a görev ver: …' → draft_ai_task approval card (nothing created yet)", tool(m1) === "draft_ai_task" && (await invoke(page, "orch_get_overview")).tasks.length === tA, tool(m1) ?? "no card");
  if (m1?.meta?.plan?.token) await invoke(page, "assistant_approve", { token: m1.meta.plan.token });
  const ovA = await invoke(page, "orch_get_overview");
  const asDraft = ovA.tasks.find((t) => t.origin === "assistant");
  check("approving the card creates a READ-ONLY DRAFT marked as proposed by the Assistant; nothing runs", !!asDraft && asDraft.state === "draft" && asDraft.scope === "readOnly" && logs().length === nA);
  if (asDraft) { const ap = await invoke(page, "orch_plan_tasks", { ids: [asDraft.id] }); check("its execution plan warns that the Assistant proposed it", ap.tasks[0].warnings.includes("orch.w.proposedBy"), ap.tasks[0].warnings.join(",")); await invoke(page, "orch_reject_plan", { token: ap.token }); }
  const m2 = await ask("Çalışan AI görevlerini göster");
  check("TR: 'Çalışan AI görevlerini göster' → read answer (no card)", !m2?.meta?.plan && /aiTasks/.test(JSON.stringify(m2?.meta ?? {})), m2?.meta?.intent ?? "");
  const m3 = await ask("Claude'u başlat");
  check("'Claude'u başlat' stays an application launch (not a task)", tool(m3) !== "draft_ai_task", tool(m3) ?? "no card");
  if (m3?.meta?.plan?.token) await invoke(page, "assistant_reject", { token: m3.meta.plan.token });

  group = "Atlas, privacy, persistence";
  const atl = await invoke(page, "atlas_get_graph", { query: { layers: [], search: null, focus: null, depth: null, projectId: null, includeIdle: true, limit: 400 } }).catch(() => null);
  if (atl) check("Atlas shows AI tasks with Project / Provider relations (titles only)", atl.nodes.some((n) => n.kind === "aiTask") && atl.edges.some((e) => e.rel === "runsOn"), `${atl.nodes.filter((n) => n.kind === "aiTask").length} task node(s)`);
  else check("Atlas view answers", false);
  const rows = dbRows("SELECT json FROM orch_tasks");
  check("tasks are persisted (bounded rows) and no approval token is stored", rows.length > 5 && !dbRows("SELECT sql FROM sqlite_master WHERE name LIKE 'orch_%'").some((r) => /token/i.test(r.sql ?? "")));
  const st = await invoke(page, "orch_get_overview");
  await invoke(page, "orch_set_settings", { settings: { ...st.settings, privacy: { ...st.settings.privacy, keepContent: false } }, timeline: false });
  const pv = await invoke(page, "orch_set_draft", { draft: draft({ title: "Private", instructions: "secret-instructions-xyz" }) });
  check("privacy off: instructions are not written to the database", !dbRows("SELECT json FROM orch_tasks").some((r) => r.json.includes("secret-instructions-xyz")) && !!pv.id);
  const cl = await invoke(page, "orch_plan_clear");
  const cleared = await invoke(page, "orch_execute_clear", { token: cl.token });
  check("clearing history is two-step and removes only finished records", cleared === cl.count && (await invoke(page, "orch_get_overview")).tasks.every((t) => !["completed", "failed", "cancelled", "interrupted"].includes(t.state)), `${cleared}`);
  check("the clear token is single-use", await rejected(page, "orch_execute_clear", { token: cl.token }));

  group = "performance (synthetic fixture)";
  {
    // event ingestion: 3000 provider events through S's real pipe → parser → sanitiser → state, as fast as they come
    const cpu0 = cpuS(pid); const t1 = performance.now();
    const { t: bt } = await runOne(draft({ title: "Burst", instructions: "[fx:burst]" }));
    const bd = await waitState(bt.id, (t) => ["completed", "failed"].includes(t.state), 30000);
    const ms = performance.now() - t1; const cpuSec = (cpuS(pid) - cpu0) / 1e7;
    check("3000-event burst ingested; task completes", bd.state === "completed", bd.state);
    note("event ingestion (3000 events, plan + approve + run incl.)", `${ms.toFixed(0)} ms ≈ ${Math.round(3000 / (ms / 1000))} events/s · S CPU time ${cpuSec.toFixed(2)} s (provider process excluded)`);
    // several concurrent fixture tasks (user's limits raised to 3 for this check, restored after)
    const sNow = (await invoke(page, "orch_get_overview")).settings;
    await invoke(page, "orch_set_settings", { settings: { ...sNow, limits: { ...sNow.limits, maxConcurrent: 3, perProvider: 3 } }, timeline: false });
    const ids = [];
    for (let k = 0; k < 3; k++) ids.push((await invoke(page, "orch_set_draft", { draft: draft({ title: `Par ${k}`, instructions: "[fx:slow]" }) })).id);
    const pp = await invoke(page, "orch_plan_tasks", { ids });
    const t2 = performance.now();
    await invoke(page, "orch_execute_tasks", { token: pp.token });
    const allRun = await until(async () => (await invoke(page, "orch_get_overview")).tasks.filter((t) => ids.includes(t.id) && t.state === "running").length === 3, 10000);
    const runMs = performance.now() - t2;
    check("3 approved tasks run concurrently within the user's limit (3 separate processes)", allRun && fixturePids().length === 3, `${fixturePids().length} process(es)`);
    const c3a = cpuS(pid), f3a = cpuFx(); await sleep(5000); const c3b = cpuS(pid), f3b = cpuFx();
    const pct = (a, b) => (((b - a) / 1e7 / 5 / CORES) * 100).toFixed(2);
    note("3 concurrent tasks", `all running after ${runMs.toFixed(0)} ms · S (without provider processes) ${pct(c3a, c3b)} % · 3 synthetic provider processes ${pct(f3a, f3b)} % of ${CORES} logical processors (5 s; each emits an event every 200 ms) · RAM ${mbTree(pid)} MB`);
    const t3 = performance.now();
    for (const x of ids) await invoke(page, "orch_cancel_task", { id: x });
    const allCx = await until(async () => (await invoke(page, "orch_get_overview")).tasks.filter((t) => ids.includes(t.id) && t.state === "cancelled").length === 3, 10000);
    check("cancelling all three ends all three processes", allCx && (await until(async () => fixturePids().length === 0, 5000)));
    note("cancel latency, 3 concurrent tasks", `${(performance.now() - t3).toFixed(0)} ms`);
    await invoke(page, "orch_set_settings", { settings: sNow, timeline: false });
  }

  group = "Task Studio screen & idle cost";
  t0 = performance.now();
  await page.eval(`location.hash = "#/ai/tasks"`);
  const ok = await until(() => page.eval("!!document.querySelector('#view .ot-board, #view .ot .empty')"), 10000);
  const renderMs = performance.now() - t0;
  const ui = await page.eval("({ cols: document.querySelectorAll('#view .ot-col').length, mock: !!document.querySelector('#view .mock-badge'), html: /<img|onerror/.test(document.querySelector('#view').innerText) })");
  check("Task Studio renders the board (5 columns)", ok && ui.cols === 5, JSON.stringify(ui));
  note("Task Studio first render", `${renderMs.toFixed(0)} ms`);
  for (const v of ["review", "teams"]) { await page.eval(`location.hash = "#/ai/${v}"`); check(`#/ai/${v} renders`, await until(() => page.eval("!!document.querySelector('#view .ail-h')"), 8000)); }
  await page.eval(`location.hash = "#/ai/tasks"`); await sleep(5000); // settle after the heavy run above (WebView GC / compositor)
  const c1t = cpuTree(pid); await sleep(10000); const c2t = cpuTree(pid);
  const cpu = ((c2t - c1t) / 1e7 / 10 / CORES) * 100;
  note("idle with the Task Studio open", `RAM ${mbTree(pid)} MB private working set · CPU ${cpu.toFixed(2)} % of ${CORES} logical processors (10 s)`);
  check("idle S process tree CPU below 1 % with the Task Studio open (no polling)", cpu < 1, `${cpu.toFixed(2)} %`);
  if (cpu >= 1) note("idle CPU by process (diagnosis)", ps(`$ids=@(${tree(pid).map((x) => x.pid).join(",")}); Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { "$($_.Name):$([int64]$_.KernelModeTime + [int64]$_.UserModeTime)" }`).replace(/\s+/g, " "));
  // hidden Intelligence Office: the 3D office must not render while the window is minimised
  await page.eval(`location.hash = "#/ai/office"`);
  await until(() => page.eval("!!document.querySelector('.ail-stage canvas')"), 10000); await sleep(4000);
  const ov1 = cpuTree(pid); await sleep(10000); const ov2 = cpuTree(pid);
  const cpuVis = ((ov2 - ov1) / 1e7 / 10 / CORES) * 100;
  const hwnd = mainHwnd(pid);
  ps(`Add-Type -Namespace S -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);'; [void][S.W]::ShowWindow([IntPtr]${hwnd}, 6)`);
  await sleep(4000);
  const hiddenState = await page.eval("document.visibilityState");
  const oh1 = cpuTree(pid); await sleep(10000); const oh2 = cpuTree(pid);
  const cpuHid = ((oh2 - oh1) / 1e7 / 10 / CORES) * 100;
  ps(`Add-Type -Namespace S -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);'; [void][S.W]::ShowWindow([IntPtr]${hwnd}, 9)`);
  note("Intelligence Office (3D) visible vs minimised", `visible ${cpuVis.toFixed(2)} % · minimised ${cpuHid.toFixed(2)} % (${hiddenState}) of ${CORES} logical processors, S process tree, 10 s each · RAM ${mbTree(pid)} MB`);
  // WebView2 under Tauri keeps visibilityState "visible" when minimised; the Office renders on demand, so the real
  // check is the cost: it must stay idle while nobody looks at it
  check("minimised Office stays idle below 1 % (no continuous hidden rendering)", cpuHid < 1 && cpuHid <= cpuVis + 0.1, `${cpuHid.toFixed(2)} % (visibilityState ${hiddenState})`);
  await page.eval(`location.hash = "#/home"`);

  left = await quit();
  check("S exits cleanly", left.length === 0, left.join(","));
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  await quit().catch(() => {});
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  check("no fixture process left behind", fixturePids().length === 0, fixturePids().join(","));
  if (HAVE_GIT) check("the synthetic user repository's own tree was never modified by S", repoState() === REPO0);
  cleanupTestData(); rmDir(FIX); rmDir(BIN); rmDir(LOG);
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-orchestration.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-orchestration: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
