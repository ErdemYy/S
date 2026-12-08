// Shared pieces of the Developer Hub: loading one thing when a view opens, messages, dialogs, starting and stopping runs.
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { commands, type DevRunPlan_Serialize as Plan, type ShellKind } from "../../ipc/bindings";
import { hasKey, lang, t } from "../../core/i18n";
import { esc } from "../../core/dom";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { refreshDev } from "../../core/developer";
import { bytes as fmtBytes } from "../../system/format";

export function err(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return k && hasKey(k) ? t(k) : t("dev.err.generic");
}
export const loc = () => (lang() === "tr" ? "tr-TR" : "en-GB");
export const when = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(loc(), { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" }) : "—");
export const size = (n: number | null | undefined) => (n == null ? t("dev.unknown") : fmtBytes(n, lang()));
export const num = (n: number | null | undefined) => (n == null ? t("dev.unknown") : n.toLocaleString(loc()));

export interface Load<T> { data: T | null; err: string | null; busy: boolean; reload: () => void }
/** Read once when the view opens and again on request. Nothing polls; an answer for an older key is dropped. */
export function useLoad<T>(f: (() => Promise<T>) | null, key: string): Load<T> {
  const [s, set] = useState<{ key: string; data: T | null; err: string | null; busy: boolean }>({ key, data: null, err: null, busy: !!f });
  const seq = useRef(0); const fn = useRef(f); fn.current = f;
  const reload = useCallback(() => {
    const my = ++seq.current; const g = fn.current; if (!g) return;
    set((o) => (o.key === key ? { ...o, busy: true, err: null } : { key, data: null, err: null, busy: true }));
    g().then((data) => { if (my === seq.current) set({ key, data, err: null, busy: false }); }, (e) => { if (my === seq.current) set({ key, data: null, err: err(e), busy: false }); });
  }, [key]);
  useEffect(() => { reload(); return () => { seq.current++; }; }, [reload]);
  return { ...(s.key === key ? s : { data: null, err: null, busy: !!f }), reload };
}

export function Wait<T>({ l, children }: { l: Load<T>; children: (d: T) => ReactNode }) {
  if (l.err) return <div className="lstate" role="alert"><p>{l.err}</p><button type="button" className="btn btn--sm" onClick={l.reload}>{t("dev.retry")}</button></div>;
  if (!l.data) return <p className="uni-empty" role="status">{t("dev.loading")}</p>;
  return <>{children(l.data)}</>;
}
export const Lede = ({ k, children }: { k: string; children?: ReactNode }) => <div className="dv-lede"><p>{t(k)}</p>{children}</div>;
export const Reload = ({ l }: { l: Load<unknown> }) => <button type="button" className="btn btn--sm" disabled={l.busy} onClick={l.reload}>{t("dev.refresh")}</button>;
export function Empty({ title, text, children }: { title: string; text: string; children?: ReactNode }) {
  return <div className="lstate"><h2>{title}</h2><p>{text}</p>{children}</div>;
}
export const Sec = ({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) => <section className="dv-sec"><header><h2>{title}</h2>{aside}</header>{children}</section>;
export function Facts({ rows }: { rows: [string, ReactNode][] }) {
  return <dl className="dv-facts">{rows.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>;
}
export const State = ({ s }: { s: string }) => <span className="dv-st" data-s={s}>{t(`dev.rs.${s}`)}</span>;

/** Read-only text (a diff, a log, program output): plain text in a dialog, never HTML. */
export function TextDialog({ title, note, text, diff, onClose, children }: { title: string; note?: string | null; text: string; diff?: boolean; onClose: () => void; children?: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => { const d = ref.current; d?.showModal(); return () => d?.close(); }, []);
  return <dialog ref={ref} className="dv-dlg dv-dlg--text" aria-labelledby="dv-td" onCancel={(e) => { e.preventDefault(); onClose(); }}>
    <header><h2 id="dv-td">{title}</h2><button type="button" className="btn btn--sm" onClick={onClose}>{t("dev.close")}</button></header>
    {children}{note && <p className="uni-note">{note}</p>}
    <pre tabIndex={0}>{diff ? text.split("\n").map((l, i) => <span key={i} className={l.startsWith("+") && !l.startsWith("+++") ? "is-add" : l.startsWith("-") && !l.startsWith("---") ? "is-del" : l.startsWith("@@") ? "is-hunk" : undefined}>{l}{"\n"}</span>) : text}</pre>
  </dialog>;
}

// ── actions several views use ──
const dl = (rows: [string, string][]) => `<dl class="dv-plan">${rows.map(([k, v]) => `<dt>${esc(k)}</dt><dd>${v}</dd>`).join("")}</dl>`;
const code = (s: string) => `<code>${esc(s)}</code>`;
const warn = (w: string[]) => w.map((k) => `<p class="dv-warn">${esc(hasKey(k) ? t(k) : k)}</p>`).join("");
export const planHtml = (rows: [string, string][], warnings: string[]) => dl(rows) + warn(warnings);
export const planCode = code;

function runBody(p: Plan): string {
  const rows: [string, string][] = [[t("dev.project"), esc(p.project)], [t("dev.plan.program"), code(p.program)], [t("dev.plan.args"), p.args.length ? p.args.map(code).join(" ") : esc(t("dev.plan.noArgs"))], [t("dev.plan.folder"), code(p.folder)]];
  if (p.script) rows.push([t("dev.plan.script"), code(p.script)]);
  if (p.env.length) rows.push([t("dev.plan.env"), p.env.map(code).join(" ")]);
  rows.push([t("dev.plan.limit"), esc(p.timeoutSecs ? t("dev.plan.min", { n: Math.ceil(p.timeoutSecs / 60) }) : t("dev.plan.noLimit"))]);
  return dl(rows) + warn(p.warnings) + (p.busyPorts.length ? `<p class="dv-warn">${esc(t("dev.plan.busy", { p: p.busyPorts.join(", ") }))}</p>` : "");
}
/** Start a profile. The plan is always resolved again; the dialog is skipped only when the user confirmed exactly this
 *  start before and nothing else needs attention. */
export async function startRun(id: string): Promise<boolean> {
  try {
    const p = await commands.developerPlanRun(id);
    if ((!p.approved || p.busyPorts.length) && !(await confirmDialog({ title: t("dev.plan.t"), body: runBody(p), confirm: t("dev.plan.ok") }))) return false;
    await commands.developerExecuteRun(p.token); toast(t("dev.run.started")); void refreshDev(); return true;
  } catch (e) { toast(err(e)); return false; }
}
export async function stopRun(id: string) {
  try {
    const r = await commands.developerStopRun(id);
    if (r.forceToken && (await confirmDialog({ title: t("dev.force.t"), body: `<p>${esc(t("dev.force.d"))}</p>`, confirm: t("dev.force.ok"), danger: true }))) await commands.developerExecuteKill(r.forceToken);
    if (r.ended) toast(t("dev.run.stopped"));
  } catch (e) { toast(err(e)); }
  void refreshDev();
}
/** Opens an empty interactive shell in the terminal window. */
export async function openTerminal(shell: ShellKind, projectId: string | null = null, o: { distro?: string; venv?: string } = {}) {
  try { await commands.terminalOpen({ shell, projectId, distro: o.distro ?? null, venv: o.venv ?? null }, 100, 30); void refreshDev(); } catch (e) { toast(err(e)); }
}
