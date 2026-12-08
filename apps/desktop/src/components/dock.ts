import { store } from "../core/store";
import { t } from "../core/i18n";
import { router } from "../core/router";
import { $, $$, esc } from "../core/dom";
import { moduleOff } from "../core/modules";
import { animate } from "../core/motion";
import { logoSvg, openMenu, toast } from "./ui";

export interface Module { id: string; icon: string; label: () => string; route?: string; run?: () => void; kbd?: string }
let modules: Record<string, Module> = {};
export function registerModules(list: Module[]) { modules = Object.fromEntries(list.map((m) => [m.id, m])); }

const root = document.documentElement;
let dockEl: HTMLElement; let popEl: HTMLElement | null = null;

function activeId() {
  const r = router.current()?.name;
  return r === "project" ? "projects" : r ?? "home";
}

function items() {
  const { order, pinned } = store.get().dock;
  return order.filter((id) => pinned.includes(id) && modules[id] && !moduleOff(id));
}
/** Overflow: pinned items that do not fit (small windows, left dock) + unpinned navigation modules. */
let overflow: string[] = [];
function fit(ids: string[]) {
  const d = store.get().dock; const vertical = d.position === "left"; const slot = (d.compact ? 40 : 48) + 4;
  const avail = (vertical ? window.innerHeight - 48 : window.innerWidth - 64) / (parseFloat(getComputedStyle(root).getPropertyValue("--ui-scale")) || 1);
  const max = Math.max(4, Math.floor((avail - 3 * slot - 24) / slot));
  const unpinnedRoutes = d.order.filter((id) => modules[id]?.route && !d.pinned.includes(id) && !moduleOff(id));
  if (ids.length <= max) { overflow = unpinnedRoutes; return ids; }
  // keep the active module visible
  const act = activeId(); let shown = ids.slice(0, max);
  if (ids.includes(act) && !shown.includes(act)) shown = [...shown.slice(0, max - 1), act];
  overflow = [...ids.filter((id) => !shown.includes(id)), ...unpinnedRoutes];
  return shown;
}

export function renderDock() {
  const ids = fit(items()); const act = activeId();
  dockEl.innerHTML = `
    <button type="button" class="dock__logo" data-id="logo" data-tip="S · ${esc(t("nav.home"))}" aria-label="S — ${esc(t("nav.home"))}">${logoSvg("")}</button>
    <span class="dock__sep" aria-hidden="true"></span>
    ${ids.map((id) => { const m = modules[id]; return `<button type="button" class="dock__item" draggable="true" data-id="${esc(id)}" data-tip="${esc(m.label())}" ${m.kbd ? `data-kbd="${esc(m.kbd)}"` : ""} aria-label="${esc(m.label())}" ${act === id ? 'aria-current="page"' : ""}><svg class="i" aria-hidden="true"><use href="#i-${esc(m.icon)}"/></svg></button>`; }).join("")}
    ${overflow.length ? `<button type="button" class="dock__item${overflow.includes(act) ? " is-overflow-current" : ""}" data-id="more" data-tip="${esc(t("dock.more", { n: overflow.length }))}" aria-label="${esc(t("dock.more", { n: overflow.length }))}" aria-haspopup="menu"><svg class="i" aria-hidden="true"><use href="#i-more"/></svg></button>` : ""}
    <span class="dock__sep" aria-hidden="true"></span>
    <button type="button" class="dock__item" data-id="settings" data-tip="${esc(t("nav.settings"))}" aria-label="${esc(t("nav.settings"))}" aria-haspopup="dialog" aria-expanded="${!!popEl}"><svg class="i" aria-hidden="true"><use href="#i-settings"/></svg></button>`;
  const btns = $$<HTMLButtonElement>("button", dockEl);
  const cur = btns.find((b) => b.getAttribute("aria-current") === "page") ?? btns[0];
  btns.forEach((b) => (b.tabIndex = b === cur ? 0 : -1));
}

function move(id: string, delta: number) {
  const order = [...store.get().dock.order];
  const visible = items(); const vi = visible.indexOf(id); const target = visible[vi + delta];
  if (!target) return;
  const a = order.indexOf(id), b = order.indexOf(target);
  [order[a], order[b]] = [order[b], order[a]];
  store.set({ dock: { ...store.get().dock, order } });
  requestAnimationFrame(() => (dockEl.querySelector(`[data-id="${CSS.escape(String(id))}"]`) as HTMLElement | null)?.focus());
}
function togglePin(id: string) {
  const d = store.get().dock;
  const pinned = d.pinned.includes(id) ? d.pinned.filter((x) => x !== id) : [...d.pinned, id];
  if (!pinned.length) return;
  store.set({ dock: { ...d, pinned, order: d.order.includes(id) ? d.order : [...d.order, id] } });
}

function activate(id: string, btn: HTMLElement) {
  if (id === "logo") return router.go("#/home");
  if (id === "settings") return popEl ? closeSettings() : openSettings(btn);
  if (id === "more") { const r = btn.getBoundingClientRect(); const vertical = root.dataset.dock === "left";
    openMenu(overflow.map((x) => ({ label: modules[x].label(), icon: modules[x].icon, hint: modules[x].kbd, run: () => activate(x, btn) })), vertical ? { x: r.right + 10, y: r.top - 20 } : { x: r.left - 60, y: r.top - 46 * overflow.length - 16 }, btn); return; }
  const m = modules[id]; if (!m) return;
  if (m.route) router.go(m.route); else m.run?.();
}

export function mountDock() {
  dockEl = document.createElement("nav");
  dockEl.className = "dock"; dockEl.id = "dock"; dockEl.setAttribute("aria-label", "S Dock");
  document.body.append(dockEl);
  const reveal = document.createElement("div"); reveal.className = "dock-reveal"; reveal.setAttribute("aria-hidden", "true"); document.body.append(reveal);
  reveal.addEventListener("pointerenter", () => root.dataset.dockHidden = "false");
  dockEl.addEventListener("pointerleave", () => syncHidden());
  dockEl.addEventListener("focusin", () => (root.dataset.dockHidden = "false"));
  dockEl.addEventListener("focusout", (e) => { if (!dockEl.contains(e.relatedTarget as Node)) syncHidden(); });

  dockEl.addEventListener("click", (e) => { const b = (e.target as Element).closest("button") as HTMLElement | null; if (b) activate(b.dataset.id!, b); });
  dockEl.addEventListener("keydown", (e) => {
    const btns = $$<HTMLButtonElement>("button", dockEl);
    const i = btns.indexOf(document.activeElement as HTMLButtonElement); if (i < 0) return;
    const vertical = root.dataset.dock === "left";
    const next = vertical ? "ArrowDown" : "ArrowRight", prev = vertical ? "ArrowUp" : "ArrowLeft";
    const id = btns[i].dataset.id!;
    if (e.altKey && (e.key === next || e.key === prev) && modules[id]) { e.preventDefault(); move(id, e.key === next ? 1 : -1); return; }
    let n = -1;
    if (e.key === next) n = (i + 1) % btns.length; else if (e.key === prev) n = (i - 1 + btns.length) % btns.length;
    else if (e.key === "Home") n = 0; else if (e.key === "End") n = btns.length - 1;
    else if ((e.key === "F10" && e.shiftKey) || e.key === "ContextMenu") { e.preventDefault(); itemMenu(btns[i]); return; }
    if (n >= 0) { e.preventDefault(); btns.forEach((b) => (b.tabIndex = -1)); btns[n].tabIndex = 0; btns[n].focus(); }
  });
  dockEl.addEventListener("contextmenu", (e) => { const b = (e.target as Element).closest("button") as HTMLElement | null; if (b && modules[b.dataset.id!]) { e.preventDefault(); itemMenu(b, { x: e.clientX, y: e.clientY }); } });
  // drag & drop reorder
  let dragId = "";
  dockEl.addEventListener("dragstart", (e) => { const b = (e.target as Element).closest("[data-id]") as HTMLElement | null; dragId = b?.dataset.id ?? ""; e.dataTransfer?.setData("text/plain", dragId); });
  dockEl.addEventListener("dragover", (e) => { if (dragId) e.preventDefault(); });
  dockEl.addEventListener("drop", (e) => {
    e.preventDefault();
    const over = (e.target as Element).closest("[data-id]") as HTMLElement | null; const overId = over?.dataset.id;
    if (!dragId || !overId || dragId === overId || !modules[overId]) return;
    const order = store.get().dock.order.filter((x) => x !== dragId);
    order.splice(order.indexOf(overId), 0, dragId);
    store.set({ dock: { ...store.get().dock, order } }); dragId = "";
  });

  store.subscribe((s, ch) => { if (ch.includes("prefs")) syncHidden(); if (ch.includes("dock") || ch.includes("lang")) { applyDockAttrs(); renderDock(); if (popEl) renderSettings(); } else if (ch.includes("theme") || ch.includes("motion")) { if (popEl) renderSettings(); } if (ch.includes("homeState")) syncHidden(); void s; });
  router.onChange(() => { renderDock(); syncHidden(); });
  let rz = 0; window.addEventListener("resize", () => { clearTimeout(rz); rz = window.setTimeout(renderDock, 150); });
  applyDockAttrs(); renderDock();
}

function applyDockAttrs() {
  const d = store.get().dock;
  root.dataset.dock = d.position; root.dataset.dockCompact = String(d.compact);
  root.style.setProperty("--dock-h", d.position === "bottom" ? (d.compact ? "46px" : "60px") : "0px");
  root.style.setProperty("--dock-w", d.compact ? "46px" : "60px");
  syncHidden();
}
export function syncHidden() {
  const s = store.get(); const r = router.current()?.name;
  const want = (s.dock.autoHideInFocus && s.homeState === "focus" && r === "home")
    || (r === "focus" && s.prefs.focus.hideDock && root.dataset.focusRun === "true") || (r === "focus" && root.dataset.zen === "true") || s.prefs.dockAlwaysHide;
  const hide = want && !dockEl?.matches(":focus-within") && !popEl;
  root.dataset.dockHidden = String(hide);
}

function itemMenu(btn: HTMLElement, at?: { x: number; y: number }) {
  const id = btn.dataset.id!; const vertical = root.dataset.dock === "left";
  const r = btn.getBoundingClientRect();
  openMenu([
    { label: t("dock.unpin"), icon: "minus", run: () => togglePin(id) },
    { label: t(vertical ? "dock.moveUp" : "dock.moveLeft"), icon: "chev-left", hint: "Alt+" + (vertical ? "↑" : "←"), run: () => move(id, -1) },
    { label: t(vertical ? "dock.moveDown" : "dock.moveRight"), icon: "chev-right", hint: "Alt+" + (vertical ? "↓" : "→"), run: () => move(id, 1) },
    { label: t("dock.customize"), icon: "settings", separatorBefore: true, run: () => openSettings(dockEl.querySelector('[data-id="settings"]') as HTMLElement) },
  ], at ?? { x: r.left, y: vertical ? r.top : r.top - 150 }, btn);
}

// ── settings popover ─────────────────────────────────────────────────────
function seg(name: string, opts: [string, string][], cur: string) {
  return `<div class="seg" role="radiogroup" aria-label="${esc(name)}">${opts.map(([v, l]) => `<button type="button" role="radio" data-v="${esc(v)}" aria-checked="${v === cur}">${esc(l)}</button>`).join("")}</div>`;
}
function renderSettings() {
  if (!popEl) return;
  const s = store.get();
  popEl.innerHTML = `<h2 id="set-title">${esc(t("set.title"))}</h2>
    <div class="set-row"><span>${esc(t("set.theme"))}</span>${seg(t("set.theme"), [["system", t("set.system")], ["dark", t("set.dark")], ["light", t("set.light")]], s.theme).replace('class="seg"', 'class="seg" data-k="theme"')}</div>
    <div class="set-row"><span>${esc(t("set.lang"))}</span>${seg(t("set.lang"), [["tr", "Türkçe"], ["en", "English"]], s.lang).replace('class="seg"', 'class="seg" data-k="lang"')}</div>
    <div class="set-row"><span>${esc(t("set.motion"))}</span>${seg(t("set.motion"), [["system", t("set.system")], ["full", t("set.full")], ["reduced", t("set.reduced")]], s.motion).replace('class="seg"', 'class="seg" data-k="motion"')}</div>
    <div class="set-row"><span>${esc(t("set.dock"))}</span>${seg(t("set.dock"), [["bottom", t("set.bottom")], ["left", t("set.left")]], s.dock.position).replace('class="seg"', 'class="seg" data-k="position"')}</div>
    <div class="set-row"><label for="sw-compact">${esc(t("set.compact"))}</label><input id="sw-compact" class="switch" type="checkbox" ${s.dock.compact ? "checked" : ""}></div>
    <div class="set-row"><label for="sw-autohide">${esc(t("set.autohide"))}</label><input id="sw-autohide" class="switch" type="checkbox" ${s.dock.autoHideInFocus ? "checked" : ""}></div>
    <p class="overline" style="margin:14px 0 4px">${esc(t("dock.customize"))}</p>
    <ul class="set-list">${s.dock.order.filter((id) => modules[id]).map((id, i, arr) => `<li><svg class="i" aria-hidden="true"><use href="#i-${esc(modules[id].icon)}"/></svg><span>${esc(modules[id].label())}</span>
      <button type="button" class="btn btn--ghost btn--sm btn--icon" data-up="${esc(id)}" aria-label="${esc(t("dock.moveUp"))}: ${esc(modules[id].label())}" ${i === 0 ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-chev-left"/></svg></button>
      <button type="button" class="btn btn--ghost btn--sm btn--icon" data-down="${esc(id)}" aria-label="${esc(t("dock.moveDown"))}: ${esc(modules[id].label())}" ${i === arr.length - 1 ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-chev-right"/></svg></button>
      <input class="switch" type="checkbox" data-pin="${esc(id)}" aria-label="${esc(t("dock.pin"))}: ${esc(modules[id].label())}" ${s.dock.pinned.includes(id) ? "checked" : ""}></li>`).join("")}</ul>
    <div class="set-foot"><button type="button" class="btn btn--sm" data-all-settings>${esc(t("set.all"))}</button><button type="button" class="btn btn--ghost btn--sm" data-reset>${esc(t("set.reset"))}</button></div>`;
}
function openSettings(anchor: HTMLElement) {
  if (popEl) return;
  popEl = document.createElement("div"); popEl.className = "dock-popover"; popEl.setAttribute("role", "dialog"); popEl.setAttribute("aria-labelledby", "set-title");
  document.body.append(popEl); renderSettings();
  const r = anchor.getBoundingClientRect(); const pr = popEl.getBoundingClientRect();
  if (root.dataset.dock === "left") { popEl.style.left = `${r.right + 14}px`; popEl.style.top = `${Math.max(12, Math.min(window.innerHeight - pr.height - 12, r.bottom - pr.height))}px`; }
  else { popEl.style.left = `${Math.min(window.innerWidth - pr.width - 12, r.right - pr.width + 20)}px`; popEl.style.top = `${r.top - pr.height - 14}px`; }
  animate(popEl, [{ opacity: 0, transform: "translateY(6px) scale(.98)" }, { opacity: 1, transform: "none" }], "smooth");
  anchor.setAttribute("aria-expanded", "true");
  ($("button[aria-checked='true']", popEl) as HTMLElement | null)?.focus();
  popEl.addEventListener("click", (e) => {
    const b = (e.target as Element).closest("button") as HTMLElement | null; if (!b) return;
    const k = b.closest("[data-k]")?.getAttribute("data-k");
    const d = store.get().dock;
    if (k === "theme" || k === "lang" || k === "motion") store.set({ [k]: b.dataset.v } as never);
    else if (k === "position") store.set({ dock: { ...d, position: b.dataset.v as "bottom" | "left" } });
    else if (b.dataset.up || b.dataset.down) {
      const id = (b.dataset.up || b.dataset.down)!; const order = [...d.order]; const i = order.indexOf(id); const j = i + (b.dataset.up ? -1 : 1);
      if (j >= 0 && j < order.length) { [order[i], order[j]] = [order[j], order[i]]; store.set({ dock: { ...d, order } }); }
    } else if (b.hasAttribute("data-reset")) { store.reset(); toast(t("set.resetDone")); }
    else if (b.hasAttribute("data-all-settings")) { closeSettings(false); router.go("#/settings"); return; }
    requestAnimationFrame(() => { const sel = k ? `[data-k="${CSS.escape(String(k))}"] [data-v="${b.dataset.v}"]` : b.dataset.up ? `[data-up="${b.dataset.up}"]` : b.dataset.down ? `[data-down="${b.dataset.down}"]` : ""; if (sel) ($(sel, popEl!) as HTMLElement | null)?.focus(); });
  });
  popEl.addEventListener("change", (e) => {
    const inp = e.target as HTMLInputElement; const d = store.get().dock;
    if (inp.id === "sw-compact") store.set({ dock: { ...d, compact: inp.checked } });
    else if (inp.id === "sw-autohide") store.set({ dock: { ...d, autoHideInFocus: inp.checked } });
    else if (inp.dataset.pin) { togglePin(inp.dataset.pin); requestAnimationFrame(() => ($(`[data-pin="${inp.dataset.pin}"]`, popEl!) as HTMLElement | null)?.focus()); }
  });
  popEl.addEventListener("keydown", (e) => {
    if (e.key === "Escape") { e.preventDefault(); closeSettings(); }
    const g = (e.target as Element).closest(".seg");
    if (g && (e.key === "ArrowRight" || e.key === "ArrowLeft")) { e.preventDefault(); const bs = $$<HTMLButtonElement>("button", g); const i = bs.indexOf(e.target as HTMLButtonElement); bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length].click(); }
  });
  setTimeout(() => document.addEventListener("pointerdown", outside), 0);
}
function outside(e: PointerEvent) { if (popEl && !popEl.contains(e.target as Node) && !(e.target as Element).closest('[data-id="settings"]')) closeSettings(false); }
export function closeSettings(refocus = true) {
  if (!popEl) return;
  popEl.remove(); popEl = null; document.removeEventListener("pointerdown", outside);
  const s = dockEl.querySelector('[data-id="settings"]') as HTMLElement | null;
  s?.setAttribute("aria-expanded", "false"); if (refocus) s?.focus(); syncHidden();
}
