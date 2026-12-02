// Shared live storage state (Phase 06, native only). One cache for Storage, Home, S Command, Atlas, Assistant and
// Settings — framework-free so vanilla and React surfaces read the same data.
// - Nothing is scanned automatically: the overview lists volumes and the roots the user granted; scans start only
//   from an explicit user action (after the scope is shown).
// - While a scan runs its status is polled (600 ms); `storage://scan-done` reloads the overview.
// - Real storage data never mixes with the prototype's demo tree (data/storageState.ts), which the browser build shows.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { commands, type Overview_Serialize, type StorageScanStatus_Serialize, type StorageRoot_Serialize, type Sizes_Serialize, type Category } from "../ipc/bindings";
import { isNative } from "../platform/native";
import { lang } from "../core/i18n";
import "../core/i18n-storage-core";

export type Root = StorageRoot_Serialize;
export interface LiveStorage {
  loaded: boolean;
  error: string | null;
  overview: Overview_Serialize | null;
  status: StorageScanStatus_Serialize;
  rootId: number | null;
}

const IDLE: StorageScanStatus_Serialize = { phase: "idle", rootId: null, files: 0, dirs: 0, logical: 0, elapsedMs: 0 };
const st: LiveStorage = { loaded: false, error: null, overview: null, status: IDLE, rootId: null };
type L = (s: LiveStorage) => void;
const subs = new Set<L>();
const emit = () => subs.forEach((f) => f(st));
let poll = 0;
let unlisten: UnlistenFn | null = null;
const KEY = "s.storage.root";

export const storageState = (): LiveStorage => st;
export function onStorage(f: L): () => void {
  subs.add(f);
  if (subs.size === 1) void start();
  else f(st);
  return () => { subs.delete(f); if (!subs.size) stop(); };
}

export function errKey(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return typeof k === "string" && /^errors\.[a-zA-Z_.]+$/.test(k) ? k : "errors.storage.db";
}

async function start() {
  if (!isNative) return;
  await reload();
  if (!unlisten) unlisten = await listen("storage://scan-done", () => { void reload(); });
}
function stop() { clearTimeout(poll); poll = 0; unlisten?.(); unlisten = null; }

export async function reload() {
  if (!isNative) return;
  try {
    const o = await commands.storageGetOverview();
    st.overview = o; st.status = o.scan; st.loaded = true; st.error = null;
    const saved = Number(sessionStorage.getItem(KEY));
    const ids = o.roots.map((r) => r.id);
    if (st.rootId == null || !ids.includes(st.rootId)) st.rootId = ids.includes(saved) ? saved : (o.roots.find((r) => r.last?.explorable)?.id ?? ids[0] ?? null);
    if (o.scan.phase !== "idle") schedule();
  } catch (e) { st.error = errKey(e); st.loaded = true; }
  emit();
}

function schedule() { clearTimeout(poll); poll = window.setTimeout(() => void pollStatus(), 600); }
async function pollStatus() {
  try { st.status = await commands.storageGetStatus(); } catch { st.status = IDLE; }
  emit();
  if (st.status.phase !== "idle") schedule(); else void reload();
}

export function selectRoot(id: number) { st.rootId = id; sessionStorage.setItem(KEY, String(id)); emit(); }
export const activeRoot = (): Root | null => st.overview?.roots.find((r) => r.id === st.rootId) ?? null;
/** Scan id whose tree is explorable in this session (else null: summary only). */
export const explorableScan = (): number | null => { const r = activeRoot(); return r?.last?.explorable ? r.last.scanId : null; };
export const scanning = () => st.status.phase !== "idle";

export async function startScan(rootId: number) {
  await commands.storageStartScan(rootId);
  st.status = { ...IDLE, phase: "walking", rootId };
  emit(); schedule();
}
export async function cancelScan() { await commands.storageCancel(); schedule(); }

// ── formatting ──
const UNITS = ["B", "KB", "MB", "GB", "TB", "PB"];
/** Binary units (1 KB = 1024 B, as Explorer shows). */
export function bytes(n: number | null | undefined, digits = 1): string {
  if (n == null || !Number.isFinite(n)) return "—";
  let v = Math.max(0, n), i = 0;
  while (v >= 1024 && i < UNITS.length - 1) { v /= 1024; i++; }
  const d = i === 0 ? 0 : v >= 100 ? 0 : digits;
  return `${v.toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { minimumFractionDigits: d, maximumFractionDigits: d })} ${UNITS[i]}`;
}
export type Basis = "allocated" | "logical";
export const size = (s: Sizes_Serialize | null | undefined, b: Basis): number => (b === "allocated" && s?.allocated != null ? s.allocated : s?.logical ?? 0);
/** The approved File Universe palette has three colour groups; the detailed category is named in text. */
export type Group = "personal" | "rebuild" | "system";
export const GROUP: Record<Category, Group> = { source: "personal", userData: "personal", dependency: "rebuild", generatedBuild: "rebuild", cache: "rebuild", temporary: "rebuild", system: "system", unknown: "system" };
export const CATS: Category[] = ["source", "userData", "dependency", "generatedBuild", "cache", "temporary", "system", "unknown"];
export const pct = (a: number, b: number) => (b > 0 ? `${((a / b) * 100).toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { maximumFractionDigits: 1 })} %` : "—");
export function ago(ms: number | null | undefined): { n: number; unit: "min" | "h" | "d" } | null {
  if (!ms) return null;
  const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
  return m < 60 ? { n: m, unit: "min" } : m < 2880 ? { n: Math.round(m / 60), unit: "h" } : { n: Math.round(m / 1440), unit: "d" };
}
/** Total used/free of the volume holding the most space, for Home and the Assistant (real values only). */
export function lowDisk(): { root: string; free: number; total: number } | null {
  const v = st.overview?.volumes.filter((x) => x.scannable && x.total && x.free != null) ?? [];
  const low = v.map((x) => ({ root: x.root, free: x.free!, total: x.total! })).filter((x) => x.free / x.total < 0.1 || x.free < 10 * 1024 ** 3);
  return low.sort((a, b) => a.free / a.total - b.free / b.total)[0] ?? null;
}
