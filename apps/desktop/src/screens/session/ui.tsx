// Shared pieces of Session Studio. Layout pieces (Sec, Facts, Note, Empty) come from the Research Studio.
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { commands, type SesDoc_Serialize as SesDoc, type SesIcon, type SesKind, type SesSummary_Serialize as SesSummary } from "../../ipc/bindings";
import { hasKey, t } from "../../core/i18n";
import { router } from "../../core/router";
import { esc } from "../../core/dom";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { projectsState } from "../../projects/live";
import { when } from "../research/ui";
export { Empty, Facts, Note, Sec, loc, when } from "../research/ui";

export function err(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return k && hasKey(k) ? t(k) : t("ses.err.generic");
}
export async function act<T>(p: Promise<T>): Promise<T | null> { try { return await p; } catch (e) { toast(err(e)); return null; } }
export const ok = async (p: Promise<unknown>) => { try { await p; return true; } catch (e) { toast(err(e)); return false; } };

/** Read when the view opens, again when `key` changes or on request. An answer for an older read is dropped. */
export function useRead<T>(f: () => Promise<T>, key: string): { data: T | null; err: string | null; reload: () => void } {
  const [s, set] = useState<{ data: T | null; err: string | null }>({ data: null, err: null }); const seq = useRef(0); const fn = useRef(f); fn.current = f;
  const reload = useCallback(() => { const my = ++seq.current; fn.current().then((data) => { if (my === seq.current) set({ data, err: null }); }, (e) => { if (my === seq.current) set({ data: null, err: err(e) }); }); }, []);
  useEffect(() => { reload(); return () => { seq.current++; }; }, [reload, key]);
  return { ...s, reload };
}

export const KINDS: SesKind[] = ["project", "research", "general", "focus", "custom"];
export const ICONS: SesIcon[] = ["code", "bot", "book", "globe", "palette", "target", "grid"];
const SPRITE: Record<SesIcon, string> = { code: "code", bot: "assistant", book: "knowledge", globe: "globe", palette: "cube", target: "focus", grid: "grid" };
export const Icon = ({ id }: { id: string }) => <svg className="i" aria-hidden="true"><use href={`#i-${id}`} /></svg>;
export const Mark = ({ icon, color, big }: { icon: SesIcon; color: string; big?: boolean }) => <span className="se-mark" data-c={color} data-big={big || undefined}><Icon id={SPRITE[icon]} /></span>;
export const Loading = ({ e }: { e?: string | null }) => <p className="uni-empty" role="status">{e ?? t("ses.loading")}</p>;

export const projectName = (id: string | null) => (id ? projectsState().projects.find((p) => p.id === id)?.name ?? t("ses.projectGone") : "");
export const emptyDoc = (name: string, kind: SesKind): SesDoc => ({ v: 1, name, description: "", kind, icon: "grid", color: "neutral", tags: [], projectId: null, workspaceId: null, apps: [], browser: null, terminals: [], services: [], ai: [], knowledge: [], research: [], focus: null, notes: { goal: "", nextSteps: "", blockers: "", lastState: "", free: "" }, autoUpdate: [] });

export function Card({ s, children }: { s: SesSummary; children?: ReactNode }) {
  return <li className="se-card" data-c={s.color}>
    <Mark icon={s.icon} color={s.color} />
    <div className="se-card__b">
      <h3>{s.damaged ? <span>{t("ses.damaged")}</span> : <a href={`#/sessions/session/${s.id}`}>{s.name}</a>}{s.favorite && <span className="se-fav" title={t("ses.favorite")}><Icon id="star" /></span>}</h3>
      <p className="se-meta">{[t(`ses.k.${s.kind}`), projectName(s.projectId), t("ses.items", { n: s.resources }), when(s.updatedAt)].filter(Boolean).join(" · ")}</p>
      {s.nextSteps && <p className="se-next">{s.nextSteps}</p>}
      {s.tags.length > 0 && <p className="se-tags">{s.tags.map((x) => <span key={x}>{x}</span>)}</p>}
    </div>
    <div className="dv-acts">{children}</div>
  </li>;
}

/** Removes S's record only; says so before asking. */
export async function remove(id: string, name: string): Promise<boolean> {
  const tk = await act(commands.sessionPlanDelete(id)); if (!tk) return false;
  const yes = await confirmDialog({ title: t("ses.del.title"), body: `<p>${esc(t("ses.del.body", { t: name }))}</p>`, confirm: t("ses.del.do"), danger: true, detail: t("ses.del.note") });
  return yes ? ok(commands.sessionExecuteDelete(tk)) : false;
}
export const go = (h: string) => router.go(h);
export const Pair = ({ k, children }: { k: string; children: ReactNode }) => <label className="vs-q">{k}{children}</label>;
