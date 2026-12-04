// Native Focus client (Phase 10). The timer lives in S's native Focus engine (s-activity): monotonic time, sleep /
// clock-change handling, persistence and recovery are all there. This module only
//   - caches the last status the engine returned (every action returns one; `focus://changed` triggers a refresh),
//   - interpolates the displayed seconds between refreshes from `performance.now()` (display only — the engine's
//     figure replaces it on the next status), and
//   - maps the engine's states onto the shared UI shape used by Focus, Home, Island, Command and the Assistant.
// Nothing here counts time that is stored; nothing is written to localStorage.
import { listen } from "@tauri-apps/api/event";
import { commands, type FocusStatus_Serialize as St, type FocusSession_Serialize as Sess, type Mode } from "../ipc/bindings";
import { store } from "./store";

export type Preset = "25/5" | "50/10" | "90/15" | "free" | "custom";
const MODE: Record<Preset, Mode> = { "25/5": "pomodoro", "50/10": "deep", "90/15": "extended", free: "open", custom: "custom" };
const PRESET: Record<Mode, Preset> = { pomodoro: "25/5", deep: "50/10", extended: "90/15", open: "free", custom: "custom" };
const PID = /^p[0-9a-f]{16}$/;

let st: St | null = null; let at = 0; let lastWasBreak = false; let err: string | null = null;
let today: Sess[] = [];
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
export const onChange = (f: () => void) => { subs.add(f); return () => subs.delete(f); };
export const lastError = () => err;

function take(s: St) {
  if (st?.state === "break" && s.state !== "break") lastWasBreak = true;
  else if (s.state !== "completed" && s.state !== "idle") lastWasBreak = false;
  st = s; at = performance.now(); emit();
}
async function refresh() { try { take(await commands.focusGetStatus()); err = null; } catch { err = "errors.focus.unavailable"; } }
async function loadToday() {
  const d0 = new Date().setHours(0, 0, 0, 0);
  try { today = await commands.focusListSessions({ from: d0, to: d0 + 86_400_000 + 3_600_000, limit: 200 }); emit(); } catch { /* keep last */ }
}
// Actions run one after another and each decides on the state left by the previous one, so a quick
// pause → resume (or a click while a request is in flight) never acts on a stale status.
let chain: Promise<unknown> = Promise.resolve();
function queue(f: () => Promise<St> | null) { chain = chain.then(async () => { const p = f(); if (p) await act(p); }).catch(() => {}); }
async function act(p: Promise<St>) {
  try { take(await p); err = null; } catch (e) { const k = (e as { messageKey?: string } | null)?.messageKey; err = typeof k === "string" ? k : "errors.focus.state"; void refresh(); }
  void loadToday();
}

/** elapsed ms of the current phase, interpolated for display while the engine is counting */
function elapsedMs(): number {
  if (!st) return 0;
  const base = (st.state === "break" ? st.breakMs : st.activeMs) ?? 0;
  const run = st.ticking ? performance.now() - at : 0;
  const cap = st.state === "break" ? st.breakPlannedMs : st.plannedMs;
  return cap != null && cap > 0 ? Math.min(cap, base + run) : base + run;
}

export type UiStatus = "idle" | "running" | "paused" | "workDone" | "breakDone";
export function state() {
  const s = st; const live = !!s && s.mode != null; // a live session (work, pause, break, or just completed)
  let status: UiStatus = "idle"; let phase: "work" | "break" = "work";
  if (s && live) {
    if (s.state === "running") status = "running";
    else if (s.state === "paused") status = "paused";
    else if (s.state === "break") { status = s.ticking ? "running" : "paused"; phase = "break"; }
    else if (s.state === "completed") status = "workDone";
  } else if (s?.state === "completed" && lastWasBreak) { status = "breakDone"; phase = "break"; }
  const prefs = store.get().prefs.focus;
  const preset: Preset = live && s?.mode ? PRESET[s.mode] : (prefs.preset as Preset);
  const plannedMs = live ? (phase === "break" ? s?.breakPlannedMs : s?.plannedMs) ?? 0 : 0;
  const free = live && phase === "work" && !s?.plannedMs;
  const el = Math.floor(elapsedMs() / 1000);
  const plannedSec = live ? Math.round(plannedMs / 1000) : presetSec(preset, prefs);
  const left = free ? 0 : Math.max(0, plannedSec - el);
  return {
    status, phase, running: status === "running", left: live ? left : plannedSec, total: plannedSec, elapsed: live ? el : 0, free, preset,
    progress: free || !live ? 0 : Math.min(1, el / (plannedSec || 1)), goal: live ? s?.note ?? "" : prefs.goal,
    project: live ? s?.projectId ?? undefined : undefined, startedAt: live ? s?.startedAt ?? undefined : undefined,
    sessionId: s?.sessionId ?? undefined, pauseReason: s?.pauseReason ?? undefined,
  };
}
function presetSec(p: Preset, f: { customMin: number }) {
  return p === "25/5" ? 1500 : p === "50/10" ? 3000 : p === "90/15" ? 5400 : p === "custom" ? f.customMin * 60 : 0;
}

export function start(o: { preset?: Preset; goal?: string; project?: string; workspace?: string; plan?: string } = {}) { queue(() => startNow(o)); }
function startNow(o: { preset?: Preset; goal?: string; project?: string; workspace?: string; plan?: string }): Promise<St> | null {
  const s = state();
  if (s.status === "paused" && s.phase === "work") return commands.focusResumeSession();
  if (s.status === "running" && s.phase === "work") return null;
  const f = store.get().prefs.focus; const preset = o.preset ?? (f.preset as Preset);
  const note = (o.goal ?? f.goal ?? "").slice(0, 120);
  return commands.focusStartSession({
    mode: MODE[preset], workMin: preset === "custom" ? f.customMin : null, breakMin: preset === "custom" ? f.breakMin : null,
    projectId: o.project && PID.test(o.project) ? o.project : null, workspaceId: o.workspace ?? null, planId: o.plan ?? null, note: note || null,
  });
}
export const pause = () => queue(() => (state().status === "running" && state().phase === "work" ? commands.focusPauseSession() : null));
export const resume = () => queue(() => (state().status === "paused" && state().phase === "work" ? commands.focusResumeSession() : null));
/** End now. Work: the block is cancelled (observed time is kept — the engine never discards real time). Break: skipped. */
export function end() {
  queue(() => {
    const s = state();
    if (s.phase === "break" && (s.status === "running" || s.status === "paused")) return commands.focusSkipBreak();
    if (s.status === "running" || s.status === "paused") return commands.focusCancelSession();
    if (s.status === "workDone") return commands.focusSkipBreak();
    lastWasBreak = false; emit(); return null;
  });
}
/** Back to idle. The native engine keeps time that was observed, so "reset" ends the block like `end`. */
export const reset = end;
export const complete = () => queue(() => commands.focusCompleteSession());
export const extend = (min: number) => queue(() => commands.focusExtendSession(Math.max(1, Math.min(120, Math.round(min)))));
export const startBreak = () => queue(() => commands.focusStartBreak());
/** resolves when every queued action has been applied (tests, sequencing) */
export const settled = () => chain.then(() => undefined);
export function setNote(note: string) {
  const id = st?.sessionId; if (!id || st?.mode == null) return;
  void commands.focusSetNote(id, note.slice(0, 500)).then(() => { if (st) st = { ...st, note: note.slice(0, 500) }; emit(); }).catch(() => {});
}

export function sessions() {
  return today.filter((x) => x.startedAt != null).map((x) => ({
    id: x.id, start: x.startedAt as number, end: (x.endedAt ?? x.startedAt) as number, activeSec: Math.floor((x.activeMs ?? 0) / 1000),
    plannedSec: Math.round((x.plannedMs ?? 0) / 1000), preset: PRESET[x.mode], goal: x.note, project: x.projectId ?? undefined,
    completed: x.state === "completed", pauses: x.intervals.filter((i) => i.kind === "pause").length, state: x.state,
  }));
}

let installed = false;
export function install() {
  if (installed) return; installed = true;
  void listen("focus://changed", () => { void refresh(); void loadToday(); });
  void refresh(); void loadToday();
}
