// Shared native telemetry hub (framework-free; used by System (React), Home, Command, Atlas, Island).
// - One native subscription per surface; the Rust sampler merges demand, so two surfaces never create two
//   collectors for the same metric.
// - Every frame is merged into ONE shared LiveState: surfaces without their own subscription (Island) read it.
// - Browser prototype (no Tauri): mode "demo", nothing is subscribed, screens keep their labelled demo data.
// - subscribe() returns an idempotent disposer; it is called on route change / unmount, so no subscription,
//   timer or listener outlives its screen.
import { isNative } from "../platform/native";
import { store } from "../core/store";
import { emptyState, mergeFrame } from "./merge";
import { TOPICS, type Client, type Frame, type LiveState, type Rate, type Topic } from "./types";
import type { HistoryRange } from "../ipc/bindings";

type Listener = (s: LiveState, changed: Topic[]) => void;
const state: LiveState = emptyState(isNative ? "native" : "demo");
if (isNative && !store.get().prefs.system.enabled) state.disabled = true;
const listeners = new Set<Listener>();
let active = 0;

const api = () => import("../ipc/bindings").then((m) => m.commands);

export const live = (): LiveState => state;

// The "disabled" flag mirrors Settings › System: when the user switches telemetry back on, surfaces that are
// showing the "off" state must re-subscribe even though no frame has arrived yet (no one may be subscribed).
if (isNative) {
  store.subscribe((s, ch) => {
    if (!ch.includes("prefs")) return;
    const on = s.prefs.system.enabled;
    if (on && state.disabled) { state.disabled = false; notify([...TOPICS]); }
    else if (!on && !state.disabled) { state.disabled = true; notify([...TOPICS]); }
  });
}
export const activeSubscriptions = () => active;

function notify(changed: Topic[]) {
  if (!changed.length) return;
  for (const l of [...listeners]) { try { l(state, changed); } catch (e) { console.error("[S] telemetry listener", e); } }
}

/** Listen to shared state changes without creating a native subscription. */
export function onLive(fn: Listener): () => void {
  listeners.add(fn);
  return () => { listeners.delete(fn); };
}

/** Subscribe a surface to topics at a rate. `fn` is called on every change of any topic (filter by `changed`). */
export function subscribe(client: Client, topics: Topic[], rate: Rate, fn?: Listener): () => void {
  if (fn) listeners.add(fn);
  if (!isNative) return () => { if (fn) listeners.delete(fn); };
  let id: number | null = null; let dead = false;
  active++;
  void Promise.all([api(), import("@tauri-apps/api/core")]).then(async ([c, core]) => {
    if (dead) return;
    const ch = new core.Channel<Frame>();
    ch.onmessage = (f) => { if (!dead) notify(mergeFrame(state, f, Date.now())); };
    try {
      const got = await c.systemSubscribe(client, topics, rate, ch as never);
      if (dead) void c.systemUnsubscribe(got).catch(() => {}); else { id = got; state.error = null; }
    } catch (e) {
      state.error = (e as { messageKey?: string })?.messageKey ?? "errors.system.subscribe";
      notify(topics);
    }
  });
  return () => {
    if (dead) return;
    dead = true; active--;
    if (fn) listeners.delete(fn);
    if (id != null) { const x = id; id = null; void api().then((c) => c.systemUnsubscribe(x)).catch(() => {}); }
  };
}

export const refresh = (t: Topic) => (isNative ? api().then((c) => c.systemRefresh(t)) : Promise.resolve(null));
export const processDetail = (pid: number, start: number) => api().then((c) => c.systemGetProcess(pid, start));
export const history = (metric: string, range: HistoryRange) => api().then((c) => c.systemGetHistory(metric, range));
export const historyStats = () => api().then((c) => c.systemGetHistoryStats());
export const clearHistory = () => api().then((c) => c.systemClearHistory());
export const engineStatus = () => api().then((c) => c.systemGetStatus());
export const sources = () => api().then((c) => c.securityListSources());
export const auditLog = (limit: number) => api().then((c) => c.securityListAudit(limit));
