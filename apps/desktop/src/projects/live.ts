// Shared live project state (Phase 04, native only). One cache for Projects, Project Details, Home, S Command,
// Atlas and the Island context — framework-free so vanilla and React surfaces read the same data.
// - Nothing is scanned automatically: list/roots are read from S's database; scans start only on user action.
// - While a scan runs, its status is polled (700 ms) and the list reloads when Rust reports `projects://scan-done`.
// - Live projects never mix with the prototype's demo projects (data/projects.ts), which the browser build shows.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { commands, type ProjectSummary, type RootInfo, type ScanStatus, type Tech, type RunningRow, type RuntimeState } from "../ipc/bindings";
import { isNative } from "../platform/native";

export interface LiveProjects {
  loaded: boolean;
  error: string | null;
  projects: ProjectSummary[];
  roots: RootInfo[];
  scan: ScanStatus;
  running: Map<string, RuntimeState>;
  /** last project the user opened from S in this session (Island / Command context) */
  context: { id: string; name: string } | null;
}

const IDLE: ScanStatus = { phase: "idle", rootId: null, dirsVisited: 0, found: 0 };
const st: LiveProjects = { loaded: false, error: null, projects: [], roots: [], scan: IDLE, running: new Map(), context: null };
type L = (s: LiveProjects) => void;
const subs = new Set<L>();
const emit = () => subs.forEach((f) => f(st));
let poll = 0;
let unlisten: UnlistenFn | null = null;

export const projectsState = (): LiveProjects => st;
export function onProjects(f: L): () => void {
  subs.add(f);
  if (subs.size === 1) void start();
  return () => { subs.delete(f); if (!subs.size) stop(); };
}

export function errKey(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return typeof k === "string" && /^errors\.[a-zA-Z.]+$/.test(k) ? k : "errors.projects.db";
}

async function start() {
  if (!isNative) return;
  await reload();
  if (!unlisten) unlisten = await listen("projects://scan-done", () => { void reload(); });
  await refreshScan();
}
function stop() {
  clearTimeout(poll); poll = 0;
  unlisten?.(); unlisten = null;
}

export async function reload() {
  if (!isNative) return;
  try {
    const [projects, roots] = await Promise.all([commands.projectsList(), commands.projectsListRoots()]);
    st.projects = projects; st.roots = roots; st.loaded = true; st.error = null;
  } catch (e) { st.error = errKey(e); st.loaded = true; }
  emit();
}

async function refreshScan() {
  clearTimeout(poll);
  try { st.scan = await commands.projectsGetScanStatus(); } catch { st.scan = IDLE; }
  emit();
  if (st.scan.phase !== "idle" && subs.size) poll = window.setTimeout(() => { void refreshScan(); }, 700);
}

export async function pickRoot(kind: "single" | "parent"): Promise<RootInfo | null> {
  const r = await commands.projectsPickRoot(kind);
  await reload(); await refreshScan();
  return r;
}
export async function rescan(rootId: number | null = null) { await commands.projectsStartScan(rootId); await refreshScan(); }
export async function cancelScan() { await commands.projectsCancelScan(); await refreshScan(); }
export async function removeRoot(id: number) { await commands.projectsRemoveRoot(id); await reload(); }
export async function update(id: string, patch: { favorite?: boolean | null; archived?: boolean | null; hidden?: boolean | null; category?: string | null; notes?: string | null }) {
  await commands.projectsUpdate(id, { favorite: patch.favorite ?? null, archived: patch.archived ?? null, hidden: patch.hidden ?? null, category: patch.category ?? null, notes: patch.notes ?? null });
  const p = st.projects.find((x) => x.id === id);
  if (p) { if (patch.favorite != null) p.favorite = patch.favorite; if (patch.archived != null) p.archived = patch.archived; if (patch.hidden != null) p.hidden = patch.hidden; if (patch.category != null) p.category = patch.category; }
  emit();
}
export async function removeProject(id: string) { await commands.projectsRemove(id); await reload(); }
export async function refreshRunning() {
  try { const rows: RunningRow[] = await commands.projectsListRunning(); st.running = new Map(rows.map((r) => [r.id, r.state])); emit(); } catch { /* telemetry off: states stay unknown */ }
}
/** The user opened a project in S (details). Recorded as S's own interaction; also the Island/Command context. */
export function setOpened(p: { id: string; name: string }) {
  st.context = { id: p.id, name: p.name };
  void commands.projectsSetOpened(p.id).catch(() => {});
  emit();
}

// ── presentation helpers (pure) ──
export const TECH_LABEL: Record<Tech, string> = {
  node: "Node.js", react: "React", nextJs: "Next.js", vue: "Vue", python: "Python", fastApi: "FastAPI", django: "Django", flask: "Flask", rust: "Rust", tauri: "Tauri",
  unity: "Unity", unreal: "Unreal Engine", dotNet: ".NET", java: "Java", go: "Go", cpp: "C/C++", dockerCompose: "Docker Compose", flutter: "Flutter", git: "Git",
};
export type Kind = "game" | "web" | "backend" | "desktop" | "mobile" | "native" | "unknown";
/** Primary product type from detected technologies (first match wins; "unknown" when nothing was proven). */
export function kindOf(techs: Tech[]): Kind {
  const h = (t: Tech) => techs.includes(t);
  if (h("unity") || h("unreal")) return "game";
  if (h("flutter")) return "mobile";
  if (h("tauri")) return "desktop";
  if (h("react") || h("nextJs") || h("vue")) return "web";
  if (h("fastApi") || h("django") || h("flask") || h("go") || h("java") || h("dotNet") || h("python") || h("node")) return "backend";
  if (h("rust") || h("cpp")) return "native";
  return "unknown";
}
/** Technologies shown on cards (Git is a property, not a stack item). */
export const stackOf = (techs: Tech[]) => techs.filter((t) => t !== "git");
