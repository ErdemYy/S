// S — Personal Command Center, main window entry (loaded by boot.ts after native state is ready).
// Phase 02: screens show labelled demo data except preferences, window state and the Focus timer, which are
// real and stored on this computer. Nothing on this computer is scanned, launched, moved or deleted.
import "./styles/app.css";
import "./styles/intel.css";
import "./styles/prod.css";
import { store, type State } from "./core/store";
import { t, missing, parity } from "./core/i18n";
import { router, type Route, type ProdName } from "./core/router";
import { GO_DEFAULT } from "./core/store";
import * as focus from "./core/focus";
import { transition } from "./core/motion";
import { esc } from "./core/dom";
import { installSprite, installTooltips, logoSvg, menuOpen } from "./components/ui";
import { mountDock, registerModules, renderDock } from "./components/dock";
import { loadModules, moduleOff, onModules } from "./core/modules";
import "./core/i18n-bkp-core";
import "./core/i18n-dev-core";
import "./core/i18n-vis-core";
import "./core/i18n-res-core";
import "./core/i18n-ses-core";
import "./core/i18n-not-core";
import { mountIsland, toggleIsland } from "./components/island";
import { openCommand, closeCommand, commandOpen } from "./components/command";
import { mountHome } from "./screens/home";
import { mountProjects } from "./screens/projects";
import { mountProject } from "./screens/project";
import { mountWorkspaces } from "./screens/workspaces";
import { mountSystem } from "./screens/systemDemo";
import "./core/i18n-sys";
import { mountStorage } from "./screens/storage";
import { mountAI } from "./screens/ai";
import { mountKnowledge } from "./screens/knowledge";
import { mountAtlas } from "./screens/atlas";
import { consistency, sumOk } from "./data/world";
import { storage } from "./data/storageState";
import { isNative } from "./platform/native";
import { installAutomationBridge } from "./automation/live";
import "./core/i18n-native";

const root = document.documentElement;
const view = document.getElementById("view") as HTMLElement;

function applyPrefs(s: State) {
  if (s.theme === "system") delete root.dataset.theme; else root.dataset.theme = s.theme;
  if (s.motion === "system") delete root.dataset.motion; else root.dataset.motion = s.motion;
  root.lang = s.lang;
  // Settings › Appearance / Performance preferences that the prototype really applies
  const p = s.prefs;
  root.dataset.density = p.density; root.dataset.glass = String(p.glass); root.dataset.accent = p.accent; root.dataset.tips = p.dockTips;
  root.dataset.effects = String(p.perf.effects); root.style.setProperty("--ui-scale", String(p.textScale / 100));
  root.dataset.islandOff = String(!p.island.enabled); root.dataset.islandSize = p.island.size;
}
function renderChrome() {
  document.getElementById("brandline")!.innerHTML = `${logoSvg("logo")}<b>S</b><span lang="en">${esc(t("app.studio"))}</span>${isNative ? "" : `<span class="proto-chip" data-tip="${esc(t("app.demoNote"))}" tabindex="0">${esc(t("app.prototype"))}</span>`}`;
  const skip = document.querySelector(".skip"); if (skip) skip.textContent = t("app.skip");
}

installSprite(); installTooltips();
applyPrefs(store.get()); renderChrome();
// Phase 13: in the desktop app the Island is its own native window (island.html); the in-app prototype is not mounted
if (!isNative) mountIsland();
registerModules([
  { id: "home", icon: "home", label: () => t("nav.home"), route: "#/home", kbd: "G H" },
  { id: "projects", icon: "projects", label: () => t("nav.projects"), route: "#/projects", kbd: "G P" },
  { id: "workspaces", icon: "workspaces", label: () => t("nav.workspaces"), route: "#/workspaces", kbd: "G W" },
  { id: "system", icon: "system", label: () => t("nav.system"), route: "#/system", kbd: "G S" },
  { id: "storage", icon: "storage", label: () => t("nav.storage"), route: "#/storage", kbd: "G D" },
  { id: "ai", icon: "ai", label: () => t("nav.ai"), route: "#/ai", kbd: "G A" },
  { id: "knowledge", icon: "knowledge", label: () => t("nav.knowledge"), route: "#/knowledge", kbd: "G K" },
  { id: "atlas", icon: "atlas", label: () => t("nav.atlas"), route: "#/atlas", kbd: "G T" },
  { id: "automations", icon: "automations", label: () => t("nav.automations"), route: "#/automations", kbd: "G O" },
  { id: "timeline", icon: "timeline", label: () => t("nav.timeline"), route: "#/timeline", kbd: "G L" },
  { id: "focus", icon: "focus", label: () => t("nav.focus"), route: "#/focus", kbd: "G F" },
  { id: "assistant", icon: "assistant", label: () => t("nav.assistant"), route: "#/assistant", kbd: "G I" },
  ...(isNative ? [{ id: "control", icon: "control", label: () => t("nav.control"), route: "#/control", kbd: "G C" }] : []),
  // Phase 18: Personal Intelligence exists only in the desktop app (its records live in S's local database)
  ...(isNative ? [{ id: "intelligence", icon: "memory", label: () => t("nav.intelligence"), route: "#/intelligence", kbd: "G M" }] : []),
  // Phase 19: the unified Center (Activity · Approvals · Privacy · Work plans) — desktop only (real records)
  ...(isNative ? [{ id: "center", icon: "list", label: () => t("nav.center"), route: "#/center", kbd: "G E" }] : []),
  // Phase 21: S Backup — desktop only
  ...(isNative ? [{ id: "backup", icon: "backup", label: () => t("nav.backup"), route: "#/backup", kbd: "G B" }] : []),
  // Phase 22: Developer Hub — desktop only
  ...(isNative ? [{ id: "developer", icon: "code", label: () => t("nav.developer"), route: "#/developer", kbd: "G V" }] : []),
  // Phase 23: S Vision — desktop only
  ...(isNative ? [{ id: "vision", icon: "eye", label: () => t("nav.vision"), route: "#/vision", kbd: "G N" }] : []),
  // Phase 25: S Web Intelligence — desktop only
  ...(isNative ? [{ id: "research", icon: "globe", label: () => t("nav.research"), route: "#/research", kbd: "G R" }] : []),
  // Phase 26: S Session Studio — desktop only
  ...(isNative ? [{ id: "sessions", icon: "session", label: () => t("nav.sessions"), route: "#/sessions", kbd: "G J" }] : []),
  // Phase 27: S Note Studio — desktop only
  ...(isNative ? [{ id: "notes", icon: "note", label: () => t("nav.notes"), route: "#/notes", kbd: "G Y" }] : []),
  { id: "command", icon: "command", label: () => t("nav.command"), run: () => openCommand(), kbd: "Ctrl K" },
  { id: "island", icon: "island", label: () => t("nav.island"), run: () => (isNative ? void import("./ipc/bindings").then((m) => m.commands.desktopIslandInput("toggle")).catch(() => {}) : toggleIsland()) },
]);
mountDock();
// Phase 21: a module that is off disappears from the Dock; its open screen says so
onModules(() => { renderDock(); const r = router.current(); if (r && (moduleOff(r.name) || !mounted)) show(r); });
void loadModules();
store.subscribe((s, ch) => { if (ch.some((k) => k === "theme" || k === "motion" || k === "lang" || k === "prefs")) applyPrefs(s); if (ch.includes("lang")) { renderChrome(); setTitle(router.current()); } });

// ── screens ──
type Handle = { update?: (r: Route) => void; destroy: () => void };
let handle: Handle | null = null; let firstShow = true; let mounted: Route["name"] | null = null;
const TITLES: Record<Route["name"], string> = { home: "nav.home", projects: "nav.projects", project: "nav.projects", workspaces: "nav.workspaces", system: "nav.system", storage: "nav.storage", ai: "nav.ai", knowledge: "nav.knowledge", atlas: "nav.atlas", automations: "nav.automations", timeline: "nav.timeline", focus: "nav.focus", assistant: "nav.assistant", settings: "nav.settings", control: "nav.control", intelligence: "nav.intelligence", center: "nav.center", backup: "nav.backup", developer: "nav.developer", vision: "nav.vision", research: "nav.research", sessions: "nav.sessions", notes: "nav.notes" };
// Productivity screens are lazy chunks (loaded on first visit; prefetched when the pointer reaches the Dock item).
type Mount = (v: HTMLElement, r: Route) => Handle;
const LAZY: Record<ProdName, () => Promise<Mount>> = {
  // Phase 09: the desktop app runs the real Automation Studio; the browser prototype keeps the labelled simulation
  automations: () => (isNative ? import("./screens/automations-live").then((m) => m.mountAutomationsLive) : import("./screens/automations").then((m) => m.mountAutomations)),
  // Phase 10: the desktop app shows S's own recorded history; the browser prototype keeps the labelled demo history
  timeline: () => (isNative ? import("./screens/timeline-live/index").then((m) => m.mountTimelineLive) : import("./screens/timeline").then((m) => m.mountTimeline)),
  focus: () => import("./screens/focus").then((m) => m.mountFocus),
  assistant: () => (isNative ? import("./screens/assistant-live/index").then((m) => m.mountAssistantLive) : import("./screens/assistant").then((m) => m.mountAssistant)),
  settings: () => import("./screens/settings").then((m) => m.mountSettings),
  // Phase 14: Windows Control Center exists only in the desktop app (the browser prototype has nothing to control)
  control: () => import("./screens/control-live").then((m) => m.mountControlLive as unknown as Mount),
  // Phase 18: Personal Intelligence Center (desktop app only)
  intelligence: () => import("./screens/intelligence-live").then((m) => m.mountIntelligenceLive as unknown as Mount),
  center: () => import("./screens/center").then((m) => m.mountCenter as unknown as Mount),
  // Phase 21: S Backup (desktop app only)
  backup: () => import("./screens/backup").then((m) => m.mountBackup as unknown as Mount),
  // Phase 22: Developer Hub (desktop app only); the terminals are a separate window
  developer: () => import("./screens/developer").then((m) => m.mountDeveloper as unknown as Mount),
  // Phase 23: Vision Studio (desktop app only)
  vision: () => import("./screens/vision").then((m) => m.mountVision as unknown as Mount),
  research: () => import("./screens/research").then((m) => m.mountResearch as unknown as Mount),
  sessions: () => import("./screens/session").then((m) => m.mountSessions as unknown as Mount),
  notes: () => import("./screens/notes").then((m) => m.mountNotes as unknown as Mount),
};
const LIVE_SYSTEM = () => import("./screens/system/index").then((m) => m.mountSystemLive);
// Phase 04: real projects (native only); the browser prototype keeps the labelled demo gallery
const LIVE_PROJECTS = () => import("./screens/projects-live/index").then((m) => m.mountProjectsLive);
const LIVE_PROJECT = () => import("./screens/projects-live/index").then((m) => m.mountProjectLive);
// Phase 05: real workspaces (native only); the browser prototype keeps the labelled demo rooms
const LIVE_WORKSPACES = () => import("./screens/workspaces-live/index").then((m) => m.mountWorkspacesLive);
const LIVE_STORAGE = () => import("./screens/storage-live/index").then((m) => m.mountStorageLive);
// Phase 08: real knowledge (native only); the browser prototype keeps the labelled demo Knowledge Universe
const LIVE_KNOWLEDGE = () => import("./screens/knowledge-live/index").then((m) => m.mountKnowledgeLive);
const LIVE_AI = () => import("./screens/ai-live/index").then((m) => m.mountAiLive);
const SCREEN_DATA: Record<Route["name"], "live" | "mixed" | "demo"> = { home: "live", projects: "live", project: "live", workspaces: "live", system: "live", storage: "live", ai: "live", knowledge: "live", atlas: "live", automations: "live", timeline: "live", focus: "live", assistant: "live", settings: "live", control: "live", intelligence: "live", center: "live", backup: "live", developer: "live", vision: "live", research: "live", sessions: "live", notes: "live" };
const LIVE_ATLAS = () => import("./screens/atlas-live/index").then((m) => m.mountAtlasLive);
let navToken = 0;
function mountLazy(name: ProdName, r: Route, load: () => Promise<Mount> = LAZY[name as keyof typeof LAZY]): Handle {
  const my = ++navToken; let latest = r; let real: Handle | null = null; let dead = false;
  view.innerHTML = `<div class="lstate lstate--boot" role="status" aria-busy="true"><div class="skel"><i></i><i></i><i></i></div><p class="sr-only">${esc(t("ls.loading"))}</p></div>`;
  load().then((mount) => { if (dead || my !== navToken) return; view.innerHTML = ""; real = mount(view, latest); if (!view.contains(document.activeElement) && !commandOpen()) view.focus({ preventScroll: true }); })
    .catch(() => { if (!dead) view.innerHTML = `<div class="lstate lstate--error" role="alert"><h3>${esc(t("ls.error"))}</h3><p>${esc(t("ls.error.d", { what: t(TITLES[name]) }))}</p></div>`; });
  return { update: (nr) => { latest = nr; real?.update?.(nr); }, destroy: () => { dead = true; real?.destroy(); } };
}
document.addEventListener("pointerover", (e) => { const id = (e.target as Element).closest?.(".dock__item[data-id]")?.getAttribute("data-id") as string | undefined; if (id && id in LAZY) void LAZY[id as ProdName]().catch(() => {}); else if (id === "system" && isNative) void LIVE_SYSTEM().catch(() => {}); });
let nativeTitle: ((title: string) => void) | null = null;
function setTitle(r: Route | null) { if (r) { document.title = `S · ${t(TITLES[r.name])}`; nativeTitle?.(document.title); } }

function show(r: Route) {
  setTitle(r);
  // project covers are dark artwork in both themes: keep the brand line legible above them
  const bl = document.getElementById("brandline")!; if (r.name === "project") bl.dataset.theme = "dark"; else delete bl.dataset.theme;
  // native System screen shows real data (its own "live" chip): the global demo chip would be misleading there
  // Phase 12 reality audit: what each screen shows. Desktop app: every route reads S's real engines (Settings →
  // About lists the same sources); the browser prototype is demo data throughout. A "mixed" screen would keep the
  // chip with its own label — there is none today. The brandline chip is shown only where it is true.
  const kind = isNative ? SCREEN_DATA[r.name] : "demo";
  bl.dataset.data = kind; bl.toggleAttribute("data-live", kind === "live");
  if (handle && mounted === r.name && handle.update) { handle.update(r); return; }
  handle?.destroy(); handle = null; mounted = r.name;
  view.innerHTML = "";
  if (moduleOff(r.name)) {
    mounted = null;
    view.innerHTML = `<div class="lstate" role="status"><h1>${esc(t("bkc.off.t"))}</h1><p>${esc(t("bkc.off.d", { m: t(TITLES[r.name]) }))}</p><a class="btn" href="#/settings/modules">${esc(t("bkc.off.b"))}</a></div>`;
    return;
  }
  if (r.name === "home") { const off = mountHome(view); handle = { destroy: off }; }
  else if (r.name === "projects") { if (isNative) handle = mountLazy("projects" as ProdName, r, LIVE_PROJECTS); else { const off = mountProjects(view); handle = { destroy: off }; } }
  else if (r.name === "project") handle = isNative ? mountLazy("project" as ProdName, r, LIVE_PROJECT) : mountProject(view, r);
  else if (r.name === "workspaces") handle = isNative ? mountLazy("workspaces" as ProdName, r, LIVE_WORKSPACES) : mountWorkspaces(view, r);
  // native: live React screen (Phase 03, real data only); browser prototype: the labelled demo screen
  else if (r.name === "system") handle = isNative ? mountLazy("system" as ProdName, r, LIVE_SYSTEM) : mountSystem(view, r);
  else if (r.name === "storage") handle = isNative ? mountLazy("storage" as ProdName, r, LIVE_STORAGE) : mountStorage(view, r);
  else if (r.name === "ai") handle = isNative ? mountLazy("ai" as ProdName, r, LIVE_AI) : mountAI(view, r);
  else if (r.name === "knowledge") handle = isNative ? mountLazy("knowledge" as ProdName, r, LIVE_KNOWLEDGE) : mountKnowledge(view, r);
  else if (r.name === "atlas") handle = isNative ? mountLazy("atlas" as ProdName, r, LIVE_ATLAS) : mountAtlas(view, r);
  else handle = mountLazy(r.name as ProdName, r);
  window.scrollTo({ top: 0 });
  // move focus to the new content on in-app navigation only (first load keeps the skip link as first Tab stop)
  if (!firstShow && !view.contains(document.activeElement) && !commandOpen()) view.focus({ preventScroll: true });
  firstShow = false;
}
router.onChange((r, prev) => {
  // Settings › General › start screen: applies when the app opens without a route
  if (!prev && r.name === "home" && r.params.empty && store.get().prefs.startScreen !== "home") { router.go(`#/${store.get().prefs.startScreen}`, { replace: true }); return; }
  show(r);
});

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
const commandKey = (e: KeyboardEvent) => { const c = store.get().prefs.keys.command; const k = e.key.toLowerCase();
  if (c === "Ctrl+K") return (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && k === "k";
  if (c === "Ctrl+Space") return e.ctrlKey && !e.shiftKey && !e.altKey && e.code === "Space";
  return e.altKey && !e.ctrlKey && e.code === "Space"; };
document.addEventListener("keydown", (e) => {
  if (e.defaultPrevented) return;
  if (commandKey(e)) { e.preventDefault(); if (commandOpen()) closeCommand(); else openCommand(); return; }
  if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "f") { e.preventDefault(); transition(() => router.go("#/focus")); return; }
  if (commandOpen() || menuOpen() || e.ctrlKey || e.altKey || e.metaKey || typing(document.activeElement)) return;
  const k = e.key.toLowerCase();
  // G-chords come from Settings › Keyboard (letters are validated and conflict-checked there)
  const go = store.get().prefs.keys.go; const G: Record<string, string> = {};
  for (const id of Object.keys(GO_DEFAULT)) { const key = go[id] ?? GO_DEFAULT[id]; if (!(key in G)) G[key] = `#/${id}`; }
  if (gPending && G[k]) {
    clearTimeout(gPending); gPending = 0; e.preventDefault();
    transition(() => router.go(G[k])); return;
  }
  if (k === "g") { gPending = window.setTimeout(() => (gPending = 0), 900); }
});

// QA hook (read-only diagnostics): only in a test-mode S, which sets the flag before any script runs (SEC-06)
if (window.__S_TEST__) (window as unknown as { __sqa: unknown }).__sqa = { focus, missing: () => [...missing], parity, consistency, storageOk: () => sumOk(storage.tree()) && storage.tree().size === storage.usedMB(), freeGB: () => Math.round(storage.freeMB() / 1024) };
router.start();
// native window chrome, close/tray handling and runtime facts (desktop app only; lazy chunk)
if (isNative) void import("./platform/shell").then((m) => m.installNativeShell((fn) => { nativeTitle = fn; setTitle(router.current()); }));
// Phase 09: automation effects (S-internal only) and the run/approval indicator
if (isNative) void installAutomationBridge();
