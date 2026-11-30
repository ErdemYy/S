// S — Core Experience Studio entry. Interactive prototype (not the native app): every value shown is
// prototype data; nothing on this computer is read, launched, moved or deleted.
import "./styles/app.css";
import "./styles/intel.css";
import { store, type State } from "./core/store";
import { t, missing, parity } from "./core/i18n";
import { router, type Route } from "./core/router";
import { transition } from "./core/motion";
import { esc } from "./core/dom";
import { installSprite, installTooltips, logoSvg, menuOpen } from "./components/ui";
import { mountDock, registerModules } from "./components/dock";
import { mountIsland, toggleIsland } from "./components/island";
import { openCommand, closeCommand, commandOpen } from "./components/command";
import { mountHome } from "./screens/home";
import { mountProjects } from "./screens/projects";
import { mountProject } from "./screens/project";
import { mountWorkspaces } from "./screens/workspaces";
import { mountSystem } from "./screens/system";
import { mountStorage } from "./screens/storage";
import { mountAI } from "./screens/ai";
import { mountKnowledge } from "./screens/knowledge";
import { mountAtlas } from "./screens/atlas";
import { consistency, sumOk } from "./data/world";
import { storage } from "./data/storageState";

const root = document.documentElement;
const view = document.getElementById("view") as HTMLElement;

function applyPrefs(s: State) {
  if (s.theme === "system") delete root.dataset.theme; else root.dataset.theme = s.theme;
  if (s.motion === "system") delete root.dataset.motion; else root.dataset.motion = s.motion;
  root.lang = s.lang;
}
function renderChrome() {
  document.getElementById("brandline")!.innerHTML = `${logoSvg("logo")}<b>S</b><span lang="en">${esc(t("app.studio"))}</span><span class="proto-chip" data-tip="${esc(t("app.demoNote"))}" tabindex="0">${esc(t("app.prototype"))}</span>`;
  const skip = document.querySelector(".skip"); if (skip) skip.textContent = t("app.skip");
}

installSprite(); installTooltips();
applyPrefs(store.get()); renderChrome();
mountIsland();
registerModules([
  { id: "home", icon: "home", label: () => t("nav.home"), route: "#/home", kbd: "G H" },
  { id: "projects", icon: "projects", label: () => t("nav.projects"), route: "#/projects", kbd: "G P" },
  { id: "workspaces", icon: "workspaces", label: () => t("nav.workspaces"), route: "#/workspaces", kbd: "G W" },
  { id: "system", icon: "system", label: () => t("nav.system"), route: "#/system", kbd: "G S" },
  { id: "storage", icon: "storage", label: () => t("nav.storage"), route: "#/storage", kbd: "G D" },
  { id: "ai", icon: "ai", label: () => t("nav.ai"), route: "#/ai", kbd: "G A" },
  { id: "knowledge", icon: "knowledge", label: () => t("nav.knowledge"), route: "#/knowledge", kbd: "G K" },
  { id: "atlas", icon: "atlas", label: () => t("nav.atlas"), route: "#/atlas", kbd: "G T" },
  { id: "command", icon: "command", label: () => t("nav.command"), run: () => openCommand(), kbd: "Ctrl K" },
  { id: "focus", icon: "focus", label: () => t("home.state.focus"), run: () => { store.set({ homeState: "focus" }); router.go("#/home"); } },
  { id: "island", icon: "island", label: () => t("nav.island"), run: () => toggleIsland() },
]);
mountDock();
store.subscribe((s, ch) => { if (ch.some((k) => k === "theme" || k === "motion" || k === "lang")) applyPrefs(s); if (ch.includes("lang")) { renderChrome(); setTitle(router.current()); } });

// ── screens ──
type Handle = { update?: (r: Route) => void; destroy: () => void };
let handle: Handle | null = null; let firstShow = true; let mounted: Route["name"] | null = null;
const TITLES: Record<Route["name"], string> = { home: "nav.home", projects: "nav.projects", project: "nav.projects", workspaces: "nav.workspaces", system: "nav.system", storage: "nav.storage", ai: "nav.ai", knowledge: "nav.knowledge", atlas: "nav.atlas" };
function setTitle(r: Route | null) { if (r) document.title = `S · ${t(TITLES[r.name])}`; }

function show(r: Route) {
  setTitle(r);
  // project covers are dark artwork in both themes: keep the brand line legible above them
  const bl = document.getElementById("brandline")!; if (r.name === "project") bl.dataset.theme = "dark"; else delete bl.dataset.theme;
  if (handle && mounted === r.name && handle.update) { handle.update(r); return; }
  handle?.destroy(); handle = null; mounted = r.name;
  view.innerHTML = "";
  if (r.name === "home") { const off = mountHome(view); handle = { destroy: off }; }
  else if (r.name === "projects") { const off = mountProjects(view); handle = { destroy: off }; }
  else if (r.name === "project") handle = mountProject(view, r);
  else if (r.name === "workspaces") handle = mountWorkspaces(view, r);
  else if (r.name === "system") handle = mountSystem(view, r);
  else if (r.name === "storage") handle = mountStorage(view, r);
  else if (r.name === "ai") handle = mountAI(view, r);
  else if (r.name === "knowledge") handle = mountKnowledge(view, r);
  else handle = mountAtlas(view, r);
  window.scrollTo({ top: 0 });
  // move focus to the new content on in-app navigation only (first load keeps the skip link as first Tab stop)
  if (!firstShow && !view.contains(document.activeElement) && !commandOpen()) view.focus({ preventScroll: true });
  firstShow = false;
}
router.onChange((r) => show(r));

// in-app links get a view transition
document.addEventListener("click", (e) => {
  if (e.defaultPrevented || e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey) return;
  const a = (e.target as Element).closest?.('a[href^="#/"]') as HTMLAnchorElement | null; if (!a) return;
  e.preventDefault(); const href = a.getAttribute("href")!;
  transition(() => router.go(href));
});

// ── global keyboard ──
let gPending = 0;
const typing = (el: Element | null) => !!el && (el.matches("input, textarea, select, [contenteditable='true']") || el.closest("[role='application']") !== null);
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "k") { e.preventDefault(); if (commandOpen()) closeCommand(); else openCommand(); return; }
  if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "f") { e.preventDefault(); store.set({ homeState: "focus" }); router.go("#/home"); return; }
  if (commandOpen() || menuOpen() || e.ctrlKey || e.altKey || e.metaKey || typing(document.activeElement)) return;
  const k = e.key.toLowerCase();
  const G: Record<string, string> = { h: "#/home", p: "#/projects", w: "#/workspaces", s: "#/system", d: "#/storage", a: "#/ai", k: "#/knowledge", t: "#/atlas" };
  if (gPending && G[k]) {
    clearTimeout(gPending); gPending = 0; e.preventDefault();
    transition(() => router.go(G[k])); return;
  }
  if (k === "g") { gPending = window.setTimeout(() => (gPending = 0), 900); }
});

// QA hook (read-only diagnostics; prototype only)
(window as unknown as { __sqa: unknown }).__sqa = { missing: () => [...missing], parity, consistency, storageOk: () => sumOk(storage.tree()) && storage.tree().size === storage.usedMB(), freeGB: () => Math.round(storage.freeMB() / 1024) };
router.start();
