import { store, type IslandScenario } from "../core/store";
import { isNative } from "../platform/native";
import { islandWarning } from "../system/glance";
import { t, fmtNum } from "../core/i18n";
import { $, esc } from "../core/dom";
import { flipSize } from "../core/motion";
import * as focus from "../core/focus";
import { live } from "../core/live";
import { router } from "../core/router";
import { logoSvg, toast } from "./ui";
import { onProjects } from "../projects/live";
import { islandProjectContext } from "../projects/adapters";
import { onAi, aiState, isOpen, providerName } from "../ai/live";
import { onWorkspaces, workspacesState, running as wsRunning, cancelRun } from "../workspaces/live";
import { onAssistant, assistantStatus } from "../assistant/live";

/** Native: the workspace activation S runs (or ran last in this session) — real progress, no demo text. */
function wsRun() { return isNative ? workspacesState().run : null; }
const FINAL = new Set(["done", "launched", "adjusted", "skipped", "failed", "cancelled"]);

const SCN: IslandScenario[] = ["idle", "workspace", "focus", "ai", "background", "warning", "automation"];
const GLYPH: Record<IslandScenario, string> = { idle: "", workspace: "workspaces", focus: "", ai: "ai", background: "storage", warning: "warning", automation: "automations" };
// Settings › S Island › content types: a disabled type falls back to the idle capsule
function allowed(s: IslandScenario) { const p = store.get().prefs.island; return s === "ai" ? p.ai : s === "focus" ? p.focus : s === "automation" ? p.automations : s === "warning" || s === "background" ? p.system : true; }
const eff = () => { const s = store.get().island; return allowed(s) ? s : "idle"; };
let el: HTMLElement; let open = false;
// demo background task: advances 1 step/second while the scenario is visible; stops at 100.
let bg = 0; let bgTimer = 0;
function syncBg() {
  clearInterval(bgTimer);
  if (store.get().island === "background" && bg < 100) bgTimer = window.setInterval(() => { if (document.hidden) return; bg = Math.min(100, bg + 4); render(); if (bg >= 100) clearInterval(bgTimer); }, 1000);
}

function value(s: IslandScenario) {
  if (s === "focus") return focus.fmt();
  if (s === "background") return t("isl.background.v", { p: fmtNum(bg) });
  if (s === "automation") { const r = live.run(); return r ? (r.status === "running" ? (r.total ? t("isl.automation.v", { s: r.step, n: r.total }) : t("au.rs.running")) : r.status === "blocked" && !r.total ? t("au.cmd.waiting") : t(`au.rs.${r.status}`)) : t("isl.automation.idle"); }
  // native: the warning capsule reads the shared telemetry state (real alerts only; Phase 13 builds the real Island)
  if (s === "warning" && isNative) return islandWarning()?.v ?? t("sys.h.none");
  // native: the project the user last opened from S (shared project context); prototype keeps its demo text
  if (s === "workspace" && isNative) {
    const r = wsRun();
    if (r) return wsRunning(r) ? t("isl.ws.running", { name: r.workspaceName, done: r.steps.filter((x) => FINAL.has(x.status)).length, n: r.steps.length }) : t("isl.ws.done", { name: r.workspaceName, state: t(`wl.st.${r.state}`) });
    const c = islandProjectContext(); if (c) return c.name;
  }
  // native: observed AI sessions only (hook events); subscribes the first time this capsule is shown
  if (s === "ai" && isNative) {
    if (!offAi) offAi = onAi(() => { if (eff() === "ai") render(); });
    const ss = (aiState().overview?.sessions ?? []).filter(isOpen).sort((a, b) => (b.lastEvent ?? 0) - (a.lastEvent ?? 0));
    const w = ss.find((x) => x.state === "waitingForUser") ?? ss.find((x) => x.state === "working") ?? ss[0];
    return w ? t(`ail.isl.${w.state === "waitingForUser" ? "waiting" : "state"}`, { p: providerName(w.provider), s: t(`ail.st.${w.state}`) }) : t("ail.home.none");
  }
  return t(`isl.${s}.v`);
}
let offAi: (() => void) | null = null;

function render() {
  const s = eff();
  el.dataset.scn = s; el.dataset.open = String(open); el.dataset.asst = String(isNative && (assistantStatus()?.pendingApprovals ?? 0) > 0);
  const glyph = s === "idle" ? `<span class="island__glyph">${logoSvg("logo-glyph")}</span>` : s === "focus" ? `<span class="live-dot" aria-hidden="true"></span>` : `<span class="island__glyph"><svg class="i" aria-hidden="true"><use href="#i-${GLYPH[s]}"/></svg></span>`;
  const acts: Record<IslandScenario, string> = {
    idle: "",
    workspace: (wsRunning(wsRun()) ? `<button type="button" class="btn btn--sm" data-act="wsCancel">${esc(t("wl.cancel"))}</button>` : "")
      + (wsRun() ? `<button type="button" class="btn btn--sm" data-act="wsOpen">${esc(t("isl.open"))}</button>` : isNative && islandProjectContext() ? `<button type="button" class="btn btn--sm" data-act="proj">${esc(t("isl.open"))}</button>` : `<button type="button" class="btn btn--sm" data-act="ws">${esc(t("isl.open"))}</button>`),
    focus: `<button type="button" class="btn btn--sm btn--primary" data-act="focus">${esc(t(focusLabel()))}</button><button type="button" class="btn btn--sm" data-act="openFocus">${esc(t("isl.open"))}</button>`,
    automation: live.run() ? `<button type="button" class="btn btn--sm" data-act="openAuto">${esc(t("isl.open"))}</button>` : "",
    ai: `<button type="button" class="btn btn--sm" data-act="proto">${esc(t("isl.open"))}</button>`,
    background: `<button type="button" class="btn btn--sm" data-act="cancel" ${bg >= 100 ? "disabled" : ""}>${esc(t("isl.cancel"))}</button>`,
    warning: `<button type="button" class="btn btn--sm" data-act="proto">${esc(t("isl.review"))}</button>`,
  };
  el.innerHTML = `<button type="button" class="island__cap" aria-expanded="${open}" aria-controls="island-body" aria-label="${esc(t("isl.label"))}: ${esc(t(`isl.${s}`))} — ${esc(value(s))}. ${esc(t(open ? "isl.collapse" : "isl.expand"))}">
      ${glyph}<span class="island__k">${esc(t(`isl.${s}`))}</span><span class="island__v">${esc(value(s))}</span></button>
    ${isNative && (assistantStatus()?.pendingApprovals ?? 0) > 0 ? `<button type="button" class="island__asst" data-act="asst" aria-label="${esc(t("isl.asst", { n: assistantStatus()!.pendingApprovals }))}"><svg class="i" aria-hidden="true"><use href="#i-assistant"/></svg>${esc(String(assistantStatus()!.pendingApprovals))}</button>` : ""}
    ${s === "background" ? `<div class="island__prog" aria-hidden="true"><i style="--p:${bg}%"></i></div>` : ""}
    ${s === "workspace" && wsRunning(wsRun()) ? `<div class="island__prog" aria-hidden="true"><i style="--p:${Math.round((100 * wsRun()!.steps.filter((x) => FINAL.has(x.status)).length) / Math.max(1, wsRun()!.steps.length))}%"></i></div>` : ""}
    <div class="island__body" id="island-body" ${open ? "" : "hidden"}>
      <p>${esc(s === "workspace" && wsRun() ? t("wl.progress") : t(`isl.${s}.d`))}${s === "workspace" && wsRun() ? "" : ` <span class="muted">· ${esc(t("isl.demo"))}</span>`}</p>
      ${s === "workspace" && wsRun() ? `<ul class="island__steps">${wsRun()!.steps.map((x) => `<li data-ss="${esc(x.status)}">${esc(x.label)} · ${esc(t(`wl.ss.st.${x.status}`))}</li>`).join("")}</ul>` : ""}
      <div class="island__acts">${acts[s]}</div>
      <div class="island__scn" role="radiogroup" aria-label="${esc(t("isl.scenario"))}"><p class="overline">${esc(t("isl.scenario"))} · ${esc(t("isl.demo"))}</p>
        ${SCN.map((x) => `<button type="button" class="chip" role="radio" aria-checked="${x === s}" aria-pressed="${x === s}" data-scn="${x}">${esc(t(`isl.${x}`))}</button>`).join("")}</div>
    </div>`;
}

const focusLabel = () => { const f = focus.focusState(); return f.status === "running" ? "home.focus.pause" : f.status === "paused" ? "home.focus.resume" : "home.focus.start"; };
export function toggleIsland(force?: boolean) {
  const done = flipSize(el, "gentle");
  open = force ?? !open; render(); done();
  if (open) ($(".island__scn [aria-checked='true']", el) as HTMLElement | null)?.focus(); else ($(".island__cap", el) as HTMLElement | null)?.focus();
}

export function mountIsland() {
  el = document.createElement("section"); el.className = "island"; el.id = "island"; el.setAttribute("aria-label", "S Island");
  document.body.append(el);
  if (isNative) onProjects(() => { if (store.get().island === "workspace") render(); });
  // Phase 11: pending Assistant approval cards (count only; the cards themselves live in the Assistant)
  if (isNative) { let last = -1; onAssistant((a) => { const n = a?.pendingApprovals ?? 0; if (n !== last) { last = n; render(); } }); }
  // a confirmed activation brings the workspace capsule forward once (when the user allows that content type)
  let shownRun = 0;
  if (isNative) onWorkspaces((w) => {
    const r = w.run;
    if (r && wsRunning(r) && r.run !== shownRun) { shownRun = r.run; if (store.get().island !== "workspace") { store.set({ island: "workspace" }); return; } }
    if (store.get().island === "workspace") render();
  });
  el.addEventListener("click", (e) => {
    const b = (e.target as Element).closest("button") as HTMLElement | null; if (!b) return;
    if (b.classList.contains("island__cap")) return toggleIsland();
    if (b.dataset.scn) { const done = flipSize(el, "gentle"); store.set({ island: b.dataset.scn as IslandScenario }); if (b.dataset.scn === "background") bg = 0; done(); requestAnimationFrame(() => ($(`[data-scn="${b.dataset.scn}"]`, el) as HTMLElement | null)?.focus()); return; }
    const a = b.dataset.act;
    if (a === "focus") { const f = focus.focusState(); if (f.status === "running") focus.pause(); else if (f.status === "paused") focus.resume(); else { focus.reset(); focus.start(); } }
    else if (a === "openFocus") router.go("#/focus");
    else if (a === "openAuto") router.go("#/automations");
    else if (a === "cancel") { clearInterval(bgTimer); store.set({ island: "idle" }); toast(t("cmd.protoToast", { label: t("isl.background") })); }
    else if (a === "ws") location.hash = "#/workspaces";
    else if (a === "wsCancel") void cancelRun();
    else if (a === "wsOpen") { const r = wsRun(); const w = r && workspacesState().list.find((x) => x.id === r.workspaceId); router.go(w ? `#/workspaces/${w.category}/${w.id}` : "#/workspaces"); }
    else if (a === "proj") { const c = islandProjectContext(); if (c) router.go(`#/projects/${encodeURIComponent(c.id)}`); }
    else if (a === "asst") router.go("#/assistant");
    else if (a === "proto") toast(t("cmd.protoToast", { label: t(`isl.${store.get().island}`) }));
  });
  el.addEventListener("keydown", (e) => { if (e.key === "Escape" && open) { e.preventDefault(); toggleIsland(false); } });
  store.subscribe((_s, ch) => { if (ch.includes("island") || ch.includes("lang") || ch.includes("prefs")) { syncBg(); render(); } });
  // shared Focus session → the island follows it (same state as the Focus screen and Home)
  let lastStatus = focus.focusState().status;
  focus.onFocus(() => {
    const st = focus.focusState().status;
    if (st !== lastStatus && st === "running" && lastStatus === "idle" && store.get().prefs.island.focus && store.get().island !== "focus") { lastStatus = st; store.set({ island: "focus" }); return; }
    const changed = st !== lastStatus; lastStatus = st;
    if (eff() === "focus") { const v = el.querySelector(".island__v"); if (v && !open && !changed) v.textContent = focus.fmt(); else render(); }
  });
  let lastRun = live.run()?.id;
  live.subscribe(() => { const r = live.run(); if (r && r.id !== lastRun && store.get().prefs.island.automations && store.get().island !== "automation") { lastRun = r.id; store.set({ island: "automation" }); return; } lastRun = r?.id; if (eff() === "automation") render(); });
  el.addEventListener("pointerenter", () => { if (store.get().prefs.island.expand === "hover" && !open) toggleIsland(true); });
  el.addEventListener("pointerleave", () => { if (store.get().prefs.island.expand === "hover" && open && !el.contains(document.activeElement)) { const done = flipSize(el, "gentle"); open = false; render(); done(); } });
  syncBg(); render();
}
