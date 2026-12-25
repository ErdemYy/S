// Shared pieces of Note Studio.
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { hasKey, lang, t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { router } from "../../core/router";
import { projectsState } from "../../projects/live";
import type { NtSummary_Serialize as Summary } from "../../ipc/bindings";

export function err(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return k && hasKey(k) ? t(k) : t("nt.err.generic");
}
export async function act<T>(p: Promise<T>): Promise<T | null> { try { return await p; } catch (e) { toast(err(e)); return null; } }
export const loc = () => (lang() === "tr" ? "tr-TR" : "en-GB");
export const when = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(loc(), { day: "2-digit", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" }) : "—");
export const day = (d: string) => new Date(`${d}T12:00:00`).toLocaleDateString(loc(), { weekday: "long", day: "numeric", month: "long", year: "numeric" });
export const kb = (n: number | null) => { const b = n ?? 0; return b < 1024 * 1024 ? `${Math.max(1, Math.round(b / 1024)).toLocaleString(loc())} KB` : `${(b / 1024 / 1024).toLocaleString(loc(), { maximumFractionDigits: 1 })} MB`; };
export const go = (h: string) => router.go(h);
export const projectName = (id: string | null) => (id ? projectsState().projects.find((p) => p.id === id)?.name ?? t("nt.projectGone") : "");
export const Icon = ({ id }: { id: string }) => <svg className="i" aria-hidden="true"><use href={`#i-${id}`} /></svg>;
export const Empty = ({ title, text, children }: { title: string; text: string; children?: ReactNode }) => <div className="lstate"><h2>{title}</h2><p>{text}</p>{children}</div>;
export const Note = ({ children, warn }: { children: ReactNode; warn?: boolean }) => <p className={warn ? "dv-warn" : "uni-note"}>{children}</p>;
export const Sec = ({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) => <section className="dv-sec"><header><h2>{title}</h2>{aside}</header>{children}</section>;
export const Loading = ({ e }: { e?: string | null }) => <p className="uni-empty" role="status">{e ?? t("nt.loading")}</p>;

/** Read when the view opens, again when `key` changes or on request. An answer for an older read is dropped. */
export function useRead<T>(f: () => Promise<T>, key: string): { data: T | null; err: string | null; reload: () => void } {
  const [s, set] = useState<{ data: T | null; err: string | null }>({ data: null, err: null }); const seq = useRef(0); const fn = useRef(f); fn.current = f;
  const reload = useCallback(() => { const my = ++seq.current; fn.current().then((data) => { if (my === seq.current) set({ data, err: null }); }, (e) => { if (my === seq.current) set({ data: null, err: err(e) }); }); }, []);
  useEffect(() => { reload(); return () => { seq.current++; }; }, [reload, key]);
  return { ...s, reload };
}

export function Row({ n, sel, href }: { n: Summary; sel?: boolean; href: string }) {
  return <li className={sel ? "is-sel" : undefined}><a href={href} aria-current={sel ? "true" : undefined}>
    <b>{n.pinned && <span className="nt-pin" title={t("nt.pinned")}><Icon id="pin" /></span>}{n.title}</b>
    <small>{[n.daily ? t("nt.daily") : "", projectName(n.projectId), when(n.trashedAt ?? n.updatedAt)].filter(Boolean).join(" · ")}{n.favorite ? " ★" : ""}</small>
    {n.hits.length ? <span className="nt-ex">{n.hits.map((s, i) => (s.hit ? <mark key={i}>{s.text}</mark> : <span key={i}>{s.text}</span>))}</span> : n.excerpt && <span className="nt-ex">{n.excerpt.replace(/[#>*_`[\]-]+/g, " ").slice(0, 140)}</span>}
  </a></li>;
}

/** A small modal with its own focus trap; Escape and the backdrop close it. */
export function Dialog({ title, children, onClose, wide }: { title: string; children: ReactNode; onClose: () => void; wide?: boolean }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const back = document.activeElement as HTMLElement | null;
    box.current?.querySelector<HTMLElement>("input, textarea, select, button")?.focus();
    return () => { if (back && document.contains(back)) back.focus(); };
  }, []);
  const key = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); }
    if (e.key === "Tab" && box.current) {
      const f = [...box.current.querySelectorAll<HTMLElement>("a[href], button:not([disabled]), input, textarea, select, [tabindex='0']")]; if (!f.length) return;
      const i = f.indexOf(document.activeElement as HTMLElement);
      if (e.shiftKey && i <= 0) { e.preventDefault(); f[f.length - 1].focus(); } else if (!e.shiftKey && i === f.length - 1) { e.preventDefault(); f[0].focus(); }
    }
  };
  return <div className="dlg-scrim" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
    <div ref={box} className={`dlg${wide ? " nt-dlg--wide" : ""}`} role="dialog" aria-modal="true" aria-label={title} onKeyDown={key}><h2>{title}</h2>{children}</div></div>;
}
