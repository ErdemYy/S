import spriteRaw from "../../../../design/brand/icons/sprite.svg?raw";
import logoRaw from "../../../../design/brand/final/s-logo.svg?raw";
import { $, $$, esc } from "../core/dom";
import { animate } from "../core/motion";

/** Inject the icon sprite once. */
export function installSprite() {
  const holder = document.createElement("div");
  holder.hidden = true; holder.innerHTML = spriteRaw;
  // extra glyphs used only by the prototype (same 20-grid, 1.5 stroke rules)
  holder.querySelector("svg")!.insertAdjacentHTML("beforeend", `
    <symbol id="i-terminal" viewBox="0 0 20 20"><rect x="3" y="4" width="14" height="12" rx="1.5"/><path d="m6 8 2.4 2L6 12M10.5 12.5H14"/></symbol>
    <symbol id="i-code" viewBox="0 0 20 20"><path d="M7 5.5 2.8 10 7 14.5M13 5.5l4.2 4.5-4.2 4.5M11.3 4.5 8.7 15.5"/></symbol>
    <symbol id="i-backup" viewBox="0 0 20 20"><path d="M3.5 4h13v3.2h-13zM4.8 7.2v8.6h10.4V7.2M10 9.2v4.2M8.1 11.6l1.9 1.9 1.9-1.9"/></symbol>
    <symbol id="i-star" viewBox="0 0 20 20"><path d="m10 3.2 2 4.3 4.6.5-3.4 3.1.9 4.6L10 13.4l-4.1 2.3.9-4.6L3.4 8l4.6-.5Z"/></symbol>
    <symbol id="i-more" viewBox="0 0 20 20"><path d="M5 10h.01M10 10h.01M15 10h.01" stroke-width="2.4"/></symbol>
    <symbol id="i-arrow-left" viewBox="0 0 20 20"><path d="M15.5 10h-11M9 5 4 10l5 5"/></symbol>
    <symbol id="i-chev-left" viewBox="0 0 20 20"><path d="m12 5-5 5 5 5"/></symbol>
    <symbol id="i-chev-right" viewBox="0 0 20 20"><path d="m8 5 5 5-5 5"/></symbol>
    <symbol id="i-play" viewBox="0 0 20 20"><path d="M6.5 4.5v11l9-5.5Z"/></symbol>
    <symbol id="i-pause" viewBox="0 0 20 20"><path d="M7 4.5v11M13 4.5v11"/></symbol>
    <symbol id="i-reset" viewBox="0 0 20 20"><path d="M4 10a6 6 0 1 0 1.8-4.3M4 3.5v3h3"/></symbol>
    <symbol id="i-plus" viewBox="0 0 20 20"><path d="M10 4.5v11M4.5 10h11"/></symbol>
    <symbol id="i-minus" viewBox="0 0 20 20"><path d="M4.5 10h11"/></symbol>
    <symbol id="i-grid" viewBox="0 0 20 20"><rect x="3.5" y="3.5" width="5" height="5" rx="1.2"/><rect x="11.5" y="3.5" width="5" height="5" rx="1.2"/><rect x="3.5" y="11.5" width="5" height="5" rx="1.2"/><rect x="11.5" y="11.5" width="5" height="5" rx="1.2"/></symbol>
    <symbol id="i-list" viewBox="0 0 20 20"><path d="M7 5.5h9.5M7 10h9.5M7 14.5h9.5M3.5 5.5h.01M3.5 10h.01M3.5 14.5h.01"/></symbol>
    <symbol id="i-cube" viewBox="0 0 20 20"><path d="m10 2.8 6.5 3.6v7.2L10 17.2l-6.5-3.6V6.4Z"/><path d="M3.5 6.4 10 10l6.5-3.6M10 10v7.2"/></symbol>
    <symbol id="i-file" viewBox="0 0 20 20"><path d="M5.5 3h6L15 6.5v10a.5.5 0 0 1-.5.5h-9a.5.5 0 0 1-.5-.5v-13A.5.5 0 0 1 5.5 3Z"/><path d="M11.5 3v3.5H15"/></symbol>
    <symbol id="i-atlas" viewBox="0 0 20 20"><circle cx="10" cy="10" r="2.2"/><circle cx="10" cy="10" r="6.5"/><circle cx="16.5" cy="10" r="1.3"/><circle cx="5.4" cy="5.4" r="1.3"/><circle cx="6.6" cy="15.6" r="1.3"/></symbol>
    <symbol id="i-copy" viewBox="0 0 20 20"><rect x="7" y="7" width="9.5" height="9.5" rx="1.5"/><path d="M13 7V4.5A1 1 0 0 0 12 3.5H4.5a1 1 0 0 0-1 1V12a1 1 0 0 0 1 1H7"/></symbol>
    <symbol id="i-note" viewBox="0 0 20 20"><path d="M5 3h7l3 3v11H5z"/><path d="M12 3v3h3M7.5 10h5M7.5 13h3.5"/></symbol>
    <symbol id="i-session" viewBox="0 0 20 20"><rect x="3" y="4" width="14" height="10" rx="2"/><path d="M6.5 17h7M8 9.8l1.6 1.6L12.6 7.6"/></symbol>
    <symbol id="i-branch" viewBox="0 0 20 20"><circle cx="5.5" cy="4.5" r="1.8"/><circle cx="5.5" cy="15.5" r="1.8"/><circle cx="14.5" cy="7.5" r="1.8"/><path d="M5.5 6.3v7.4M14.5 9.3c0 3-4 2.6-7.6 5"/></symbol>
    <symbol id="i-globe" viewBox="0 0 20 20"><circle cx="10" cy="10" r="7.5"/><path d="M2.5 10h15M10 2.5c2.2 2.3 3.2 4.8 3.2 7.5s-1 5.2-3.2 7.5c-2.2-2.3-3.2-4.8-3.2-7.5s1-5.2 3.2-7.5Z"/></symbol>
    <symbol id="i-eye" viewBox="0 0 20 20"><path d="M2.5 10s2.8-5 7.5-5 7.5 5 7.5 5-2.8 5-7.5 5-7.5-5-7.5-5Z"/><circle cx="10" cy="10" r="2.2"/></symbol>
    <symbol id="i-undo" viewBox="0 0 20 20"><path d="M7.5 5.5 4 9l3.5 3.5"/><path d="M4 9h7.5a4.5 4.5 0 0 1 0 9H9"/></symbol>
    <symbol id="i-redo" viewBox="0 0 20 20"><path d="M12.5 5.5 16 9l-3.5 3.5"/><path d="M16 9H8.5a4.5 4.5 0 0 0 0 9H11"/></symbol>
    <symbol id="i-trash" viewBox="0 0 20 20"><path d="M4 5.5h12M8 5.5V4h4v1.5M5.5 5.5l.8 10.5h7.4l.8-10.5M8.5 8.5v5M11.5 8.5v5"/></symbol>
    <symbol id="i-mic" viewBox="0 0 20 20"><rect x="7.5" y="3" width="5" height="9" rx="2.5"/><path d="M4.8 9.6a5.2 5.2 0 0 0 10.4 0M10 14.8V17M7.4 17h5.2"/></symbol>
    <symbol id="i-assistant" viewBox="0 0 20 20"><path d="M3.5 4.5h13v9h-7l-3.5 3v-3h-2.5Z"/><path d="M7 8.2h6M7 10.8h3.5"/></symbol>
    <symbol id="i-calendar" viewBox="0 0 20 20"><rect x="3.5" y="4.5" width="13" height="12" rx="1.5"/><path d="M3.5 8.5h13M7 3v3M13 3v3"/></symbol>
    <symbol id="i-sparkline" viewBox="0 0 20 20"><path d="M3 13.5 7 9l3 3 7-7"/></symbol>
    <symbol id="i-control" viewBox="0 0 20 20"><path d="M4 5.5h7M14.5 5.5H16M4 10h2M9.5 10H16M4 14.5h5M12.5 14.5H16"/><circle cx="12.8" cy="5.5" r="1.7"/><circle cx="7.8" cy="10" r="1.7"/><circle cx="10.8" cy="14.5" r="1.7"/></symbol>
    <symbol id="i-memory" viewBox="0 0 20 20"><path d="M10 3.5a4.5 4.5 0 0 0-4.5 4.5c0 1.6.8 2.7 1.7 3.6.6.6.8 1.2.8 1.9v.5h4v-.5c0-.7.2-1.3.8-1.9.9-.9 1.7-2 1.7-3.6A4.5 4.5 0 0 0 10 3.5ZM8 16.5h4"/></symbol>`);
  document.body.prepend(holder);
}

export const logoSvg = (cls = "logo") => logoRaw.replace(/<!--[\s\S]*?-->\n?/, "").replace("<svg ", `<svg class="${cls}" aria-hidden="true" focusable="false" `).replace(/<title>.*?<\/title>/, "");

// ── toast ────────────────────────────────────────────────────────────────
let toastTimer = 0;
export function toast(text: string) {
  let t = $("#toast");
  if (!t) { t = document.createElement("div"); t.id = "toast"; t.className = "toast"; t.setAttribute("role", "status"); t.setAttribute("aria-live", "polite"); document.body.append(t); }
  t.textContent = text; t.hidden = false;
  animate(t, [{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], "snappy");
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => (t!.hidden = true), 2600);
}

// ── accessible tooltip (hover + keyboard focus; Escape dismisses) ────────
let tipEl: HTMLElement | null = null;
export function installTooltips() {
  tipEl = document.createElement("div"); tipEl.className = "tip"; tipEl.id = "tip"; tipEl.setAttribute("role", "tooltip"); tipEl.hidden = true; document.body.append(tipEl);
  const show = (target: HTMLElement) => {
    const text = target.dataset.tip; if (!text || !tipEl) return;
    tipEl.innerHTML = esc(text) + (target.dataset.kbd ? target.dataset.kbd.split(" ").map((k) => `<kbd>${esc(k)}</kbd>`).join("") : "");
    tipEl.hidden = false;
    target.setAttribute("aria-describedby", "tip");
    const r = target.getBoundingClientRect(); const tr = tipEl.getBoundingClientRect();
    const left = document.documentElement.dataset.dock === "left" && target.closest(".dock");
    const x = left ? r.right + 10 : Math.min(window.innerWidth - tr.width - 8, Math.max(8, r.left + r.width / 2 - tr.width / 2));
    const y = left ? r.top + r.height / 2 - tr.height / 2 : (target.closest(".dock") ? r.top - tr.height - 10 : r.bottom + 8);
    tipEl.style.left = `${x}px`; tipEl.style.top = `${y}px`;
  };
  const hide = (target?: HTMLElement) => { if (tipEl) tipEl.hidden = true; target?.removeAttribute("aria-describedby"); };
  // Settings › S Dock › tooltips: on / delayed / off (Dock only; other tooltips explain data and stay on)
  let tipDelay = 0;
  const mode = (t: HTMLElement) => (t.closest(".dock") ? document.documentElement.dataset.tips ?? "on" : "on");
  document.addEventListener("pointerover", (e) => { const t = (e.target as Element).closest?.("[data-tip]") as HTMLElement | null; if (!t) return; const m = mode(t); clearTimeout(tipDelay); if (m === "off") return; if (m === "delay") tipDelay = window.setTimeout(() => show(t), 700); else show(t); });
  document.addEventListener("pointerout", (e) => { const t = (e.target as Element).closest?.("[data-tip]") as HTMLElement | null; clearTimeout(tipDelay); if (t) hide(t); });
  document.addEventListener("focusin", (e) => { const t = (e.target as Element).closest?.("[data-tip]") as HTMLElement | null; if (t && t.matches(":focus-visible")) show(t); else hide(); });
  document.addEventListener("focusout", (e) => { const t = (e.target as Element).closest?.("[data-tip]") as HTMLElement | null; if (t) hide(t); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") hide(); }, true);
}

// ── context menu (L2) ────────────────────────────────────────────────────
export interface MenuItem { label: string; icon?: string; hint?: string; run: () => void; separatorBefore?: boolean }
let menuEl: HTMLElement | null = null; let menuReturn: HTMLElement | null = null;
export function closeMenu() { menuEl?.remove(); menuEl = null; menuReturn?.focus(); menuReturn = null; }
export function openMenu(items: MenuItem[], at: { x: number; y: number }, returnFocus?: HTMLElement) {
  closeMenu();
  menuReturn = returnFocus ?? (document.activeElement as HTMLElement);
  menuEl = document.createElement("div"); menuEl.className = "cmenu"; menuEl.setAttribute("role", "menu");
  menuEl.innerHTML = items.map((it, i) => `${it.separatorBefore ? "<hr>" : ""}<button type="button" role="menuitem" data-i="${i}" tabindex="-1">${it.icon ? `<svg class="i" aria-hidden="true"><use href="#i-${it.icon}"/></svg>` : "<span></span>"}<span>${esc(it.label)}</span>${it.hint ? `<small>${esc(it.hint)}</small>` : "<span></span>"}</button>`).join("");
  document.body.append(menuEl);
  const r = menuEl.getBoundingClientRect();
  menuEl.style.left = `${Math.min(at.x, window.innerWidth - r.width - 8)}px`;
  menuEl.style.top = `${Math.min(at.y, window.innerHeight - r.height - 8)}px`;
  const btns = $$<HTMLButtonElement>("button", menuEl);
  btns[0]?.focus();
  animate(menuEl, [{ opacity: 0, transform: "scale(.97)" }, { opacity: 1, transform: "none" }], "snappy");
  menuEl.addEventListener("click", (e) => { const b = (e.target as Element).closest("button"); if (!b) return; const it = items[+b.dataset.i!]; closeMenu(); it.run(); });
  menuEl.addEventListener("keydown", (e) => {
    const i = btns.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "ArrowDown") { e.preventDefault(); btns[(i + 1) % btns.length].focus(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); btns[(i - 1 + btns.length) % btns.length].focus(); }
    else if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); closeMenu(); }
  });
  setTimeout(() => document.addEventListener("pointerdown", function off(ev) { if (menuEl && !menuEl.contains(ev.target as Node)) { closeMenu(); } document.removeEventListener("pointerdown", off); }), 0);
}
export const menuOpen = () => !!menuEl;
