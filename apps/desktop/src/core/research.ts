// Phase 25 — S Web Intelligence status shared by Home and the Research Studio. Read once when a surface asks and again
// when Rust reports a change (the event carries no data). Nothing polls; no question or source text is kept here.
import { listen } from "@tauri-apps/api/event";
import { commands, type ResStatus_Serialize as Status } from "../ipc/bindings";

let st: Status | null = null; let started = false; let seq = 0; let timer = 0;
const subs = new Set<(s: Status | null) => void>();
/** Research changed (a run advanced, a record was edited): views that show one research read it again. */
const changed = new Set<() => void>();
export const resState = () => st;
export function setRes(s: Status) { seq++; st = s; subs.forEach((f) => f(st)); }
export async function refreshRes() {
  const my = ++seq;
  // refused while the module is off
  const s = await commands.researchGetStatus().catch(() => null);
  if (my !== seq) return;
  st = s; subs.forEach((f) => f(st));
}
function start() {
  if (started) return;
  started = true;
  void listen("research://changed", () => {
    changed.forEach((f) => f());
    if (subs.size && !timer) timer = window.setTimeout(() => { timer = 0; void refreshRes(); }, 120);
  }).catch(() => {});
}
export function onRes(f: (s: Status | null) => void) {
  subs.add(f); start();
  if (st) f(st);
  void refreshRes();
  return () => { subs.delete(f); };
}
export function onResChanged(f: () => void) { changed.add(f); start(); return () => { changed.delete(f); }; }

/** Approval tokens of plans the user is looking at (memory only; single use, bound to the plan hash in Rust). */
const tokens = new Map<string, string>();
export const keepToken = (id: string, token: string | null | undefined) => { if (token) tokens.set(id, token); else tokens.delete(id); };
export const takeToken = (id: string) => { const t = tokens.get(id) ?? null; tokens.delete(id); return t; };
export const hasToken = (id: string) => tokens.has(id);
