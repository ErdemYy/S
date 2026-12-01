// Persistence adapter (ADR-0012 §1). Screens keep their synchronous get/set calls; in the native app the
// values live in SQLite behind typed IPC:
//   "s-experience-v1"  → settings_get / settings_set / settings_reset (validated field-by-field in Rust)
//   other "s-…" keys    → state_get_all / state_set / state_remove (Rust allow-list decides user vs demo scope)
// Reads come from a cache filled once at boot; writes are queued, coalesced per key and sent one at a time
// (in order). `flush()` resolves when everything queued has reached Rust (used before hide/quit).
import type { LoadStatus, SettingsSnapshot, StateEntry, SError } from "../ipc/bindings";
import { commands } from "../ipc/bindings";

export const SETTINGS_KEY = "s-experience-v1";

let native = false;
const cache = new Map<string, string>();
const queue = new Map<string, string | null>();
let draining: Promise<void> | null = null;

export interface SettingsReport { status: LoadStatus; repaired: string[]; persisted: boolean }
export let settingsReport: SettingsReport | null = null;

const reportError = (key: string, e: SError | unknown) => {
  const code = (e as SError)?.code ?? "INTERNAL";
  // never log values: only which kind of key failed and the error code
  console.warn(`[S] could not save ${key === SETTINGS_KEY ? "settings" : "local state"}: ${code}`);
  window.dispatchEvent(new CustomEvent("s:persist-error", { detail: { code } }));
};

export function initNativeKv(settings: SettingsSnapshot, entries: StateEntry[]) {
  native = true;
  cache.set(SETTINGS_KEY, JSON.stringify(settings.document));
  for (const e of entries) cache.set(e.key, e.value);
  settingsReport = { status: settings.status, repaired: settings.repaired, persisted: settings.persisted };
}

async function drain() {
  while (queue.size) {
    const [key, value] = queue.entries().next().value as [string, string | null];
    queue.delete(key);
    try {
      if (key === SETTINGS_KEY) {
        const r = value === null ? await commands.settingsReset() : await commands.settingsSet(JSON.parse(value));
        settingsReport = { status: r.status, repaired: r.repaired, persisted: r.persisted };
      } else if (value === null) await commands.stateRemove(key);
      else await commands.stateSet(key, value);
    } catch (e) { reportError(key, e); }
  }
}
function enqueue(key: string, value: string | null) {
  queue.set(key, value);
  if (!draining) draining = drain().finally(() => { draining = null; });
}

export const kv = {
  isNative: () => native,
  get(key: string): string | null {
    if (!native) { try { return localStorage.getItem(key); } catch { return null; } }
    return cache.get(key) ?? null;
  },
  set(key: string, value: string) {
    if (!native) { try { localStorage.setItem(key, value); } catch { /* storage blocked */ } return; }
    cache.set(key, value); enqueue(key, value);
  },
  remove(key: string) {
    if (!native) { try { localStorage.removeItem(key); } catch { /* ignore */ } return; }
    cache.delete(key); enqueue(key, null);
  },
  /** stored "s-…" keys with their value length (Settings › Privacy › Local data) */
  entries(): [string, number][] {
    const out: [string, number][] = [];
    if (native) { for (const [k, v] of cache) out.push([k, v.length]); }
    else { try { for (let i = 0; i < localStorage.length; i++) { const k = localStorage.key(i)!; if (k.startsWith("s-")) out.push([k, (localStorage.getItem(k) ?? "").length]); } } catch { /* blocked */ } }
    return out.sort();
  },
  async flush() { while (draining) await draining; },
};
