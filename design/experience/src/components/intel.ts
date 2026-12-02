// Shared building blocks for the Intelligence screens: availability values, demo load states,
// page header, view tabs and the confirmation dialog (two-step pattern, ADR-0006).
import { t, lang } from "../core/i18n";
import { esc, $$ } from "../core/dom";
import { oneOf } from "../core/safe";
import { animate } from "../core/motion";
import { router } from "../core/router";
import type { Av, L, LoadState } from "../data/world";

export const tl = (x: L) => x[lang()];

/** Availability value: never renders 0 for unknown (ADR-0007). */
export function av(v: Av<string>, opts: { bar?: number } = {}) {
  if (v.s === "available") return `<span class="avv">${esc(v.v)}</span>${opts.bar != null ? `<span class="meter" aria-hidden="true"><i style="--p:${Math.round(opts.bar * 100)}%"></i></span>` : ""}`;
  const icon = v.s === "unknown" ? "unknown" : v.s === "permission" ? "permission" : "warning";
  return `<span class="avv avv--${v.s}" data-tip="${esc(tl(v.why))}" tabindex="0"><svg class="i" aria-hidden="true"><use href="#i-${icon}"/></svg>${esc(t(`av.${v.s}`))}</span>`;
}

// ── demo load-state switcher (per screen, prototype only) ──
const loadStates: LoadState[] = ["available", "loading", "empty", "unknown", "unavailable", "error"];
/** DOM values (the demo <select>) are untrusted: only a known state passes, anything else is "available". */
export const asLoadState = (v: unknown): LoadState => oneOf(v, loadStates, "available");
export function stateSwitch(cur: LoadState) {
  return `<label class="demo-state"><span>${esc(t("in.demoState"))}</span><select data-demo-state aria-label="${esc(t("in.demoState"))}">${loadStates.map((s) => `<option value="${s}" ${s === cur ? "selected" : ""}>${esc(t(`ls.${s}`))}</option>`).join("")}</select></label>`;
}
/** Full-area placeholder for non-available load states. */
export function stateView(s: LoadState, what: string) {
  if (s === "loading") return `<div class="lstate" role="status" aria-busy="true"><div class="skel"><i></i><i></i><i></i><i></i></div><p>${esc(t("ls.loading.d", { what }))}</p></div>`;
  const icon = s === "empty" ? "info" : s === "unknown" ? "unknown" : s === "unavailable" ? "permission" : "error";
  return `<div class="lstate lstate--${esc(s)}" role="status"><svg class="i" aria-hidden="true"><use href="#i-${icon}"/></svg><h3>${esc(t(`ls.${s}`))}</h3><p>${esc(t(`ls.${s}.d`, { what }))}</p>${s === "error" ? `<button type="button" class="btn btn--sm" data-demo-retry>${esc(t("ls.retry"))}</button>` : ""}</div>`;
}

/** Screen header: editorial title + subtitle + demo chip + optional extra controls. */
export function pageHead(title: string, sub: string, extra = "", kicker = "") {
  return `<header class="in-head">${kicker ? `<p class="overline">${esc(kicker)}</p>` : ""}<h1>${esc(title)}</h1><p class="in-head__sub">${esc(sub)}</p>
    <div class="in-head__tools"><span class="proto-chip" data-tip="${esc(t("app.demoNote"))}" tabindex="0">${esc(t("app.demoData"))}</span>${extra}</div></header>`;
}

/** View tabs (links → routes, so the browser history and deep links work). */
export function viewTabs(base: string, views: string[], cur: string, label: string, ns: string) {
  return `<nav class="in-tabs" aria-label="${esc(label)}">${views.map((v) => `<a href="#/${base}/${v}" class="in-tab" ${v === cur ? 'aria-current="page"' : ""}>${esc(t(`${ns}.${v}`))}</a>`).join("")}</nav>`;
}

// ── confirmation dialog ──
export function confirmDialog(o: { title: string; body: string; confirm: string; danger?: boolean; detail?: string }): Promise<boolean> {
  return new Promise((resolve) => {
    const back = document.activeElement as HTMLElement | null;
    const scrim = document.createElement("div"); scrim.className = "dlg-scrim";
    scrim.innerHTML = `<div class="dlg" role="alertdialog" aria-modal="true" aria-labelledby="dlg-t" aria-describedby="dlg-b">
      <h2 id="dlg-t"><svg class="i" aria-hidden="true"><use href="#i-warning"/></svg>${esc(o.title)}</h2>
      <div id="dlg-b" class="dlg__b">${o.body}</div>${o.detail ? `<p class="dlg__note">${esc(o.detail)}</p>` : ""}
      <div class="dlg__acts"><button type="button" class="btn" data-r="0">${esc(t("cmd.risk.cancel"))}</button><button type="button" class="btn ${o.danger ? "btn--danger" : "btn--primary"}" data-r="1">${esc(o.confirm)}</button></div></div>`;
    document.body.append(scrim);
    const btns = $$<HTMLButtonElement>("button", scrim); btns[0].focus(); // safe default: Cancel
    animate(scrim.firstElementChild!, [{ opacity: 0, transform: "translateY(8px) scale(.98)" }, { opacity: 1, transform: "none" }], "smooth");
    // Phase 01C/D: navigating away (browser Back, deep link) cancels the dialog — it must never confirm on a screen that no longer exists
    let off: () => void = () => {};
    const done = (r: boolean) => { off(); scrim.remove(); if (document.contains(back)) back?.focus?.(); resolve(r); };
    off = (() => { const h = router.onChange(() => done(false)); return () => { h(); }; })();
    scrim.addEventListener("click", (e) => { const b = (e.target as Element).closest("[data-r]") as HTMLElement | null; if (b) done(b.dataset.r === "1"); else if (e.target === scrim) done(false); });
    scrim.addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); done(false); }
      if (e.key === "Tab") { const i = btns.indexOf(document.activeElement as HTMLButtonElement); e.preventDefault(); btns[(i + (e.shiftKey ? btns.length - 1 : 1)) % btns.length].focus(); }
    });
  });
}

export const gb = (mb: number, d = 1) => (mb / 1024).toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { minimumFractionDigits: d, maximumFractionDigits: d }) + " GB";
export const num = (n: number, d = 0) => n.toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { minimumFractionDigits: d, maximumFractionDigits: d });
