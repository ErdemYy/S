// Shared AI Center helpers (used by the office and the other views; kept apart to avoid an import cycle).
import type { AiDept, AiSessionState } from "../../ipc/bindings";
import { t, lang } from "../../core/i18n";
import { visual } from "../../ai/live";
import { projectsState } from "../../projects/live";

export const DEPTS: AiDept[] = ["design", "frontend", "backend", "game3d", "qa", "security", "research", "devops"];
export const STATES: AiSessionState[] = ["detected", "ready", "working", "waitingForUser", "testing", "completed", "failed", "stale", "disconnected", "unknown"];
export const fmtTime = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { dateStyle: "short", timeStyle: "medium" }) : "—");
export const projectName = (id: string | null) => (id ? projectsState().projects.find((p) => p.id === id)?.name ?? id : null);
export function StateTag({ s }: { s: AiSessionState }) {
  return <span className={`tstate tstate--${visual(s)}`}><i aria-hidden="true" />{t(`ail.st.${s}`)}</span>;
}
