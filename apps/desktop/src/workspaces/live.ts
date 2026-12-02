// Shared live workspace state (Phase 05, native only). One cache for Workspaces, Home, Projects, S Command, Island
// and Atlas — framework-free so vanilla and React surfaces read the same data.
// - Nothing runs in the background: the list is read on demand; activation progress arrives as Rust events
//   (`workspaces://progress`) only while an activation the user confirmed is running.
// - Activation is always plan → confirmation dialog → execute (the plan lives in Rust behind a single-use token).
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { commands, type ActivationPlan, type ActivationStatus, type AppRef, type Workspace } from "../ipc/bindings";
import { isNative } from "../platform/native";
import { t } from "../core/i18n";
import * as focus from "../core/focus";
import { toast } from "../components/ui";
import "../core/i18n-workspaces";
import "../styles/workspaces-live.css"; // plan dialog + Home line are used outside the Workspaces screen

export interface LiveWorkspaces {
  loaded: boolean;
  error: string | null;
  list: Workspace[];
  /** last progress report of the running / most recent activation in this session */
  run: ActivationStatus | null;
}

const st: LiveWorkspaces = { loaded: false, error: null, list: [], run: null };
type L = (s: LiveWorkspaces) => void;
const subs = new Set<L>();
const emit = () => subs.forEach((f) => f(st));
let unlisten: UnlistenFn | null = null;

export const workspacesState = (): LiveWorkspaces => st;
export function onWorkspaces(f: L): () => void {
  subs.add(f);
  if (subs.size === 1) void start();
  return () => { subs.delete(f); if (!subs.size) stop(); };
}

export function errKey(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return typeof k === "string" && /^(errors|ws)\.[a-zA-Z.]+$/.test(k) ? k : "errors.workspaces.db";
}

let focusedRun = 0;
async function start() {
  if (!isNative) return;
  await reload();
  if (!unlisten) unlisten = await listen<ActivationStatus>("workspaces://progress", (e) => onProgress(e.payload));
  try { const s = await commands.workspacesGetStatus(); if (s) st.run = s; emit(); } catch { /* none */ }
}
function stop() { unlisten?.(); unlisten = null; }

function onProgress(s: ActivationStatus) {
  st.run = s; emit();
  if (s.finishedAt != null) {
    void reload();
    // Focus starts only if the user chose it for this workspace, and only after a (partly) successful activation
    if (s.focus.start && focusedRun !== s.run && (s.state === "active" || s.state === "partiallyActive") && focus.focusState().status === "idle") {
      focusedRun = s.run;
      focus.start({ preset: s.focus.minutes === 50 ? "50/10" : s.focus.minutes === 25 ? "25/5" : "custom", goal: s.workspaceName });
    }
  }
}

export async function reload() {
  if (!isNative) return;
  try { st.list = await commands.workspacesList(); st.loaded = true; st.error = null; } catch (e) { st.error = errKey(e); st.loaded = true; }
  emit();
}

/** Plan → confirmation dialog → execute. Returns true when an activation started. */
export async function activate(id: string): Promise<boolean> {
  let plan: ActivationPlan;
  try { plan = await commands.workspacesPlanActivation(id); } catch (e) { toast(t(errKey(e))); return false; }
  emit(); // "awaiting confirmation"
  return confirmAndRun(plan);
}

export async function restore(snapshotId: number, launchMissing: boolean): Promise<boolean> {
  let plan: ActivationPlan;
  try { plan = await commands.workspacesPlanRestore(snapshotId, launchMissing); } catch (e) { toast(t(errKey(e))); return false; }
  return confirmAndRun(plan);
}

async function confirmAndRun(plan: ActivationPlan): Promise<boolean> {
  const { planDialog } = await import("./planDialog");
  const c = await planDialog(plan);
  if (!c) { void commands.workspacesDiscardPlan(plan.token).catch(() => {}); void reload(); return false; }
  try { await commands.workspacesExecute(c); return true; } catch (e) { toast(t(errKey(e))); void reload(); return false; }
}

export async function cancelRun() { try { await commands.workspacesCancel(); } catch { /* nothing running */ } }

// ── presentation helpers (pure) ──
export const appKey = (a: AppRef) => (a.kind === "known" ? `k:${a.id}` : a.id);
export const sameApp = (a: AppRef, b: AppRef) => appKey(a) === appKey(b);
export const ROOMS = ["development", "gamedev", "study", "creative", "gaming", "personal"] as const;
export type RoomId = (typeof ROOMS)[number];
export const running = (s: ActivationStatus | null) => !!s && s.finishedAt == null;
/** The workspace S activated most recently (only S's own activations count). */
export const currentWs = () => st.list.find((w) => w.current) ?? null;
export const favorites = () => st.list.filter((w) => w.favorite && !w.archived && w.spec);
