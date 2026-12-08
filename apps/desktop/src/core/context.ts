// Phase 19 — the one shared work context (ADR-0029). Every surface that needs "the active project", the pending
// approval count, running AI tasks or the unread activity count reads it from here; nothing keeps its own copy.
// The context is built in Rust (`unified_get_context`) from the engines; this module only keeps the last answer
// and refreshes it when an existing engine event says something changed (projects, workspaces, AI tasks,
// automation, Focus, Assistant) — debounced, only while someone is subscribed and the window is visible.
// Native only; the browser prototype has no context (null).
import { listen } from "@tauri-apps/api/event";
import { commands, type UniContext_Serialize as UniContext } from "../ipc/bindings";
import { isNative } from "../platform/native";
import { pageHidden } from "./visibility";

type L = (c: UniContext | null) => void;
let ctx: UniContext | null = null;
const subs = new Set<L>();
let offs: (() => void)[] = [];
let timer = 0; let inflight = false; let again = false; let stale = false;
/** listener generation: a stop() during an async start() makes that start drop what it registered (no duplicates) */
let gen = 0;

export const context = () => ctx;

async function load() {
  if (inflight) { again = true; return; }
  if (pageHidden()) { stale = true; return; }
  inflight = true;
  try { ctx = await commands.unifiedGetContext(); } catch { /* keep the last answer; surfaces show their own empty state */ }
  inflight = false;
  subs.forEach((f) => f(ctx));
  if (again) { again = false; schedule(); }
}

/** Coalesce bursts of engine events into one context read. */
export function schedule(ms = 400) { clearTimeout(timer); timer = window.setTimeout(() => void load(), ms); }

const onVisible = () => { if (!pageHidden() && stale) { stale = false; schedule(0); } };

async function start() {
  if (!isNative) return;
  const my = ++gen;
  document.addEventListener("visibilitychange", onVisible);
  const evs = ["projects://scan-done", "ai://changed", "orch://event", "automation://changed", "focus://changed", "workspaces://progress", "assistant://event", "activity://changed", "control://event"];
  for (const ev of evs) {
    try {
      const off = await listen<{ type?: string }>(ev, (e) => { if ((e.payload as { type?: string } | null)?.type === "delta") return; schedule(); });
      if (my !== gen) { off(); return; } // stopped (or restarted) while starting
      offs.push(off);
    } catch { /* event not available: the context still refreshes on navigation */ }
  }
}
function stop() { gen++; offs.forEach((f) => f()); offs = []; document.removeEventListener("visibilitychange", onVisible); clearTimeout(timer); }

/** Subscribe; the first subscriber starts the event listeners, the last one stops them (no leak, no polling). */
export function onContext(f: L): () => void {
  subs.add(f);
  if (subs.size === 1) { void start(); schedule(0); } else f(ctx);
  return () => { subs.delete(f); if (!subs.size) stop(); };
}

/** For tests / diagnostics: how many surfaces listen right now. */
export const contextSubscribers = () => subs.size;
