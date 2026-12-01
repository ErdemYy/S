// Pure frame merge (unit-tested). A frame carries only the topics that changed for that subscriber.
import { TOPICS, type Frame, type LiveState, type Topic } from "./types.ts";

export function emptyState(mode: LiveState["mode"]): LiveState {
  return { mode, disabled: false, error: null, at: {} };
}

/** Merge a frame into the shared state; returns the topics that changed. */
export function mergeFrame(s: LiveState, f: Frame, now: number): Topic[] {
  if (f.disabled) {
    const was = s.disabled;
    s.disabled = true;
    // switched off: forget every value so nothing stale is shown as current
    for (const t of TOPICS) { delete (s as unknown as Record<string, unknown>)[t]; delete s.at[t]; }
    return was ? [] : [...TOPICS];
  }
  s.disabled = false;
  const changed: Topic[] = [];
  for (const t of TOPICS) {
    const v = (f as unknown as Record<string, unknown>)[t];
    if (v != null) { (s as unknown as Record<string, unknown>)[t] = v; s.at[t] = now; changed.push(t); }
  }
  return changed;
}
