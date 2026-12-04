// Focus Studio (Phase 10, native only): today's goal, the day's plan and the day's sessions — all from S's native
// Focus engine. Figures are observed work time (interval union, computed in Rust); nothing is estimated or scored.
// Renders into its own section under the timer; reloads when the Focus state changes, not every second.
import "../core/i18n-fs";
import { commands, type Plan_Serialize as Plan, type BucketSummary_Serialize as Sum, type Mode } from "../ipc/bindings";
import { t, lang } from "../core/i18n";
import { esc, $ } from "../core/dom";
import * as focus from "../core/focus";
import { toast } from "../components/ui";

const MODES: Mode[] = ["pomodoro", "deep", "extended", "open"];
const PRESET: Record<Mode, focus.Preset> = { pomodoro: "25/5", deep: "50/10", extended: "90/15", open: "free", custom: "custom" };
export const dayKey = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const hm = (ms: number) => new Date(ms).toLocaleTimeString(lang() === "tr" ? "tr-TR" : "en-GB", { hour: "2-digit", minute: "2-digit" });
const mins = (ms: number | null | undefined) => Math.floor((ms ?? 0) / 60_000);
function errText(e: unknown) { const k = (e as { messageKey?: string } | null)?.messageKey; return t(typeof k === "string" && /^errors\.[a-zA-Z_.]+$/.test(k) ? k : "errors.activity.db"); }

export function mountStudio(host: HTMLElement, opts: { project: () => string | undefined; workspace: () => string | undefined }) {
  let plans: Plan[] = []; let sum: Sum | null = null; let failed = false; let key = "";
  const day = () => dayKey();
  async function load() {
    const d0 = new Date().setHours(0, 0, 0, 0); const d1 = new Date(d0).setDate(new Date(d0).getDate() + 1); // 23/25 h on DST days
    try {
      const [p, s] = await Promise.all([commands.focusListPlans(day()), commands.activityGetSummary({ buckets: [{ from: d0, to: d1, day: day() }] })]);
      plans = p; sum = s[0] ?? null; failed = false;
    } catch { failed = true; }
    render();
  }
  function render() {
    const ses = focus.sessions().slice().reverse();
    const goal = sum?.goalMin ?? 0; const done = mins(sum?.focusMs);
    const pct = goal ? Math.min(100, Math.round((done / goal) * 100)) : 0;
    host.innerHTML = failed ? `<p class="muted">${esc(t("fs.unavailable"))}</p>` : `
      <div class="fs-col">
        <h2 class="fs-h">${esc(t("fs.goal"))}</h2>
        <p class="fs-goal num"><b>${done}</b> / ${goal ? `${goal} ${esc(t("fo.min"))}` : esc(t("fs.noGoal"))}</p>
        ${goal ? `<div class="fs-meter" role="meter" aria-valuemin="0" aria-valuemax="${goal}" aria-valuenow="${Math.min(done, goal)}" aria-label="${esc(t("fs.goal"))}"><i style="width:${pct}%"></i></div>` : ""}
        <p class="muted fs-note">${esc(t("fs.goalNote"))}</p>
        <label class="fo-num"><span>${esc(t("fs.goalSet"))}</span><input type="number" id="fs-goal" min="0" max="960" step="5" value="${goal}"><span>${esc(t("fo.min"))}</span></label>
      </div>
      <div class="fs-col">
        <h2 class="fs-h">${esc(t("fs.plan"))} <span class="muted num">${sum?.plansDone ?? 0}/${sum?.plansTotal ?? 0}</span></h2>
        ${plans.length ? `<ul class="fs-list">${plans.map((p) => `<li data-state="${esc(p.state)}"><span class="fs-t">${esc(p.title)}</span><span class="muted num">${p.plannedMin} ${esc(t("fo.min"))} · ${esc(t(`fs.m.${p.mode}`))}</span>
          <span class="fs-acts">${p.state === "planned" ? `<button type="button" class="btn btn--sm" data-pstart="${esc(p.id)}">${esc(t("fo.start"))}</button><button type="button" class="btn btn--ghost btn--sm" data-pdone="${esc(p.id)}">${esc(t("fs.done"))}</button>` : `<span class="muted">${esc(t(`fs.ps.${p.state}`))}</span>`}
          <button type="button" class="btn btn--ghost btn--sm" data-pdel="${esc(p.id)}" aria-label="${esc(t("fs.delete"))}: ${esc(p.title)}">×</button></span></li>`).join("")}</ul>` : `<p class="muted">${esc(t("fs.planEmpty"))}</p>`}
        <form class="fs-add" id="fs-add"><input id="fs-ptitle" maxlength="80" required placeholder="${esc(t("fs.planPh"))}" aria-label="${esc(t("fs.planPh"))}">
          <select id="fs-pmode" aria-label="${esc(t("fo.preset"))}">${MODES.map((m) => `<option value="${m}">${esc(t(`fs.m.${m}`))}</option>`).join("")}</select>
          <button type="submit" class="btn btn--sm">${esc(t("fs.add"))}</button></form>
      </div>
      <div class="fs-col">
        <h2 class="fs-h">${esc(t("fs.sessions"))}</h2>
        ${ses.length ? `<ul class="fs-list">${ses.map((s) => `<li><span class="num">${esc(hm(s.start))}–${esc(hm(s.end))}</span><span>${esc(t(`fo.p.${s.preset.replace("/", "_")}`))}${s.goal ? ` · ${esc(s.goal)}` : ""}</span>
          <span class="muted num">${Math.floor(s.activeSec / 60)} ${esc(t("fo.min"))} · ${esc(t(`fs.ss.${s.state ?? (s.completed ? "completed" : "cancelled")}`))}</span></li>`).join("")}</ul>` : `<p class="muted">${esc(t("fs.sessionsEmpty"))}</p>`}
        <a class="linkbtn" href="#/timeline/day">${esc(t("fs.toTimeline"))}</a>
      </div>`;
  }
  async function run(p: Promise<unknown>) { try { await p; } catch (e) { toast(errText(e)); } void load(); }
  const onClick = (e: Event) => {
    const b = (e.target as Element).closest("button") as HTMLElement | null; if (!b) return;
    if (b.dataset.pstart) {
      const p = plans.find((x) => x.id === b.dataset.pstart); if (!p) return;
      focus.start({ preset: PRESET[p.mode], goal: p.title, project: p.projectId ?? opts.project(), workspace: p.workspaceId ?? undefined, plan: p.id });
    } else if (b.dataset.pdone) void run(commands.focusSetPlanState(b.dataset.pdone, "done"));
    else if (b.dataset.pdel) void run(commands.focusDeletePlan(b.dataset.pdel));
  };
  const onSubmit = (e: Event) => {
    e.preventDefault();
    const title = ($("#fs-ptitle", host) as HTMLInputElement).value.trim(); if (!title) return;
    const mode = ($("#fs-pmode", host) as HTMLSelectElement).value as Mode;
    const plannedMin = mode === "pomodoro" ? 25 : mode === "deep" ? 50 : mode === "extended" ? 90 : 30;
    void run(commands.focusSavePlan({ day: day(), title, plannedMin, mode, projectId: opts.project() ?? null, workspaceId: opts.workspace() ?? null }))
      .then(() => ($("#fs-ptitle", host) as HTMLInputElement | null)?.focus());
  };
  const onChange = (e: Event) => {
    const tg = e.target as HTMLInputElement; if (tg.id !== "fs-goal") return;
    const v = Math.max(0, Math.min(960, Math.round(+tg.value || 0)));
    void run(commands.focusSetGoal(day(), v));
  };
  host.addEventListener("click", onClick); host.addEventListener("submit", onSubmit); host.addEventListener("change", onChange);
  const off = focus.onFocus(() => { const s = focus.focusState(); const k = `${s.status}|${s.phase}|${s.sessionId ?? ""}`; if (k !== key) { key = k; void load(); } });
  void load();
  return { destroy() { off(); host.removeEventListener("click", onClick); host.removeEventListener("submit", onSubmit); host.removeEventListener("change", onChange); }, render };
}
