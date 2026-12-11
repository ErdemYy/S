// Phase 07 — AI Center QA on the REAL release S.exe + s-ai-hook.exe (Windows, WebView2). No real AI tool is run and
// no model is contacted: hook events are synthetic stdin fixtures fed to the real helper, which talks to the real
// bridge of an isolated S (s-test-* data dir; hooks home = <testdir>\home). The user's production S folder and their
// real ~/.claude/settings.json and ~/.codex/hooks.json are fingerprinted before and after.
import { mkdirSync, writeFileSync, readFileSync, readdirSync, existsSync, mkdtempSync, copyFileSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { tmpdir, homedir } from "node:os";
import { spawnSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { connect } from "node:net";
import { DatabaseSync } from "node:sqlite";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DATA, TEST_DB, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const REAL = [join(homedir(), ".claude", "settings.json"), join(homedir(), ".codex", "hooks.json")];
const realPrint = () => REAL.map((p) => (existsSync(p) ? createHash("sha256").update(readFileSync(p)).digest("hex").slice(0, 16) : "absent")).join(",");
const REAL0 = realPrint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase07"); mkdirSync(OUT, { recursive: true });
const HOOK = join(ROOT, "target", "release", "s-ai-hook.exe");
const PORT = 9247;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
// a value as a JavaScript literal for code evaluated in our own test page: JSON plus escaping of characters that could
// end a script context or a line (CodeQL js/bad-code-sanitization)
const lit = (v) => JSON.stringify(v).replace(/[<>\/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => "REJECTED:" + (typeof e === "string" ? e.slice(0, 60) : (e?.messageKey ?? e?.code ?? "?")))`, true);
const until = async (p, expr, ms = 12000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${lit(h)}`);
const MARK = "pwnai";
const SECRETS = ["SECRET-PROMPT-7f3a", "SECRET-CMD-91bc", "SECRET-NOTE-55de", "s-test-cwdmark", "transcript-secret-path"];

// ── fixtures: a registered project folder and a synthetic home with the user's own hooks ──
const FIX = mkdtempSync(join(tmpdir(), "s-test-aifix-"));
const APP = join(FIX, "s-test-cwdmark-app"); mkdirSync(join(APP, "src"), { recursive: true });
writeFileSync(join(APP, "package.json"), JSON.stringify({ name: "cwdmark-app", version: "1.0.0" }));
writeFileSync(join(APP, "src", "index.ts"), "export {};\n");
const HOME = join(TEST_DATA, "home");
const CLAUDE = join(HOME, ".claude", "settings.json"), CODEX = join(HOME, ".codex", "hooks.json");
const USER_SETTINGS = { model: "user-choice", permissions: { allow: ["Read"] }, hooks: { PreToolUse: [{ matcher: "Bash", hooks: [{ type: "command", command: "user-own-hook.cmd" }] }] } };
const fileHas = (p, s) => readFileSync(p, "utf8").includes(s);

/** Feed one synthetic hook event to the real helper (always exits 0 and prints nothing). */
function hook(provider, payload, raw) {
  const t0 = performance.now();
  const r = spawnSync(HOOK, provider == null ? [] : [provider], { input: raw ?? JSON.stringify(payload), env: { ...process.env, S_TEST_DATA_DIR: TEST_DATA }, timeout: 8000, windowsHide: true });
  return { status: r.status, out: `${r.stdout ?? ""}${r.stderr ?? ""}`, ms: performance.now() - t0 };
}
const ev = (name, sid, extra = {}) => ({ session_id: sid, hook_event_name: name, cwd: APP, transcript_path: `C:\\transcript-secret-path\\${sid}.jsonl`, ...extra });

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
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const mbTree = (root) => { const v = ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`); return Math.round(Number(v) / 1048576); };
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;
const ov = (p) => invoke(p, "ai_get_overview");
const prov = (o, id) => o.providers.find((x) => x.id === id);
const sess = (o, ps_) => o.sessions.find((x) => x.providerSession === ps_);
const dbText = () => { let s = ""; for (const f of readdirSync(TEST_DATA)) if (/^s\.db/.test(f)) s += readFileSync(join(TEST_DATA, f)).toString("latin1"); return s; };
const aiTables = () => JSON.stringify(["ai_sessions", "ai_events", "ai_settings", "ai_provider_prefs"].map((t) => dbRows(`SELECT * FROM ${t}`)));
const dbRows = (sql) => { const db = new DatabaseSync(TEST_DB, { readOnly: true }); try { return db.prepare(sql).all(); } finally { db.close(); } };

freshTestData();
mkdirSync(join(HOME, ".claude"), { recursive: true });
writeFileSync(CLAUDE, JSON.stringify(USER_SETTINGS, null, 2));
const CLAUDE0 = readFileSync(CLAUDE);
try {
  check("release helper present", existsSync(HOOK), HOOK.replace(ROOT, "."));
  let { pid, page } = await start();

  // ═════ first use: nothing invented ═════
  group = "first use";
  await until(page, `window.__TAURI_INTERNALS__.invoke("ai_get_overview").then((o) => o.bridge.state === "listening")`, 10000);
  let o = await ov(page);
  check("bridge listening (user-only named pipe)", o.bridge.state === "listening", o.bridge.reason ?? "");
  check("no sessions, no events, nothing estimated", o.sessions.length === 0 && o.privacy.sessions === 0 && o.privacy.events === 0);
  check("five providers reported", ["claude", "codex", "antigravity", "gemini", "ollama"].every((id) => prov(o, id)), o.providers.map((p) => `${p.id}:${p.connection}`).join(" "));
  check("no usage/quota numbers anywhere", !/quota|usage|tokens|cost/i.test(JSON.stringify(o.providers.map(({ id, capabilities }) => ({ id, capabilities })))));
  check("hooks not installed, observing off by default", ["claude", "codex"].every((id) => prov(o, id).hooks === "notInstalled" && !prov(o, id).observe));
  check("Gemini: no integration (later phase); Antigravity process-only; neither connected", prov(o, "gemini").integration === "none" && prov(o, "antigravity").integration === "processOnly" && ["gemini", "antigravity"].every((id) => prov(o, id).connection !== "connected"), `${prov(o, "gemini").integration}/${prov(o, "antigravity").integration}`);
  check("Ollama not contacted until the user connects", prov(o, "ollama").connection !== "connected" && !prov(o, "ollama").connect && prov(o, "ollama").ollama == null, prov(o, "ollama").reason ?? "");

  // ═════ events before consent are rejected ═════
  group = "consent";
  const r0 = o.bridge.rejected;
  const h0 = hook("claude", ev("SessionStart", "qa-sess-0", { source: "startup" }));
  check("helper exits 0 and prints nothing", h0.status === 0 && h0.out === "", `exit ${h0.status}`);
  await until(page, `window.__TAURI_INTERNALS__.invoke("ai_get_overview").then((o) => o.bridge.rejected > ${r0})`, 4000);
  o = await ov(page);
  check("event without the user's consent is rejected, no session", o.bridge.rejected > r0 && o.sessions.length === 0, `rejected ${o.bridge.rejected}`);

  // ═════ project registration (for cwd → project matching) ═════
  group = "project";
  await invoke(page, "projects_pick_root", { kind: "parent" });
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_list").then((l) => l.length > 0)`, 30000);
  const proj = (await invoke(page, "projects_list")).find((p) => /cwdmark/.test(p.name));
  check("fixture project registered", !!proj, proj?.name ?? "none");

  // ═════ hook install: preview → confirmation → write ═════
  group = "hooks";
  const plan = await invoke(page, "ai_plan_hooks", { provider: "claude", action: "install" });
  check("preview shows file, events, the user's hooks, command", plan.file === "~/.claude/settings.json" && plan.fileExists && plan.userHooks === 1 && plan.sHooks === 0 && plan.events.length >= 6 && /s-ai-hook\.exe claude$/.test(plan.command), `${plan.events.join(",")}`);
  check("preview writes nothing", Buffer.compare(readFileSync(CLAUDE), CLAUDE0) === 0);
  check("execute with a forged token rejected", (await invokeErr(page, "ai_execute_hooks", { token: "0".repeat(32) })).startsWith("REJECTED"));
  await invoke(page, "ai_discard_plan", { token: plan.token });
  check("discarded plan cannot be executed", (await invokeErr(page, "ai_execute_hooks", { token: plan.token })).startsWith("REJECTED"));
  const plan2 = await invoke(page, "ai_plan_hooks", { provider: "claude", action: "install" });
  writeFileSync(CLAUDE, JSON.stringify({ ...USER_SETTINGS, theme: "dark" }, null, 2)); // user edits the file after the preview
  const chg = await invokeErr(page, "ai_execute_hooks", { token: plan2.token });
  check("file changed after the preview → refused, file untouched", chg.startsWith("REJECTED") && !fileHas(CLAUDE, "s-ai-hook"), chg);
  writeFileSync(CLAUDE, CLAUDE0);
  const plan3 = await invoke(page, "ai_plan_hooks", { provider: "claude", action: "install" });
  const res = await invoke(page, "ai_execute_hooks", { token: plan3.token });
  const after = JSON.parse(readFileSync(CLAUDE, "utf8"));
  check("installed: S handler on every planned event", plan3.events.every((e) => JSON.stringify(after.hooks[e] ?? []).includes("s-ai-hook.exe")), `changed ${res.changed}`);
  check("user's own hook and other settings preserved", after.model === "user-choice" && after.permissions.allow[0] === "Read" && JSON.stringify(after.hooks.PreToolUse).includes("user-own-hook.cmd"));
  check("no BOM, valid JSON", readFileSync(CLAUDE)[0] === 0x7b);
  const bak = readdirSync(join(HOME, ".claude")).find((f) => f.includes(".s-backup-"));
  check("backup of the original written next to it", !!bak && Buffer.compare(readFileSync(join(HOME, ".claude", bak)), CLAUDE0) === 0, bak ?? "none");
  check("token is single-use", (await invokeErr(page, "ai_execute_hooks", { token: plan3.token })).startsWith("REJECTED"));
  o = await ov(page);
  check("Claude connected + observing after consent", prov(o, "claude").hooks === "installed" && prov(o, "claude").observe && prov(o, "claude").connection === "connected", prov(o, "claude").connection);
  const cp = await invoke(page, "ai_plan_hooks", { provider: "codex", action: "install" });
  check("Codex preview: new file, trust note", cp.file === "~/.codex/hooks.json" && !cp.fileExists && cp.needsProviderTrust === true);
  await invoke(page, "ai_execute_hooks", { token: cp.token });
  check("Codex hooks.json created with S handlers only", existsSync(CODEX) && fileHas(CODEX, "s-ai-hook.exe codex") && readFileSync(CODEX)[0] === 0x7b);

  // ═════ real helper → real bridge → session state ═════
  group = "events";
  const SID = "qa-sess-1";
  const waitState = (st) => until(page, `window.__TAURI_INTERNALS__.invoke("ai_get_overview").then((o) => o.sessions.some((s) => s.providerSession === ${lit(SID)} && s.state === ${lit(st)}))`, 5000);
  const lat = [];
  const step = async (payload, st) => { const t0 = performance.now(); const h = hook("claude", payload); const ok = await waitState(st); lat.push(performance.now() - t0); return h.status === 0 && h.out === "" && ok; };
  check("SessionStart → ready", await step(ev("SessionStart", SID, { source: "startup", model: "x" }), "ready"));
  check("UserPromptSubmit → working", await step(ev("UserPromptSubmit", SID, { prompt: `${SECRETS[0]} please` }), "working"));
  check("PreToolUse → working (tool name only)", await step(ev("PreToolUse", SID, { tool_name: "Bash", tool_input: { command: SECRETS[1] } }), "working"));
  check("Notification permission_prompt → waiting for user", await step(ev("Notification", SID, { notification_type: "permission_prompt", message: SECRETS[2] }), "waitingForUser"));
  check("Stop → completed", await step(ev("Stop", SID, { stop_hook_active: false }), "completed"));
  o = await ov(page); const s1 = sess(o, SID);
  check("session matched to the registered project (cwd → project id)", s1 && proj && s1.projectId === proj.id, s1?.projectId ?? "none");
  check("first seen set; provider start from SessionStart; unassigned", s1.firstSeen > 0 && s1.startedAt > 0 && s1.dept == null && s1.events === 5);
  const evs = await invoke(page, "ai_list_events", { before: null, limit: 50, session: s1.id });
  check("activity: 5 events, tool detail = name only", evs.length === 5 && evs.some((e) => e.kind === "tool" && e.detail === "Bash"), evs.map((e) => e.kind).join(","));
  hook("claude", ev("UserPromptSubmit", "qa-sess-mid")); await sleep(600);
  const mid = sess(await ov(page), "qa-sess-mid");
  check("session first seen mid-way: start unknown (null), not guessed", mid && mid.startedAt == null && mid.state === "working");
  hook("codex", { session_id: "qa-codex-1", hook_event_name: "SessionStart", cwd: APP, model: "m", source: "startup" }); await sleep(600);
  check("Codex event via the same helper", !!sess(await ov(page), "qa-codex-1"));
  lat.sort((a, b) => a - b);
  note("event latency (helper spawn → visible in overview)", `median ${lat[2].toFixed(0)} ms · max ${lat[4].toFixed(0)} ms`);
  check("event latency below 1.5 s", lat[4] < 1500, `${lat[4].toFixed(0)} ms`);

  // ═════ privacy: nothing sensitive is stored or shown ═════
  group = "privacy";
  const all = JSON.stringify(await ov(page)) + JSON.stringify(await invoke(page, "ai_list_events", { before: null, limit: 200, session: null }));
  check("IPC results contain no prompt, tool input, message, cwd or transcript path", SECRETS.every((x) => !all.includes(x)));
  check("database files contain no prompt, tool input, message or transcript path", SECRETS.filter((x) => x !== "s-test-cwdmark").every((x) => !dbText().includes(x)));
  check("AI tables contain no cwd (only the project id)", !aiTables().includes("cwdmark") && aiTables().includes(proj.id));
  check("schema v13 (Phase 25 bump) (Phase 15) + AI tables", dbRows("PRAGMA user_version")[0].user_version === 13 && dbRows("SELECT name FROM sqlite_master WHERE name LIKE 'ai_%' AND type='table'").length === 4);

  // ═════ rejection: untrusted senders and malformed input ═════
  group = "rejection";
  const n0 = (await ov(page)).sessions.length;
  const bad = [hook("gemini", ev("SessionStart", "qa-bad-1")), hook(null, ev("SessionStart", "qa-bad-2")), hook("claude", null, "{not json"),
    hook("claude", null, JSON.stringify(ev("SessionStart", "qa-bad-3", { pad: "x".repeat(2 * 1048576) }))), hook("claude", ev("SessionStart", "qa bad <img src=x id=pwnai>"))];
  check("bad args / bad JSON / > 1 MiB / hostile id: helper still exits 0, silent", bad.every((h) => h.status === 0 && h.out === ""), bad.map((h) => h.status).join(","));
  hook("claude", ev("PreToolUse", SID, { tool_name: `<img src=x id=${MARK} onerror=window.${MARK}=1>` }));
  await sleep(800);
  let o2 = await ov(page);
  check("none of them created a session", o2.sessions.length === n0, `${o2.sessions.length} vs ${n0}`);
  const evT = await invoke(page, "ai_list_events", { before: null, limit: 5, session: sess(o2, SID).id });
  check("hostile tool name stored as \"other\"", evT[0].kind === "tool" && evT[0].detail === "other", evT[0].detail);
  // a copy of the helper outside S's folder: the bridge rejects its image, and it refuses to send to an unverified server
  const COPY = mkdtempSync(join(tmpdir(), "s-test-aicopy-")); copyFileSync(HOOK, join(COPY, "s-ai-hook.exe"));
  spawnSync(join(COPY, "s-ai-hook.exe"), ["claude"], { input: JSON.stringify(ev("SessionStart", "qa-copy-1")), env: { ...process.env, S_TEST_DATA_DIR: TEST_DATA }, timeout: 8000 });
  // a foreign client (node.exe) writing a well-formed frame straight into the pipe
  const pipe = ps("[System.IO.Directory]::GetFiles('\\\\.\\pipe\\') | Where-Object { $_ -match 's-ai' } | Select-Object -First 1");
  let foreign = "no pipe";
  if (pipe) foreign = await new Promise((res) => {
    const frame = Buffer.from(JSON.stringify({ v: 1, id: randomBytes(16).toString("hex"), ts: Date.now(), provider: "claude", event: "sessionStart", session: "qa-foreign-1" }));
    const len = Buffer.alloc(2); len.writeUInt16LE(frame.length);
    const c = connect(pipe); let got = "";
    c.on("connect", () => c.write(Buffer.concat([len, frame])));
    c.on("data", (d) => { got += d.toString("hex"); }); c.on("error", (e) => res(`error ${e.code}`)); c.on("close", () => res(`closed ack=${got || "none"}`));
    setTimeout(() => { c.destroy(); res(`timeout ack=${got || "none"}`); }, 4000);
  });
  await sleep(800); o2 = await ov(page);
  check("copied helper outside S's folder: no session", !sess(o2, "qa-copy-1"));
  check("foreign process on the pipe: no session", !sess(o2, "qa-foreign-1"), foreign);
  await invoke(page, "ai_set_observe", { provider: "claude", observe: false });
  hook("claude", ev("SessionStart", "qa-paused-1")); await sleep(600);
  check("paused observing → events rejected", !sess(await ov(page), "qa-paused-1"));
  await invoke(page, "ai_set_observe", { provider: "claude", observe: true });
  check("pipe name not visible in the UI or IPC", !JSON.stringify(await ov(page)).includes("\\\\.\\pipe"));
  rmSync(COPY, { recursive: true, force: true });

  // ═════ IPC input validation (negative) ═════
  group = "ipc";
  const neg = [["ai_set_department", { session: "x", dept: "qa" }], ["ai_set_department", { session: "ais-zzzzzzzzzzzzzzzz", dept: null }], ["ai_set_department", { session: s1.id, dept: "marketing" }],
    ["ai_set_testing", { session: "../x", testing: true }], ["ai_list_events", { before: null, limit: 0, session: null }], ["ai_list_events", { before: -1, limit: 10, session: null }],
    ["ai_list_events", { before: 1.5, limit: 10, session: null }], ["ai_set_retention", { days: 0 }], ["ai_set_retention", { days: 1000 }], ["ai_set_connect", { provider: "claude", connect: true }],
    ["ai_plan_hooks", { provider: "gemini", action: "install" }], ["ai_plan_hooks", { provider: "ollama", action: "install" }], ["ai_discard_plan", { token: "bad" }], ["ai_execute_hooks", { token: "nope" }],
    ["ai_clear_history", { provider: "openai" }]];
  const negR = []; for (const [c, a] of neg) negR.push(await invokeErr(page, c, a));
  check(`${neg.length} invalid calls rejected`, negR.every((x) => x.startsWith("REJECTED")), negR.map((x, i) => (x.startsWith("REJECTED") ? "" : neg[i][0])).filter(Boolean).join(",") || "all rejected");
  await invoke(page, "ai_set_department", { session: s1.id, dept: "qa" });
  await invoke(page, "ai_set_testing", { session: mid.id, testing: true });
  o2 = await ov(page);
  check("manual department + testing mark stored", sess(o2, SID).dept === "qa" && sess(o2, "qa-sess-mid").state === "testing" && sess(o2, "qa-sess-mid").userTesting);
  await invoke(page, "ai_set_connect", { provider: "ollama", connect: true });
  const ol = prov(await invoke(page, "ai_refresh"), "ollama");
  check("Ollama connected but not running → reason, no invented models", ol.connect && (ol.connection !== "connected" || (ol.ollama && Array.isArray(ol.ollama.installed))) && (ol.connection === "connected" || ol.reason), `${ol.connection} ${ol.reason ?? ""}`);
  await invoke(page, "ai_set_connect", { provider: "ollama", connect: false });

  // ═════ UI ═════
  group = "ui";
  await go(page, "#/ai/office");
  check("AI Center (React) renders the office", await until(page, "!!document.querySelector('.aic.ail .office')", 8000));
  check("3D floor builds (WebGL canvas)", await until(page, "!!document.querySelector('.ail-stage canvas')", 10000));
  check("directory lists 8 departments + lobby", await page.eval("document.querySelectorAll('.floor-dir li').length") === 9);
  check("QA department shows the session's state dot", await page.eval("!!document.querySelector('.floor-dir li:nth-child(5) .dot')"));
  await page.eval("[...document.querySelectorAll('.seg [role=radio]')].find((b) => b.textContent === '2D').click()");
  check("2D alternative shows the session in QA", await until(page, "[...document.querySelectorAll('.o2d-dept')][4]?.textContent.includes('Claude')", 4000));
  check("3D runtime released after switching to 2D", await until(page, "!document.querySelector('.ail-stage canvas') && !window.__s3d", 4000));
  writeFileSync(join(OUT, "ai-office-2d.png"), await page.screenshot());
  await page.eval("[...document.querySelectorAll('.seg [role=radio]')].find((b) => b.textContent === '3D').click()");
  await until(page, "!!document.querySelector('.ail-stage canvas')", 10000); await sleep(1500);
  writeFileSync(join(OUT, "ai-office-3d.png"), await page.screenshot());
  await go(page, "#/ai/sessions"); check("sessions table", await until(page, "document.querySelectorAll('.dtable tbody tr[data-key]').length >= 3", 5000));
  await go(page, "#/ai/activity"); check("activity stream", await until(page, "document.querySelectorAll('.ail-stream li').length >= 5", 5000));
  await go(page, "#/ai/providers"); check("providers: 5 cards, Claude connected", await until(page, "document.querySelectorAll('.ail-provs .prov').length === 5 && !!document.querySelector('.prov[data-key=claude] .ail-conn--connected')", 5000));
  writeFileSync(join(OUT, "ai-providers.png"), await page.screenshot());
  await page.eval("document.querySelector('.prov[data-key=claude] .sheet__acts .btn:not(.btn--primary)').click()");
  check("remove preview opens as a dialog", await until(page, "!!document.querySelector('[role=dialog] .ail-cmd') || !!document.querySelector('[role=dialog]')", 4000));
  await page.eval("[...document.querySelectorAll('[role=dialog] button')].find((b) => /Vazgeç|Cancel/.test(b.textContent)).click()");
  check("cancel leaves the file untouched", fileHas(CLAUDE, "s-ai-hook.exe"));
  await go(page, "#/ai/privacy"); check("privacy center lists defaults + 5 providers", await until(page, "document.querySelectorAll('.ail-defaults li').length === 5 && document.querySelectorAll('.dtable tbody tr').length === 5", 5000));
  check("no injected markup anywhere", await page.eval(`!document.querySelector('#${MARK}') && !window.${MARK}`));
  await go(page, "#/home"); check("Home shows the AI line", await until(page, "/AI/.test(document.querySelector('#home-ai')?.textContent ?? '')", 5000));
  // Phase 10 replaced the prototype Timeline: AI sessions now form their own swimlane (hook-reported, never Focus time)
  await go(page, "#/timeline"); check("Timeline has the separate AI lane (hook sessions, not Focus)", await until(page, "document.querySelectorAll('.tl-lane--ai .tl-ev').length >= 3 && !document.querySelector('.tl-lane--focus .tl-ev[data-ev^=\"ai:\"]')", 8000));
  await go(page, `#/projects/${encodeURIComponent(proj.id)}`); check("Project Details lists the project's AI sessions", await until(page, "/Claude/.test(document.querySelector('#pai-h')?.parentElement?.textContent ?? '')", 6000));
  // Phase 12 replaced the prototype Atlas: the relation is a hook-observed `worksOn` edge AI session → project; the list view
  // shows the session in the AI layer. Only evidence S observed (hook cwd) links them — nothing inferred.
  await go(page, "#/atlas");
  await until(page, "!!document.querySelector('.atl-tools .seg [role=radio]')", 10000);
  await page.eval("[...document.querySelectorAll('.atl-tools .seg [role=radio]')][1].click()");
  const atlasUi = await until(page, "/Claude|claude/.test(document.querySelector('#atl-l-ai')?.parentElement?.textContent ?? '')", 8000);
  const ag = await invoke(page, "atlas_get_graph", { query: { layers: [], search: null, focus: null, depth: null, projectId: null, includeIdle: true, limit: 400 } });
  const pn = ag.nodes.find((n) => n.kind === "project" && (n.projectId === proj.id || n.name === proj.name));
  const rel = pn && ag.edges.filter((e) => e.rel === "worksOn" && e.to === pn.id && ag.nodes.find((n) => n.id === e.from)?.kind === "aiSession");
  check("Atlas: AI session → project relation (hook-observed only)", atlasUi && !!rel?.length && rel.every((e) => e.evidence === "observed"), `${rel?.length ?? 0} edge(s) ${rel?.map((e) => e.evidence).join(",") ?? ""}`);

  // ═════ idle cost on the office ═════
  group = "performance";
  hook("claude", ev("Stop", SID)); await waitState("completed"); // the rejection group left this session working
  await go(page, "#/ai/office"); await until(page, "!!document.querySelector('.ail-stage canvas')", 10000); await sleep(3000);
  const c0 = cpuTree(pid), w0 = Date.now(); await sleep(10000); const c1 = cpuTree(pid);
  const cpu = ((c1 - c0) / 1e7) / ((Date.now() - w0) / 1000) / CORES * 100;
  note("AI Center office idle (10 s, no working session)", `CPU ${cpu.toFixed(2)} % (tree, all cores) · private WS ${mbTree(pid)} MB (tree)`);
  check("office idle CPU below 1 %", cpu < 1, `${cpu.toFixed(2)} %`);
  const st = await page.eval("window.__s3d?.stats()");
  check("no animation when nothing is working", st && !st.animating, JSON.stringify(st ?? {}).slice(0, 120));
  hook("claude", ev("UserPromptSubmit", SID)); await waitState("working"); await sleep(1500);
  const st2 = await page.eval("window.__s3d?.stats()");
  check("a real working event animates the desk", st2 && st2.animating, `frames ${st2?.frames}`);

  // ═════ remove hooks + clear history ═════
  group = "undo";
  const rp = await invoke(page, "ai_plan_hooks", { provider: "claude", action: "remove" });
  await invoke(page, "ai_execute_hooks", { token: rp.token });
  const rem = JSON.parse(readFileSync(CLAUDE, "utf8"));
  check("remove: no S handler left, user's hook and settings kept", !JSON.stringify(rem).includes("s-ai-hook") && rem.model === "user-choice" && JSON.stringify(rem.hooks.PreToolUse).includes("user-own-hook.cmd"));
  const rc = await invoke(page, "ai_plan_hooks", { provider: "codex", action: "remove" }); await invoke(page, "ai_execute_hooks", { token: rc.token });
  check("Codex remove leaves no S handler", !fileHas(CODEX, "s-ai-hook"));
  check("removing again → nothing to remove", (await invokeErr(page, "ai_plan_hooks", { provider: "claude", action: "remove" })).startsWith("REJECTED"));
  const cl = await invoke(page, "ai_clear_history", { provider: null });
  o2 = await ov(page);
  check("clear history: sessions + events gone", cl.sessions === 3 && o2.sessions.length === 0 && dbRows("SELECT COUNT(*) n FROM ai_events")[0].n === 0, `${cl.sessions} sessions`);
  check("audit log records hook changes + clear (no content)", dbRows("SELECT COUNT(*) n FROM audit_log WHERE kind LIKE 'ai.%'")[0].n >= 5);
  const left = await quit();
  check("quit ends every S process", left.length === 0, `${left.length} left`);
} catch (e) {
  check("run completed without exception", false, String(e?.stack ?? e).slice(0, 400));
  await quit().catch(() => {});
}
group = "isolation";
check("user's production S folder unchanged (SHA-256 of every file)", JSON.stringify(PROD0) === JSON.stringify(productionFingerprint()), Object.keys(PROD0).join(","));
check("user's real ~/.claude/settings.json and ~/.codex/hooks.json unchanged", realPrint() === REAL0, REAL0);
cleanupTestData();
rmSync(FIX, { recursive: true, force: true });
writeFileSync(join(OUT, "qa-ai.json"), JSON.stringify(R, null, 2));
const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
console.log(`QA-ai: ${pass}/${pass + fail} passed · ${R.filter((r) => r.ok === null).length} info`);
process.exit(fail ? 1 : 0);
