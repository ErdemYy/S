// Phase 11: Assistant status for other surfaces (in-app S Island, Home). Native only; reads `assistant_get_status`
// when the engine announces a change. Never reads conversations here.
import { listen } from "@tauri-apps/api/event";
import { commands, type AssistantStatus } from "../ipc/bindings";

let st: AssistantStatus | null = null;
const subs = new Set<(s: AssistantStatus | null) => void>();
let started = false; let timer = 0;

async function refresh() { try { st = await commands.assistantGetStatus(); } catch { st = null; } subs.forEach((f) => f(st)); }
function start() {
  if (started) return; started = true;
  void refresh();
  // coalesce bursts (streaming turns emit many events; only turn/message/changed matter)
  void listen<{ type: string }>("assistant://event", (e) => { if (e.payload.type === "delta") return; clearTimeout(timer); timer = window.setTimeout(() => void refresh(), 250); });
}
export const assistantStatus = () => st;
export function onAssistant(f: (s: AssistantStatus | null) => void) { subs.add(f); start(); return () => { subs.delete(f); }; }
