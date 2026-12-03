// Shared live knowledge state (Phase 08, native only). One cache for the Knowledge screen, Home, S Command, Atlas,
// Project Details, Settings and the Assistant — framework-free so vanilla and React surfaces read the same data.
// - Nothing is indexed automatically: sources exist only after the user confirmed a preview; indexing starts only
//   from an explicit action. While a job runs its status is polled (700 ms); `knowledge://index-done` reloads.
// - Real knowledge data never mixes with the prototype's demo corpus (data/world.ts), which the browser build shows.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { commands, type KnowledgeOverview_Serialize, type IndexStatus_Serialize, type DocKind, type DocState, type GraphNodeKind } from "../ipc/bindings";
import { isNative } from "../platform/native";
import { lang } from "../core/i18n";
import "../core/i18n-knowledge-core";

export interface LiveKnowledge {
  loaded: boolean;
  error: string | null;
  overview: KnowledgeOverview_Serialize | null;
  status: IndexStatus_Serialize;
  /** result word of the last finished job ("ok" | "limit" | "cancelled" | "unavailable" | "failed") */
  lastResult: string | null;
}

const IDLE: IndexStatus_Serialize = { phase: "idle", sourceId: null, sourcesLeft: 0, discovered: 0, processed: 0, indexed: 0, unchanged: 0, skipped: 0, failed: 0, elapsedMs: 0, cancelling: false };
const st: LiveKnowledge = { loaded: false, error: null, overview: null, status: IDLE, lastResult: null };
type L = (s: LiveKnowledge) => void;
const subs = new Set<L>();
const emit = () => subs.forEach((f) => f(st));
let poll = 0;
let unlisten: UnlistenFn | null = null;
/** bumps on every change that may alter search results / documents / notes (views re-query on change) */
let gen = 0;
export const generation = () => gen;

export const knowledgeState = (): LiveKnowledge => st;
export function onKnowledge(f: L): () => void {
  subs.add(f);
  if (subs.size === 1) void start();
  else f(st);
  return () => { subs.delete(f); if (!subs.size) stop(); };
}

export function errKey(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return typeof k === "string" && /^errors\.[a-zA-Z_.]+$/.test(k) ? k : "errors.knowledge.db";
}

async function start() {
  if (!isNative) return;
  await reload();
  if (!unlisten) unlisten = await listen<{ sourceId: number | null; result: string }>("knowledge://index-done", (e) => { st.lastResult = e.payload.result; gen++; void reload(); });
}
function stop() { clearTimeout(poll); poll = 0; unlisten?.(); unlisten = null; }

export async function reload() {
  if (!isNative) return;
  try {
    const o = await commands.knowledgeGetOverview();
    st.overview = o; st.status = o.status; st.loaded = true; st.error = null;
    if (o.status.phase !== "idle") schedule();
  } catch (e) { st.error = errKey(e); st.loaded = true; }
  emit();
}
/** Something the user changed (note, tag, link, source): views re-query. */
export function touched() { gen++; void reload(); }

function schedule() { clearTimeout(poll); poll = window.setTimeout(() => void pollStatus(), 700); }
async function pollStatus() {
  try { st.status = await commands.knowledgeGetStatus(); } catch { st.status = IDLE; }
  emit();
  if (st.status.phase !== "idle") schedule(); else { gen++; void reload(); }
}

export const indexing = () => st.status.phase !== "idle";
export async function startIndex(sourceId: number | null) {
  await commands.knowledgeStartIndex(sourceId);
  st.status = { ...IDLE, phase: "discovering", sourceId };
  st.lastResult = null;
  emit(); schedule();
}
export async function cancelIndex() { await commands.knowledgeCancel(); schedule(); }

// ── vocabulary shared by the screen and integrations ──
export const DOC_KINDS: DocKind[] = ["markdown", "text", "pdf", "docx", "pptx", "xlsx", "other"];
export const NODE_KINDS: GraphNodeKind[] = ["project", "source", "document", "adr", "note", "tag"];
/** states that mean "we hold searchable text" vs. a reason we do not */
export const OK_STATES: DocState[] = ["indexed"];
export const fmtDate = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleDateString(lang() === "tr" ? "tr-TR" : "en-GB", { dateStyle: "medium" }) : "—");
export const fmtNum = (n: number) => n.toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB");
