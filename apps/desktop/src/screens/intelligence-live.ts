// Personal Intelligence Center (native, Phase 18, ADR-0028). Everything goes through the typed `intel_*` commands;
// nothing polls (load on open, on tab change and after an action), nothing is derived while the engine is off, and
// no button starts, edits or runs anything outside Personal Intelligence: continuity actions are links to the screen
// that owns the action. Memory text is user content: always escaped, never rendered as HTML.
import "../core/i18n-int";
import "../styles/settings.css";
import "../styles/intelligence.css";
import {
  commands,
  type IntOverview_Serialize as Overview, type IntMemoryView_Serialize as MemView, type IntMemory_Serialize as Memory,
  type IntHistoryRow as HistoryRow, type IntBriefing_Serialize as Briefing, type IntContinuity_Serialize as Continuity,
  type IntAnalytics_Serialize as Analytics, type IntRecommendation_Serialize as Rec, type IntAutomationProposal_Serialize as Proposal,
  type IntGoalView_Serialize as GoalView, type IntGoalKind, type IntPrivacy as Privacy, type IntSettings as Settings,
  type IntProfile_Serialize as Profile, type IntCategory, type IntRetention, type IntRange, type IntEvidence_Serialize as Evidence,
  type IntMemState, type IntContext_Serialize as Context, type ProjectSummary_Serialize as Project,
} from "../ipc/bindings";
import { t } from "../core/i18n";
import { esc } from "../core/dom";
import { confirmDialog } from "../components/intel";
import { toast } from "../components/ui";
import type { Route } from "../core/router";

const VIEWS = ["overview", "memory", "briefing", "continuity", "analytics", "suggestions", "goals", "profile", "privacy"] as const;
type View = (typeof VIEWS)[number];
const CATS: IntCategory[] = ["preference", "projectDecision", "convention", "routine", "learningGoal", "fact", "assistantPreference", "technology", "milestone", "nextStep", "note"];
const RETS: IntRetention[] = ["keep", "days30", "days90", "days365"];
const FILTERS = ["all", "preferences", "projects", "decisions", "learning", "suggested", "history"] as const;
type Filter = (typeof FILTERS)[number];
const KINDS: IntGoalKind[] = ["weeklyFocus", "learning", "project", "task"];
const PROVIDERS = ["claude", "codex", "gemini", "antigravity", "ollama", "openai", "anthropic", "local"];
const HOME = ["briefing", "resume", "goals", "suggestions", "focus", "ai"];
const SENSITIVE: Record<string, string> = { "int.err.financial": "financial", "int.err.health": "health", "int.err.nationalId": "nationalId", "int.err.privateMessage": "privateMessage" };

const errKey = (e: unknown) => { const k = (e as { messageKey?: string } | null)?.messageKey; return typeof k === "string" && /^(int|errors)\.[A-Za-z_.]+$/.test(k) ? k : "int.err.failed"; };
const tv = (k: string, p: Record<string, string | number> = {}) => (/^int\.[A-Za-z.]+$/.test(k) ? t(k, p) : k);
const dt = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(document.documentElement.lang === "tr" ? "tr-TR" : "en-GB", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" }) : "—");
const day = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleDateString(document.documentElement.lang === "tr" ? "tr-TR" : "en-GB", { day: "2-digit", month: "short" }) : "—");
const list = (s: string) => s.split(",").map((x) => x.trim()).filter(Boolean).slice(0, 12);
const safeRoute = (r: string | null | undefined) => (r && /^#\/[A-Za-z0-9/_-]{0,118}$/.test(r) ? r : null);

export function mountIntelligenceLive(view: HTMLElement, route: Route) {
  let cur: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "overview";
  // Phase 19: #/intelligence/memory/<id> · #/intelligence/goals/<id> (Universal Search, Atlas) — highlight that record
  let selId = /^[A-Za-z0-9_-]{1,64}$/.test(route.params.sel ?? "") ? route.params.sel : "";
  let dead = false; let busy = false;
  let ov: Overview | null = null; let projects: Project[] = [];
  let mems: MemView[] = []; let hist: HistoryRow[] = []; let filter: Filter = "all"; let query = ""; let matchAll = false; let projFilter = ""; let editing: string | null = null; let adding = false;
  let brief: Briefing | null = null; let cont: Continuity[] = []; let range: IntRange = "week"; let an: Analytics | null = null;
  let recs: Rec[] = []; let props: Proposal[] = []; let goals: GoalView[] = []; let goalForm = false; let priv: Privacy | null = null; let ctx: Context | null = null; let ctxQ = "";

  view.innerHTML = `<section class="int" aria-busy="true"><header class="in-head"><p class="overline">${esc(t("int.kicker"))}</p><h1>${esc(t("int.title"))}</h1>
    <p class="in-head__sub">${esc(t("int.sub"))}</p><div class="in-head__tools"><button type="button" class="btn btn--sm" data-a="refresh">${esc(t("int.refresh"))}</button></div></header>
    <nav class="in-tabs int-tabs" aria-label="${esc(t("int.title"))}"></nav><div class="int-body" tabindex="-1"></div></section>`;
  const root = view.querySelector<HTMLElement>(".int")!; const body = view.querySelector<HTMLElement>(".int-body")!;
  const tabs = () => { view.querySelector(".int-tabs")!.innerHTML = VIEWS.map((v) => `<a href="#/intelligence/${v}" class="in-tab" ${v === cur ? 'aria-current="page"' : ""}>${esc(t(`int.v.${v}`))}</a>`).join(""); };
  const pname = (id: string | null | undefined) => (id ? projects.find((p) => p.id === id)?.name ?? id : "");
  const on = () => !!ov?.settings.enabled;

  async function load(v: View = cur) {
    try {
      ov = await commands.intelGetOverview();
      if (!projects.length) projects = (await commands.projectsList().catch(() => [] as Project[])).filter((p) => !p.hidden);
      if (on() || v === "profile" || v === "privacy" || v === "memory") {
        if (v === "overview") recs = await commands.intelListRecommendations();
        if (v === "memory") { if (filter === "history") hist = await commands.intelListHistory(200); else mems = await commands.intelListMemories(memFilter()); }
        if (v === "briefing") brief = await commands.intelGetBriefing();
        if (v === "continuity") cont = await commands.intelListContinuity(8);
        if (v === "analytics") an = await commands.intelGetAnalytics(range);
        if (v === "suggestions") [recs, props] = await Promise.all([commands.intelListRecommendations(), commands.intelListProposals()]);
        if (v === "goals") goals = await commands.intelListGoals();
        if (v === "privacy") priv = await commands.intelGetPrivacy();
      }
    } catch (e) { toast(t(errKey(e))); }
    if (!dead) draw();
  }
  function memFilter() {
    const cat: Partial<Record<Filter, IntCategory>> = { decisions: "projectDecision", learning: "learningGoal" };
    return {
      query: query.trim() || null, matchAll, category: cat[filter] ?? null, projectId: projFilter || null,
      state: (filter === "suggested" ? "suggested" : "active") as IntMemState, includeDisabled: true, limit: 300,
    };
  }

  // ── shared pieces ──
  const grp = (title: string, inner: string, note = "") => `<section class="set-group int-g"><h3>${esc(title)}</h3>${inner}${note ? `<p class="se-note">${esc(note)}</p>` : ""}</section>`;
  const row = (title: string, desc: string, ctl: string) => `<div class="set-group__row"><div class="se-txt"><b>${esc(title)}</b>${desc ? `<span>${esc(desc)}</span>` : ""}</div><div class="se-ctl">${ctl}</div></div>`;
  const sw = (k: string, v: boolean, label: string) => `<input class="switch" type="checkbox" data-set="${esc(k)}" ${v ? "checked" : ""} aria-label="${esc(label)}">`;
  const evid = (ev: Evidence[]) => ev.length ? `<details class="int-ev"><summary>${esc(t("int.s.evidence"))}</summary><ul>${ev.map((e) => `<li>${esc(tv(e.key, e.params))} · ${esc(t("int.ev.count", { n: e.count }))}${e.firstAt || e.lastAt ? ` · ${esc(t("int.ev.span", { a: day(e.firstAt), b: day(e.lastAt) }))}` : ""}</li>`).join("")}</ul></details>` : "";
  const empty = (k: string) => `<p class="int-empty">${esc(t(k))}</p>`;
  const opt = (v: string, label: string, sel: boolean) => `<option value="${esc(v)}" ${sel ? "selected" : ""}>${esc(label)}</option>`;
  const projOpts = (sel: string | null | undefined, none = t("int.m.noProject")) => opt("", none, !sel) + projects.map((p) => opt(p.id, p.name, p.id === sel)).join("");

  function draw() {
    root.removeAttribute("aria-busy"); tabs();
    if (!on() && !["profile", "privacy", "memory"].includes(cur)) {
      body.innerHTML = `<div class="int-off" role="status"><p>${esc(t("int.off"))}</p><button type="button" class="btn btn--primary btn--sm" data-a="turnOn">${esc(t("int.turnOn"))}</button></div>`;
      return;
    }
    body.innerHTML = ({ overview: vOverview, memory: vMemory, briefing: vBriefing, continuity: vContinuity, analytics: vAnalytics, suggestions: vSuggestions, goals: vGoals, profile: vProfile, privacy: vPrivacy } as Record<View, () => string>)[cur]();
    if (selId) {
      const hit = body.querySelector<HTMLElement>(`[data-rec="${CSS.escape(selId)}"]`);
      if (hit) { hit.classList.add("int-hit"); hit.setAttribute("tabindex", "-1"); hit.scrollIntoView({ block: "center" }); hit.focus({ preventScroll: true }); }
      // one-shot once the records are on screen: later redraws do not steal focus
      if (hit || (cur === "memory" && mems.length) || (cur === "goals" && goals.length) || (cur !== "memory" && cur !== "goals")) selId = "";
    }
  }

  // ── views ──
  function vOverview() {
    const o = ov!;
    const stat = (k: string, n: number, href: string) => `<a class="int-stat" href="${href}"><b class="num">${n}</b><span>${esc(t(k))}</span></a>`;
    return `<div class="int-stats">${stat("int.ov.memories", o.memories, "#/intelligence/memory")}${stat("int.ov.suggested", o.suggested, "#/intelligence/memory")}${stat("int.ov.goals", o.goals, "#/intelligence/goals")}${stat("int.ov.recs", o.recommendations, "#/intelligence/suggestions")}</div>
      ${grp(t("int.ov.next"), recs.length ? recs.slice(0, 4).map(recRow).join("") : empty("int.s.none"))}
      <p class="se-note">${esc(t("int.ov.local"))}</p>`;
  }
  function recRow(r: Rec) {
    const href = safeRoute(r.route);
    return `<div class="set-group__row int-rec"><div class="se-txt"><b>${esc(tv(r.kind, r.params))}</b>${evid(r.evidence)}</div><div class="se-ctl">
      ${href ? `<a class="btn btn--sm" href="${esc(href)}">${esc(t("int.s.open"))}</a>` : ""}
      <button type="button" class="btn btn--ghost btn--sm" data-dismiss="${esc(r.key)}" data-days="7">${esc(t("int.s.dismiss"))}</button>
      <button type="button" class="btn btn--ghost btn--sm" data-dismiss="${esc(r.key)}">${esc(t("int.s.mute"))}</button></div></div>`;
  }

  function vMemory() {
    const chips = `<div class="int-chips" role="tablist">${FILTERS.map((f) => `<button type="button" role="tab" class="chip" data-filter="${f}" aria-selected="${f === filter}">${esc(t(`int.m.f.${f}`))}</button>`).join("")}</div>`;
    if (filter === "history") {
      return chips + grp(t("int.m.f.history"), hist.length ? `<ul class="int-hist" role="list">${hist.map((h) => `<li><span>${esc(t(`int.h.${h.action}`))}</span><code>${esc(h.memoryId.slice(0, 8))}</code><time>${esc(dt(h.at))}</time></li>`).join("")}</ul>` : empty("int.h.empty"), t("int.h.note"));
    }
    const tools = `<div class="int-tools"><label class="field int-search"><input type="search" data-q value="${esc(query)}" placeholder="${esc(t("int.m.search"))}" aria-label="${esc(t("int.m.search"))}" maxlength="200"></label>
      <label class="int-all"><input type="checkbox" data-all ${matchAll ? "checked" : ""}> ${esc(t("int.m.matchAll"))}</label>
      <select class="field se-sel" data-proj aria-label="${esc(t("int.m.project"))}">${projOpts(projFilter, t("int.m.allProjects"))}</select>
      ${filter === "suggested" ? `<button type="button" class="btn btn--sm" data-a="suggest" ${ov?.settings.suggestions ? "" : "disabled"}>${esc(t("int.m.refreshSuggestions"))}</button>` : `<button type="button" class="btn btn--primary btn--sm" data-a="new">${esc(t("int.m.new"))}</button>`}
      <button type="button" class="btn btn--ghost btn--sm" data-a="export">${esc(t("int.m.export"))}</button></div>`;
    let shown = mems;
    if (filter === "preferences") shown = mems.filter((m) => m.memory.category === "preference" || m.memory.category === "assistantPreference");
    if (filter === "projects") shown = mems.filter((m) => m.memory.projectId);
    const note = filter === "suggested" && !ov?.settings.suggestions ? `<p class="se-note">${esc(t("int.m.suggestionsOff"))}</p>` : "";
    const items = shown.length ? `<ul class="int-mems" role="list">${shown.map(memItem).join("")}</ul>`
      : empty(filter === "suggested" ? "int.m.emptySuggested" : mems.length || query || projFilter ? "int.m.emptyFilter" : "int.m.empty");
    return chips + tools + (adding ? memForm(null) : "") + note + items;
  }
  function memForm(m: Memory | null) {
    return `<form class="int-form" data-form="${m ? esc(m.id) : "new"}">
      <label class="int-lab">${esc(t("int.m.content"))}<textarea name="content" rows="3" maxlength="1000" required>${esc(m?.content ?? "")}</textarea></label>
      <div class="int-row">
        <label class="int-lab">${esc(t("int.m.category"))}<select class="field se-sel" name="category">${CATS.map((c) => opt(c, t(`int.cat.${c}`), (m?.category ?? "fact") === c)).join("")}</select></label>
        ${m ? "" : `<label class="int-lab">${esc(t("int.m.project"))}<select class="field se-sel" name="project">${projOpts(projFilter || null)}</select></label>`}
        <label class="int-lab">${esc(t("int.m.retention"))}<select class="field se-sel" name="retention">${RETS.map((r) => opt(r, t(`int.ret.${r}`), (m?.retention ?? "keep") === r)).join("")}</select></label>
        <label class="int-check"><input type="checkbox" name="assistant" ${m ? (m.assistantUse ? "checked" : "") : "checked"}> ${esc(t("int.m.assistantUse"))}</label>
      </div>
      <div class="int-actions"><button type="submit" class="btn btn--primary btn--sm">${esc(t("int.m.save"))}</button><button type="button" class="btn btn--ghost btn--sm" data-a="cancelForm">${esc(t("int.m.cancel"))}</button></div></form>`;
  }
  function memItem(v: MemView) {
    const m = v.memory;
    if (editing === m.id) return `<li class="int-mem">${memForm(m)}</li>`;
    const badges = [
      `<span class="int-badge">${esc(t(`int.cat.${m.category}`))}</span>`,
      v.projectName ? `<span class="int-badge">${esc(v.projectName)}</span>` : "",
      !m.enabled && m.state === "active" ? `<span class="int-badge int-badge--off">${esc(t("int.m.disabled"))}</span>` : "",
      v.stale ? `<span class="int-badge">${esc(t("int.m.stale"))}</span>` : "",
      v.refOk === false ? `<span class="int-badge int-badge--warn">${esc(t("int.m.refGone"))}</span>` : "",
      m.flags.includes("instructionLike") ? `<span class="int-badge int-badge--warn">${esc(t("int.m.instructionLike"))}</span>` : "",
      !m.assistantUse && m.state === "active" ? `<span class="int-badge">${esc(t("int.m.noAssistant"))}</span>` : "",
    ].join("");
    const acts = m.state === "suggested"
      ? `<button type="button" class="btn btn--sm" data-m="approve" data-id="${esc(m.id)}">${esc(t("int.m.approve"))}</button><button type="button" class="btn btn--ghost btn--sm" data-m="edit" data-id="${esc(m.id)}">${esc(t("int.m.edit"))}</button><button type="button" class="btn btn--ghost btn--sm" data-m="reject" data-id="${esc(m.id)}">${esc(t("int.m.reject"))}</button>`
      : `<button type="button" class="btn btn--ghost btn--sm" data-m="edit" data-id="${esc(m.id)}">${esc(t("int.m.edit"))}</button>
        <button type="button" class="btn btn--ghost btn--sm" data-m="pin" data-id="${esc(m.id)}" aria-pressed="${m.pinned}">${esc(t(m.pinned ? "int.m.unpin" : "int.m.pin"))}</button>
        <button type="button" class="btn btn--ghost btn--sm" data-m="toggle" data-id="${esc(m.id)}">${esc(t(m.enabled ? "int.m.disable" : "int.m.enable"))}</button>
        <button type="button" class="btn btn--ghost btn--sm" data-m="remove" data-id="${esc(m.id)}">${esc(t("int.m.remove"))}</button>`;
    return `<li class="int-mem${m.pinned ? " int-mem--pinned" : ""}${!m.enabled ? " int-mem--off" : ""}" data-rec="${esc(m.id)}"><p class="int-mem__t">${esc(m.content)}</p>
      <p class="int-mem__meta">${badges}<span class="muted">${esc(t(`int.m.o.${m.origin}`))} · ${esc(t("int.m.updated", { d: dt(m.updatedAt) }))}</span></p>
      ${evid(m.evidence)}<div class="int-actions">${acts}</div></li>`;
  }

  function vBriefing() {
    const b = brief;
    if (!b || b.empty) return grp(t("int.v.briefing"), empty("int.b.empty"), t("int.b.local"));
    const ai = (k: string, xs: { id: string; title: string }[]) => xs.length ? `<p class="int-sub">${esc(t(k))}</p><ul class="int-list" role="list">${xs.map((x) => `<li><a href="#/ai/tasks/${esc(encodeURIComponent(x.id))}">${esc(x.title)}</a></li>`).join("")}</ul>` : "";
    const focus = b.focusMinutesToday == null ? t("int.b.focusUnknown") : `${t("int.b.focusToday", { m: b.focusMinutesToday })}${b.focusGoalMinutes ? ` · ${t("int.b.focusGoal", { m: b.focusGoalMinutes })}` : ""}`;
    return `${b.name ? `<p class="int-hello">${esc(t("int.b.hello", { name: b.name }))}</p>` : ""}
      ${grp(t("int.b.priorities"), b.priorities.length ? `<ul class="int-list" role="list">${b.priorities.map((p) => `<li class="${p.state === "planned" ? "" : "muted"}">${esc(p.title)} <span class="muted">· ${p.plannedMin} min${p.projectId ? ` · ${esc(pname(p.projectId))}` : ""}</span></li>`).join("")}</ul>` : empty("int.b.noPlan"))}
      ${grp(t("int.b.focus"), `<p>${esc(focus)}</p>`)}
      ${b.aiAwaiting.length || b.aiPending.length || b.aiDone.length ? grp(t("int.b.ai"), ai("int.b.awaiting", b.aiAwaiting) + ai("int.b.running", b.aiPending) + ai("int.b.done", b.aiDone)) : ""}
      ${b.projects.length ? grp(t("int.b.projects"), b.projects.map(contMini).join("")) : ""}
      ${b.goals.length ? grp(t("int.b.goals"), b.goals.map(goalMini).join("")) : ""}
      ${b.personalGoals.length ? grp(t("int.b.personal"), `<ul class="int-list" role="list">${b.personalGoals.map((g) => `<li>${esc(g)}</li>`).join("")}</ul>`) : ""}
      ${b.next.length ? grp(t("int.b.next"), b.next.map(recRow).join("")) : ""}
      ${b.alerts.length ? grp(t("int.b.alerts"), `<p><a href="#/system">${b.alerts.length}</a></p>`) : ""}
      <p class="se-note">${esc(t("int.b.local"))}</p>`;
  }
  const contMini = (c: Continuity) => `<div class="set-group__row"><div class="se-txt"><b>${esc(c.projectName)}</b><span>${esc(t(`int.c.st.${c.status}`))}${c.plan[0] ? ` · ${esc(c.plan[0].text)}` : ""}</span></div><div class="se-ctl"><a class="btn btn--ghost btn--sm" href="#/intelligence/continuity">${esc(t("int.c.plan"))}</a></div></div>`;
  const goalMini = (g: GoalView) => `<div class="int-goalmini"><span>${esc(g.goal.title)}</span>${bar(g.percent)}</div>`;
  const bar = (p: number | null | undefined) => p == null ? `<span class="muted">${esc(t("int.g.notMeasurable"))}</span>` : `<span class="int-bar" role="img" aria-label="${p} %"><i style="width:${Math.max(0, Math.min(100, p))}%"></i></span><span class="num">${p} %</span>`;

  function vContinuity() {
    if (!cont.length) return grp(t("int.v.continuity"), empty("int.c.empty"));
    return `<div class="int-cards">${cont.map((c) => {
      const review = c.aiReview[0] ?? c.aiActive[0];
      return `<article class="int-card"><header><b>${esc(c.projectName)}</b><span class="int-badge">${esc(t(`int.c.st.${c.status}`))}</span></header>
        <p class="muted">${c.lastAt ? esc(t("int.c.last", { d: dt(c.lastAt) })) : ""}${c.git ? ` · ${esc(t("int.c.branch", { b: c.git.branch ?? "—", n: c.git.changed }))}` : ""}${c.lastFocus ? ` · ${esc(t("int.c.lastFocus", { m: c.lastFocus.minutes }))}` : ""}</p>
        <p class="int-sub">${esc(t("int.c.plan"))}</p>
        ${c.plan.length ? `<ol class="int-plan">${c.plan.map((s) => { const r = safeRoute(s.route); return `<li><span class="int-badge">${esc(t(s.key))}</span> ${r ? `<a href="${esc(r)}">${esc(s.text)}</a>` : esc(s.text)}</li>`; }).join("")}</ol>` : empty("int.c.noPlan")}
        ${c.decisions.length ? `<p class="int-sub">${esc(t("int.c.decisions"))}</p><ul class="int-list" role="list">${c.decisions.map((d) => `<li>${esc(d.content)}</li>`).join("")}</ul>` : ""}
        <form class="int-step" data-step="${esc(c.projectId)}"><input class="field" name="step" maxlength="300" placeholder="${esc(t("int.c.stepPh"))}" aria-label="${esc(t("int.c.addStep"))}"><button type="submit" class="btn btn--sm">${esc(t("int.c.addStep"))}</button></form>
        <div class="int-actions"><a class="btn btn--sm" href="#/projects/${esc(encodeURIComponent(c.projectId))}">${esc(t("int.c.open"))}</a>
          <a class="btn btn--ghost btn--sm" href="#/workspaces">${esc(t("int.c.workspace"))}</a>
          ${review ? `<a class="btn btn--ghost btn--sm" href="#/ai/tasks/${esc(encodeURIComponent(review.id))}">${esc(t(c.aiReview.length ? "int.c.review" : "int.c.report"))}</a>` : ""}</div></article>`;
    }).join("")}</div><p class="se-note">${esc(t("int.c.manual"))}</p>`;
  }

  function vAnalytics() {
    const a = an;
    const seg = `<div class="seg int-seg" role="radiogroup">${(["day", "week", "month"] as IntRange[]).map((r) => `<button type="button" role="radio" data-range="${r}" aria-checked="${r === range}">${esc(t(`int.a.${r}`))}</button>`).join("")}</div>`;
    if (!a) return seg;
    const max = Math.max(1, ...a.byProject.map((p) => p.minutes));
    return `${seg}${a.insufficient ? `<p class="int-warn" role="status">${esc(t("int.a.insufficient"))}</p>` : ""}
      ${grp(t("int.a.observed"), `<p>${esc(t("int.a.observedV", { h: a.observedHours ?? 0, d: a.observedDays }))}</p>`)}
      ${grp(t("int.a.focus"), `<p>${esc(t("int.a.focusV", { m: a.focusMinutes, n: a.focusSessions, c: a.focusCompleted }))}</p>
        ${a.byProject.length ? `<p class="int-sub">${esc(t("int.a.byProject"))}</p><ul class="int-bars" role="list">${a.byProject.map((p) => `<li><span>${esc(p.name ?? t("int.a.noProject"))}</span><span class="int-bar"><i style="width:${Math.round((p.minutes / max) * 100)}%"></i></span><span class="num">${p.minutes} min</span></li>`).join("")}</ul>` : ""}`)}
      ${grp(t("int.a.ai"), `<p>${esc(t("int.a.aiV", { c: a.aiCreated, d: a.aiCompleted, f: a.aiFailed, o: a.aiOpen }))}</p>`)}
      ${grp(t("int.a.other"), `<p>${esc(t("int.a.otherV", { r: a.automationRuns, w: a.workspaceActivations, a: a.appsLaunched }))}</p>`)}
      ${a.goals.length ? grp(t("int.v.goals"), a.goals.filter((g) => !g.goal.archived).map(goalMini).join("")) : ""}
      <p class="se-note">${esc(t("int.a.note"))}</p>`;
  }

  function vSuggestions() {
    return grp(t("int.s.recs"), recs.length ? recs.map(recRow).join("") : empty("int.s.none"))
      + grp(t("int.s.auto"), props.length ? props.map((p) => `<div class="set-group__row"><div class="se-txt"><b>${esc(tv(p.kind, p.params))}</b>${evid(p.evidence)}</div><div class="se-ctl"><a class="btn btn--sm" href="#/automations">${esc(t("int.s.openAuto"))}</a><button type="button" class="btn btn--ghost btn--sm" data-dismiss="${esc(p.key)}">${esc(t("int.s.mute"))}</button></div></div>`).join("") : empty("int.s.autoNone"), t("int.s.autoNote"));
  }

  function vGoals() {
    const form = goalForm ? `<form class="int-form" data-goal="new">
      <label class="int-lab">${esc(t("int.g.title"))}<input class="field" name="title" maxlength="80" required></label>
      <div class="int-row"><label class="int-lab">${esc(t("int.g.kind"))}<select class="field se-sel" name="kind">${KINDS.map((k) => opt(k, t(`int.g.k.${k}`), k === "weeklyFocus")).join("")}</select></label>
        <label class="int-lab">${esc(t("int.g.target"))}<input class="field" name="target" type="number" min="15" max="6000" step="15" value="300"></label>
        <label class="int-lab">${esc(t("int.m.project"))}<select class="field se-sel" name="project">${projOpts(null)}</select></label>
        <label class="int-lab">${esc(t("int.g.due"))}<input class="field" name="due" type="date"></label></div>
      <label class="int-lab">${esc(t("int.g.milestones"))}<textarea name="ms" rows="3" maxlength="1700"></textarea></label>
      <div class="int-actions"><button type="submit" class="btn btn--primary btn--sm">${esc(t("int.m.save"))}</button><button type="button" class="btn btn--ghost btn--sm" data-a="cancelGoal">${esc(t("int.m.cancel"))}</button></div></form>`
      : `<div class="int-tools"><button type="button" class="btn btn--primary btn--sm" data-a="newGoal">${esc(t("int.g.new"))}</button></div>`;
    const card = (g: GoalView) => `<article class="int-card" data-rec="${esc(g.goal.id)}"><header><b>${esc(g.goal.title)}</b><span class="int-badge">${esc(t(`int.g.st.${g.status}`))}</span></header>
      <p class="muted">${esc(t(`int.g.k.${g.goal.kind}`))}${g.projectName ? ` · ${esc(g.projectName)}` : ""}${g.goal.due ? ` · ${esc(g.goal.due)}` : ""}</p>
      <div class="int-goalmini">${bar(g.percent)}</div>${g.measuredMinutes != null ? `<p class="muted">${esc(t("int.g.measured", { m: g.measuredMinutes }))}</p>` : ""}
      ${g.goal.milestones.length ? `<ul class="int-ms" role="list">${g.goal.milestones.map((m, i) => `<li><label><input type="checkbox" data-ms="${esc(g.goal.id)}" data-i="${i}" ${m.done ? "checked" : ""}> ${esc(m.title)}</label></li>`).join("")}</ul>` : ""}
      <div class="int-actions"><button type="button" class="btn btn--ghost btn--sm" data-g="done" data-id="${esc(g.goal.id)}">${esc(t(g.goal.done ? "int.g.reopen" : "int.g.markDone"))}</button>
        <button type="button" class="btn btn--ghost btn--sm" data-g="archive" data-id="${esc(g.goal.id)}">${esc(t(g.goal.archived ? "int.g.unarchive" : "int.g.archive"))}</button>
        <button type="button" class="btn btn--ghost btn--sm" data-g="delete" data-id="${esc(g.goal.id)}">${esc(t("int.g.delete"))}</button></div></article>`;
    const open = goals.filter((g) => !g.goal.archived); const arch = goals.filter((g) => g.goal.archived);
    return form + (open.length ? `<div class="int-cards">${open.map(card).join("")}</div>` : empty("int.g.empty"))
      + (arch.length ? `<details class="int-arch"><summary>${esc(t("int.g.archived"))} (${arch.length})</summary><div class="int-cards">${arch.map(card).join("")}</div></details>` : "");
  }

  function vProfile() {
    const s = ov!.settings; const p = ov!.profile as Profile;
    const sel = (name: string, cur: string | null, vals: [string, string][]) => `<select class="field se-sel" name="${name}">${opt("", t("int.p.unset"), !cur)}${vals.map(([v, l]) => opt(v, l, v === cur)).join("")}</select>`;
    const hm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
    const settings = grp(t("int.set.title"), (["enabled", "personalization", "suggestions", "assistantMemory", "recommendations", "island", "atlas"] as const).map((k) => row(t(`int.set.${k}`), t(`int.set.${k}.d`), sw(k, s[k], t(`int.set.${k}`)))).join(""))
      + grp(t("int.set.home"), `<ul class="int-homecards" role="list">${[...s.homeCards, ...HOME.filter((h) => !s.homeCards.includes(h))].map((h, i, arr) => { const shown = s.homeCards.includes(h); return `<li><label><input type="checkbox" data-card="${h}" ${shown ? "checked" : ""}> ${esc(t(`int.home.${h}`))}</label>${shown ? `<span><button type="button" class="btn btn--ghost btn--sm" data-move="${h}" data-dir="-1" ${i === 0 ? "disabled" : ""} aria-label="${esc(t("int.set.up"))}">↑</button><button type="button" class="btn btn--ghost btn--sm" data-move="${h}" data-dir="1" ${i >= s.homeCards.length - 1 || i === arr.length - 1 ? "disabled" : ""} aria-label="${esc(t("int.set.down"))}">↓</button></span>` : ""}</li>`; }).join("")}</ul>`, t("int.set.home.d"));
    const about = `<form class="int-form" data-profile><p class="se-note">${esc(t("int.p.aboutNote"))}</p>
      <div class="int-row"><label class="int-lab">${esc(t("int.p.name"))}<input class="field" name="name" maxlength="80" value="${esc(p.name ?? "")}"></label>
        <label class="int-lab">${esc(t("int.p.language"))}${sel("language", p.language, [["tr", "Türkçe"], ["en", "English"]])}</label>
        <label class="int-lab">${esc(t("int.p.answerLength"))}${sel("answerLength", p.answerLength, [["short", t("int.p.short")], ["detailed", t("int.p.detailed")]])}</label>
        <label class="int-lab">${esc(t("int.p.notifications"))}${sel("notifications", p.notifications, [["all", t("int.p.all")], ["important", t("int.p.important")], ["none", t("int.p.none")]])}</label>
        <label class="int-lab">${esc(t("int.p.focusMinutes"))}<input class="field" name="focusMinutes" type="number" min="5" max="240" value="${p.focusMinutes ?? ""}"></label></div>
      <label class="int-lab">${esc(t("int.p.workAreas"))}<input class="field" name="workAreas" maxlength="900" value="${esc(p.workAreas.join(", "))}"></label>
      <label class="int-lab">${esc(t("int.p.devTools"))}<input class="field" name="devTools" maxlength="900" value="${esc(p.devTools.join(", "))}"></label>
      <label class="int-lab">${esc(t("int.p.learning"))}<input class="field" name="learningGoals" maxlength="900" value="${esc(p.learningGoals.join(", "))}"></label>
      <label class="int-lab">${esc(t("int.p.personal"))}<input class="field" name="personalGoals" maxlength="900" value="${esc(p.personalGoals.join(", "))}"></label>
      <fieldset class="int-fs"><legend>${esc(t("int.p.providers"))}</legend>${PROVIDERS.map((v) => `<label class="int-check"><input type="checkbox" name="prov" value="${v}" ${p.aiProviders.includes(v) ? "checked" : ""}> <span lang="en">${esc(v)}</span></label>`).join("")}</fieldset>
      <fieldset class="int-fs"><legend>${esc(t("int.p.favorites"))}</legend>${projects.length ? projects.map((x) => `<label class="int-check"><input type="checkbox" name="fav" value="${esc(x.id)}" ${p.favoriteProjects.includes(x.id) ? "checked" : ""}> ${esc(x.name)}</label>`).join("") : `<span class="muted">—</span>`}</fieldset>
      <fieldset class="int-fs"><legend>${esc(t("int.p.hours"))}</legend><label class="int-check">${esc(t("int.p.hoursFrom"))} <input class="field" type="time" name="hFrom" value="${p.workHours ? hm(p.workHours.start) : ""}"></label><label class="int-check">${esc(t("int.p.hoursTo"))} <input class="field" type="time" name="hTo" value="${p.workHours ? hm(p.workHours.end) : ""}"></label></fieldset>
      <div class="int-actions"><button type="submit" class="btn btn--primary btn--sm">${esc(t("int.p.save"))}</button><button type="button" class="btn btn--ghost btn--sm" data-clear="profile">${esc(t("int.p.clear"))}</button></div></form>`;
    return settings + grp(t("int.p.about"), about);
  }

  function vPrivacy() {
    const p = priv;
    const n = (k: string, v: number | string) => `<li><span>${esc(t(k))}</span><b class="num">${esc(v)}</b></li>`;
    const kb = p?.bytes != null ? `${Math.max(1, Math.round(p.bytes / 1024))} KB` : "—";
    const stored = p ? `<ul class="int-kv" role="list">${n("int.pr.active", p.memoriesActive)}${n("int.pr.disabledN", p.memoriesDisabled)}${n("int.pr.suggestedN", p.memoriesSuggested)}${n("int.pr.goalsN", p.goals)}${n("int.pr.historyN", p.historyRows)}${n("int.pr.profile", p.profileFields)}${n("int.pr.size", kb)}</ul>
      ${p.byCategory.length ? `<p class="int-sub">${esc(t("int.pr.byCat"))}</p><ul class="int-kv" role="list">${p.byCategory.map(([c, v]) => n(`int.cat.${c}`, v)).join("")}</ul>` : ""}` : "";
    const ctxHtml = ctx ? (ctx.items.length ? `<ul class="int-ctx" role="list">${ctx.items.map((i) => `<li><span class="int-badge">${esc(t(`int.pr.k.${i.kind}`))}</span> ${esc(i.text)}${i.stale ? ` <span class="int-badge">${esc(t("int.m.stale"))}</span>` : ""}${i.source ? ` <span class="muted">· ${esc(i.source.label)}</span>` : ""}</li>`).join("")}</ul>` : empty("int.pr.ctxNone"))
      + `<p class="muted">${esc(t("int.pr.ctxStats", { n: ctx.items.length, c: ctx.chars, b: ctx.budget, w: ctx.withheld }))}</p><p class="se-note">${esc(t("int.pr.ctxExternal"))}</p>` : "";
    return grp(t("int.pr.stored"), stored, `${t("int.pr.encrypted")} ${t("int.pr.erase")}`)
      + grp(t("int.pr.sources"), p ? `<ul class="int-list" role="list">${p.sources.map((s) => `<li>${esc(t(s))}</li>`).join("")}</ul>` : "", t("int.pr.never"))
      + grp(t("int.pr.ctx"), `<form class="int-step" data-ctx><input class="field" name="q" maxlength="2000" value="${esc(ctxQ)}" placeholder="${esc(t("int.pr.ctxPh"))}" aria-label="${esc(t("int.pr.ctx"))}"><button type="submit" class="btn btn--sm">${esc(t("int.pr.ctxRun"))}</button></form>${ctxHtml}`, t("int.pr.ctxD"))
      + grp(t("int.pr.clear"), [
        row(t("int.pr.clearSugg"), "", `<button type="button" class="btn btn--sm" data-clear="suggested">${esc(t("int.pr.preview"))}</button>`),
        row(t("int.pr.clearHist"), "", `<button type="button" class="btn btn--sm" data-clear="history">${esc(t("int.pr.preview"))}</button>`),
        row(t("int.pr.clearProfile"), "", `<button type="button" class="btn btn--sm" data-clear="profile">${esc(t("int.pr.preview"))}</button>`),
        row(t("int.pr.clearCat"), "", `<select class="field se-sel" data-clearcat aria-label="${esc(t("int.m.category"))}">${CATS.map((c) => opt(c, t(`int.cat.${c}`), false)).join("")}</select><button type="button" class="btn btn--sm" data-clear="category">${esc(t("int.pr.preview"))}</button>`),
        row(t("int.pr.clearAll"), "", `<button type="button" class="btn btn--sm" data-clear="all">${esc(t("int.pr.preview"))}</button><button type="button" class="btn btn--ghost btn--sm" data-a="export">${esc(t("int.m.export"))}</button>`),
      ].join(""));
  }

  // ── actions ──
  async function act(fn: () => Promise<unknown>, ok?: string) {
    if (busy) return; busy = true;
    try { await fn(); if (ok) toast(ok); } catch (e) { toast(t(errKey(e))); }
    busy = false; await load();
  }
  async function saveSettings(patch: Partial<Settings>) { await act(async () => { await commands.intelSetSettings({ ...ov!.settings, ...patch }); }); }
  async function createMemory(input: Parameters<typeof commands.intelCreateMemory>[0]) {
    try { await commands.intelCreateMemory(input, false); }
    catch (e) {
      const k = errKey(e);
      if (!(k in SENSITIVE)) throw e;
      const ok = await confirmDialog({ title: t("int.m.sensitiveT"), body: `<p>${esc(t("int.m.sensitiveB", { k: t(k) }))}</p>`, confirm: t("int.m.sensitiveOk"), danger: true });
      if (!ok) return;
      await commands.intelCreateMemory(input, true);
    }
  }
  async function exportJson() {
    await act(async () => {
      const data = await commands.intelExport();
      const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: "application/json" }));
      const a = document.createElement("a"); a.href = url; a.download = `s-personal-intelligence-${new Date().toISOString().slice(0, 10)}.json`; a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    }, t("int.m.exported"));
  }
  async function clear(scope: string) {
    const category = scope === "category" ? (view.querySelector<HTMLSelectElement>("[data-clearcat]")?.value as IntCategory) : null;
    let plan;
    try { plan = await commands.intelPlanClear({ scope, category }); } catch (e) { toast(t(errKey(e))); return; }
    if (!plan.memories && !plan.suggested && !plan.goals && !plan.history && !plan.profile) { toast(t("int.pr.nothing")); return; }
    const ok = await confirmDialog({ title: t("int.pr.planT"), danger: true, confirm: t("int.pr.confirm"),
      body: `<p>${esc(t("int.pr.planB", { m: plan.memories, s: plan.suggested, g: plan.goals, h: plan.history, p: plan.profile ? t("int.pr.planProfile") : "" }))}</p>`, detail: t("int.pr.erase") });
    if (!ok) return;
    await act(async () => { const n = await commands.intelExecuteClear(plan.token); toast(t("int.pr.cleared", { n })); });
  }
  const goalInput = (g: GoalView["goal"], patch: Partial<GoalView["goal"]>) => ({ kind: g.kind, title: g.title, projectId: g.projectId, targetMinutes: g.targetMinutes, due: g.due, milestones: g.milestones, done: g.done, archived: g.archived, ...patch });

  const onClick = async (e: Event) => {
    const el = (e.target as Element).closest<HTMLElement>("[data-a],[data-filter],[data-m],[data-dismiss],[data-g],[data-range],[data-clear],[data-move]");
    if (!el || !view.contains(el)) return;
    const d = el.dataset;
    if (d.a === "refresh") return void load();
    if (d.a === "turnOn") return void saveSettings({ enabled: true });
    if (d.a === "new") { adding = true; editing = null; return draw(); }
    if (d.a === "cancelForm") { adding = false; editing = null; return draw(); }
    if (d.a === "newGoal") { goalForm = true; return draw(); }
    if (d.a === "cancelGoal") { goalForm = false; return draw(); }
    if (d.a === "export") return void exportJson();
    if (d.a === "suggest") return void act(async () => { const n = await commands.intelRefreshSuggestions(); toast(t("int.m.suggestedN", { n })); });
    if (d.filter) { filter = d.filter as Filter; adding = false; editing = null; return void load(); }
    if (d.range) { range = d.range as IntRange; return void load(); }
    if (d.dismiss) return void act(() => commands.intelDismiss(d.dismiss!, d.days ? Number(d.days) : null));
    if (d.clear) return void clear(d.clear);
    if (d.move) {
      const cards = [...ov!.settings.homeCards]; const i = cards.indexOf(d.move); const j = i + Number(d.dir);
      if (i < 0 || j < 0 || j >= cards.length) return; [cards[i], cards[j]] = [cards[j], cards[i]];
      return void saveSettings({ homeCards: cards });
    }
    const id = d.id ?? "";
    const m = mems.find((x) => x.memory.id === id)?.memory;
    if (d.m === "edit") { editing = id; adding = false; return draw(); }
    if (d.m === "approve") return void act(() => commands.intelApproveMemory(id, null), t("int.m.approved"));
    if (d.m === "reject") return void act(() => commands.intelRejectMemory(id), t("int.m.rejected"));
    if (d.m === "pin" && m) return void act(() => commands.intelUpdateMemory(id, { pinned: !m.pinned }, false));
    if (d.m === "toggle" && m) return void act(() => commands.intelUpdateMemory(id, { enabled: !m.enabled }, false));
    if (d.m === "remove") {
      if (await confirmDialog({ title: t("int.m.removeT"), body: `<p>${esc(m?.content ?? "")}</p><p>${esc(t("int.m.removeB"))}</p>`, confirm: t("int.m.remove"), danger: true }))
        return void act(() => commands.intelRemoveMemory(id), t("int.m.removed"));
      return;
    }
    const g = goals.find((x) => x.goal.id === id)?.goal;
    if (d.g === "done" && g) return void act(() => commands.intelUpdateGoal(id, goalInput(g, { done: !g.done })));
    if (d.g === "archive" && g) return void act(() => commands.intelUpdateGoal(id, goalInput(g, { archived: !g.archived })));
    if (d.g === "delete" && (await confirmDialog({ title: t("int.g.deleteT"), body: `<p>${esc(g?.title ?? "")}</p><p>${esc(t("int.g.deleteB"))}</p>`, confirm: t("int.g.delete"), danger: true })))
      return void act(() => commands.intelDeleteGoal(id));
  };
  const onChange = (e: Event) => {
    const el = e.target as HTMLInputElement;
    if (el.dataset.set) return void saveSettings({ [el.dataset.set]: el.checked } as Partial<Settings>);
    if (el.dataset.card) { const s = ov!.settings.homeCards.filter((c) => c !== el.dataset.card); return void saveSettings({ homeCards: el.checked ? [...s, el.dataset.card] : s }); }
    if (el.matches("[data-all]")) { matchAll = el.checked; return void load().then(() => view.querySelector<HTMLInputElement>("[data-all]")?.focus()); }
    if (el.dataset.proj !== undefined && el.matches("[data-proj]")) { projFilter = (el as unknown as HTMLSelectElement).value; return void load(); }
    if (el.dataset.ms) {
      const g = goals.find((x) => x.goal.id === el.dataset.ms)?.goal; if (!g) return;
      const ms = g.milestones.map((x, i) => (i === Number(el.dataset.i) ? { ...x, done: el.checked } : x));
      return void act(() => commands.intelUpdateGoal(g.id, goalInput(g, { milestones: ms })));
    }
  };
  let qTimer = 0;
  const onInput = (e: Event) => {
    const el = e.target as HTMLInputElement;
    if (el.matches("[data-q]")) { clearTimeout(qTimer); qTimer = window.setTimeout(() => { query = el.value; void load().then(() => { const q = view.querySelector<HTMLInputElement>("[data-q]"); if (q) { q.focus(); q.setSelectionRange(q.value.length, q.value.length); } }); }, 250); }
  };
  const onSubmit = (e: Event) => {
    const f = e.target as HTMLFormElement; e.preventDefault();
    const v = (n: string) => (f.elements.namedItem(n) as HTMLInputElement | null)?.value ?? "";
    const c = (n: string) => !!(f.elements.namedItem(n) as HTMLInputElement | null)?.checked;
    if (f.dataset.form === "new") return void act(async () => { await createMemory({ category: v("category") as IntCategory, content: v("content"), projectId: v("project") || null, sourceRef: null, pinned: false, assistantUse: c("assistant"), retention: v("retention") as IntRetention }); adding = false; }, t("int.m.saved"));
    if (f.dataset.form) { const id = f.dataset.form; return void act(async () => {
      const patch = { content: v("content"), category: v("category") as IntCategory, retention: v("retention") as IntRetention, assistantUse: c("assistant") };
      const m = mems.find((x) => x.memory.id === id)?.memory;
      if (m?.state === "suggested") await commands.intelApproveMemory(id, patch.content);
      else {
        try { await commands.intelUpdateMemory(id, patch, false); }
        catch (err) {
          const k = errKey(err); if (!(k in SENSITIVE)) throw err;
          if (!(await confirmDialog({ title: t("int.m.sensitiveT"), body: `<p>${esc(t("int.m.sensitiveB", { k: t(k) }))}</p>`, confirm: t("int.m.sensitiveOk"), danger: true }))) return;
          await commands.intelUpdateMemory(id, patch, true);
        }
      }
      editing = null; }, t("int.m.saved")); }
    if (f.dataset.step !== undefined) { const text = v("step").trim(); if (!text) return; return void act(() => createMemory({ category: "nextStep", content: text, projectId: f.dataset.step!, sourceRef: null, pinned: false, assistantUse: true, retention: "keep" }), t("int.m.saved")); }
    if (f.dataset.goal) {
      const kind = v("kind") as IntGoalKind;
      const ms = v("ms").split("\n").map((x) => x.trim()).filter(Boolean).slice(0, 20).map((title) => ({ title, done: false, doneAt: null }));
      return void act(async () => { await commands.intelCreateGoal({ kind, title: v("title"), projectId: v("project") || null, targetMinutes: kind === "weeklyFocus" ? Number(v("target")) : null, due: v("due") || null, milestones: ms, done: false, archived: false }); goalForm = false; }, t("int.m.saved"));
    }
    if (f.dataset.ctx !== undefined) { ctxQ = v("q"); void commands.intelPreviewContext(ctxQ, null).then((x) => { ctx = x; draw(); }, (err) => toast(t(errKey(err)))); return; }
    if (f.dataset.profile !== undefined) {
      const toMin = (s: string) => { const [h, m] = s.split(":").map(Number); return h * 60 + m; };
      const from = v("hFrom"), to = v("hTo");
      const fm = v("focusMinutes");
      return void act(() => commands.intelSetProfile({
        name: v("name") || null, language: v("language") || null, answerLength: v("answerLength") || null, notifications: v("notifications") || null,
        focusMinutes: fm ? Number(fm) : null, workAreas: list(v("workAreas")), devTools: list(v("devTools")), learningGoals: list(v("learningGoals")), personalGoals: list(v("personalGoals")),
        aiProviders: [...f.querySelectorAll<HTMLInputElement>('input[name="prov"]:checked')].map((x) => x.value),
        favoriteProjects: [...f.querySelectorAll<HTMLInputElement>('input[name="fav"]:checked')].map((x) => x.value),
        workHours: from && to ? { start: toMin(from), end: toMin(to), days: [1, 2, 3, 4, 5] } : null, defaultWorkspace: ov?.profile.defaultWorkspace ?? null,
      }), t("int.p.saved"));
    }
  };
  view.addEventListener("click", onClick); view.addEventListener("change", onChange); view.addEventListener("input", onInput); view.addEventListener("submit", onSubmit);
  const onFocus = () => { if (!busy && !document.hidden) void load(); };
  window.addEventListener("focus", onFocus);
  tabs(); void load();
  return {
    update(r: Route) {
      const v = (VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "overview";
      if (/^[A-Za-z0-9_-]{1,64}$/.test(r.params.sel ?? "")) { selId = r.params.sel; if (v === cur) draw(); }
      if (v !== cur) { cur = v; adding = false; editing = null; goalForm = false; body.innerHTML = ""; void load(); } },
    destroy() { dead = true; clearTimeout(qTimer); window.removeEventListener("focus", onFocus); view.removeEventListener("click", onClick); view.removeEventListener("change", onChange); view.removeEventListener("input", onInput); view.removeEventListener("submit", onSubmit); },
  };
}
