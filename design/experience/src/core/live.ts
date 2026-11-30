// Tiny cross-module bus (eagerly loaded, no data): what is "live" right now in the demo and the
// events this session produced. Focus has its own core/focus.ts. Automations and the Assistant
// publish here; S Island, Home and Timeline read it. Prototype state only, never persisted.
import type { L } from "../data/world";

export interface LiveRun { id: string; name: string; step: number; total: number; status: "running" | "succeeded" | "failed" | "stopped" | "blocked" }
/** A runtime ActivityEvent produced in this session (merged into Timeline's demo history). */
export interface SessionEvent { id: string; kind: "automation" | "assistant" | "workspace"; start: number; end: number; title: L; detail: L; project?: string; ref?: string }

let run: LiveRun | null = null;
const events: SessionEvent[] = [];
const ls = new Set<() => void>();
const emit = () => ls.forEach((l) => l());

export const live = {
  run: () => run,
  setRun(r: LiveRun | null) { run = r; emit(); },
  events: () => [...events],
  log(e: Omit<SessionEvent, "id">) { events.push({ ...e, id: `se${events.length + 1}` }); emit(); },
  subscribe(l: () => void) { ls.add(l); return () => ls.delete(l); },
};
