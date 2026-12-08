// Phase 19 — the unified Center (ADR-0029): Activity · Approvals · Privacy · Work plans. Native only.
// It only shows: every decision happens on the owning screen, where that engine re-validates its own single-use plan
// (no tokens reach this screen, no bulk approve). Nothing polls: each view loads on open, on tab change, on the
// refresh button and when the shared context (core/context.ts) reports a change while the screen is visible.
// Every href comes from Rust (`valid_href`) and is re-checked here before it becomes a link; labels are i18n keys
// or escaped record names — never content.
import "../core/i18n-uni";
import "../core/i18n-tlv";
import "../core/i18n-asl";
import "../styles/settings.css";
import "../styles/center.css";
import {
  commands,
  type UniActivityPage_Serialize as ActivityPage, type UniApprovals_Serialize as Approvals,
  type UniPrivacy_Serialize as PrivacyState, type UniContext_Serialize as Ctx, type Workspace_Serialize as Workspace,
} from "../ipc/bindings";
import { t, hasKey } from "../core/i18n";
import { esc } from "../core/dom";
import { toast } from "../components/ui";
import { isNative } from "../platform/native";
import { onContext } from "../core/context";
import type { Route } from "../core/router";

const VIEWS = ["activity", "approvals", "privacy", "plans"] as const;
type View = (typeof VIEWS)[number];
const CATS = ["ai", "automation", "focus", "control", "knowledge", "storage", "project", "workspace", "voice", "approval", "personal", "system"] as const;
const PRIVACY = ["memory", "knowledge", "appObservation", "timeline", "aiSharing", "aiResults", "microphone", "voiceTranscripts", "remote", "notifications", "audit"] as const;
const DAYS = 7;

/** Only typed in-app routes become links (same rule as Rust `valid_href`). */
export const safeRoute = (r: string | null | undefined) => (r && /^#\/[A-Za-z0-9/_:-]{0,160}$/.test(r) ? r : null);
/** A key the engine sent: translated when it is one of ours, otherwise a neutral fallback (never raw text). */
const tk = (k: string | null | undefined, fallback: string) => (k && /^[a-zA-Z]+(\.[A-Za-z0-9_]+)+$/.test(k) && hasKey(k) ? t(k) : t(fallback));
const when = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(document.documentElement.lang === "tr" ? "tr-TR" : "en-GB", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" }) : "—");

export function mountCenter(view: HTMLElement, route: Route) {
  let cur: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "activity";
  let cat = ""; let dead = false; let loading = true; let failed = false;
  let act: ActivityPage | null = null; let aps: Approvals | null = null; let priv: PrivacyState[] = []; let ctx: Ctx | null = null; let wss: Workspace[] = [];

  view.innerHTML = `<section class="uni" aria-busy="true"><header class="in-head"><p class="overline">${esc(t("uni.kicker"))}</p><h1 class="uni-h1"></h1>
    <p class="in-head__sub">${esc(t("uni.sub"))}</p><div class="in-head__tools"><button type="button" class="btn btn--sm" data-a="refresh">${esc(t("uni.refresh"))}</button></div></header>
    <nav class="in-tabs uni-tabs" aria-label="${esc(t("nav.center"))}"></nav><div class="uni-body" tabindex="-1" aria-live="polite"></div></section>`;
  const root = view.querySelector<HTMLElement>(".uni")!; const body = view.querySelector<HTMLElement>(".uni-body")!;

  if (!isNative) { body.innerHTML = `<p class="uni-empty">${esc(t("uni.desktopOnly"))}</p>`; root.setAttribute("aria-busy", "false"); return { destroy() {} }; }

  async function load(v: View = cur) {
    loading = true; failed = false; draw();
    try {
      if (v === "activity") act = await commands.unifiedListActivity(cat || null, DAYS, 200);
      if (v === "approvals") aps = await commands.unifiedListApprovals();
      if (v === "privacy") priv = await commands.unifiedGetPrivacy();
      if (v === "plans") wss = (await commands.workspacesList().catch(() => [] as Workspace[])).filter((w) => !w.archived);
    } catch { failed = true; }
    loading = false;
    if (!dead) draw();
  }

  function draw() {
    root.setAttribute("aria-busy", loading ? "true" : "false");
    view.querySelector(".uni-h1")!.textContent = t(`uni.${{ activity: "act", approvals: "ap", privacy: "pv", plans: "pl" }[cur]}.title`);
    const badge = (v: View) => (v === "approvals" && ctx?.approvals ? ` <span class="uni-count">${ctx.approvals}</span>` : v === "activity" && ctx?.unread ? ` <span class="uni-count">${ctx.unread}</span>` : "");
    view.querySelector(".uni-tabs")!.innerHTML = VIEWS.map((v) => `<a href="#/center/${v}" class="in-tab" ${v === cur ? 'aria-current="page"' : ""}>${esc(t(`uni.v.${v}`))}${badge(v)}</a>`).join("");
    if (failed) { body.innerHTML = `<div class="uni-off"><p>${esc(t("uni.error"))}</p><button type="button" class="btn btn--sm" data-a="refresh">${esc(t("uni.retry"))}</button></div>`; return; }
    if (loading && !hasData()) { body.innerHTML = `<p class="uni-empty">${esc(t("uni.loading"))}</p>`; return; }
    body.innerHTML = cur === "activity" ? activity() : cur === "approvals" ? approvals() : cur === "privacy" ? privacy() : plans();
  }
  const hasData = () => (cur === "activity" ? !!act : cur === "approvals" ? !!aps : cur === "privacy" ? priv.length > 0 : true);

  // ── Activity ──
  function activity() {
    if (!act) return "";
    const chips = [["", t("uni.act.all")] as const, ...CATS.map((c) => [c, t(`uni.cat.${c}`)] as const)]
      .map(([c, l]) => `<button type="button" class="chip" role="tab" data-cat="${c}" aria-selected="${c === cat}">${esc(l)}</button>`).join("");
    const rows = act.items.map((i) => {
      const href = safeRoute(i.href);
      const label = i.category === "system" && i.event === "uni.ev.alert" ? tk("uni.alert." + i.subject, "uni.ev.alert") : tk(i.event, `uni.cat.${CATS.includes(i.category as never) ? i.category : "system"}`);
      const subj = i.category === "system" ? "" : i.subject;
      const inner = `<span class="uni-row__k">${esc(label)}${subj ? ` <span class="uni-row__s">· ${esc(subj)}</span>` : ""}</span>
        <span class="uni-row__m">${esc(t(`uni.cat.${CATS.includes(i.category as never) ? i.category : "system"}`))}${i.state ? ` · ${esc(tk(`tlv.st.${i.state}`, "uni.open"))}` : ""}${i.count > 1 ? ` · ${esc(t("uni.act.times", { n: i.count }))}` : ""}</span>
        <time class="uni-row__t">${esc(when(i.at))}</time>${i.unread ? `<span class="uni-new">${esc(t("uni.act.new"))}</span>` : ""}`;
      return `<li class="uni-row${i.unread ? " uni-row--unread" : ""}">${href ? `<a href="${esc(href)}">${inner}</a>` : `<div>${inner}</div>`}</li>`;
    }).join("");
    return `<p class="uni-lede">${esc(t("uni.act.lede", { d: DAYS }))}</p>
      <div class="uni-tools"><div class="int-chips uni-chips" role="tablist">${chips}</div>
      ${act.unread ? `<span class="uni-meta">${esc(t("uni.act.unread", { n: act.unread }))}</span><button type="button" class="btn btn--sm" data-a="seen">${esc(t("uni.act.markRead"))}</button>` : ""}</div>
      ${rows ? `<ul class="uni-list">${rows}</ul>` : `<p class="uni-empty">${esc(t(cat ? "uni.act.emptyCat" : "uni.act.empty"))}</p>`}
      <p class="uni-note">${esc(t("uni.act.notRecorded"))}</p>
      <p class="uni-note">${esc(t("uni.act.quiet"))} <a href="#/settings/island">${esc(t("uni.act.quietLink"))}</a></p>`;
  }

  // ── Approvals (index only; decisions on the owning screen) ──
  function approvals() {
    if (!aps) return "";
    const now = Date.now();
    const items = aps.items.map((a) => {
      const href = safeRoute(a.href);
      const expired = a.expiresAt != null && a.expiresAt <= now;
      const risk = ["low", "medium", "high", "critical"].includes(a.risk) ? a.risk : "high";
      return `<li class="uni-ap uni-ap--${risk}"><div class="uni-ap__head"><span class="uni-ap__src">${esc(tk(`uni.src.${a.source}`, "uni.v.approvals"))}</span>
          <span class="int-badge${risk === "high" || risk === "critical" ? " int-badge--warn" : ""}">${esc(t("uni.ap.risk"))}: ${esc(t(`uni.risk.${risk}`))}</span>${expired ? `<span class="int-badge int-badge--off">${esc(t("uni.ap.expired"))}</span>` : ""}</div>
        <dl class="uni-dl"><dt>${esc(t("uni.ap.purpose"))}</dt><dd>${esc(tk(a.purpose, "uni.ap.decide"))}</dd>
          ${a.target ? `<dt>${esc(t("uni.ap.target"))}</dt><dd>${esc(a.target)}</dd>` : ""}
          <dt>${esc(t("uni.ap.scope"))}</dt><dd>${esc(tk(a.scope, "uni.ap.scope"))}</dd>
          <dt>${esc(t("uni.ap.expires"))}</dt><dd>${a.expiresAt ? esc(when(a.expiresAt)) : esc(t("uni.ap.noExpiry"))}</dd>
          <dt>${esc(t("uni.ap.effect"))}</dt><dd>${esc(tk(a.effect, "uni.ap.effect"))}</dd></dl>
        ${href && !expired ? `<a class="btn btn--sm" href="${esc(href)}">${esc(t("uni.ap.decide"))}</a>` : ""}</li>`;
    }).join("");
    const srcs = aps.sources.map((s) => `<li><span>${esc(tk(`uni.src.${s.source}`, "uni.ap.sources"))}</span><span class="uni-meta">${esc(tk(`uni.ap.mode.${s.mode}`, "uni.st.unavailable"))}${s.mode === "queued" ? ` · ${s.pending}` : ""}</span></li>`).join("");
    return `<p class="uni-lede">${esc(t("uni.ap.lede"))}</p>
      ${items ? `<ul class="uni-aps">${items}</ul>` : `<p class="uni-empty">${esc(t("uni.ap.empty"))}</p>`}
      <h2 class="int-sub">${esc(t("uni.ap.sources"))}</h2><ul class="uni-srcs">${srcs}</ul>`;
  }

  // ── Privacy ──
  function privacy() {
    const by = new Map(priv.map((p) => [p.id, p]));
    const cards = PRIVACY.map((id) => {
      const p = by.get(id);
      const st = p && ["on", "off", "partial", "locked", "unavailable"].includes(p.state) ? p.state : "unavailable";
      const href = safeRoute(p?.href);
      const facts = [
        p?.count != null ? t("uni.pv.records", { n: p.count }) : "",
        p?.retentionDays != null ? `${t("uni.pv.retention")}: ${t("uni.pv.days", { n: p.retentionDays })}` : "",
      ].filter(Boolean).join(" · ");
      return `<li class="uni-pv"><div class="uni-ap__head"><h3>${esc(t(`uni.pv.${id}.t`))}</h3><span class="uni-st uni-st--${st}">${esc(t(`uni.st.${st}`))}</span></div>
        ${facts ? `<p class="uni-meta">${esc(facts)}</p>` : ""}
        <dl class="uni-dl"><dt>${esc(t("uni.pv.collected"))}</dt><dd>${esc(t(`uni.pv.${id}.c`))}</dd><dt>${esc(t("uni.pv.source"))}</dt><dd>${esc(t(`uni.pv.${id}.s`))}</dd>
          <dt>${esc(t("uni.pv.purpose"))}</dt><dd>${esc(t(`uni.pv.${id}.p`))}</dd><dt>${esc(t("uni.pv.remove"))}</dt><dd>${esc(t(`uni.pv.${id}.r`))}</dd></dl>
        ${href ? `<a class="btn btn--sm" href="${esc(href)}">${esc(t("uni.pv.manage"))}</a>` : ""}</li>`;
    }).join("");
    return `<p class="uni-lede">${esc(t("uni.pv.lede"))}</p><ul class="uni-pvs">${cards}</ul><p class="uni-note">${esc(t("uni.pv.note"))}</p>`;
  }

  // ── Work plans: drafts that only open the screen of each step; nothing runs from here ──
  function plans() {
    const p = ctx?.activeProject ?? null;
    const proj = p ? `#/projects/${encodeURIComponent(p.id)}` : "#/projects";
    const gamingWs = wss.filter((w) => w.category === "gaming");
    const step = (key: string, href: string | null, meta = "", needs = false) => {
      const h = safeRoute(href);
      return `<li class="uni-step"><span class="uni-step__k">${esc(t(key))}</span>${meta ? `<span class="uni-meta">${esc(meta)}</span>` : ""}${needs ? `<span class="int-badge">${esc(t("uni.pl.needs"))}</span>` : ""}
        ${h ? `<a class="btn btn--sm" href="${esc(h)}">${esc(t("uni.pl.open"))}</a>` : `<span class="uni-meta">${esc(t("uni.pl.unavailable"))}</span>`}</li>`;
    };
    const plan = (id: string, steps: string) => `<li class="uni-plan"><div class="uni-ap__head"><h3>${esc(t(`uni.pl.${id}.t`))}</h3><span class="int-badge">${esc(t("uni.pl.draft"))}</span></div>
      <p class="uni-meta">${esc(t(`uni.pl.${id}.d`))}</p><ol class="uni-steps">${steps}</ol></li>`;
    const projWs = p ? wss.filter((w) => w.project?.id === p.id) : wss;
    return `<p class="uni-lede">${esc(t("uni.pl.lede"))}</p><ul class="uni-plans">
      ${plan("dev", step("uni.st.project", proj, p ? p.name : t("uni.pl.pick")) + step("uni.st.resume", p ? `#/projects/${encodeURIComponent(p.id)}/overview` : "#/intelligence/continuity")
        + step("uni.st.workspace", "#/workspaces", t("uni.pl.ws", { n: projWs.length })) + step("uni.st.apps", "#/workspaces", "", true)
        + step("uni.st.focus", "#/focus") + step("uni.st.aiTasks", "#/ai/tasks", t("uni.pl.tasks", { n: ctx?.aiTasks.length ?? 0 }))) }
      ${plan("review", step("uni.st.task", "#/ai/review", t("uni.pl.tasks", { n: ctx?.aiReview ?? 0 })) + step("uni.st.result", "#/ai/review")
        + step("uni.st.newReview", "#/ai/tasks", "", true) + step("uni.st.perm", "#/center/privacy"))}
      ${plan("study", step("uni.st.goal", "#/intelligence/goals", t("uni.pl.goals", { n: ctx?.personal.goalsOpen ?? 0 }))
        + step("uni.st.sources", "#/knowledge", ctx?.knowledgeSources != null ? t("uni.pl.sources", { n: ctx.knowledgeSources }) : "") + step("uni.st.focus", "#/focus") + step("uni.st.notes", "#/knowledge"))}
      ${plan("daily", step("uni.st.focusSum", "#/focus") + step("uni.st.aiDone", "#/ai/review") + step("uni.st.open", "#/intelligence/continuity")
        + step("uni.st.goals", "#/intelligence/goals") + step("uni.st.next", "#/intelligence/briefing"))}
      ${plan("gaming", step("uni.st.gamingWs", gamingWs.length ? "#/workspaces/gaming" : null, gamingWs.length ? t("uni.pl.ws", { n: gamingWs.length }) : t("uni.pl.noGaming"), true)
        + step("uni.st.audio", "#/control") + step("uni.st.ctlProfile", "#/control", ctx?.controlProfile ?? "") + step("uni.st.notify", "#/settings/island"))}
    </ul>`;
  }

  view.addEventListener("click", async (e) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>("[data-a],[data-cat]");
    if (!el) return;
    if (el.dataset.cat !== undefined) { cat = el.dataset.cat; act = null; await load("activity"); body.querySelector<HTMLElement>(`[data-cat="${cat}"]`)?.focus(); return; }
    if (el.dataset.a === "refresh") { await load(); return; }
    if (el.dataset.a === "seen" && act) {
      const until = act.items.reduce((m, i) => Math.max(m, i.at ?? 0), 0) || Date.now();
      try { await commands.unifiedMarkActivitySeen(until); } catch { toast(t("uni.error")); }
      await load("activity");
    }
  });

  // the shared context keeps tab badges / plan facts current; the open view reloads only when something it shows changed
  let lastSig = "";
  const offCtx = onContext((c) => {
    ctx = c;
    const sig = `${c?.approvals}|${c?.unread}|${c?.aiReview}|${c?.aiRunning}`;
    const changed = lastSig !== "" && sig !== lastSig; lastSig = sig;
    if (dead) return;
    if (changed && (cur === "activity" || cur === "approvals")) void load(); else if (!loading) draw();
  });
  void load();

  return {
    update(r: Route) {
      const v = (VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "activity";
      if (v !== cur) { cur = v; void load(); body.focus({ preventScroll: true }); }
    },
    destroy() { dead = true; offCtx(); },
  };
}
