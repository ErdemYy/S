// Phase 26 — S Session Studio status shared by Home and the Studio. Read once when a surface asks and again when Rust
// reports a change (the event carries no data). Nothing polls.
import { listen } from "@tauri-apps/api/event";
import { commands, type SesPlan_Serialize as SesPlan, type SesStatus_Serialize as SesStatus } from "../ipc/bindings";

let st: SesStatus | null = null; let started = false; let seq = 0; let timer = 0;
const subs = new Set<(s: SesStatus | null) => void>();
const changed = new Set<() => void>();
export const sesState = () => st;
export async function refreshSes() {
  const my = ++seq;
  const s = await commands.sessionGetStatus().catch(() => null); // refused while the module is off
  if (my !== seq) return;
  st = s; subs.forEach((f) => f(st));
}
function start() {
  if (started) return;
  started = true;
  void listen("session://changed", () => {
    changed.forEach((f) => f());
    if (subs.size && !timer) timer = window.setTimeout(() => { timer = 0; void refreshSes(); }, 120);
  }).catch(() => {});
}
export function onSes(f: (s: SesStatus | null) => void) { subs.add(f); start(); if (st) f(st); void refreshSes(); return () => { subs.delete(f); }; }
export function onSesChanged(f: () => void) { changed.add(f); start(); return () => { changed.delete(f); }; }

/** What the preview view was opened for: an interrupted run to finish (memory only). */
let resume: { id: string; run: string } | null = null;
export const keepResume = (id: string, run: string) => { resume = { id, run }; };
export const takeResume = (id: string) => { const r = resume?.id === id ? resume.run : null; resume = null; return r; };
export type { SesPlan };
