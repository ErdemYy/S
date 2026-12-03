// Shared live automation state (Phase 09, native only). One cache for Automations, Home, S Command, the Island
// indicator and Project Details. Framework-free.
// - Data comes only from S's automation engine. `automation://changed` (coalesced by S) triggers one overview
//   reload; there is no polling loop.
// - `automation://effect` carries S-internal effects of a run (notification, activity, navigation, Focus). Nothing
//   on the operating system is done here; routes are checked against S's own screens before navigating.
// - The Focus timer lives in the UI; its state is reported as a closed enum so the shell can derive Focus triggers.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { commands, type AutomationOverview_Serialize, type WorkflowSummary_Serialize, type FocusRun, type FocusPreset } from "../ipc/bindings";
import { isNative } from "../platform/native";
import { live } from "../core/live";
import { router } from "../core/router";
import { store } from "../core/store";
import * as focus from "../core/focus";
import { toast } from "../components/ui";
import { t } from "../core/i18n";

/** Payload of `automation://effect` (mirrors s_automation::model::UiEffect; event payloads are not in the generated bindings). */
export type UiEffect =
  | { kind: "notify"; runId: string; workflow: string; text: string; context: string | null }
  | { kind: "activity"; runId: string; workflow: string; text: string }
  | { kind: "navigate"; route: string }
  | { kind: "focusStart"; preset: FocusPreset; goal: string }
  | { kind: "focusStop" };

export interface LiveAuto { loaded: boolean; error: string | null; overview: AutomationOverview_Serialize | null; workflows: WorkflowSummary_Serialize[] }
const st: LiveAuto = { loaded: false, error: null, overview: null, workflows: [] };
type L = (s: LiveAuto) => void;
const subs = new Set<L>();
const emit = () => subs.forEach((f) => f(st));
let inflight: Promise<void> | null = null; let again = false;

export const autoState = (): LiveAuto => st;
export function onAuto(f: L): () => void { subs.add(f); f(st); if (!st.loaded) void reload(); return () => subs.delete(f); }

export function errKey(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return typeof k === "string" && /^errors\.[a-zA-Z_.]+$/.test(k) ? k : "errors.automation.db";
}

export async function reload(): Promise<void> {
  if (!isNative) return;
  if (inflight) { again = true; return inflight; }
  inflight = (async () => {
    try { [st.overview, st.workflows] = await Promise.all([commands.automationGetOverview(), commands.automationList()]); st.error = null; } catch (e) { st.error = errKey(e); }
    st.loaded = true; inflight = null; emit(); mirrorIsland();
    if (again) { again = false; void reload(); }
  })();
  return inflight;
}

/** Island / dock indicator: a running workflow or a pending approval (real data only). */
function mirrorIsland() {
  const o = st.overview; if (!o) return;
  const r = o.running[0];
  if (o.pending.length) { const p = o.pending[0]; live.setRun({ id: p.runId, name: p.workflowName, step: 0, total: 0, status: "blocked" }); return; }
  if (r) { live.setRun({ id: r.id, name: o.last?.id === r.id ? o.last.workflowName : "S", step: 0, total: 0, status: "running" }); return; }
  const cur = live.run(); if (cur && /^run[0-9a-f]{16}$/.test(cur.id)) live.setRun(null);
}

const ROUTE = /^#\/(home|projects(\/p[0-9a-f]{16})?|workspaces|system|storage|ai|knowledge|automations|timeline|focus)$/;
function applyEffect(e: UiEffect) {
  if (!e || typeof e !== "object") return;
  const nf = store.get().prefs.notify; const quiet = nf.quietInFocus && focus.focusState().status === "running";
  switch (e.kind) {
    case "notify": if (nf.automations && !quiet) toast(`S · ${e.workflow}: ${e.text}${e.context ? ` · ${e.context}` : ""}`); break;
    case "activity": live.log({ kind: "automation", start: Date.now(), end: Date.now(), title: { tr: `Otomasyon: ${e.workflow}`, en: `Automation: ${e.workflow}` }, detail: { tr: e.text, en: e.text }, ref: "#/automations/runs" }); break;
    case "navigate": if (ROUTE.test(e.route)) router.go(e.route); break;
    case "focusStart": { const s = focus.focusState().status; if (s !== "running" && s !== "paused") { if (s !== "idle") focus.reset(); focus.start({ preset: e.preset, goal: e.goal }); } break; } // never interrupts a running block
    case "focusStop": if (focus.focusState().status === "running" || focus.focusState().status === "paused") focus.end(); break;
  }
}

function focusRun(): FocusRun {
  const s = focus.focusState().status;
  return s === "running" ? "running" : s === "paused" ? "paused" : s === "idle" ? "idle" : "done";
}

/** Manual run from S Command / Home / Project Details: a user action; risky steps still wait for their own approval. */
export async function runWorkflow(id: string, name: string) {
  try { await commands.automationRun(id); toast(t("au.cmd.started", { n: name })); } catch (e) { toast(t(errKey(e))); }
  void reload();
}

let installed = false; const offs: UnlistenFn[] = [];
/** Installed once by the native shell. */
export async function installAutomationBridge() {
  if (!isNative || installed) return; installed = true;
  offs.push(await listen("automation://changed", () => { void reload(); }));
  offs.push(await listen<UiEffect>("automation://effect", (ev) => applyEffect(ev.payload)));
  let last: FocusRun | null = null;
  const report = () => { const r = focusRun(); if (r !== last) { last = r; void commands.automationFocusState(r).catch(() => {}); } };
  focus.onFocus(report); report();
  void reload();
}
