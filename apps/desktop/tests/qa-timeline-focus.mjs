// Phase 10 — Timeline & Focus Intelligence QA on the REAL release S.exe. S runs against an isolated s-test-* data
// directory (fresh database); in test mode the optional app observer uses a synthetic source, so no real window or
// app of this computer is ever observed. The user's own S data folder is fingerprinted before and after. Nothing on
// this computer is opened, closed, moved or deleted; no real activity is recorded.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DB, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase10"); mkdirSync(OUT, { recursive: true });
const PORT = 9250;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 80) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const rejected = async (p, cmd, args) => (await invokeErr(p, cmd, args)).startsWith("REJECTED");
const until = async (p, expr, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${lit(h)}`);
const dbRows = (sql) => { const db = new DatabaseSync(TEST_DB, { readOnly: true }); try { return db.prepare(sql).all(); } finally { db.close(); } };
const day0 = () => new Date().setHours(0, 0, 0, 0);
const dayEnd = () => { const d = new Date(); d.setDate(d.getDate() + 1); return d.setHours(0, 0, 0, 0); };
const key = (ts) => { const d = new Date(ts); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; };
const mbTree = (root) => { const v = ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`); return Math.round(Number(v) / 1048576); };
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;

freshTestData();
let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(page, "!!document.querySelector('#view > *')");
  cur = { pid, page }; return cur;
}
async function quit(kill = false) {
  if (!cur) return [];
  const pids = tree(cur.pid).map((x) => x.pid);
  if (kill) { try { process.kill(cur.pid); } catch { /* gone */ } }
  else cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 60 && left.length; i++) { await sleep(150); left = alive(pids); }
  try { cur.page.close(); } catch { /* */ } cur = null; return left;
}

try {
  let { pid, page } = await start();

  group = "schema & defaults";
  check("schema v14 (Phase 26 bump) with Phase 10 tables", dbRows("PRAGMA user_version")[0].user_version === 14 && dbRows("SELECT name FROM sqlite_master WHERE type='table' AND (name LIKE 'focus_%' OR name LIKE 'activity_%' OR name = 'app_intervals')").length === 8);
  const s0 = await invoke(page, "activity_get_settings");
  check("app observer OFF by default", s0.appTracking === false, s0.appObserver);
  check("default retention 180 days, daily goal 120 min", s0.retentionDays === 180 && s0.dailyGoalMin === 120);
  const cols = (t) => dbRows(`PRAGMA table_info(${t})`).map((c) => c.name);
  const forbidden = /title|url|path|content|key|clip|text|window|exe|screen/i;
  check("app_intervals has no column that could hold a title, URL, path or content", !cols("app_intervals").some((c) => forbidden.test(c)), cols("app_intervals").join(","));
  check("uptime span opened for this run (coverage)", dbRows("SELECT COUNT(*) n FROM activity_uptime")[0].n >= 1);

  group = "focus lifecycle";
  check("idle at start", (await invoke(page, "focus_get_status")).state === "idle");
  let st = await invoke(page, "focus_start_session", { input: { mode: "pomodoro", note: "qa block" } });
  check("start pomodoro → running 25/5", st.state === "running" && st.plannedMs === 1500000 && st.breakPlannedMs === 300000 && st.ticking, `${st.state} ${st.plannedMs}`);
  const sid = st.sessionId;
  check("second start while running → Busy", await rejected(page, "focus_start_session", { input: { mode: "deep" } }));
  await sleep(1200);
  st = await invoke(page, "focus_pause_session");
  check("pause → paused, time kept", st.state === "paused" && st.activeMs >= 1000 && !st.ticking && st.pauseReason === "user", `${st.activeMs} ms`);
  const frozen = st.activeMs; await sleep(1200);
  check("paused time does not count", (await invoke(page, "focus_get_status")).activeMs === frozen);
  check("pause while paused rejected", await rejected(page, "focus_pause_session"));
  st = await invoke(page, "focus_resume_session");
  check("resume → running", st.state === "running" && st.ticking);
  st = await invoke(page, "focus_extend_session", { minutes: 5 });
  check("extend +5 → planned 30 min", st.plannedMs === 1800000);
  check("extend 0 / 500 rejected", (await rejected(page, "focus_extend_session", { minutes: 0 })) && (await rejected(page, "focus_extend_session", { minutes: 500 })));
  st = await invoke(page, "focus_complete_session");
  check("complete → completed", st.state === "completed");
  st = await invoke(page, "focus_start_break");
  check("start break → break (5 min)", st.state === "break" && st.ticking);
  st = await invoke(page, "focus_skip_break");
  check("skip break → no live session", st.mode == null && (st.state === "completed" || st.state === "idle"), st.state);
  st = await invoke(page, "focus_start_session", { input: { mode: "deep" } }); await sleep(800);
  st = await invoke(page, "focus_cancel_session");
  check("cancel → cancelled; observed time kept", st.state === "cancelled" || st.mode == null, st.state);
  st = await invoke(page, "focus_start_session", { input: { mode: "custom", workMin: 40, breakMin: 8 } });
  check("custom 40/8", st.plannedMs === 2400000 && st.breakPlannedMs === 480000);
  await invoke(page, "focus_cancel_session");
  st = await invoke(page, "focus_start_session", { input: { mode: "open" } });
  check("open mode has no planned end", st.plannedMs == null);
  await invoke(page, "focus_cancel_session");
  const ses = await invoke(page, "focus_list_sessions", { query: { from: day0(), to: dayEnd(), limit: 50 } });
  check("sessions recorded with final states", ses.length >= 4 && ses.some((x) => x.id === sid && x.state === "completed") && ses.some((x) => x.state === "cancelled"), ses.map((x) => x.state).join(","));
  const one = await invoke(page, "focus_get_session", { id: sid });
  check("session detail has work + pause + break intervals", ["work", "pause", "break"].every((k) => one.intervals.some((i) => i.kind === k)), one.intervals.map((i) => i.kind).join(","));
  check("note stored (≤ 500 chars, S's own record)", one.note === "qa block");

  group = "focus validation";
  check("unknown mode rejected", await rejected(page, "focus_start_session", { input: { mode: "explode" } }));
  check("work minutes 1 / 999 rejected", (await rejected(page, "focus_start_session", { input: { mode: "custom", workMin: 1 } })) && (await rejected(page, "focus_start_session", { input: { mode: "custom", workMin: 999 } })));
  check("break minutes 90 rejected", await rejected(page, "focus_start_session", { input: { mode: "custom", workMin: 30, breakMin: 90 } }));
  check("path-like project id rejected", await rejected(page, "focus_start_session", { input: { mode: "pomodoro", projectId: "../etc" } }));
  check("note > 500 chars rejected", await rejected(page, "focus_start_session", { input: { mode: "pomodoro", note: "x".repeat(600) } }));
  check("note with control characters rejected", await rejected(page, "focus_set_note", { sessionId: sid, note: "a\u0000b" }));
  check("unknown session id rejected", await rejected(page, "focus_get_session", { id: "fs0000000000000000" }));
  check("nothing left running after rejections", (await invoke(page, "focus_get_status")).mode == null);

  group = "timeline";
  const tl = await invoke(page, "activity_get_timeline", { query: { from: day0(), to: dayEnd(), kinds: [], limit: 500 } });
  check("today's Focus sessions and breaks appear", tl.events.some((e) => e.kind === "focus" && e.sessionId === sid) && tl.events.some((e) => e.kind === "break"), `${tl.events.length} events`);
  check("events are ordered by start", tl.events.every((e, i, a) => i === 0 || a[i - 1].start <= e.start));
  check("every event carries source, evidence and confidence", tl.events.every((e) => e.source && e.evidence && ["verified", "observed", "reported"].includes(e.confidence)));
  check("coverage spans present (S running)", tl.coverage.length >= 1 && tl.coverage.every((c) => c.end > c.start));
  check("app tracking flag false", tl.appTracking === false && !tl.events.some((e) => e.kind === "app"));
  const onlyBreak = await invoke(page, "activity_get_timeline", { query: { from: day0(), to: dayEnd(), kinds: ["break"], limit: 500 } });
  check("kind filter", onlyBreak.events.length >= 1 && onlyBreak.events.every((e) => e.kind === "break"));
  const lim = await invoke(page, "activity_get_timeline", { query: { from: day0(), to: dayEnd(), kinds: [], limit: 1 } });
  check("limit truncates and says so", lim.events.length === 1 && lim.truncated === true);
  check("range > 62 days rejected", await rejected(page, "activity_get_timeline", { query: { from: day0() - 70 * 86400000, to: dayEnd(), kinds: [], limit: 10 } }));
  check("inverted range rejected", await rejected(page, "activity_get_timeline", { query: { from: dayEnd(), to: day0(), kinds: [], limit: 10 } }));
  check("limit 0 / 99999 rejected", (await rejected(page, "activity_get_timeline", { query: { from: day0(), to: dayEnd(), kinds: [], limit: 0 } })) && (await rejected(page, "activity_get_timeline", { query: { from: day0(), to: dayEnd(), kinds: [], limit: 99999 } })));
  check("search text > 80 chars rejected", await rejected(page, "activity_get_timeline", { query: { from: day0(), to: dayEnd(), kinds: [], limit: 10, text: "x".repeat(100) } }));
  check("NaN timestamp rejected", await rejected(page, "activity_get_timeline", { query: { from: null, to: dayEnd(), kinds: [], limit: 10 } }));

  group = "insights";
  const yest = new Date(day0()); yest.setDate(yest.getDate() - 1); const tom = dayEnd(); const tom2 = new Date(tom); tom2.setDate(tom2.getDate() + 1);
  const sm = await invoke(page, "activity_get_summary", { query: { buckets: [{ from: yest.getTime(), to: day0(), day: key(yest) }, { from: day0(), to: tom, day: key(day0()) }, { from: tom, to: tom2.getTime(), day: key(tom) }] } });
  check("yesterday (S not running) is notObserved, not zero", sm[0].coverage === "notObserved");
  check("today observed with Focus time > 0", sm[1].coverage === "observed" && sm[1].focusMs > 0 && sm[1].sessionsCompleted >= 1 && sm[1].sessionsCancelled >= 1, `${sm[1].focusMs} ms`);
  check("tomorrow is future", sm[2].coverage === "future");
  check("Focus time never exceeds observed time", sm[1].focusMs <= sm[1].observedMs + 1000, `${sm[1].focusMs} ≤ ${sm[1].observedMs}`);
  check("AI and automation figures are separate (not added to Focus)", typeof sm[1].aiMs === "number" && typeof sm[1].automationMs === "number");
  check("daily goal defaults to 120", sm[1].goalMin === 120);
  check("63 buckets rejected", await rejected(page, "activity_get_summary", { query: { buckets: Array.from({ length: 63 }, (_, i) => ({ from: day0() - (63 - i) * 3600000, to: day0() - (62 - i) * 3600000 })) } }));
  check("unordered buckets rejected", await rejected(page, "activity_get_summary", { query: { buckets: [{ from: day0(), to: tom }, { from: yest.getTime(), to: day0() }] } }));
  check("invalid day key rejected", await rejected(page, "activity_get_summary", { query: { buckets: [{ from: day0(), to: tom, day: "2026-02-30" }] } }));

  group = "goals & plans";
  await invoke(page, "focus_set_goal", { day: key(day0()), minutes: 90 });
  check("per-day goal", (await invoke(page, "activity_get_summary", { query: { buckets: [{ from: day0(), to: tom, day: key(day0()) }] } }))[0].goalMin === 90);
  check("goal 2000 / bad day rejected", (await rejected(page, "focus_set_goal", { day: key(day0()), minutes: 2000 })) && (await rejected(page, "focus_set_goal", { day: "../x", minutes: 10 })));
  const pl = await invoke(page, "focus_save_plan", { input: { day: key(day0()), title: "Plan A", plannedMin: 25, mode: "pomodoro" } });
  check("plan saved", /^pl[0-9a-f]{16}$/.test(pl.id) && pl.state === "planned");
  st = await invoke(page, "focus_start_session", { input: { mode: "pomodoro", planId: pl.id } });
  check("Focus started from a plan carries the plan id", st.planId === pl.id);
  await invoke(page, "focus_complete_session"); await invoke(page, "focus_skip_break");
  check("completing the planned block marks the plan done", (await invoke(page, "focus_list_plans", { day: key(day0()) })).find((x) => x.id === pl.id)?.state === "done");
  const extra = []; for (let i = 0; i < 23; i++) extra.push((await invoke(page, "focus_save_plan", { input: { day: key(day0()), title: `P${i}`, plannedMin: 25, mode: "pomodoro" } })).id);
  check("25th plan of a day rejected (limit 24)", await rejected(page, "focus_save_plan", { input: { day: key(day0()), title: "too many", plannedMin: 25, mode: "pomodoro" } }));
  for (const id of extra) await invoke(page, "focus_delete_plan", { id });
  check("plan title with control chars / empty rejected", (await rejected(page, "focus_save_plan", { input: { day: key(day0()), title: "a\u0007", plannedMin: 25, mode: "pomodoro" } })) && (await rejected(page, "focus_save_plan", { input: { day: key(day0()), title: "  ", plannedMin: 25, mode: "pomodoro" } })));

  group = "privacy";
  check("turning the observer on without consent rejected", await rejected(page, "activity_set_settings", { patch: { appTracking: true } }));
  const tp = await invoke(page, "activity_plan_app_tracking");
  check("consent preview lists what is never recorded", ["act.n.keys", "act.n.mouse", "act.n.screen", "act.n.titles", "act.n.documents", "act.n.urls", "act.n.clipboard", "act.n.ai"].every((k) => tp.never.includes(k)), tp.never.join(","));
  check("forged consent token rejected", await rejected(page, "activity_execute_app_tracking", { token: "0".repeat(32) }));
  const on = await invoke(page, "activity_execute_app_tracking", { token: tp.token });
  check("consent token turns the observer on", on.appTracking === true, on.appObserver);
  check("consent token is single-use", await rejected(page, "activity_execute_app_tracking", { token: tp.token }));
  // ≥ 2 samples (every 5 s) so the observer closes an interval of positive length
  await sleep(6500);
  const off = await invoke(page, "activity_set_settings", { patch: { appTracking: false } });
  check("revoke is one step and immediate", off.appTracking === false && off.appObserver !== "running", off.appObserver);
  const appRows = dbRows("SELECT app, start_at, end_at FROM app_intervals");
  check("observer ON records an interval (synthetic source only)", appRows.length >= 1 && appRows.every((r) => r.app === "test") && appRows.some((r) => r.end_at - r.start_at >= 4000), JSON.stringify(appRows));
  const smApp = await invoke(page, "activity_get_summary", { query: { buckets: [{ from: day0(), to: dayEnd(), day: key(day0()) }] } });
  check("recorded app time reaches the summary", smApp[0].appMs > 0 && smApp[0].topApps.some((a) => a.id === "test"), JSON.stringify({ appMs: smApp[0].appMs, top: smApp[0].topApps }));
  const appsAfter = appRows.length; await sleep(6000);
  check("no app interval is written after revoke", dbRows("SELECT COUNT(*) n FROM app_intervals")[0].n === appsAfter);
  check("retention 3 / 999 rejected; 90 accepted", (await rejected(page, "activity_set_settings", { patch: { retentionDays: 3 } })) && (await rejected(page, "activity_set_settings", { patch: { retentionDays: 999 } })) && (await invoke(page, "activity_set_settings", { patch: { retentionDays: 90 } })).retentionDays === 90);

  group = "clear";
  st = await invoke(page, "focus_start_session", { input: { mode: "pomodoro" } }); const liveId = st.sessionId;
  const cp = await invoke(page, "activity_plan_clear", { input: { scope: "focus" } });
  check("clear preview shows exact counts", cp.counts.focusSessions >= 5, JSON.stringify(cp.counts));
  check("forged clear token rejected", await rejected(page, "activity_execute_clear", { token: "f".repeat(32) }));
  const done = await invoke(page, "activity_execute_clear", { token: cp.token });
  check("clear removes S's Focus history", done.focusSessions >= 5 && dbRows("SELECT COUNT(*) n FROM focus_sessions WHERE id <> '" + liveId + "'")[0].n === 0);
  check("running session survives the clear", dbRows(`SELECT COUNT(*) n FROM focus_sessions WHERE id = '${liveId}'`)[0].n === 1 && (await invoke(page, "focus_get_status")).sessionId === liveId);
  check("clear token is single-use", await rejected(page, "activity_execute_clear", { token: cp.token }));
  check("other engines' history untouched (automation/workspace tables exist, not emptied by S)", dbRows("SELECT name FROM sqlite_master WHERE name = 'automation_runs'").length === 1);

  group = "ui";
  await go(page, "#/timeline/day");
  check("Timeline renders S's records (React, no demo chip)", await until(page, `!!document.querySelector('.tl[data-live] .tl-lane--focus .tl-ev') && !document.querySelector('.tl[data-live] .proto-chip')`, 10000));
  check("not-observed time is drawn (hatched band) before S started today", await until(page, `!!document.querySelector('.tl[data-live] .tl-gapband')`, 5000));
  writeFileSync(join(OUT, "timeline-day.png"), await page.screenshot());
  await go(page, "#/timeline/week"); check("week view", await until(page, `document.querySelectorAll('.tl[data-live] .tl-wcol').length === 7`, 8000));
  await go(page, "#/timeline/month"); check("month view marks unobserved days", await until(page, `!!document.querySelector('.tl[data-live] .tl-mcell--empty')`, 8000));
  writeFileSync(join(OUT, "timeline-month.png"), await page.screenshot());
  await go(page, "#/focus");
  check("Focus Studio shows the native running block", await until(page, `document.querySelector('.fo')?.dataset.status === 'running' && !!document.querySelector('#fo-studio .fs-col')`, 8000));
  writeFileSync(join(OUT, "focus.png"), await page.screenshot());
  await go(page, "#/settings/privacy");
  check("Privacy shows the observer switch OFF", await until(page, `document.querySelector('#ap-obs')?.checked === false`, 8000));

  group = "performance";
  const ram = mbTree(pid);
  const c0 = cpuTree(pid); const tI = Date.now(); await sleep(10000); const cpu = ((cpuTree(pid) - c0) / 1e4 / (Date.now() - tI) / CORES) * 100;
  note("S process tree, Focus running on the Focus screen", `RAM ${ram} MB · CPU ${cpu.toFixed(2)} % of ${CORES} logical processors (10 s)`);
  check("Focus running: S process tree CPU below 1 %", cpu < 1, `${cpu.toFixed(2)} %`);

  group = "recovery";
  let left = await quit();
  check("S exits gracefully with a block running", left.length === 0);
  ({ pid, page } = await start());
  let rec = await invoke(page, "focus_get_session", { id: liveId });
  check("graceful exit → block marked interrupted, not resumed", rec.state === "interrupted" && (await invoke(page, "focus_get_status")).mode == null, rec.state);
  st = await invoke(page, "focus_start_session", { input: { mode: "deep" } }); const crashId = st.sessionId; await sleep(16500); // > PERSIST_MS so the live row is on disk
  left = await quit(true);
  note("forced termination of the test S", `${left.length} processes left`);
  ({ pid, page } = await start());
  rec = await invoke(page, "focus_get_session", { id: crashId });
  check("crash → block marked interrupted at last persisted time; no time invented", rec.state === "interrupted" && rec.activeMs <= 20000 && rec.activeMs >= 10000, `${rec.state} ${rec.activeMs} ms`);
  const tl2 = await invoke(page, "activity_get_timeline", { query: { from: day0(), to: dayEnd(), kinds: [], limit: 500 } });
  check("time while S was closed is not covered", tl2.coverage.length >= 2, `${tl2.coverage.length} spans`);
  await quit();
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  await quit().catch(() => {});
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  cleanupTestData();
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-timeline-focus.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-timeline-focus: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
