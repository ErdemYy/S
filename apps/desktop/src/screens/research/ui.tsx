// Shared pieces of the Research Studio: errors, one read per view, consent card for model requests, downloads.
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { commands, type ResAiPlan_Serialize as AiPlan, type ResAiTask, type ResCite, type ResMode, type ResStage } from "../../ipc/bindings";
import { hasKey, lang, t } from "../../core/i18n";
import { toast } from "../../components/ui";

export function err(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return k && hasKey(k) ? t(k) : t("rs.err.generic");
}
export async function act<T>(p: Promise<T>): Promise<T | null> { try { return await p; } catch (e) { toast(err(e)); return null; } }
export const loc = () => (lang() === "tr" ? "tr-TR" : "en-GB");
export const when = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(loc(), { day: "2-digit", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" }) : "—");
export const mb = (b: number | null) => `${((b ?? 0) / (1024 * 1024)).toLocaleString(loc(), { maximumFractionDigits: 1 })} MB`;
export const MODES: ResMode[] = ["quick", "standard", "deep", "developer", "academic", "page"];

/** Read when the view opens, again when `key` changes or on request. An answer for an older read is dropped. */
export function useRead<T>(f: () => Promise<T>, key: string): { data: T | null; err: string | null; reload: () => void } {
  const [s, set] = useState<{ data: T | null; err: string | null }>({ data: null, err: null }); const seq = useRef(0); const fn = useRef(f); fn.current = f;
  const reload = useCallback(() => { const my = ++seq.current; fn.current().then((data) => { if (my === seq.current) set({ data, err: null }); }, (e) => { if (my === seq.current) set({ data: null, err: err(e) }); }); }, []);
  useEffect(() => { reload(); return () => { seq.current++; }; }, [reload, key]);
  return { ...s, reload };
}

export const Stage = ({ s }: { s: ResStage }) => <span className="rs-stage" data-s={s}>{t(`rs.st.${s}`)}</span>;
export const Note = ({ children, warn }: { children: ReactNode; warn?: boolean }) => <p className={warn ? "dv-warn" : "uni-note"}>{children}</p>;
export const Empty = ({ title, text, children }: { title: string; text: string; children?: ReactNode }) => <div className="lstate"><h2>{title}</h2><p>{text}</p>{children}</div>;
export const Sec = ({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) => <section className="dv-sec"><header><h2>{title}</h2>{aside}</header>{children}</section>;
export function Facts({ rows }: { rows: [string, ReactNode][] }) {
  return <dl className="dv-facts">{rows.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>;
}
export function Cites({ cites, unknown }: { cites: ResCite[]; unknown?: string[] }) {
  return <span className="rs-cites">{cites.map((c) => <a key={c.sourceId} className="rs-cite" data-s={c.status} href={`#src-${c.sourceId}`} title={t(`rs.cite.${c.status}`)}>{c.sourceId}{c.status === "notRead" ? "*" : c.status === "quoteNotFound" ? "?" : ""}</a>)}
    {unknown && unknown.length > 0 && <span className="rs-cite" data-s="unknown" title={t("rs.cite.unknown")}>{t("rs.cite.removed", { ids: unknown.join(", ") })}</span>}</span>;
}

/** Save text where the user chooses (the window's own download; S writes no file itself). */
export function download(name: string, text: string, mime: string) {
  const url = URL.createObjectURL(new Blob([text], { type: mime }));
  const a = document.createElement("a"); a.href = url; a.download = name; a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** A model request: shows exactly what would be sent and to whom; sends only after the user confirms. */
export function AiAsk({ id, task, label, disabled, onDone }: { id: string; task: ResAiTask; label: string; disabled?: boolean; onDone?: () => void }) {
  const [plan, setPlan] = useState<AiPlan | null>(null); const [busy, setBusy] = useState(false);
  useEffect(() => () => { if (plan) void commands.researchAiDrop(plan.request.token).catch(() => {}); }, [plan]);
  const prepare = async () => { setBusy(true); const p = await act(commands.researchAiPlan(id, task)); setBusy(false); if (p) setPlan(p); };
  const drop = () => { if (plan) void commands.researchAiDrop(plan.request.token).catch(() => {}); setPlan(null); };
  const send = async () => { if (!plan) return; const tk = plan.request.token; setPlan(null); setBusy(true); const r = await act(commands.researchAiRun(tk)); setBusy(false); if (r !== null) { toast(t("rs.ai.sent")); onDone?.(); } };
  if (!plan) return <button type="button" className="btn" disabled={disabled || busy} onClick={() => void prepare()}>{busy ? t("rs.ai.preparing") : label}</button>;
  const r = plan.request;
  return <div className="vs-plan rs-consent" data-external={r.external} role="group" aria-label={t("rs.ai.title")} tabIndex={-1} ref={(el) => el?.focus()}>
    <h2>{t("rs.ai.title")}</h2>
    <Facts rows={[[t("rs.ai.provider"), r.provider], [t("rs.ai.model"), r.model], [t("rs.ai.host"), r.host], [t("rs.ai.where"), r.external ? t("rs.ai.external") : t("rs.ai.local")], [t("rs.ai.cost"), r.paid ? t("rs.ai.paid") : t("rs.ai.free")], [t("rs.ai.tokens"), String(r.maxAnswerTokens)], [t("rs.ai.allow"), `${plan.used} / ${plan.allowed}`], [t("rs.ai.chars"), (plan.system.length + plan.prompt.length).toLocaleString(loc())]]} />
    <p>{t("rs.ai.injection")}</p>
    <details><summary>{t("rs.ai.exact")}</summary><pre className="vs-pre" tabIndex={0}>{plan.system}{"\n\n"}{plan.prompt}</pre></details>
    <div className="dv-acts"><button type="button" className="btn" onClick={drop}>{t("rs.cancel")}</button><button type="button" className="btn btn--primary" onClick={() => void send()}>{r.external ? t("rs.ai.sendExt") : t("rs.ai.send")}</button></div>
  </div>;
}
