// Phase 22 — what the Developer Hub and S Terminal are doing now, shared by Home, S Command, Project Details and the hub.
// Loaded once when a surface asks and again when Rust reports a change (the events carry no data). Nothing polls.
import { listen } from "@tauri-apps/api/event";
import { commands, type DevRunList_Serialize as RunList, type TermInfo_Serialize as Term } from "../ipc/bindings";

export interface DevState { runs: RunList; terms: Term[] }
let st: DevState | null = null; let started = false; let seq = 0; let timer = 0;
const subs = new Set<(s: DevState | null) => void>();
export const devState = () => st;
export async function refreshDev() {
  const my = ++seq;
  // either module can be off: the other one is still shown
  const [runs, terms] = await Promise.all([commands.developerListRuns(null).catch(() => null), commands.terminalList().catch(() => [])]);
  if (my !== seq) return;
  st = { runs: runs ?? { profiles: [], live: [], results: [] }, terms };
  subs.forEach((f) => f(st));
}
export function onDev(f: (s: DevState | null) => void) {
  subs.add(f);
  if (!started) {
    started = true;
    const on = () => { if (subs.size && !timer) timer = window.setTimeout(() => { timer = 0; void refreshDev(); }, 150); };
    void listen("developer://changed", on).catch(() => {}); void listen("terminal://changed", on).catch(() => {});
  }
  if (st) f(st);
  void refreshDev();
  return () => { subs.delete(f); };
}
