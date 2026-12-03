// Shared live AI state (Phase 07, native only). One cache for the AI Center, Home, S Command, Atlas and Project
// Details. Framework-free so vanilla and React surfaces read the same data.
// - Data comes only from S's AI engine: installation checks, the user's hook consent, metadata-only events from the
//   local bridge and (if the user connected it) Ollama on loopback. Nothing here is estimated or demo data; the
//   browser build keeps the prototype (data/world.ts) with its demo label.
// - `ai://changed` (coalesced by S to ≤ 4/s) triggers one overview reload; there is no polling loop.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { commands, type AiOverview_Serialize, type AiSession_Serialize, type AiSessionState, type ProviderId } from "../ipc/bindings";
import { isNative } from "../platform/native";
import "../core/i18n-ai-core";

export interface LiveAi { loaded: boolean; error: string | null; overview: AiOverview_Serialize | null }
const st: LiveAi = { loaded: false, error: null, overview: null };
type L = (s: LiveAi) => void;
const subs = new Set<L>();
const emit = () => subs.forEach((f) => f(st));
let unlisten: UnlistenFn | null = null;
let inflight: Promise<void> | null = null;
let again = false;

export const aiState = (): LiveAi => st;
export function onAi(f: L): () => void {
  subs.add(f);
  if (subs.size === 1) void start();
  else f(st);
  return () => { subs.delete(f); if (!subs.size) stop(); };
}

export function errKey(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return typeof k === "string" && /^errors\.[a-zA-Z_.]+$/.test(k) ? k : "errors.ai.db";
}

async function start() {
  if (!isNative) return;
  await reload();
  if (!unlisten && subs.size) unlisten = await listen("ai://changed", () => { void reload(); });
}
function stop() { unlisten?.(); unlisten = null; }

/** Reload the overview; concurrent calls coalesce into one follow-up request. */
export function reload(refresh = false): Promise<void> {
  if (!isNative) return Promise.resolve();
  if (inflight) { again = true; return inflight; }
  inflight = (async () => {
    try { st.overview = await (refresh ? commands.aiRefresh() : commands.aiGetOverview()); st.error = null; }
    catch (e) { st.error = errKey(e); }
    st.loaded = true; inflight = null; emit();
    if (again) { again = false; void reload(); }
  })();
  return inflight;
}

/** Visual class used by the approved state chips / office (`tstate--*`). */
export function visual(s: AiSessionState): "idle" | "working" | "waiting" | "reviewing" | "completed" | "blocked" | "unknown" | "unavailable" {
  switch (s) {
    case "working": return "working";
    case "waitingForUser": return "waiting";
    case "testing": return "reviewing";
    case "completed": return "completed";
    case "failed": return "blocked";
    case "disconnected": return "unavailable";
    case "stale": case "unknown": return "unknown";
    default: return "idle";
  }
}

export const OPEN: AiSessionState[] = ["ready", "working", "waitingForUser", "testing", "completed", "failed", "detected"];
export const isOpen = (s: AiSession_Serialize) => OPEN.includes(s.state);
export const sessionsFor = (projectId: string) => (st.overview?.sessions ?? []).filter((s) => s.projectId === projectId);
export const providerName = (p: ProviderId) => st.overview?.providers.find((x) => x.id === p)?.name ?? p;

/** Short label for a provider's own session id (it is the provider's, not S's). */
export const shortId = (id: string | null) => (id ? (id.length > 10 ? `${id.slice(0, 8)}…` : id) : "—");
