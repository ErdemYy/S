// Observable store with versioned, validated persistence. Native app: SQLite via typed IPC (Rust re-validates
// every field, platform/kv.ts); browser: localStorage (prototype behaviour).
import { kv, settingsReport } from "../platform/kv";
// Schema v2 (Phase 01B.3): every field is validated on load; unknown / corrupt values fall back to defaults
// field by field, so a broken or old record never stops the app from opening. No credentials, keys or
// private data are ever written here.
export type Theme = "system" | "dark" | "light";
export type Lang = "tr" | "en";
export type Motion = "system" | "full" | "reduced";
export type HomeState = "neutral" | "development" | "gamedev" | "study" | "focus";
export type DockPos = "bottom" | "left";
export type IslandScenario = "idle" | "workspace" | "focus" | "ai" | "background" | "warning" | "automation";

/** UserPreferences — the Settings screen model. */
export interface Prefs {
  startScreen: "home" | "projects" | "workspaces" | "focus" | "timeline" | "assistant";
  clock: "24h" | "12h";
  dateFmt: "long" | "numeric" | "iso";
  notify: { system: boolean; ai: boolean; automations: boolean; quietInFocus: boolean };
  accent: "signal" | "graphite";
  density: "comfortable" | "compact" | "spacious";
  textScale: 100 | 110 | 125;
  glass: boolean;
  dockTips: "on" | "delay" | "off";
  dockAlwaysHide: boolean;
  island: { enabled: boolean; expand: "click" | "hover"; size: "s" | "m" | "l"; ai: boolean; focus: boolean; system: boolean; media: boolean; automations: boolean; hideFullscreen: boolean; monitor: "primary" | "active" | "cursor"; startup: boolean };
  keys: { command: "Ctrl+K" | "Ctrl+Space" | "Alt+Space"; go: Record<string, string> };
  perf: { profile: "standard" | "low" | "high" | "custom"; quality: "low" | "medium" | "high"; renderScale: 1 | 1.25 | 1.5 | 1.75 | 2; effects: boolean; background: "pause" | "reduce" };
  privacy: { activity: "off" | "projects" | "apps"; aiShare: "never" | "ask"; telemetry: boolean; logs: boolean };
  focus: { preset: "25/5" | "50/10" | "90/15" | "free" | "custom"; customMin: number; breakMin: number; ambient: "silent" | "space" | "rain" | "workspace"; hideDock: boolean; goal: string };
  /** Phase 02 (native): what the window close button does. "ask" until the user chooses. */
  app: { closeAction: "ask" | "tray" | "quit" };
  /** Phase 03 (native): system telemetry. Mirrors s-core::prefs (Rust re-validates). */
  system: { enabled: boolean; profile: "balanced" | "economy" | "detailed"; history: boolean; historyDays: 1 | 7 | 30; background: boolean;
    sources: { gpuVendor: boolean; processes: boolean; services: boolean; ports: boolean; docker: boolean; wsl: boolean };
    alerts: { enabled: boolean; cpuPct: number; ramPct: number; diskPct: number } };
}

export interface State {
  schema: 2;
  theme: Theme;
  lang: Lang;
  motion: Motion;
  homeState: HomeState;
  dock: { position: DockPos; compact: boolean; autoHideInFocus: boolean; order: string[]; pinned: string[] };
  /** module ids the stored dock already knows; new modules are added once (migration), never re-added after unpinning */
  dockKnown: string[];
  favorites: string[];
  recentCommands: string[];
  projectsView: "gallery" | "list";
  island: IslandScenario;
  prefs: Prefs;
}

// Phase 19: control / intelligence / center were registered but missing here, so the in-app Dock never listed them
export const MODULE_IDS = ["home", "projects", "workspaces", "system", "storage", "ai", "knowledge", "atlas", "automations", "timeline", "focus", "assistant", "control", "intelligence", "center", "backup", "developer", "vision", "research", "sessions", "notes", "command", "island"];
export const GO_DEFAULT: Record<string, string> = { home: "h", projects: "p", workspaces: "w", system: "s", storage: "d", ai: "a", knowledge: "k", atlas: "t", automations: "o", timeline: "l", focus: "f", assistant: "i", control: "c", intelligence: "m", center: "e", backup: "b", developer: "v", vision: "n", research: "r", sessions: "j", notes: "y", settings: "," };

export const DEFAULT_PREFS: Prefs = {
  startScreen: "home", clock: "24h", dateFmt: "long",
  notify: { system: true, ai: true, automations: true, quietInFocus: true },
  accent: "signal", density: "comfortable", textScale: 100, glass: true, dockTips: "on", dockAlwaysHide: false,
  island: { enabled: true, expand: "click", size: "m", ai: true, focus: true, system: true, media: false, automations: true, hideFullscreen: true, monitor: "primary", startup: false },
  keys: { command: "Ctrl+K", go: { ...GO_DEFAULT } },
  perf: { profile: "standard", quality: "medium", renderScale: 1.75, effects: true, background: "pause" },
  privacy: { activity: "off", aiShare: "ask", telemetry: false, logs: true },
  focus: { preset: "25/5", customMin: 40, breakMin: 8, ambient: "silent", hideDock: true, goal: "" },
  app: { closeAction: "ask" },
  system: { enabled: true, profile: "balanced", history: true, historyDays: 7, background: false,
    sources: { gpuVendor: true, processes: true, services: true, ports: true, docker: true, wsl: true },
    alerts: { enabled: true, cpuPct: 90, ramPct: 90, diskPct: 90 } },
};

const DEFAULTS: State = {
  schema: 2,
  theme: "system",
  lang: "tr",
  motion: "system",
  homeState: "development",
  dock: { position: "bottom", compact: false, autoHideInFocus: true, order: [...MODULE_IDS], pinned: MODULE_IDS.filter((x) => x !== "island") },
  dockKnown: [...MODULE_IDS],
  favorites: [],
  recentCommands: [],
  projectsView: "gallery",
  island: "workspace",
  prefs: DEFAULT_PREFS,
};

const KEY = "s-experience-v1";
type Listener = (s: State, changed: (keyof State)[]) => void;

// ── validation helpers ──
type U = unknown;
const obj = (v: U): Record<string, U> => (v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, U>) : {});
const one = <T,>(v: U, list: readonly T[], d: T): T => (list.includes(v as T) ? (v as T) : d);
const bool = (v: U, d: boolean) => (typeof v === "boolean" ? v : d);
const int = (v: U, min: number, max: number, d: number) => (typeof v === "number" && Number.isFinite(v) ? Math.min(max, Math.max(min, Math.round(v))) : d);
const strs = (v: U, allow?: readonly string[]) => (Array.isArray(v) ? [...new Set(v.filter((x): x is string => typeof x === "string" && (!allow || allow.includes(x))))] : null);

export function validatePrefs(raw: U): Prefs {
  const r = obj(raw), D = DEFAULT_PREFS;
  const n = obj(r.notify), i = obj(r.island), k = obj(r.keys), g = obj(k.go), p = obj(r.perf), pr = obj(r.privacy), f = obj(r.focus), a = obj(r.app), sy = obj(r.system), ss = obj(sy.sources), sa = obj(sy.alerts);
  const go: Record<string, string> = {};
  for (const id of Object.keys(GO_DEFAULT)) { const v = g[id]; go[id] = typeof v === "string" && /^[a-z0-9,.]$/.test(v) ? v : GO_DEFAULT[id]; }
  return {
    startScreen: one(r.startScreen, ["home", "projects", "workspaces", "focus", "timeline", "assistant"] as const, D.startScreen),
    clock: one(r.clock, ["24h", "12h"] as const, D.clock), dateFmt: one(r.dateFmt, ["long", "numeric", "iso"] as const, D.dateFmt),
    notify: { system: bool(n.system, D.notify.system), ai: bool(n.ai, D.notify.ai), automations: bool(n.automations, D.notify.automations), quietInFocus: bool(n.quietInFocus, D.notify.quietInFocus) },
    accent: one(r.accent, ["signal", "graphite"] as const, D.accent), density: one(r.density, ["comfortable", "compact", "spacious"] as const, D.density),
    textScale: one(r.textScale, [100, 110, 125] as const, D.textScale), glass: bool(r.glass, D.glass),
    dockTips: one(r.dockTips, ["on", "delay", "off"] as const, D.dockTips), dockAlwaysHide: bool(r.dockAlwaysHide, D.dockAlwaysHide),
    island: { enabled: bool(i.enabled, D.island.enabled), expand: one(i.expand, ["click", "hover"] as const, D.island.expand), size: one(i.size, ["s", "m", "l"] as const, D.island.size),
      ai: bool(i.ai, D.island.ai), focus: bool(i.focus, D.island.focus), system: bool(i.system, D.island.system), media: bool(i.media, D.island.media), automations: bool(i.automations, D.island.automations),
      hideFullscreen: bool(i.hideFullscreen, D.island.hideFullscreen), monitor: one(i.monitor, ["primary", "active", "cursor"] as const, D.island.monitor), startup: bool(i.startup, D.island.startup) },
    keys: { command: one(k.command, ["Ctrl+K", "Ctrl+Space", "Alt+Space"] as const, D.keys.command), go },
    perf: { profile: one(p.profile, ["standard", "low", "high", "custom"] as const, D.perf.profile), quality: one(p.quality, ["low", "medium", "high"] as const, D.perf.quality),
      renderScale: one(p.renderScale, [1, 1.25, 1.5, 1.75, 2] as const, D.perf.renderScale), effects: bool(p.effects, D.perf.effects), background: one(p.background, ["pause", "reduce"] as const, D.perf.background) },
    privacy: { activity: one(pr.activity, ["off", "projects", "apps"] as const, D.privacy.activity), aiShare: one(pr.aiShare, ["never", "ask"] as const, D.privacy.aiShare), telemetry: bool(pr.telemetry, D.privacy.telemetry), logs: bool(pr.logs, D.privacy.logs) },
    focus: { preset: one(f.preset, ["25/5", "50/10", "90/15", "free", "custom"] as const, D.focus.preset), customMin: int(f.customMin, 5, 180, D.focus.customMin), breakMin: int(f.breakMin, 1, 60, D.focus.breakMin),
      ambient: one(f.ambient, ["silent", "space", "rain", "workspace"] as const, D.focus.ambient), hideDock: bool(f.hideDock, D.focus.hideDock), goal: typeof f.goal === "string" ? f.goal.slice(0, 120) : D.focus.goal },
    app: { closeAction: one(a.closeAction, ["ask", "tray", "quit"] as const, D.app.closeAction) },
    system: { enabled: bool(sy.enabled, D.system.enabled), profile: one(sy.profile, ["balanced", "economy", "detailed"] as const, D.system.profile),
      history: bool(sy.history, D.system.history), historyDays: one(sy.historyDays, [1, 7, 30] as const, D.system.historyDays), background: bool(sy.background, D.system.background),
      sources: { gpuVendor: bool(ss.gpuVendor, D.system.sources.gpuVendor), processes: bool(ss.processes, D.system.sources.processes), services: bool(ss.services, D.system.sources.services),
        ports: bool(ss.ports, D.system.sources.ports), docker: bool(ss.docker, D.system.sources.docker), wsl: bool(ss.wsl, D.system.sources.wsl) },
      alerts: { enabled: bool(sa.enabled, D.system.alerts.enabled), cpuPct: int(sa.cpuPct, 50, 99, D.system.alerts.cpuPct), ramPct: int(sa.ramPct, 50, 99, D.system.alerts.ramPct), diskPct: int(sa.diskPct, 50, 99, D.system.alerts.diskPct) } },
  };
}

/** Validate a whole stored record (any version). Returns the state plus what was repaired. */
export function validateState(raw: U): { state: State; repaired: string[] } {
  const r = obj(raw); const repaired: string[] = []; const D = DEFAULTS;
  const pick = <T,>(k: string, v: T, d: T) => { if (r[k] !== undefined && v !== r[k] && JSON.stringify(v) !== JSON.stringify(r[k])) repaired.push(k); return v ?? d; };
  const d = obj(r.dock);
  const order0 = strs(d.order, MODULE_IDS) ?? [...D.dock.order];
  const pinned0 = strs(d.pinned, MODULE_IDS) ?? [...D.dock.pinned];
  // migration: v1 records have no dockKnown → they knew the Phase 01B.1/01B.2 modules (+ focus/island registered but unpinned)
  const known = strs(r.dockKnown, MODULE_IDS) ?? (r.schema === undefined ? ["home", "projects", "workspaces", "system", "storage", "ai", "knowledge", "atlas", "command", "focus", "island"] : [...MODULE_IDS]);
  const fresh = MODULE_IDS.filter((id) => !known.includes(id));
  let order = order0.filter((x) => MODULE_IDS.includes(x)); let pinned = pinned0;
  if (fresh.length) {
    const at = order.indexOf("command"); const add = fresh.filter((x) => !order.includes(x));
    order = at < 0 ? [...order, ...add] : [...order.slice(0, at), ...add, ...order.slice(at)];
    pinned = [...new Set([...pinned, ...fresh.filter((x) => x !== "island")])];
  }
  for (const id of MODULE_IDS) if (!order.includes(id)) order.push(id); // every module is reachable from the dock list
  if (!pinned.length) pinned = ["home"];
  const state: State = {
    schema: 2,
    theme: pick("theme", one(r.theme, ["system", "dark", "light"] as const, D.theme), D.theme),
    lang: pick("lang", one(r.lang, ["tr", "en"] as const, D.lang), D.lang),
    motion: pick("motion", one(r.motion, ["system", "full", "reduced"] as const, D.motion), D.motion),
    homeState: pick("homeState", one(r.homeState, ["neutral", "development", "gamedev", "study", "focus"] as const, D.homeState), D.homeState),
    dock: { position: one(d.position, ["bottom", "left"] as const, D.dock.position), compact: bool(d.compact, D.dock.compact), autoHideInFocus: bool(d.autoHideInFocus, D.dock.autoHideInFocus), order, pinned },
    dockKnown: [...MODULE_IDS],
    favorites: strs(r.favorites) ?? [...D.favorites],
    recentCommands: (strs(r.recentCommands) ?? []).slice(0, 5),
    projectsView: one(r.projectsView, ["gallery", "list"] as const, D.projectsView),
    island: one(r.island, ["idle", "workspace", "focus", "ai", "background", "warning", "automation"] as const, D.island),
    prefs: validatePrefs(r.prefs),
  };
  if (r.prefs !== undefined && JSON.stringify(state.prefs) !== JSON.stringify({ ...DEFAULT_PREFS, ...obj(r.prefs) })) repaired.push("prefs");
  return { state, repaired };
}

/** What happened when the stored record was read (shown in Settings › Privacy › Local data). */
export const loadReport: { status: "fresh" | "ok" | "migrated" | "repaired" | "corrupt"; repaired: string[] } = { status: "fresh", repaired: [] };

function load(): State {
  let text: string | null = null;
  try { text = kv.get(KEY); } catch { /* storage blocked */ }
  if (text == null) { if (settingsReport) loadReport.status = settingsReport.status; return structuredClone(DEFAULTS); }
  let raw: U;
  try { raw = JSON.parse(text); } catch { loadReport.status = "corrupt"; return structuredClone(DEFAULTS); }
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) { loadReport.status = "corrupt"; return structuredClone(DEFAULTS); }
  const { state, repaired } = validateState(raw);
  loadReport.repaired = repaired;
  loadReport.status = (raw as { schema?: unknown }).schema === undefined ? "migrated" : repaired.length ? "repaired" : "ok";
  // native: Rust already validated the stored record; report what it found there
  if (settingsReport) { loadReport.status = settingsReport.status; loadReport.repaired = settingsReport.repaired; }
  return state;
}

let state: State = load();
const listeners = new Set<Listener>();
const persist = () => { try { kv.set(KEY, JSON.stringify(state)); } catch { /* ignore */ } };

export const store = {
  get: () => state,
  set(patch: Partial<State>) {
    const changed = Object.keys(patch) as (keyof State)[];
    state = { ...state, ...patch };
    persist();
    listeners.forEach((l) => l(state, changed));
  },
  /** Patch preferences (deep for one level of nesting). */
  setPrefs(patch: Partial<Prefs>) { store.set({ prefs: { ...state.prefs, ...patch } }); },
  subscribe(l: Listener) { listeners.add(l); return () => listeners.delete(l); },
  reset() { try { kv.remove(KEY); } catch { /* ignore */ } state = structuredClone(DEFAULTS); loadReport.status = "fresh"; listeners.forEach((l) => l(state, Object.keys(state) as (keyof State)[])); },
  defaults: () => structuredClone(DEFAULTS),
};

// URL overrides for review/QA (?theme=light&lang=en&motion=reduced&home=focus)
const q = new URLSearchParams(location.search);
const ov: Partial<State> = {};
// URL parameters are untrusted: only listed values are applied (Phase 03S)
const qp = <T extends string>(k: string, allowed: readonly T[]): T | null => { const v = q.get(k); return v !== null && (allowed as readonly string[]).includes(v) ? (v as T) : null; };
const qTheme = qp<Theme>("theme", ["system", "dark", "light"]), qLang = qp<Lang>("lang", ["tr", "en"]), qMotion = qp<Motion>("motion", ["system", "full", "reduced"]);
const qHome = qp<HomeState>("home", ["neutral", "development", "gamedev", "study", "focus"]), qDock = qp<DockPos>("dock", ["bottom", "left"]);
if (qTheme) ov.theme = qTheme;
if (qLang) ov.lang = qLang;
if (qMotion) ov.motion = qMotion;
if (qHome) ov.homeState = qHome;
if (qDock) ov.dock = { ...state.dock, position: qDock };
if (q.has("fresh")) { state = structuredClone(DEFAULTS); }
if (Object.keys(ov).length) state = { ...state, ...ov };
