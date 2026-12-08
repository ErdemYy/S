// Phase 18 — Living Home cards (native only). Drawn from Personal Intelligence on Home load only (no polling), in the
// order the user chose; each card can be hidden (Personal Intelligence › Preferences shows / reorders them). Nothing is
// shown when the engine is off or a card has no real data — no demo content.
import "../core/i18n-int";
import "../styles/intelligence.css";
import { commands, type IntBriefing_Serialize as Briefing, type IntSettings as Settings } from "../ipc/bindings";
import { t } from "../core/i18n";
import { esc } from "../core/dom";

let inflight: Promise<[Settings, Briefing] | null> | null = null;

async function data(): Promise<[Settings, Briefing] | null> {
  const ov = await commands.intelGetOverview().catch(() => null);
  if (!ov?.settings.enabled || !ov.settings.homeCards.length) return null;
  const b = await commands.intelGetBriefing().catch(() => null);
  return b ? [ov.settings, b] : null;
}

function card(id: string, b: Briefing): string {
  const wrap = (title: string, inner: string, href: string) => `<article class="hi-card" data-card="${id}"><h3><a href="${href}">${esc(title)}</a></h3>${inner}<button type="button" class="hi-hide" data-hide="${id}" aria-label="${esc(t("int.home.hide"))}" title="${esc(t("int.home.hide"))}">×</button></article>`;
  const li = (xs: string[]) => `<ul>${xs.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>`;
  switch (id) {
    case "briefing": {
      const open = b.priorities.filter((p) => p.state === "planned");
      if (!open.length && !b.aiAwaiting.length) return "";
      return wrap(t("int.home.briefing"), li([...open.slice(0, 3).map((p) => p.title), ...(b.aiAwaiting.length ? [t("int.rec.aiApprove", { title: b.aiAwaiting[0].title })] : [])]), "#/intelligence/briefing");
    }
    case "resume": return b.projects.length ? wrap(t("int.home.resume"), li(b.projects.slice(0, 3).map((c) => c.projectName + " · " + (c.plan[0]?.text ?? t(`int.c.st.${c.status}`)))), "#/intelligence/continuity") : "";
    case "goals": return b.goals.length ? wrap(t("int.home.goals"), li(b.goals.slice(0, 3).map((g) => g.goal.title + (g.percent != null ? ` · ${g.percent} %` : ""))), "#/intelligence/goals") : "";
    case "suggestions": return b.next.length ? wrap(t("int.home.suggestions"), li(b.next.slice(0, 2).map((r) => t(r.kind, r.params))), "#/intelligence/suggestions") : "";
    case "focus": return b.focusMinutesToday != null ? wrap(t("int.home.focus"), `<p>${esc(t("int.b.focusToday", { m: b.focusMinutesToday }))}${b.focusGoalMinutes ? ` · ${esc(t("int.b.focusGoal", { m: b.focusGoalMinutes }))}` : ""}</p>`, "#/focus") : "";
    case "ai": return b.aiPending.length || b.aiAwaiting.length ? wrap(t("int.home.ai"), `<p>${esc(t("int.b.awaiting"))}: ${b.aiAwaiting.length} · ${esc(t("int.b.running"))}: ${b.aiPending.length}</p>`, "#/ai/tasks") : "";
    default: return "";
  }
}

/** Paint the Home card area; returns nothing (the element is replaced on every Home render). */
export function paintHomeIntel(el: HTMLElement) {
  inflight ??= data().finally(() => setTimeout(() => (inflight = null), 0));
  void inflight.then((r) => {
    if (!el.isConnected) return;
    if (!r) { el.hidden = true; el.innerHTML = ""; return; }
    const [s, b] = r;
    const html = s.homeCards.map((id) => card(id, b)).join("");
    el.hidden = !html;
    el.innerHTML = html ? `${html}<p class="hi-foot"><a class="linkbtn" href="#/intelligence/profile">${esc(t("int.home.manage"))}</a></p>` : "";
    el.onclick = (e) => {
      const id = (e.target as Element).closest<HTMLElement>("[data-hide]")?.dataset.hide; if (!id) return;
      void commands.intelSetSettings({ ...s, homeCards: s.homeCards.filter((c) => c !== id) }).then(() => paintHomeIntel(el), () => {});
    };
  });
}
