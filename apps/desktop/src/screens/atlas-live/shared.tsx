// Phase 12 — shared helpers of the live Atlas and the Project Mission Atlas (ADR-0022).
// Everything the Rust side sends is treated as untrusted display data: names are rendered as React text (escaped),
// ids pass the same charset check as the Rust `ids::valid`, links only through safeHref (in-app "#/…" routes).
import { t } from "../../core/i18n";
import { safeHref } from "../../core/safe";
import type { AtlasNodeKind, AtlasLayer, AtlasNode_Serialize as N, AtlasEdge_Serialize as E, AtlasNodeState } from "../../ipc/bindings";

export const LAYERS: AtlasLayer[] = ["hardware", "projects", "runtime", "ai", "knowledge", "automation", "focus", "workspace", "personal", "research"];

/** Mirrors `s_atlas::ids::valid` (prefix 1–6 lowercase letters + ':' + safe tail, or "pc" / "asst"). */
export const isAtlasId = (v: unknown): v is string => typeof v === "string" && (v === "pc" || v === "asst" || /^[a-z]{1,6}:[A-Za-z0-9._:+-]{1,140}$/.test(v));

export const ICON: Record<AtlasNodeKind, string> = {
  computer: "system", hardware: "cube", volume: "storage", adapter: "atlas", process: "app", service: "settings", port: "branch",
  container: "cube", wsl: "command", project: "projects", workspace: "workspaces", application: "app", monitor: "grid", aiProvider: "ai",
  aiSession: "ai", aiTask: "ai", department: "star", document: "file", note: "knowledge", workflow: "automations", trigger: "play", action: "redo",
  execution: "timeline", focus: "focus", storageSummary: "storage", assistantContext: "assistant", group: "more",
  profile: "memory", preference: "star", memory: "memory", decision: "branch", goal: "focus", milestone: "list", visual: "eye",
  researchCollection: "list", researchSession: "globe", researchSource: "file", workSession: "session",
};

export const RADIUS = (k: AtlasNodeKind) => (k === "computer" ? 19 : k === "project" ? 14 : k === "group" ? 13 : k === "workspace" || k === "aiProvider" || k === "assistantContext" ? 11 : 8.5);

export const off = (s: AtlasNodeState) => s === "idle" || s === "unavailable";

export const nodeHref = (n: N) => (n.href ? safeHref(n.href) : null);

/** "3 dk önce" / "3 min ago"; unknown → "—" (never a made-up time) */
export function when(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms)) return t("atl.never");
  const min = Math.max(0, Math.round((Date.now() - ms) / 60_000));
  if (min < 1) return t("time.now");
  if (min < 60) return t("time.min", { n: min });
  if (min < 1440) return t("time.hour", { n: Math.round(min / 60) });
  return t("time.day", { n: Math.round(min / 1440) });
}

/** Display name; group nodes say how many nodes they stand for. */
/** Personal-layer nodes carry no text of the user's (Phase 19): they are named by their kind (milestones by number). */
// Phase 23: a kept visual analysis is named by its kind of analysis only
const PERSONAL = new Set<AtlasNodeKind>(["profile", "preference", "memory", "decision", "goal", "milestone", "visual"]);
export const label = (n: N) => (n.kind === "group" ? `${n.count ?? 0} × ${t(`atl.k.${n.name}`)}`
  : PERSONAL.has(n.kind) ? (n.kind === "milestone" && /^\d{1,2}$/.test(n.name) ? `${t("atl.k.milestone")} ${n.name}` : t(`atl.k.${n.kind}`)) : n.name);

/** A relation in one sentence, from the point of view of `self`. */
export function relSentence(e: E, self: string, other: N | undefined): string {
  const o = other ? label(other) : e.from === self ? e.to : e.from;
  return e.from === self ? `${t(`atl.r.${e.rel}`)} → ${o}` : `${o} → ${t(`atl.r.${e.rel}`)}`;
}

export function Icon({ id }: { id: string }) {
  return <svg className="i" aria-hidden="true"><use href={`#i-${id}`} /></svg>;
}

/** Evidence line sample (same strokes as the approved legend: declared solid-thick, observed thin, inferred dashed). */
export function EvLine({ ev, stale }: { ev: E["evidence"]; stale?: boolean }) {
  return <svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" className={`al al--${ev}${stale ? " is-stale" : ""}`} /></svg>;
}
