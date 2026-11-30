// Minimal observable store with per-browser persistence (localStorage). Prototype-only state.
export type Theme = "system" | "dark" | "light";
export type Lang = "tr" | "en";
export type Motion = "system" | "full" | "reduced";
export type HomeState = "neutral" | "development" | "gamedev" | "study" | "focus";
export type DockPos = "bottom" | "left";
export type IslandScenario = "idle" | "workspace" | "focus" | "ai" | "background" | "warning";

export interface State {
  theme: Theme;
  lang: Lang;
  motion: Motion;
  homeState: HomeState;
  dock: { position: DockPos; compact: boolean; autoHideInFocus: boolean; order: string[]; pinned: string[] };
  favorites: string[];
  recentCommands: string[];
  projectsView: "gallery" | "list";
  island: IslandScenario;
  dockV2?: boolean;
}

const DEFAULTS: State = {
  theme: "system",
  lang: "tr",
  motion: "system",
  homeState: "development",
  dock: { position: "bottom", compact: false, autoHideInFocus: true, order: ["home", "projects", "workspaces", "system", "storage", "ai", "knowledge", "atlas", "command"], pinned: ["home", "projects", "workspaces", "system", "storage", "ai", "knowledge", "atlas", "command"] },
  favorites: ["s", "afet360", "wrong-floor"],
  recentCommands: [],
  projectsView: "gallery",
  island: "workspace",
};

const KEY = "s-experience-v1";
type Listener = (s: State, changed: (keyof State)[]) => void;

function load(): State {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) || "null");
    if (raw && typeof raw === "object") {
      const dock = { ...DEFAULTS.dock, ...(raw.dock || {}) };
      // Phase 01B.2 migration: docks saved before the Intelligence modules existed get them once (before "command")
      const NEW = ["system", "storage", "ai", "knowledge", "atlas"];
      if (!raw.dockV2) { const missing = NEW.filter((id) => !dock.order.includes(id)); const at = dock.order.indexOf("command"); dock.order = at < 0 ? [...dock.order, ...missing] : [...dock.order.slice(0, at), ...missing, ...dock.order.slice(at)]; dock.pinned = [...new Set([...dock.pinned, ...missing])]; }
      return { ...DEFAULTS, ...raw, dock, dockV2: true };
    }
  } catch { /* private mode etc. */ }
  return structuredClone(DEFAULTS);
}

let state: State = load();
const listeners = new Set<Listener>();

export const store = {
  get: () => state,
  set(patch: Partial<State>) {
    const changed = Object.keys(patch) as (keyof State)[];
    state = { ...state, ...patch };
    try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* ignore */ }
    listeners.forEach((l) => l(state, changed));
  },
  subscribe(l: Listener) { listeners.add(l); return () => listeners.delete(l); },
  reset() { try { localStorage.removeItem(KEY); } catch { /* ignore */ } state = structuredClone(DEFAULTS); listeners.forEach((l) => l(state, Object.keys(state) as (keyof State)[])); },
};

// URL overrides for review/QA (?theme=light&lang=en&motion=reduced&home=focus)
const q = new URLSearchParams(location.search);
const ov: Partial<State> = {};
if (q.get("theme")) ov.theme = q.get("theme") as Theme;
if (q.get("lang")) ov.lang = q.get("lang") as Lang;
if (q.get("motion")) ov.motion = q.get("motion") as Motion;
if (q.get("home")) ov.homeState = q.get("home") as HomeState;
if (q.get("dock")) ov.dock = { ...state.dock, position: q.get("dock") as DockPos };
if (q.has("fresh")) { state = structuredClone(DEFAULTS); }
if (Object.keys(ov).length) state = { ...state, ...ov };
