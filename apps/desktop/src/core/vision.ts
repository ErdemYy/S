// Phase 23 — what S Vision is doing now, shared by Home and the Studio. Read once when a surface asks and again when
// Rust reports a change (the event carries no data). Nothing polls; no picture is kept here.
import { listen } from "@tauri-apps/api/event";
import { commands, type VisStatus_Serialize as Status } from "../ipc/bindings";

let st: Status | null = null; let started = false; let seq = 0; let timer = 0;
const subs = new Set<(s: Status | null) => void>();
export const visState = () => st;
export function setVis(s: Status) { seq++; st = s; subs.forEach((f) => f(st)); }
export async function refreshVis() {
  const my = ++seq;
  // refused while the module is off
  const s = await commands.visionGetStatus().catch(() => null);
  if (my !== seq) return;
  st = s; subs.forEach((f) => f(st));
}
export function onVis(f: (s: Status | null) => void) {
  subs.add(f);
  if (!started) {
    started = true;
    void listen("vision://changed", () => { if (subs.size && !timer) timer = window.setTimeout(() => { timer = 0; void refreshVis(); }, 80); }).catch(() => {});
  }
  if (st) f(st);
  void refreshVis();
  return () => { subs.delete(f); };
}
