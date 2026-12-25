// Hash router: #/home · #/projects · #/projects/<id>[/<tab>] · #/workspaces[/<room>[/<workspace id>[/<pane>]]]
export type IntelName = "system" | "storage" | "ai" | "knowledge" | "atlas";
export const INTEL: IntelName[] = ["system", "storage", "ai", "knowledge", "atlas"];
export type ProdName = "automations" | "timeline" | "focus" | "assistant" | "settings" | "control" | "intelligence" | "center" | "backup" | "developer" | "vision" | "research" | "sessions" | "notes";
export const PROD: ProdName[] = ["automations", "timeline", "focus", "assistant", "settings", "control", "intelligence", "center", "backup", "developer", "vision", "research", "sessions", "notes"];
export interface Route { name: "home" | "projects" | "project" | "workspaces" | IntelName | ProdName; params: Record<string, string>; }
type Handler = (r: Route, prev: Route | null) => void;

export function parse(hash = location.hash): Route {
  const parts = hash.replace(/^#\/?/, "").split("/").filter(Boolean).map(decodeURIComponent);
  if (parts[0] === "projects" && parts[1]) return { name: "project", params: { id: parts[1], tab: parts[2] || "overview" } };
  if (parts[0] === "projects") return { name: "projects", params: {} };
  // #/<intel>[/<view>[/<selection>]]  e.g. #/system/docker/agnobet-postgres
  if ((INTEL as string[]).includes(parts[0]) || (PROD as string[]).includes(parts[0])) return { name: parts[0] as IntelName | ProdName, params: { view: parts[1] || "", sel: parts.slice(2).join("/") } };
  if (parts[0] === "workspaces") return { name: "workspaces", params: { room: parts[1] || "development", ws: parts[2] || "", pane: parts[3] || "" } };
  return { name: "home", params: { empty: parts.length ? "" : "1" } };
}

let current: Route | null = null; let lastHash: string | null = null;
const handlers = new Set<Handler>();
export const router = {
  current: () => current,
  /** Synchronous navigation (pushState + immediate render) so View Transitions capture the new DOM. */
  go(target: string, { replace = false } = {}) {
    if (location.hash !== target) history[replace ? "replaceState" : "pushState"](null, "", target);
    this.emit(true);
  },
  onChange(h: Handler) { handlers.add(h); return () => handlers.delete(h); },
  emit(force = false) {
    if (!force && location.hash === lastHash) return; // dedupe popstate + hashchange for one navigation
    lastHash = location.hash;
    const prev = current; current = parse(); handlers.forEach((h) => h(current!, prev));
  },
  start() {
    window.addEventListener("popstate", () => this.emit());
    window.addEventListener("hashchange", () => this.emit());
    this.emit(true);
  },
};
