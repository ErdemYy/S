// Activation / restore plan dialog (Phase 05). Shows exactly what S will do — reuse, launch, choose a window,
// skip (with the reason) and where each window goes — and returns the user's confirmation. The plan itself stays
// in Rust; the dialog only sends the token, picks among the plan's own candidate windows, and ticks AI CLI steps.
// All text is escaped (esc); nothing from a window (titles are never read) or an app is placed as markup.
import type { ActivationPlan, Confirmation, PlanStep } from "../ipc/bindings";
import { t } from "../core/i18n";
import { esc, $$ } from "../core/dom";
import { animate } from "../core/motion";
import { router } from "../core/router";

const ACTION_ICON: Record<PlanStep["action"], string> = { reuse: "ok", launch: "plus", choose: "list", skip: "minus" };

function slotText(s: PlanStep) {
  if (!s.slot) return "";
  const { target, monitor, matched, maximized } = s.slot;
  const where = t("wl.plan.monitor", { n: monitor + 1 });
  const size = maximized ? t("wl.plan.max") : `${target.w}×${target.h} px · ${target.x}, ${target.y}`;
  return `<span class="wplan__slot">${esc(where)} · ${esc(size)}${matched !== "exact" ? ` · <i class="wplan__warn">${esc(t(`wl.match.${matched}`))}</i>` : ""}</span>`;
}

function stepRow(s: PlanStep) {
  const cands = s.action === "choose"
    ? `<label class="wplan__pick"><span>${esc(t("wl.plan.pick"))}</span><select data-choice="${s.idx}"><option value="">${esc(t("wl.plan.pickNone"))}</option>${s.candidates.map((c, i) => `<option value="${esc(c.token)}">${esc(t("wl.plan.cand", { n: i + 1, w: c.frame.w, h: c.frame.h, m: c.monitor != null ? c.monitor + 1 : "?" }))}${c.state !== "normal" ? ` · ${esc(t(`wl.win.${c.state}`))}` : ""}</option>`).join("")}</select></label>`
    : "";
  const ai = s.ai && s.action === "launch"
    ? `<label class="wplan__ai"><input type="checkbox" data-ai="${s.idx}"> <span>${esc(t("wl.plan.ai"))}</span></label>`
    : "";
  return `<li class="wplan__step" data-action="${s.action}">
    <svg class="i" aria-hidden="true"><use href="#i-${ACTION_ICON[s.action]}"/></svg>
    <div><b>${esc(s.label)}</b> <span class="wplan__act">${esc(t(`wl.act.${s.action}`))}${s.withProject ? ` · ${esc(t("wl.plan.withProject"))}` : ""}</span>
      ${slotText(s)}${s.note ? `<span class="wplan__note">${esc(t(s.note))}</span>` : ""}${cands}${ai}</div></li>`;
}

export function planDialog(plan: ActivationPlan): Promise<Confirmation | null> {
  return new Promise((resolve) => {
    const back = document.activeElement as HTMLElement | null;
    const scrim = document.createElement("div"); scrim.className = "dlg-scrim";
    const runnable = plan.steps.some((s) => s.action !== "skip");
    const proj = plan.project ? `<p class="wplan__proj">${esc(t("wl.plan.project"))}: <b>${esc(plan.project.name ?? t("wl.proj.missing"))}</b>${plan.project.available ? "" : ` · <i class="wplan__warn">${esc(t("wl.proj.unavailable"))}</i>`}</p>` : "";
    scrim.innerHTML = `<div class="dlg dlg--wide wplan" role="dialog" aria-modal="true" aria-labelledby="wplan-t" aria-describedby="wplan-d">
      <h2 id="wplan-t">${esc(t(plan.kind === "activate" ? "wl.plan.title" : "wl.plan.titleRestore", { name: plan.workspaceName }))}</h2>
      <p id="wplan-d" class="dlg__b">${esc(t(plan.kind === "activate" ? "wl.plan.lede" : "wl.plan.ledeRestore"))}</p>${proj}
      ${plan.warnings.map((w) => `<p class="wplan__warnline">${esc(t(w))}</p>`).join("")}
      <ol class="wplan__steps">${plan.steps.map(stepRow).join("")}</ol>
      <p class="dlg__note">${esc(t("wl.plan.never"))}${plan.focus.start ? ` ${esc(t("wl.plan.focus", { n: plan.focus.minutes }))}` : ""}</p>
      <div class="dlg__acts"><button type="button" class="btn" data-r="0">${esc(t("cmd.risk.cancel"))}</button><button type="button" class="btn btn--primary" data-r="1" ${runnable ? "" : "disabled"}>${esc(t(plan.kind === "activate" ? "wl.plan.go" : "wl.plan.goRestore"))}</button></div></div>`;
    document.body.append(scrim);
    const focusables = () => $$<HTMLElement>("button:not([disabled]), select, input", scrim);
    scrim.querySelector<HTMLElement>('[data-r="0"]')?.focus(); // Cancel (safe default)
    animate(scrim.firstElementChild!, [{ opacity: 0, transform: "translateY(8px) scale(.98)" }, { opacity: 1, transform: "none" }], "smooth");
    // the plan expires in Rust; close the dialog with it so a stale plan is never confirmed
    const expiry = window.setTimeout(() => done(false), Math.max(5000, plan.expiresInMs - 2000));
    let off: () => void = () => {};
    const done = (ok: boolean) => {
      clearTimeout(expiry); off(); scrim.remove(); if (document.contains(back)) back?.focus?.();
      if (!ok) return resolve(null);
      const choices = $$<HTMLSelectElement>("select[data-choice]", scrim).map((s) => ({ idx: Number(s.dataset.choice), window: s.value || null }));
      const approvedAi = $$<HTMLInputElement>("input[data-ai]", scrim).filter((i) => i.checked).map((i) => Number(i.dataset.ai));
      resolve({ token: plan.token, choices, approvedAi });
    };
    off = router.onChange(() => done(false));
    scrim.addEventListener("click", (e) => { const b = (e.target as Element).closest("[data-r]") as HTMLButtonElement | null; if (b && !b.disabled) done(b.dataset.r === "1"); else if (e.target === scrim) done(false); });
    scrim.addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); done(false); }
      if (e.key === "Tab") { const f = focusables(); const i = f.indexOf(document.activeElement as HTMLElement); e.preventDefault(); f[(i + (e.shiftKey ? f.length - 1 : 1)) % f.length]?.focus(); }
    });
  });
}
