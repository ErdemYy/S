// Settings › Privacy › Activity & Focus (Phase 10, native). Everything here talks to S's activity engine:
// - The optional app observer is OFF by default. Turning it on is two-step: S shows exactly what is and is never
//   recorded (plan + single-use token), the user confirms, then S executes. Turning it off is one step and stops
//   observation immediately.
// - Clearing history is two-step as well: the preview shows exact row counts; nothing outside S is touched.
// - Retention and the default daily goal are plain settings (validated in Rust).
import "../core/i18n-fs";
import "../core/i18n-actpriv";
import { commands, type Settings_Serialize as Settings, type ActClearScope } from "../ipc/bindings";
import { t, lang } from "../core/i18n";
import { esc } from "../core/dom";
import { confirmDialog } from "../components/intel";
import { toast } from "../components/ui";

const RETENTION = [30, 90, 180, 365];
const SCOPES: ActClearScope[] = ["all", "focus", "events", "apps", "uptime"];
const err = (e: unknown) => { const k = (e as { messageKey?: string } | null)?.messageKey; return t(typeof k === "string" && /^errors\.[a-zA-Z_.]+$/.test(k) ? k : "errors.activity.db"); };
const n = (v: number) => v.toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB");

export async function fillActivity(el: HTMLElement) {
  let s: Settings;
  try { s = await commands.activityGetSettings(); } catch (e) { el.removeAttribute("aria-busy"); el.textContent = err(e); return; }
  const row = (title: string, desc: string, ctl: string) => `<div class="set-group__row"><div class="se-txt"><b>${esc(title)}</b>${desc ? `<span>${esc(desc)}</span>` : ""}</div><div class="se-ctl">${ctl}</div></div>`;
  const draw = () => {
    const c = s.counts;
    el.removeAttribute("aria-busy");
    el.innerHTML = row(t("ap.observer"), t(s.appObserver === "unsupported" ? "ap.observer.unsupported" : "ap.observer.d"),
      `<input class="switch" type="checkbox" id="ap-obs" data-ap="observer" ${s.appTracking ? "checked" : ""} ${s.appObserver === "unsupported" && !s.appTracking ? "disabled" : ""} aria-label="${esc(t("ap.observer"))}">`) +
      `<p class="se-note" role="status">${esc(t(s.appTracking ? "ap.state.on" : "ap.state.off"))}</p>` +
      row(t("ap.retention"), t("ap.retention.d"), `<select id="ap-ret" data-ap="retention" aria-label="${esc(t("ap.retention"))}">${[...new Set([...RETENTION, s.retentionDays])].sort((a, b) => a - b).map((d) => `<option value="${d}" ${d === s.retentionDays ? "selected" : ""}>${esc(t("ap.days", { n: d }))}</option>`).join("")}</select>`) +
      row(t("ap.goal"), t("ap.goal.d"), `<label class="fo-num"><input type="number" id="ap-goal" data-ap="goal" min="0" max="960" step="5" value="${s.dailyGoalMin}"><span>${esc(t("fo.min"))}</span></label>`) +
      `<p class="se-note">${esc(t("ap.stored", { e: n(c.events), f: n(c.focusSessions), a: n(c.appIntervals), u: n(c.uptime), p: n(c.plans) }))}${s.oldest ? ` ${esc(t("ap.oldest", { d: new Date(s.oldest).toLocaleDateString(lang() === "tr" ? "tr-TR" : "en-GB") }))}` : ""}</p>` +
      row(t("ap.clear"), t("ap.clear.d"), `<select id="ap-scope" aria-label="${esc(t("ap.clearScope"))}">${SCOPES.map((x) => `<option value="${x}">${esc(t(`ap.scope.${x}`))}</option>`).join("")}</select> <button type="button" class="btn btn--sm btn--danger" data-ap="clear">${esc(t("ap.clearBtn"))}</button>`) +
      `<p class="se-note">${esc(t("ap.never"))}</p>`;
  };
  draw();
  const reload = async () => { try { s = await commands.activityGetSettings(); } catch { /* keep */ } draw(); };
  el.addEventListener("change", async (e) => {
    const tg = e.target as HTMLInputElement; const k = tg.dataset.ap;
    if (k === "observer") {
      if (!tg.checked) { try { s = await commands.activitySetSettings({ appTracking: false }); toast(t("ap.offDone")); } catch (x) { toast(err(x)); } return draw(); }
      tg.checked = false; // stays off until S has the user's confirmation
      try {
        const plan = await commands.activityPlanAppTracking();
        if (!plan.supported) { toast(t("ap.observer.unsupported")); return; }
        const list = (xs: string[]) => `<ul>${xs.map((x) => `<li>${esc(t(/^act\.[cn]\.[a-zA-Z]+$/.test(x) ? x : "ap.unknown"))}</li>`).join("")}</ul>`;
        const ok = await confirmDialog({ title: t("ap.consentTitle"), body: `<p>${esc(t("ap.consentLede"))}</p><p><b>${esc(t("ap.collects"))}</b></p>${list(plan.collects)}<p><b>${esc(t("ap.neverTitle"))}</b></p>${list(plan.never)}<p>${esc(t("ap.consentRevoke"))}</p>`, confirm: t("ap.consentOk") });
        if (!ok) return;
        s = await commands.activityExecuteAppTracking(plan.token); toast(t("ap.onDone"));
      } catch (x) { toast(err(x)); }
      return draw();
    }
    if (k === "retention" || k === "goal") {
      const v = Math.round(+tg.value || 0);
      try { s = await commands.activitySetSettings(k === "retention" ? { retentionDays: v } : { dailyGoalMin: v }); toast(t("se.applied")); } catch (x) { toast(err(x)); }
      return draw();
    }
  });
  el.addEventListener("click", async (e) => {
    const b = (e.target as Element).closest("[data-ap='clear']"); if (!b) return;
    const scope = (el.querySelector("#ap-scope") as HTMLSelectElement).value as ActClearScope;
    try {
      const plan = await commands.activityPlanClear({ scope });
      const c = plan.counts; const total = c.events + c.focusSessions + c.appIntervals + c.uptime + c.plans;
      if (!total) { toast(t("ap.nothing")); return; }
      const ok = await confirmDialog({ title: t("ap.clearTitle"), body: `<p>${esc(t("ap.clearLede", { s: t(`ap.scope.${scope}`) }))}</p><p>${esc(t("ap.stored", { e: n(c.events), f: n(c.focusSessions), a: n(c.appIntervals), u: n(c.uptime), p: n(c.plans) }))}</p><p>${esc(t("ap.clearKeep"))}</p>`, confirm: t("ap.clearBtn"), danger: true });
      if (!ok) return;
      const done = await commands.activityExecuteClear(plan.token);
      toast(t("ap.cleared", { n: n(done.events + done.focusSessions + done.appIntervals + done.uptime + done.plans) }));
    } catch (x) { toast(err(x)); }
    void reload();
  });
}
