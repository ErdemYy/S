// Shared Focus session (Phase 01B.3). One source of truth for the Focus screen, Home, S Island,
import { pageHidden } from "./visibility";
import { kv } from "../platform/kv";
// S Command, the Assistant and Timeline.
// Timing is derived from wall-clock timestamps (Date.now), never from counting interval ticks:
//   elapsed = accumulated + (now − segmentStart)
// so throttled timers, hidden tabs, screen changes and even reloads cannot drift the timer.
// Rendering ticks only while running AND visible, aligned to whole seconds (≈1 wake-up / s).
import { store } from "./store";
import { isNative } from "../platform/native";
import * as N from "./focus-native";

export type Phase = "work" | "break";
export type Status = "idle" | "running" | "paused" | "workDone" | "breakDone";
export type Preset = "25/5" | "50/10" | "90/15" | "free" | "custom";
/** FocusSession — one completed (or ended early) work block. Prototype data only. */
export interface FocusSession { id: string; start: number; end: number; activeSec: number; plannedSec: number; preset: Preset; goal: string; project?: string; completed: boolean; pauses: number; state?: string }
interface Run { phase: Phase; preset: Preset; plannedSec: number; startedAt: number; accMs: number; segStart: number | null; goal: string; project?: string; pauses: number; done?: boolean }

const RUN_KEY = "s-focus-run-v1"; const HIST_KEY = "s-focus-history-v1";
type L = () => void;
const ls = new Set<L>();
let run: Run | null = null; let timer = 0;
let history: FocusSession[] = [];
const now = () => Date.now();

export function presetMinutes(p: Preset, phase: Phase = "work"): number {
  const f = store.get().prefs.focus;
  if (p === "25/5") return phase === "work" ? 25 : 5;
  if (p === "50/10") return phase === "work" ? 50 : 10;
  if (p === "90/15") return phase === "work" ? 90 : 15;
  if (p === "custom") return phase === "work" ? f.customMin : f.breakMin;
  return phase === "work" ? 0 : f.breakMin; // free: counts up; break uses the custom break length
}

// ── persistence (validated; corrupt data is ignored) ──
function save() { try { if (run) kv.set(RUN_KEY, JSON.stringify(run)); else kv.remove(RUN_KEY); kv.set(HIST_KEY, JSON.stringify(history.slice(-60))); } catch { /* ignore */ } }
function restore() {
  try {
    const r = JSON.parse(kv.get(RUN_KEY) || "null");
    if (r && (r.phase === "work" || r.phase === "break") && typeof r.startedAt === "number" && typeof r.accMs === "number" && typeof r.plannedSec === "number" && ["25/5", "50/10", "90/15", "free", "custom"].includes(r.preset))
      run = { phase: r.phase, preset: r.preset, plannedSec: Math.max(0, r.plannedSec), startedAt: r.startedAt, accMs: Math.max(0, r.accMs), segStart: typeof r.segStart === "number" ? r.segStart : null, goal: String(r.goal ?? "").slice(0, 120), project: typeof r.project === "string" ? r.project : undefined, pauses: +r.pauses || 0, done: !!r.done };
    const h = JSON.parse(kv.get(HIST_KEY) || "[]");
    if (Array.isArray(h)) history = h.filter((x) => x && typeof x.start === "number" && typeof x.end === "number" && x.end >= x.start && typeof x.activeSec === "number");
  } catch { run = null; history = []; }
}

const elapsedMs = (r = run) => (r ? r.accMs + (r.segStart != null ? Math.max(0, now() - r.segStart) : 0) : 0);

function p_focusState() {
  const plannedSec = run?.plannedSec ?? presetMinutes(store.get().prefs.focus.preset) * 60;
  const el = Math.floor(elapsedMs() / 1000);
  const free = !!run && run.plannedSec === 0;
  const left = free ? 0 : Math.max(0, plannedSec - el);
  const status: Status = !run ? "idle" : run.done ? (run.phase === "work" ? "workDone" : "breakDone") : run.segStart != null ? "running" : "paused";
  const total = plannedSec || 1;
  return { status, phase: run?.phase ?? "work", running: status === "running", left: run ? left : plannedSec, total: plannedSec, elapsed: el, free, preset: run?.preset ?? store.get().prefs.focus.preset,
    progress: free ? 0 : run ? Math.min(1, el / total) : 0, goal: run?.goal ?? store.get().prefs.focus.goal, project: run?.project, startedAt: run?.startedAt };
}
export const fmt = (s?: number) => { const f = focusState(); const v = s ?? (f.free ? f.elapsed : f.left); const h = Math.floor(v / 3600); const m = Math.floor((v % 3600) / 60), sec = v % 60; return `${h ? `${h}:` : ""}${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}`; };

const emit = () => ls.forEach((l) => l());
function schedule() {
  clearTimeout(timer); timer = 0;
  if (!run || run.segStart == null || run.done || pageHidden()) return;
  if (run.plannedSec && elapsedMs() >= run.plannedSec * 1000) { p_complete(); return; }
  const wait = 1000 - (elapsedMs() % 1000) + 5; // next whole second of elapsed time
  timer = window.setTimeout(() => { schedule(); emit(); }, wait);
}

function record(completed: boolean) {
  if (!run || run.phase !== "work") return;
  const activeSec = Math.floor(elapsedMs() / 1000);
  if (activeSec < 60 && !completed) return; // < 1 min ended early: not a session
  history.push({ id: `f${run.startedAt}`, start: run.startedAt, end: now(), activeSec: run.plannedSec ? Math.min(activeSec, run.plannedSec) : activeSec, plannedSec: run.plannedSec, preset: run.preset, goal: run.goal, project: run.project, completed, pauses: run.pauses });
}
function p_complete() {
  if (!run) return;
  if (run.segStart != null) { run.accMs = Math.min(run.plannedSec * 1000, run.accMs + now() - run.segStart); run.segStart = null; }
  if (run.phase === "work") record(true);
  run.done = true; save(); emit();
}

// ── commands ──
function p_start(opts: { preset?: Preset; goal?: string; project?: string } = {}) {
  if (run && !run.done) { if (run.segStart == null) { run.segStart = now(); save(); schedule(); emit(); } return; }
  const f = store.get().prefs.focus; const preset = opts.preset ?? f.preset;
  run = { phase: "work", preset, plannedSec: presetMinutes(preset) * 60, startedAt: now(), accMs: 0, segStart: now(), goal: (opts.goal ?? f.goal).slice(0, 120), project: opts.project, pauses: 0 };
  save(); schedule(); emit();
}
function p_pause() {
  if (!run || run.segStart == null) return;
  run.accMs += now() - run.segStart; run.segStart = null; run.pauses++;
  if (run.plannedSec && run.accMs >= run.plannedSec * 1000) { p_complete(); return; }
  save(); schedule(); emit();
}
const p_resume = () => p_start();
/** End the current block now (records the work done so far). */
function p_end() { if (!run) return; if (run.segStart != null) { run.accMs += now() - run.segStart; run.segStart = null; } if (!run.done) record(false); run = null; save(); schedule(); emit(); }
/** Discard the current block without recording it. */
function p_reset() { run = null; save(); schedule(); emit(); }
function p_startBreak() {
  const preset = run?.preset ?? store.get().prefs.focus.preset;
  run = { phase: "break", preset, plannedSec: presetMinutes(preset, "break") * 60, startedAt: now(), accMs: 0, segStart: now(), goal: "", pauses: 0 };
  save(); schedule(); emit();
}
function p_setGoal(goal: string, project?: string) { if (run) { run.goal = goal.slice(0, 120); run.project = project; save(); emit(); } }

const p_sessions = () => [...history];
function p_clearHistory() { history = []; save(); emit(); }

// hidden → visible: reconcile against the wall clock immediately (the timer may have been throttled)
document.addEventListener("visibilitychange", () => { if (isNative) nTick(); else schedule(); if (!pageHidden()) emit(); });
if (isNative) N.install(); else { restore(); schedule(); }

/** QA-only: let `ms` of wall-clock time pass. Implemented by shifting the stored timestamps back (identical to
 *  real time passing, and it survives a reload); a paused block is unaffected, as in reality. */
export const __advance = (ms: number) => {
  if (run) { if (run.segStart != null) run.segStart -= ms; run.startedAt -= ms; save(); }
  schedule(); if (!pageHidden()) emit();
};

// ── public API: native engine in the app, the approved prototype timer in the browser regression suites ──
export type FocusView = ReturnType<typeof p_focusState> & { sessionId?: string; pauseReason?: string };
export const focusState = (): FocusView => (isNative ? N.state() : p_focusState());
export const start = (o: { preset?: Preset; goal?: string; project?: string; workspace?: string; plan?: string } = {}) => (isNative ? N.start(o) : p_start(o));
export const pause = () => (isNative ? N.pause() : p_pause());
export const resume = () => (isNative ? N.resume() : p_resume());
export const end = () => (isNative ? N.end() : p_end());
export const reset = () => (isNative ? N.reset() : p_reset());
export const startBreak = () => (isNative ? N.startBreak() : p_startBreak());
export const setGoal = (goal: string, project?: string) => (isNative ? N.setNote(goal) : p_setGoal(goal, project));
export const sessions = (): FocusSession[] => (isNative ? N.sessions() : p_sessions());
export const clearHistory = () => { if (!isNative) p_clearHistory(); };
/** Native only: finish the block now as completed / add minutes. */
export const complete = () => { if (isNative) N.complete(); };
export const extend = (min: number) => { if (isNative) N.extend(min); };
export const nativeError = () => (isNative ? N.lastError() : null);
/** resolves when queued native actions are applied (immediately in the browser prototype) */
export const settled = (): Promise<void> => (isNative ? N.settled() : Promise.resolve());
export const onFocus = (l: L) => { ls.add(l); return () => ls.delete(l); };

// native display tick: one wake-up per second while counting and visible (the engine owns the real time)
let nTimer = 0;
function nTick() {
  clearTimeout(nTimer); nTimer = 0;
  if (!isNative || pageHidden() || !N.state().running) return;
  nTimer = window.setTimeout(() => { emit(); nTick(); }, 1000);
}
if (isNative) N.onChange(() => { emit(); nTick(); });
