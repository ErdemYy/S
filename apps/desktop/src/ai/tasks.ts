// Phase 15 — shared AI task state (native only). One cache for the AI Task Studio, Home, S Command and the Atlas.
// - Data comes only from S's orchestrator (`orch_get_overview`). `orch://event` triggers one coalesced reload; there
//   is no polling loop and nothing here estimates progress, cost or quota.
// - Strings from tasks and providers are untrusted: callers render them as React/DOM text, never as HTML.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { commands, type AiTask_Serialize as Task, type AiTaskOverview_Serialize as Overview, type AiTaskState, type AiTaskEvent_Serialize as TaskEvent } from "../ipc/bindings";
import { isNative } from "../platform/native";
import "../core/i18n-orch";

export interface LiveTasks { loaded: boolean; error: string | null; overview: Overview | null; seq: number }
const st: LiveTasks = { loaded: false, error: null, overview: null, seq: 0 };
type L = (s: LiveTasks, e?: TaskEvent) => void;
const subs = new Set<L>();
let unlisten: UnlistenFn | null = null;
let inflight: Promise<void> | null = null;
let again = false;
let timer: ReturnType<typeof setTimeout> | null = null;

export const tasksState = (): LiveTasks => st;
export function onTasks(f: L): () => void {
  subs.add(f);
  if (subs.size === 1) void start();
  else f(st);
  return () => { subs.delete(f); if (!subs.size) stop(); };
}

/** i18n key of an IPC error (orchestrator keys or the shared `errors.*` ones). */
export function errKey(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return typeof k === "string" && /^(errors|orch)\.[a-zA-Z_.]+$/.test(k) ? k : "orch.e.invalid";
}

async function start() {
  if (!isNative) return;
  await reload();
  if (!unlisten && subs.size) unlisten = await listen<TaskEvent>("orch://event", (ev) => {
    // activity events arrive often while a task runs: coalesce them (≤ 2 reloads/s); state changes reload at once
    subs.forEach((f) => f(st, ev.payload));
    if (ev.payload.kind === "activity") { if (!timer) timer = setTimeout(() => { timer = null; void reload(); }, 500); }
    else void reload();
  });
}
function stop() { unlisten?.(); unlisten = null; if (timer) { clearTimeout(timer); timer = null; } }

export function reload(): Promise<void> {
  if (!isNative) return Promise.resolve();
  if (inflight) { again = true; return inflight; }
  inflight = (async () => {
    try { st.overview = await commands.orchGetOverview(); st.error = null; }
    catch (e) { st.error = errKey(e); }
    st.loaded = true; st.seq++; inflight = null; subs.forEach((f) => f(st));
    if (again) { again = false; void reload(); }
  })();
  return inflight;
}

export const LIVE: AiTaskState[] = ["preparingWorkspace", "starting", "running", "waitingForUser"];
export const QUEUE: AiTaskState[] = ["queued", "waitingForDependency"];
export const DONE: AiTaskState[] = ["completed", "failed", "cancelled", "interrupted", "unknown"];
export const isLive = (t: Task) => LIVE.includes(t.state);
export const isDone = (t: Task) => DONE.includes(t.state);
export const tasksFor = (projectId: string) => (st.overview?.tasks ?? []).filter((t) => t.projectId === projectId);

/** Visual class used by the approved state chips (`tstate--*`). Running never means "working" without an event. */
export function visualOf(s: AiTaskState): "idle" | "working" | "waiting" | "reviewing" | "completed" | "blocked" | "unknown" | "unavailable" {
  switch (s) {
    case "running": case "starting": case "preparingWorkspace": return "working";
    case "waitingForUser": case "awaitingApproval": return "waiting";
    case "queued": case "waitingForDependency": return "reviewing";
    case "completed": return "completed";
    case "failed": case "interrupted": return "blocked";
    case "cancelled": return "unavailable";
    case "unknown": return "unknown";
    default: return "idle";
  }
}

/** Elapsed wall time of a started task, or null (never a guess). */
export function elapsed(t: Task, now = Date.now()): string | null {
  if (!t.startedAt) return null;
  const s = Math.max(0, Math.round(((t.endedAt ?? now) - t.startedAt) / 1000));
  const m = Math.floor(s / 60), h = Math.floor(m / 60);
  return h ? `${h}:${String(m % 60).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}` : `${m}:${String(s % 60).padStart(2, "0")}`;
}
