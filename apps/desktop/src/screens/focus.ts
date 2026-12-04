// Focus — Deep Work Space. The calmest screen in S: one large timer, one goal, minimal controls.
// The timer is the shared session in core/focus.ts (timestamp based), so Home, S Island, S Command,
// the Assistant and Timeline all see the same state. Atmospheres are CSS only (no canvas, no audio):
// sound is not part of this prototype and is labelled as such — nothing plays automatically.
import { isNative } from "../platform/native";
import "../core/i18n-native";
import "../core/i18n-fo";
import "../core/i18n-fs";
import "../styles/focus.css";
import { store } from "../core/store";
import { t, lang } from "../core/i18n";
import { esc, $ } from "../core/dom";
import type { Route } from "../core/router";
import * as focus from "../core/focus";
import { projects, byId } from "../data/projects";
import { syncHidden } from "../components/dock";
import { projectsState, onProjects } from "../projects/live";
import { workspacesState, onWorkspaces } from "../workspaces/live";
import { mountStudio } from "./focus-studio";

const PRESETS: focus.Preset[] = ["25/5", "50/10", "90/15", "free", "custom"];
const AMBIENT = ["silent", "space", "rain", "workspace"] as const;

export function mountFocus(view: HTMLElement, _route: Route) {
  const root = document.documentElement; let zen = false; let project = focus.focusState().project ?? (isNative ? "" : "s"); let workspace = "";
  view.innerHTML = `<div id="fo-main"></div>${isNative ? `<section class="fo-studio" id="fo-studio" aria-label="${esc(t("fs.plan"))}"></section>` : ""}`;
  const main = $("#fo-main", view) as HTMLElement;

  function render() {
    const s = focus.focusState(); const p = store.get().prefs.focus; const idle = s.status === "idle";
    const amb = p.ambient; root.dataset.focusScreen = "true"; root.dataset.focusRun = String(s.status === "running");
    const dash = 2 * Math.PI * 47; const prog = s.free ? (s.elapsed % 3600) / 3600 : s.progress;
    const todays = focus.sessions().filter((x) => x.start >= new Date().setHours(0, 0, 0, 0));
    const doneMin = Math.round(todays.reduce((a, x) => a + x.activeSec, 0) / 60);
    main.innerHTML = `<div class="fo" data-status="${esc(s.status)}" data-phase="${esc(s.phase)}" data-zen="${esc(zen)}">
      <div class="fo-atm fo-atm--${esc(amb)}" aria-hidden="true"><i></i><i></i><i></i></div>
      <h1 class="sr-only">${esc(t("nav.focus"))}</h1>
      <header class="fo-head"><p class="overline">${esc(t("fo.kicker"))} · <span>${esc(t(isNative ? "nat.local" : "app.prototype"))}</span></p>
        <div class="fo-head__r"><button type="button" class="btn btn--ghost btn--sm" data-zen aria-pressed="${esc(zen)}">${esc(t(zen ? "fo.zenOff" : "fo.zenOn"))}</button></div></header>
      <section class="fo-core" aria-label="${esc(t("fo.timer"))}">
        <p class="fo-phase">${esc(t(`fo.st.${s.status}`, { phase: t(`fo.ph.${s.phase}`) }))}</p>
        <div class="fo-dial"><svg viewBox="0 0 100 100" aria-hidden="true"><circle class="fo-track" cx="50" cy="50" r="47"/><circle class="fo-prog" cx="50" cy="50" r="47" style="stroke-dasharray:${dash};stroke-dashoffset:${dash * (1 - prog)}"/></svg>
          <p class="fo-time num" id="fo-time" role="timer" aria-live="off" aria-label="${esc(t(s.free ? "fo.elapsedLabel" : "fo.leftLabel"))}">${focus.fmt()}</p>
          <p class="fo-goal">${s.goal ? esc(s.goal) : `<span class="muted">${esc(t("fo.noGoal"))}</span>`}${s.project || !idle ? "" : ""}</p></div>
        <div class="fo-ctl">${controls(s)}</div>
        ${s.pauseReason === "suspend" && s.status === "paused" ? `<p class="fo-done">${esc(t("fo.suspended"))}</p>` : ""}
        <p class="sr-only" aria-live="polite" id="fo-live">${esc(t(`fo.st.${s.status}`, { phase: t(`fo.ph.${s.phase}`) }))}</p>
      </section>
      <section class="fo-setup" aria-label="${esc(t("fo.setup"))}" ${idle || s.status === "breakDone" ? "" : "data-locked"}>
        <div class="fo-row"><span class="fo-lbl" id="fo-preset-l">${esc(t("fo.preset"))}</span><div class="seg" role="radiogroup" aria-labelledby="fo-preset-l">${PRESETS.map((x) => `<button type="button" role="radio" data-preset="${esc(x)}" aria-checked="${p.preset === x}" ${idle || s.status === "breakDone" ? "" : "disabled"}>${esc(t(`fo.p.${x.replace("/", "_")}`))}</button>`).join("")}</div>
          ${p.preset === "custom" ? `<label class="fo-num"><span>${esc(t("fo.work"))}</span><input type="number" id="fo-cmin" min="5" max="180" value="${esc(p.customMin)}" ${idle ? "" : "disabled"}><span>${esc(t("fo.min"))}</span></label><label class="fo-num"><span>${esc(t("fo.break"))}</span><input type="number" id="fo-bmin" min="1" max="60" value="${esc(p.breakMin)}" ${idle ? "" : "disabled"}><span>${esc(t("fo.min"))}</span></label>` : ""}</div>
        <div class="fo-row"><label class="fo-lbl" for="fo-goal">${esc(t("fo.goal"))}</label><input class="fo-goalin" id="fo-goal" maxlength="120" value="${esc(s.status === "idle" ? p.goal : s.goal)}" placeholder="${esc(t("fo.goalPh"))}">
          <label class="field fo-proj"><span class="sr-only">${esc(t("tl.project"))}</span><select id="fo-proj" aria-label="${esc(t("tl.project"))}" ${isNative && !idle ? "disabled" : ""}>${projOptions()}</select></label>${isNative ? `<label class="field fo-proj"><span class="sr-only">${esc(t("nav.workspaces"))}</span><select id="fo-ws" aria-label="${esc(t("nav.workspaces"))}" ${idle ? "" : "disabled"}><option value="">${esc(t("nav.workspaces"))} —</option>${workspacesState().list.map((w) => `<option value="${esc(w.id)}" ${w.id === workspace ? "selected" : ""}>${esc(w.name)}</option>`).join("")}</select></label>` : ""}</div>
        <div class="fo-row"><span class="fo-lbl" id="fo-amb-l">${esc(t("fo.ambient"))}</span><div class="seg" role="radiogroup" aria-labelledby="fo-amb-l">${AMBIENT.map((x) => `<button type="button" role="radio" data-amb="${esc(x)}" aria-checked="${amb === x}">${esc(t(`fo.a.${x}`))}</button>`).join("")}</div>
          <span class="fo-sound" data-tip="${esc(t("fo.soundTip"))}" tabindex="0"><svg class="i" aria-hidden="true"><use href="#i-info"/></svg>${esc(t("fo.sound"))}</span></div>
        <div class="fo-row"><label class="chk"><input type="checkbox" id="fo-hidedock" ${p.hideDock ? "checked" : ""}>${esc(t("fo.hideDock"))}</label>
          <a class="linkbtn fo-today" href="#/timeline/day">${esc(t("fo.today", { n: todays.length, m: doneMin }))}</a></div>
      </section></div>`;
    syncHidden();
  }
  function projOptions() {
    if (!isNative) return projects.map((x) => `<option value="${esc(x.id)}" ${x.id === project ? "selected" : ""}>${esc(x.name)}</option>`).join("");
    return `<option value="">${esc(t("tl.project"))} —</option>` + projectsState().projects.filter((x) => !x.hidden && !x.archived).map((x) => `<option value="${esc(x.id)}" ${x.id === project ? "selected" : ""}>${esc(x.name)}</option>`).join("");
  }
  function controls(s: ReturnType<typeof focus.focusState>) {
    const b = (act: string, label: string, primary = false) => `<button type="button" class="btn ${primary ? "btn--primary" : ""} btn--lg" data-f="${esc(act)}">${esc(t(label))}</button>`;
    if (s.status === "idle") return b("start", "fo.start", true);
    if (isNative) {
      const ext = (m: number) => `<button type="button" class="btn btn--lg" data-f="extend" data-m="${m}">${esc(t("fo.extend", { m }))}</button>`;
      if (s.phase === "break") return s.status === "breakDone" ? b("new", "fo.newSession", true) : b("end", "fo.skipBreak", true);
      if (s.status === "running") return b("pause", "fo.pause", true) + b("complete", "fo.complete") + (s.free ? "" : ext(5)) + b("end", "fo.end");
      if (s.status === "paused") return b("resume", "fo.resume", true) + b("complete", "fo.complete") + b("end", "fo.end");
      if (s.status === "workDone") return `<p class="fo-done">${esc(t("fo.doneWork", { m: Math.round(s.elapsed / 60) }))}</p>` + b("break", "fo.startBreak", true) + ext(10) + b("new", "fo.skipBreak");
    }
    if (s.status === "running") return b("pause", "fo.pause", true) + b("end", s.phase === "break" ? "fo.skipBreak" : "fo.end") + b("reset", "fo.reset");
    if (s.status === "paused") return b("resume", "fo.resume", true) + b("end", s.phase === "break" ? "fo.skipBreak" : "fo.end") + b("reset", "fo.reset");
    if (s.status === "workDone") return `<p class="fo-done">${esc(t("fo.doneWork", { m: Math.round(s.elapsed / 60) }))}</p>` + b("break", "fo.startBreak", true) + b("new", "fo.skipBreak");
    return `<p class="fo-done">${esc(t("fo.doneBreak"))}</p>` + b("new", "fo.newSession", true);
  }
  // per-second update touches only the time text and the ring (no full render)
  function tick() {
    const s = focus.focusState(); const tm = $("#fo-time", view); const fo = $(".fo", view) as HTMLElement | null;
    if (!fo || fo.dataset.status !== s.status || fo.dataset.phase !== s.phase) return render();
    if (tm) tm.textContent = focus.fmt();
    const c = $(".fo-prog", view) as SVGCircleElement | null; if (c) { const dash = 2 * Math.PI * 47; const prog = s.free ? (s.elapsed % 3600) / 3600 : s.progress; c.style.strokeDashoffset = String(dash * (1 - prog)); }
  }
  const onClick = (e: Event) => {
    const b = (e.target as Element).closest("[data-f],[data-preset],[data-amb],[data-zen]") as HTMLElement | null; if (!b) return;
    const goal = ($("#fo-goal", view) as HTMLInputElement | null)?.value.trim() ?? "";
    if (b.dataset.preset) { store.setPrefs({ focus: { ...store.get().prefs.focus, preset: b.dataset.preset as focus.Preset } }); render(); ($(`[data-preset="${b.dataset.preset}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (b.dataset.amb) { store.setPrefs({ focus: { ...store.get().prefs.focus, ambient: b.dataset.amb as (typeof AMBIENT)[number] } }); render(); ($(`[data-amb="${b.dataset.amb}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (b.hasAttribute("data-zen")) { zen = !zen; root.dataset.zen = String(zen); render(); ($("[data-zen]", view) as HTMLElement | null)?.focus(); return; }
    const a = b.dataset.f;
    if (a === "start") { store.setPrefs({ focus: { ...store.get().prefs.focus, goal } }); focus.start({ goal, project: project || undefined, workspace: workspace || undefined }); }
    else if (a === "complete") focus.complete(); else if (a === "extend") focus.extend(+(b.dataset.m ?? 5));
    else if (a === "pause") focus.pause(); else if (a === "resume") focus.resume();
    else if (a === "end") focus.end(); else if (a === "reset") focus.reset();
    else if (a === "break") focus.startBreak(); else if (a === "new") focus.reset();
    requestAnimationFrame(() => ($(".fo-ctl .btn--primary, .fo-ctl .btn", view) as HTMLElement | null)?.focus());
  };
  const onChange = (e: Event) => {
    const tg = e.target as HTMLInputElement;
    const pf = store.get().prefs.focus;
    if (tg.id === "fo-cmin") store.setPrefs({ focus: { ...pf, customMin: Math.min(180, Math.max(5, Math.round(+tg.value || 40))) } });
    else if (tg.id === "fo-bmin") store.setPrefs({ focus: { ...pf, breakMin: Math.min(60, Math.max(1, Math.round(+tg.value || 8))) } });
    else if (tg.id === "fo-hidedock") { store.setPrefs({ focus: { ...pf, hideDock: tg.checked } }); syncHidden(); }
    else if (tg.id === "fo-ws") workspace = tg.value;
    else if (tg.id === "fo-proj") { project = tg.value; if (focus.focusState().status !== "idle") focus.setGoal(focus.focusState().goal, project); }
    else if (tg.id === "fo-goal") { if (focus.focusState().status === "idle") store.setPrefs({ focus: { ...pf, goal: tg.value.trim().slice(0, 120) } }); else focus.setGoal(tg.value.trim(), project); }
    if (tg.id === "fo-cmin" || tg.id === "fo-bmin") { const id = tg.id; render(); ($(`#${CSS.escape(String(id))}`, view) as HTMLElement | null)?.focus(); }
  };
  const onKey = (e: KeyboardEvent) => { if (e.key === "Escape" && zen) { zen = false; root.dataset.zen = "false"; render(); } };
  view.addEventListener("click", onClick); view.addEventListener("change", onChange); view.addEventListener("keydown", onKey);
  const offF = focus.onFocus(tick);
  const offS = store.subscribe((_s, ch) => { if (ch.includes("lang")) { render(); studio?.render(); } });
  render();
  const studio = isNative ? mountStudio($("#fo-studio", view) as HTMLElement, { project: () => project || undefined, workspace: () => workspace || undefined }) : null;
  const offP = isNative ? onProjects(() => { if (focus.focusState().status === "idle") render(); }) : () => {};
  const offW = isNative ? onWorkspaces(() => { if (focus.focusState().status === "idle") render(); }) : () => {};
  void byId; void lang;
  return { destroy() { studio?.destroy(); offP(); offW(); view.removeEventListener("click", onClick); view.removeEventListener("change", onChange); view.removeEventListener("keydown", onKey); offF(); offS(); delete root.dataset.focusScreen; delete root.dataset.focusRun; root.dataset.zen = "false"; syncHidden(); } };
}
