// Phase 19 — Unified Experience & Cross-module Integration QA on the REAL release S.exe. S runs against an isolated
// s-test-* data directory (fresh database) with two synthetic %TEMP%\s-test-* projects; every memory, goal and
// conversation below is synthetic. No external AI provider (Local Intelligence only), no microphone, no power action,
// no user file is read; the Remote listener stays off. The user's own S data folder is fingerprinted before / after.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, freshTestData, productionFingerprint, cleanupTestData, tmpCopyDir, rmDir } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase19"); mkdirSync(OUT, { recursive: true });
const PORT = 9269;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 80) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const rejected = async (p, cmd, args) => (await invokeErr(p, cmd, args)).startsWith("REJECTED");
const until = async (p, expr, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const untilFn = async (fn, ms = 8000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await fn()) return true; } catch { /* */ } await sleep(120); } return false; };
const go = (p, h) => p.eval(`location.hash = ${lit(h)}`);
const mbTree = (root) => { const v = ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`); return Math.round(Number(v) / 1048576); };
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-Process | Where-Object { $ids -contains $_.Id } | Measure-Object -Property CPU -Sum).Sum`)) || 0;
const send = (p, text, conversationId = null, ephemeral = false) => invoke(p, "assistant_send", { input: { conversationId, text, lang: "tr", ephemeral, context: { projectId: null, documents: [], kinds: [] } } });
const idle = async (p, ms = 20000) => until(p, `window.__TAURI_INTERNALS__.invoke("assistant_get_status").then((s) => s.running === 0)`, ms);
const lastReply = async (p, id) => { const c = await invoke(p, "assistant_get_conversation", { id }); return [...c.messages].reverse().find((m) => m.role === "assistant"); };
const HREF = /^#\/[A-Za-z0-9/_:-]{0,198}$/;
const timed = async (f) => { const t = Date.now(); const r = await f(); return [r, Date.now() - t]; };
const hasTarget = async (name) => { try { const l = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json(); return l.some((x) => x.type === "page" && x.url.includes(`/${name}.html`)); } catch { return false; } };
const SECRET = "zzuni-gizli-icerik-7731"; // memory text that must never leave Personal Intelligence views

const FIX = tmpCopyDir("s-test-unified-");
const put = (rel, data) => { const f = join(FIX, rel); mkdirSync(join(f, ".."), { recursive: true }); writeFileSync(f, data); };
put("zzuni-app/package.json", `{"name":"zzuni-app","version":"1.0.0"}`);
put("zzuni-other/Cargo.toml", `[package]\nname = "zzuni-other"\nversion = "0.1.0"\n`);

freshTestData();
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
  let left = pids; for (let i = 0; i < 60 && left.length; i++) { await sleep(150); left = alive(pids); }
  try { cur.page.close(); } catch { /* */ } cur = null; return left;
}

try {
  const { pid, page } = await start();

  group = "context: one active project";
  const c0 = await invoke(page, "unified_get_context");
  check("fresh start: no project invented, nothing pending, remote locked", c0.activeProject === null && c0.approvals === 0 && c0.aiRunning === 0 && c0.remoteLocked === true, JSON.stringify({ a: c0.activeProject, ap: c0.approvals }));
  check("personal layer reported as counts only", typeof c0.personal.memories === "number" && !("content" in c0.personal));
  await invoke(page, "projects_pick_root", { kind: "parent" });
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_list").then((l) => l.filter((p) => /zzuni/.test(p.name)).length === 2)`, 30000);
  const projs = (await invoke(page, "projects_list")).filter((p) => /zzuni/.test(p.name));
  const A = projs.find((p) => p.name === "zzuni-app"), B = projs.find((p) => p.name === "zzuni-other");
  check("fixture projects registered", !!A && !!B);
  await invoke(page, "projects_set_opened", { id: A.id }); await sleep(30); await invoke(page, "projects_set_opened", { id: B.id });
  let c = await invoke(page, "unified_get_context");
  check("last used project is active (basis: recent)", c.activeProject?.id === B.id && c.activeProject.basis === "recent", JSON.stringify(c.activeProject));
  await invoke(page, "focus_start_session", { input: { mode: "open", projectId: A.id } });
  c = await invoke(page, "unified_get_context");
  check("a running Focus session for another project wins (basis: focus)", c.activeProject?.id === A.id && c.activeProject.basis === "focus" && c.focus === "running", JSON.stringify(c.activeProject));
  const isl0 = await attach(PORT, 15000, "island");
  // the hub recomputes the Island view on its next turn (≤ ~1 s); the rule itself is the shared one
  check("the Island uses the same rule (no second definition)", await untilFn(async () => (await invoke(isl0, "desktop_get_view"))?.context.projectId === A.id, 5000), JSON.stringify((await invoke(isl0, "desktop_get_view").catch(() => null))?.context));
  try { isl0.close(); } catch { /* */ }
  await invoke(page, "focus_cancel_session");
  c = await invoke(page, "unified_get_context");
  check("after Focus ends the last used project is active again", c.activeProject?.id === B.id, c.activeProject?.id);

  group = "personal layer, search and revocation";
  const mem = (content, extra = {}) => ({ category: "projectDecision", content, projectId: A.id, sourceRef: null, pinned: false, assistantUse: true, retention: "keep", ...extra });
  const m1 = await invoke(page, "intel_create_memory", { input: mem(`zzuni karar ${SECRET}`), sensitiveAck: false });
  const g1 = await invoke(page, "intel_create_goal", { goal: { kind: "project", title: "zzuni hedef", projectId: A.id, targetMinutes: null, due: null, milestones: [{ title: "a1", done: false, doneAt: null }, { title: "a2", done: true, doneAt: null }], done: false, archived: false } });
  const hits = await invoke(page, "unified_search_personal", { query: "zzuni", limit: 10 });
  check("personal search finds memory + goal with typed deep links", hits.some((h) => h.kind === "memory" && h.href === `#/intelligence/memory/${m1.id}`) && hits.some((h) => h.kind === "goal" && h.href === `#/intelligence/goals/${g1.id}`), hits.map((h) => h.href).join(" "));
  check("hit titles are bounded (≤ 60 chars)", hits.every((h) => [...h.title].length <= 60));
  let g = await invoke(page, "atlas_get_graph", { query: { layers: ["personal"] } });
  check("Atlas personal layer live with profile, decision, goal, milestones", g.layers.find((l) => l.layer === "personal")?.state === "live" && ["profile", "decision", "goal", "milestone"].every((k) => g.nodes.some((n) => n.kind === k)), g.nodes.map((n) => n.kind).join(","));
  check("Atlas labels never carry memory text", !JSON.stringify(g).includes(SECRET) && !JSON.stringify(g).includes("zzuni karar"));
  const full = await invoke(page, "atlas_get_graph", { query: {} });
  check("Project → decision / goal relations are real edges", full.edges.some((e) => e.rel === "remembers" && e.to === `mem:${m1.id}`) && full.edges.some((e) => e.rel === "pursues"));
  const noPersonal = await invoke(page, "atlas_get_graph", { query: { layers: ["hardware", "projects", "runtime", "ai", "knowledge", "automation", "focus", "workspace"] } });
  check("the user can hide the personal layer", !noPersonal.nodes.some((n) => n.layer === "personal"));
  // disable the record → gone from search and Atlas at once (cache invalidated)
  await invoke(page, "intel_update_memory", { id: m1.id, patch: { enabled: false }, sensitiveAck: false });
  check("disabled memory leaves search immediately", !(await invoke(page, "unified_search_personal", { query: "zzuni karar", limit: 10 })).some((h) => h.id === m1.id));
  g = await invoke(page, "atlas_get_graph", { query: { layers: ["personal"] } });
  check("…and the Atlas immediately (no stale node)", !g.nodes.some((n) => n.id === `mem:${m1.id}`));
  await invoke(page, "intel_update_memory", { id: m1.id, patch: { enabled: true }, sensitiveAck: false });
  const s0 = (await invoke(page, "intel_get_overview")).settings;
  await invoke(page, "intel_set_settings", { settings: { ...s0, atlas: false } });
  g = await invoke(page, "atlas_get_graph", { query: { layers: ["personal"] } });
  // (the computer node always stays as the view's anchor)
  check("Atlas layer setting off → layer not sampled, no personal node", !g.nodes.some((n) => n.layer === "personal") && g.layers.find((l) => l.layer === "personal")?.state === "notSampled", g.layers.find((l) => l.layer === "personal")?.state);
  await invoke(page, "intel_set_settings", { settings: { ...s0, enabled: false } });
  check("Personal Intelligence off → search returns nothing", (await invoke(page, "unified_search_personal", { query: "zzuni", limit: 10 })).length === 0);
  const ipOff = await invoke(page, "unified_get_context");
  check("…and the shared context reports it off", ipOff.personal.enabled === false);
  await invoke(page, "intel_set_settings", { settings: { ...s0 } });

  group = "Island personal layer";
  const isl = await attach(PORT, 15000, "island");
  let ip = await invoke(isl, "unified_island_personal");
  check("Island layer off by default → nothing personal", ip.enabled === false && ip.goalsOpen === 0 && ip.resumeProject === null, JSON.stringify(ip));
  check("Island view flag off by default", (await invoke(isl, "desktop_get_view")).personal === false);
  await invoke(page, "intel_set_settings", { settings: { ...s0, island: true } });
  ip = await invoke(isl, "unified_island_personal");
  check("Island layer on → counts and the project to resume only", ip.enabled === true && ip.goalsOpen >= 1 && !JSON.stringify(ip).includes(SECRET) && !JSON.stringify(ip).includes("zzuni hedef"), JSON.stringify(ip));
  check("Island view flag follows the setting", await untilFn(async () => (await invoke(isl, "desktop_get_view")).personal === true, 5000));
  for (const cmd of ["unified_search_personal", "unified_get_context", "unified_list_approvals", "unified_list_activity", "intel_list_memories", "intel_get_briefing"]) {
    check(`Island cannot call ${cmd}`, await rejected(isl, cmd, { query: "zzuni", limit: 5, category: null, days: 7, filter: {} }));
  }
  check("main window cannot call the Island-only summary", await rejected(page, "unified_island_personal"));
  await invoke(page, "intel_set_settings", { settings: { ...s0 } });

  group = "Island ↔ main hand-off";
  await invoke(isl, "desktop_island_session_set", { session: { draft: "zzuni taslak", conversationId: null } });
  check("draft kept in the hub (survives the Island window)", (await invoke(isl, "desktop_island_session_get")).draft === "zzuni taslak");
  check("draft over 4000 chars refused", await rejected(isl, "desktop_island_session_set", { session: { draft: "x".repeat(4001), conversationId: null } }));
  check("path-like conversation id refused", await rejected(isl, "desktop_island_session_set", { session: { draft: "", conversationId: "../../etc" } }));
  check("main window cannot write the Island session", await rejected(page, "desktop_island_session_set", { session: { draft: "x", conversationId: null } }));
  await invoke(isl, "desktop_open", { route: "assistantSession" });
  check("hand-off without a conversation opens the Assistant with the draft pre-filled (not sent)", await until(page, `location.hash === "#/assistant" && document.querySelector("textarea")?.value === "zzuni taslak"`, 8000), await page.eval("location.hash"));
  const o1 = await send(isl, "sistem durumu nedir", null, true); await idle(page);
  const o2 = await send(isl, "RAM kullanımını açıkla", o1.conversationId, true); await idle(page);
  check("Island follow-up continues the same (ephemeral) conversation", o2.conversationId === o1.conversationId);
  await invoke(isl, "desktop_island_session_set", { session: { draft: "", conversationId: o1.conversationId } });
  await invoke(isl, "desktop_open", { route: "assistantSession" });
  check("hand-off continues the Island's conversation in the main window", await until(page, `document.querySelectorAll(".as-log .as-msg").length >= 4`, 8000));
  const listed = (await invoke(page, "assistant_list_conversations")).find((x) => x.id === o1.conversationId);
  check("the Island conversation stays ephemeral (memory only, never saved)", !listed || listed.ephemeral === true, JSON.stringify(listed ?? null));
  await invoke(isl, "desktop_island_session_set", { session: { draft: "", conversationId: null } });
  try { isl.close(); } catch { /* */ }

  group = "Assistant: open the Center (link only)";
  let o = await send(page, "onay merkezini aç"); await idle(page);
  let m = await lastReply(page, o.conversationId);
  check("'onay merkezini aç' → link to #/center/approvals, nothing runs", m.meta.local?.key === "asl.a.openCenter" && m.meta.local.links[0]?.href === "#/center/approvals" && !m.meta.plan && !(m.meta.tools ?? []).length);
  o = await send(page, "gizlilik merkezi"); await idle(page); m = await lastReply(page, o.conversationId);
  check("'gizlilik merkezi' → #/center/privacy", m.meta.local?.links[0]?.href === "#/center/privacy");

  group = "a question S asked is answered by the next message";
  o = await send(page, "projeyi aç"); await idle(page); m = await lastReply(page, o.conversationId);
  const opts = m.meta.local?.rows.map((r) => r.k) ?? [];
  check("no project named → S lists the projects, plans nothing", m.meta.local?.key === "asl.a.need.project" && opts.includes("zzuni-other") && !m.meta.plan, m.meta.local?.key);
  const other = await send(page, String(opts.indexOf("zzuni-other") + 1)); await idle(page); m = await lastReply(page, other.conversationId);
  check("the same number in another conversation answers nothing", !m.meta.plan && m.meta.local?.key === "asl.a.unknown", m.meta.local?.key);
  await send(page, String(opts.indexOf("zzuni-other") + 1), o.conversationId); await idle(page); m = await lastReply(page, o.conversationId);
  check("its number → approval card for exactly that project", m.meta.plan?.status === "proposed" && JSON.stringify(m.meta.local?.params).includes("zzuni-other"), JSON.stringify(m.meta.local?.params));
  if (m.meta.plan?.token) await invoke(page, "assistant_reject", { token: m.meta.plan.token });
  await send(page, "1", o.conversationId); await idle(page); m = await lastReply(page, o.conversationId);
  check("a question is answered only once", !m.meta.plan && m.meta.local?.key === "asl.a.unknown", m.meta.local?.key);

  group = "Assistant: automation draft (Phase 20A)";
  const flows = async () => await invoke(page, "automation_list");
  const n0 = (await flows()).length;
  o = await send(page, "Yeni otomasyon oluştur"); await idle(page); m = await lastReply(page, o.conversationId);
  check("no template named → S asks, creates nothing", m.meta.local?.key === "asl.a.need.template" && m.meta.local.rows.length === 6 && !m.meta.plan && (await flows()).length === n0, m.meta.local?.key);
  await send(page, "Bellek uyarısı", o.conversationId); await idle(page); m = await lastReply(page, o.conversationId);
  check("the template's name → approval card, still nothing created", m.meta.plan?.titleKey === "asl.plan.draft_automation" && m.meta.plan.status === "proposed" && (await flows()).length === n0, m.meta.plan?.titleKey ?? m.meta.local?.key);
  if (m.meta.plan?.token) await invoke(page, "assistant_approve", { token: m.meta.plan.token });
  await until(page, "true", 1000);
  const fl = await flows();
  check("approved → one automation, turned off", fl.length === n0 + 1 && fl.every((x) => x.enabled === false), JSON.stringify(fl.map((x) => [x.name, x.enabled])));

  group = "Approval Center (index only)";
  o = await send(page, "focus başlat lütfen"); await idle(page); m = await lastReply(page, o.conversationId);
  const token = m.meta.plan?.token;
  const ap = await invoke(page, "unified_list_approvals");
  const item = ap.items.find((x) => x.source === "assistant");
  check("a pending Assistant plan is listed with purpose, scope, risk, expiry and effect", !!item && !!item.purpose && !!item.scope && !!item.risk && item.expiresAt > Date.now() && !!item.effect, JSON.stringify(item));
  check("it links to the owning conversation (typed route)", item?.href === `#/assistant/c/${o.conversationId}` && HREF.test(item.href));
  check("the index never carries the plan token", !!token && !JSON.stringify(ap).includes(token));
  check("remote approvals reported disabled; workspace / model download inline-only", ap.sources.find((s) => s.source === "remote")?.mode === "disabled" && ap.sources.find((s) => s.source === "workspace")?.mode === "inline" && ap.sources.find((s) => s.source === "modelDownload")?.mode === "inline");
  check("there is no bulk approve command", await rejected(page, "unified_approve_all") && await rejected(page, "unified_approve", { key: item?.key ?? "x" }));
  c = await invoke(page, "unified_get_context");
  check("shared context counts the pending approval", c.approvals >= 1, c.approvals);
  await invoke(page, "assistant_reject", { token });
  check("rejecting on the owning screen removes it from the index", !(await invoke(page, "unified_list_approvals")).items.some((x) => x.source === "assistant"));
  check("nothing ran (no Focus session started)", !["running", "paused", "break"].includes((await invoke(page, "focus_get_status")).state), (await invoke(page, "focus_get_status")).state);

  group = "Activity Center";
  const act = await invoke(page, "unified_list_activity", { category: null, days: 7, limit: 200 });
  check("derived from S's own records (Focus / projects present)", act.items.some((x) => x.category === "focus") && act.items.length > 0, act.items.map((x) => x.category).join(","));
  check("every item links a typed route", act.items.every((x) => HREF.test(x.href)), act.items.find((x) => !HREF.test(x.href))?.href);
  check("no memory text, message or transcript in the feed", !JSON.stringify(act).includes(SECRET) && !JSON.stringify(act).includes("focus başlat"));
  check("it states what is not recorded", ["voiceAudio", "assistantText", "appTitles"].every((k) => act.notRecorded.includes(k)));
  const onlyFocus = await invoke(page, "unified_list_activity", { category: "focus", days: 7, limit: 200 });
  check("category filter", onlyFocus.items.length > 0 && onlyFocus.items.every((x) => x.category === "focus"));
  const seenAt = Date.now();
  await invoke(page, "unified_mark_activity_seen", { until: seenAt });
  const after = await invoke(page, "unified_list_activity", { category: null, days: 7, limit: 200 });
  check("mark as read → unread 0 (forward-only mark)", after.unread === 0 && after.seenUntil >= seenAt - 1);
  await invoke(page, "unified_mark_activity_seen", { until: seenAt - 86_400_000 });
  check("an older mark never moves it back", (await invoke(page, "unified_list_activity", { category: null, days: 7, limit: 10 })).seenUntil >= seenAt - 1);
  for (const [args, why] of [[{ category: "app", days: 7, limit: 10 }, "app lane (window titles) is not a category"], [{ category: "../x", days: 7, limit: 10 }, "path-like category"], [{ category: null, days: 0, limit: 10 }, "0 days"], [{ category: null, days: 31, limit: 10 }, "31 days"], [{ category: null, days: 7, limit: 500 }, "limit 500"]]) {
    check(`activity input refused: ${why}`, await rejected(page, "unified_list_activity", args));
  }
  check("future / non-finite read mark refused", (await rejected(page, "unified_mark_activity_seen", { until: Date.now() + 3_600_000 })) && (await rejected(page, "unified_mark_activity_seen", { until: -5 })));
  for (const [q, l] of [["a", 5], ["ab\u0000c", 5], ["ok", 0], ["ok", 99], ["x".repeat(201), 5]]) check(`personal search refused: ${JSON.stringify(q).slice(0, 20)} / ${l}`, await rejected(page, "unified_search_personal", { query: q, limit: l }));

  group = "Privacy Center";
  const pv = await invoke(page, "unified_get_privacy");
  check("12 categories (Phase 20A: + external speech), each with a real state and a typed control route", pv.length === 12 && pv.every((x) => ["on", "off", "partial", "locked", "unavailable"].includes(x.state) && HREF.test(x.href)), pv.map((x) => `${x.id}:${x.state}`).join(" "));
  check("remote is locked (Phase 17 not verified)", pv.find((x) => x.id === "remote")?.state === "locked");
  check("memory count is real", pv.find((x) => x.id === "memory")?.count >= 1);
  check("microphone off by default (no permission assumed)", ["off", "unavailable"].includes(pv.find((x) => x.id === "microphone")?.state));

  group = "screens (live data, typed navigation)";
  await go(page, "#/center/approvals");
  check("Center › Approvals renders without a bulk / approve button", await until(page, `!!document.querySelector(".uni") && document.querySelector(".uni-body")?.getAttribute("aria-busy") !== "true" && !document.querySelector(".uni [data-a='approveAll'], .uni .btn--primary")`, 8000));
  await go(page, "#/center/activity");
  check("Center › Activity lists items as typed links", await until(page, `[...document.querySelectorAll(".uni-row a")].length > 0 && [...document.querySelectorAll(".uni-row a")].every((a) => /^#\\//.test(a.getAttribute("href")))`, 8000));
  writeFileSync(join(OUT, "center-activity.png"), await page.screenshot());
  await go(page, "#/center/privacy");
  check("Center › Privacy shows the 11 categories", await until(page, `document.querySelectorAll(".uni-pv").length === 11`, 8000));
  writeFileSync(join(OUT, "center-privacy.png"), await page.screenshot());
  await go(page, "#/center/plans");
  check("Center › Work plans: 5 drafts, steps are links only (no run button)", await until(page, `document.querySelectorAll(".uni-plan").length === 5 && !document.querySelector(".uni-plan button")`, 8000));
  await go(page, `#/intelligence/goals/${g1.id}`);
  check("deep link #/intelligence/goals/<id> highlights that goal", await until(page, `!!document.querySelector('.int-hit[data-rec="${g1.id}"]')`, 8000));
  await go(page, `#/projects/${A.id}`);
  check("Project Details shows the resume card (PI-09)", await until(page, `!!document.querySelector(".uni-resume")`, 10000));
  check("…with the user's decision linked, nothing started", await until(page, `[...document.querySelectorAll(".uni-resume a")].some((a) => a.getAttribute("href") === "#/intelligence/memory/${m1.id}")`, 5000) && !["running", "paused", "break"].includes((await invoke(page, "focus_get_status")).state));
  writeFileSync(join(OUT, "project-resume.png"), await page.screenshot());
  await go(page, "#/home");
  check("Home: hero follows the shared active project", await until(page, `document.querySelector(".hero--live .hero__title")?.textContent === ${lit(B.name)}`, 8000), await page.eval(`document.querySelector(".hero--live .hero__title")?.textContent`));
  check("Home: shared status strip and the voice entry are present", await until(page, `!!document.querySelector("#home-uni") && !!document.querySelector("[data-voice]")`, 5000));
  check("Home: no prototype chip in the desktop app", await page.eval(`!document.querySelector("#brandline .proto-chip")`));
  check("in-app Dock lists Control, Personal Intelligence and the Center", await page.eval(`["#/control", "#/intelligence", "#/center"].every((h) => !!document.querySelector('.dock a[href="' + h + '"], .dock [data-route="' + h + '"], .dock [data-id]') )`));
  await page.eval(`document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true, bubbles: true }))`);
  await until(page, `!!document.querySelector(".cmd input")`, 4000);
  await page.eval(`(() => { const i = document.querySelector(".cmd input"); i.value = "zzuni"; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  check("S Command: personal hits (memory / goal) appear for a search", await until(page, `[...document.querySelectorAll(".cmd__opt .t")].some((x) => x.textContent.includes("zzuni hedef"))`, 6000));
  await page.eval(`(() => { const i = document.querySelector(".cmd input"); i.value = "onay merkezi"; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  check("S Command: Approval Center entry", await until(page, `[...document.querySelectorAll(".cmd__opt .t")].some((x) => /Onay Merkezi|Approval Center/.test(x.textContent))`, 4000));
  await page.key("Escape", { keyCode: 27 });
  await go(page, "#/settings/privacy");
  check("Settings › Privacy: no stale 'phase N' badges, real links instead", await until(page, `!!document.querySelector('a[href="#/center/privacy"]') && ![...document.querySelectorAll(".se-future")].some((x) => /0[29]|—/.test(x.textContent))`, 6000));
  check("Settings › Privacy: no hard-coded demo folders", await page.eval(`!document.body.textContent.includes("C:/Proje")`));

  group = "performance (S process tree, isolated DB)";
  const [, tCtx] = await timed(() => invoke(page, "unified_get_context"));
  const [, tAct] = await timed(() => invoke(page, "unified_list_activity", { category: null, days: 30, limit: 200 }));
  const [, tAp] = await timed(() => invoke(page, "unified_list_approvals"));
  const [, tSearch] = await timed(() => invoke(page, "unified_search_personal", { query: "zzuni", limit: 10 }));
  const [, tAtlas] = await timed(() => invoke(page, "atlas_get_graph", { query: {} }));
  note("IPC round trips", `context ${tCtx} ms · activity ${tAct} ms · approvals ${tAp} ms · personal search ${tSearch} ms · atlas ${tAtlas} ms`);
  check("context / activity / approvals / search each under 250 ms", Math.max(tCtx, tAct, tAp, tSearch) < 250, `${Math.max(tCtx, tAct, tAp, tSearch)} ms`);
  const t0 = Date.now();
  for (const h of ["#/center/activity", "#/home", "#/center/approvals", "#/intelligence/overview", "#/atlas", "#/home"]) { await go(page, h); await sleep(250); }
  note("6 screen transitions", `${Date.now() - t0} ms incl. 250 ms settle each`);
  const ramA = mbTree(pid);
  for (let i = 0; i < 6; i++) { await go(page, "#/center/activity"); await sleep(200); await go(page, "#/home"); await sleep(200); }
  await sleep(1500);
  const ramB = mbTree(pid);
  note("RAM before / after 12 extra Center ↔ Home transitions", `${ramA} MB → ${ramB} MB`);
  check("no leak across repeated transitions (< 40 MB growth)", ramB - ramA < 40, `${ramB - ramA} MB`);
  await go(page, "#/home"); await sleep(3000);
  const cpu0 = cpuTree(pid); await sleep(10_000); const cpu1 = cpuTree(pid);
  note("idle Home, 10 s", `S tree CPU ${(((cpu1 - cpu0) / 10) * 100).toFixed(1)} % of one core · RAM ${mbTree(pid)} MB (Phase 18 reference ≈ 195 MB)`);
  check("idle Home stays quiet (< 5 % of one core)", (cpu1 - cpu0) / 10 < 0.05, `${(((cpu1 - cpu0) / 10) * 100).toFixed(1)} %`);

  group = "remote stays off";
  const rs = await invokeErr(page, "remote_get_status");
  if (rs.startsWith("REJECTED")) note("remote_get_status", rs);
  else { const st = await invoke(page, "remote_get_status"); check("Remote listener off, no local URL, no session", st.server === "off" && st.localUrl == null && st.sessions === 0, JSON.stringify({ server: st.server, url: st.localUrl })); }
  check("Island window still a separate target (not merged / not leaked)", await hasTarget("island"));

  await quit();
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  await quit().catch(() => {});
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  cleanupTestData(); rmDir(FIX);
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-unified.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-unified: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
