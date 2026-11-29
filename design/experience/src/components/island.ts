import { store, type IslandScenario } from "../core/store";
import { t, fmtNum } from "../core/i18n";
import { $, esc } from "../core/dom";
import { flipSize } from "../core/motion";
import * as focus from "../core/focus";
import { logoSvg, toast } from "./ui";

const SCN: IslandScenario[] = ["idle", "workspace", "focus", "ai", "background", "warning"];
const GLYPH: Record<IslandScenario, string> = { idle: "", workspace: "workspaces", focus: "", ai: "ai", background: "storage", warning: "warning" };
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
  return t(`isl.${s}.v`);
}

function render() {
  const s = store.get().island;
  el.dataset.scn = s; el.dataset.open = String(open);
  const glyph = s === "idle" ? `<span class="island__glyph">${logoSvg("logo-glyph")}</span>` : s === "focus" ? `<span class="live-dot" aria-hidden="true"></span>` : `<span class="island__glyph"><svg class="i" aria-hidden="true"><use href="#i-${GLYPH[s]}"/></svg></span>`;
  const acts: Record<IslandScenario, string> = {
    idle: "",
    workspace: `<button type="button" class="btn btn--sm" data-act="ws">${esc(t("isl.open"))}</button>`,
    focus: `<button type="button" class="btn btn--sm btn--primary" data-act="focus">${esc(t(focus.focusState().running ? "home.focus.pause" : focus.focusState().left < focus.focusState().total ? "home.focus.resume" : "home.focus.start"))}</button><button type="button" class="btn btn--sm" data-act="reset">${esc(t("home.focus.reset"))}</button>`,
    ai: `<button type="button" class="btn btn--sm" data-act="proto">${esc(t("isl.open"))}</button>`,
    background: `<button type="button" class="btn btn--sm" data-act="cancel" ${bg >= 100 ? "disabled" : ""}>${esc(t("isl.cancel"))}</button>`,
    warning: `<button type="button" class="btn btn--sm" data-act="proto">${esc(t("isl.review"))}</button>`,
  };
  el.innerHTML = `<button type="button" class="island__cap" aria-expanded="${open}" aria-controls="island-body" aria-label="${esc(t("isl.label"))}: ${esc(t(`isl.${s}`))} — ${esc(value(s))}. ${esc(t(open ? "isl.collapse" : "isl.expand"))}">
      ${glyph}<span class="island__k">${esc(t(`isl.${s}`))}</span><span class="island__v">${esc(value(s))}</span></button>
    ${s === "background" ? `<div class="island__prog" aria-hidden="true"><i style="--p:${bg}%"></i></div>` : ""}
    <div class="island__body" id="island-body" ${open ? "" : "hidden"}>
      <p>${esc(t(`isl.${s}.d`))} <span class="muted">· ${esc(t("isl.demo"))}</span></p>
      <div class="island__acts">${acts[s]}</div>
      <div class="island__scn" role="radiogroup" aria-label="${esc(t("isl.scenario"))}"><p class="overline">${esc(t("isl.scenario"))} · ${esc(t("isl.demo"))}</p>
        ${SCN.map((x) => `<button type="button" class="chip" role="radio" aria-checked="${x === s}" aria-pressed="${x === s}" data-scn="${x}">${esc(t(`isl.${x}`))}</button>`).join("")}</div>
    </div>`;
}

export function toggleIsland(force?: boolean) {
  const done = flipSize(el, "gentle");
  open = force ?? !open; render(); done();
  if (open) ($(".island__scn [aria-checked='true']", el) as HTMLElement | null)?.focus(); else ($(".island__cap", el) as HTMLElement | null)?.focus();
}

export function mountIsland() {
  el = document.createElement("section"); el.className = "island"; el.id = "island"; el.setAttribute("aria-label", "S Island");
  document.body.append(el);
  el.addEventListener("click", (e) => {
    const b = (e.target as Element).closest("button") as HTMLElement | null; if (!b) return;
    if (b.classList.contains("island__cap")) return toggleIsland();
    if (b.dataset.scn) { const done = flipSize(el, "gentle"); store.set({ island: b.dataset.scn as IslandScenario }); if (b.dataset.scn === "background") bg = 0; done(); requestAnimationFrame(() => ($(`[data-scn="${b.dataset.scn}"]`, el) as HTMLElement | null)?.focus()); return; }
    const a = b.dataset.act;
    if (a === "focus") { const f = focus.focusState(); f.running ? focus.pause() : focus.start(); }
    else if (a === "reset") focus.reset();
    else if (a === "cancel") { clearInterval(bgTimer); store.set({ island: "idle" }); toast(t("cmd.protoToast", { label: t("isl.background") })); }
    else if (a === "ws") location.hash = "#/workspaces";
    else if (a === "proto") toast(t("cmd.protoToast", { label: t(`isl.${store.get().island}`) }));
  });
  el.addEventListener("keydown", (e) => { if (e.key === "Escape" && open) { e.preventDefault(); toggleIsland(false); } });
  store.subscribe((_s, ch) => { if (ch.includes("island") || ch.includes("lang")) { syncBg(); render(); } });
  focus.onFocus(() => { if (store.get().island === "focus") { const v = el.querySelector(".island__v"); if (v && !open) v.textContent = focus.fmt(); else render(); } });
  syncBg(); render();
}
