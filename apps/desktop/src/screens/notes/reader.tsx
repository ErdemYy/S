// Phase 27 — reading view. Builds React elements from the engine's safe Markdown events: text only, no HTML string ever
// reaches the DOM. Links to other sites are not followed by a click (the address is copied); pictures from the web are
// never loaded; code is text with optional, lazily loaded colouring. Mermaid and math stay readable source.
import { useEffect, useState, type ReactNode } from "react";
import { commands, type NtMd_Serialize as Ev } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";

interface Opts { onWiki: (title: string) => void; onTask?: (at: number, on: boolean) => void }

const pictures = new Map<string, string>();
function Picture({ id, alt }: { id: string; alt: string }) {
  const [src, set] = useState(pictures.get(id) ?? "");
  const [bad, setBad] = useState(false);
  useEffect(() => {
    if (src) return; let live = true;
    commands.notesGetPicture(id).then((u) => { if (pictures.size > 40) pictures.clear(); pictures.set(id, u); if (live) set(u); }, () => { if (live) setBad(true); });
    return () => { live = false; };
  }, [id, src]);
  if (bad) return <span className="nt-missing">{t("nt.r.picGone", { t: alt || id })}</span>;
  return src ? <img className="nt-img" src={src} alt={alt} loading="lazy" decoding="async" /> : <span className="nt-missing" role="status">{alt || "…"}</span>;
}

function Code({ lang, text }: { lang: string; text: string }) {
  const lines = text.split("\n").length; const long = lines > 40;
  const [open, setOpen] = useState(!long);
  const [html, setHtml] = useState<ReactNode[] | null>(null);
  useEffect(() => {
    if (!lang || !open || text.length > 60_000) return; let live = true;
    void import("./tokens").then((m) => m.colour(lang, text)).then((r) => { if (live && r) setHtml(r); }, () => {});
    return () => { live = false; };
  }, [lang, text, open]);
  const copy = () => void navigator.clipboard.writeText(text).then(() => toast(t("nt.copied")), () => toast(t("nt.err.clipboard")));
  if (lang === "mermaid" || lang === "math" || lang === "latex") {
    return <figure className="nt-pre nt-src"><figcaption>{t(lang === "mermaid" ? "nt.r.mermaid" : "nt.r.math")}</figcaption><pre tabIndex={0}><code>{text}</code></pre></figure>;
  }
  return <figure className="nt-pre"><figcaption><span lang="en">{lang || t("nt.r.code")}</span><span className="dv-acts">{long && <button type="button" className="btn btn--sm btn--ghost" onClick={() => setOpen(!open)} aria-expanded={open}>{open ? t("nt.r.collapse") : t("nt.r.expand", { n: lines })}</button>}<button type="button" className="btn btn--sm btn--ghost" onClick={copy}>{t("nt.r.copy")}</button></span></figcaption>
    {open && <pre tabIndex={0}><code>{html ?? text}</code></pre>}</figure>;
}

export function render(evs: Ev[], o: Opts): ReactNode[] {
  let key = 0;
  type Frame = { e: Ev | null; kids: ReactNode[]; head?: boolean };
  const stack: Frame[] = [{ e: null, kids: [] }];
  const top = () => stack[stack.length - 1];
  const text = (f: Frame): string => f.kids.map((k) => (typeof k === "string" ? k : "")).join("");
  for (const e of evs) {
    if (e.k === "end") {
      const f = stack.pop(); if (!f || !f.e) continue; const x = f.e; const k = key++; const kids = f.kids; let el: ReactNode;
      switch (x.k) {
        case "p": el = <p key={k}>{kids}</p>; break;
        case "h": { const H = `h${Math.min(6, (x.n ?? 1) + 1)}` as "h2"; el = <H key={k} className={`nt-h${x.n ?? 1}`}>{kids}</H>; break; }
        case "quote": el = <blockquote key={k} className="nt-bq" data-kind={x.a ?? undefined}>{x.a && <p className="nt-callout">{t(`nt.r.call.${x.a}`)}</p>}{kids}</blockquote>; break;
        case "pre": el = <Code key={k} lang={x.a ?? ""} text={text(f).replace(/\n$/, "")} />; break;
        case "ul": el = <ul key={k}>{kids}</ul>; break;
        case "ol": el = <ol key={k} start={x.n ?? 1}>{kids}</ol>; break;
        case "li": el = <li key={k}>{kids}</li>; break;
        case "table": el = <div key={k} className="nt-tw" tabIndex={0} role="region" aria-label={t("nt.r.table")}><table>{kids}</table></div>; break;
        case "thead": el = <thead key={k}><tr>{kids}</tr></thead>; break;
        case "tr": el = <tr key={k}>{kids}</tr>; break;
        case "td": el = f.head ? <th key={k} scope="col">{kids}</th> : <td key={k}>{kids}</td>; break;
        case "em": el = <em key={k}>{kids}</em>; break;
        case "strong": el = <strong key={k}>{kids}</strong>; break;
        case "del": el = <del key={k}>{kids}</del>; break;
        case "link": { const url = x.a ?? ""; el = <a key={k} href={url} className="nt-ext" title={t("nt.r.extLink", { u: url })} onClick={(ev) => { ev.preventDefault(); void navigator.clipboard.writeText(url).then(() => toast(t("nt.r.copiedUrl")), () => {}); }}>{kids}</a>; break; }
        case "wiki": { const title = x.a ?? ""; el = <button key={k} type="button" className="nt-wikilink" onClick={() => o.onWiki(title)}>{kids.length ? kids : title}</button>; break; }
        case "dead": el = <span key={k} className="nt-dead" title={t("nt.r.dead", { u: x.a ?? "" })}>{kids}</span>; break;
        case "foot": el = <div key={k} className="nt-foot" id={`fn-${x.a}`}><sup>{x.a}</sup> {kids}</div>; break;
        default: el = <span key={k}>{kids}</span>;
      }
      top().kids.push(el); continue;
    }
    const v = e.v ?? "";
    switch (e.k) {
      case "text": case "html": top().kids.push(v); break;
      case "code": top().kids.push(<code key={key++}>{v}</code>); break;
      case "break": top().kids.push(<br key={key++} />); break;
      case "rule": top().kids.push(<hr key={key++} />); break;
      case "task": { const on = e.n === 1; const at = Number(e.a ?? -1); top().kids.push(<input key={key++} type="checkbox" className="nt-box" checked={on} disabled={!o.onTask} aria-label={on ? t("nt.r.done") : t("nt.r.todo")} onChange={() => o.onTask?.(at, on)} />); break; }
      case "footRef": top().kids.push(<sup key={key++}><a href={`#fn-${v}`} onClick={(ev) => { ev.preventDefault(); document.getElementById(`fn-${v}`)?.scrollIntoView({ block: "center" }); }}>{v}</a></sup>); break;
      case "img": top().kids.push(<Picture key={key++} id={e.a ?? ""} alt={v} />); break;
      case "imgExt": top().kids.push(<span key={key++} className="nt-missing" title={e.a ?? ""}>{t("nt.r.extPic", { t: v || (e.a ?? "") })}</span>); break;
      default: { const head = e.k === "thead" || (e.k === "td" && top().head); stack.push({ e, kids: [], head: e.k === "thead" ? true : head }); }
    }
  }
  while (stack.length > 1) { const f = stack.pop()!; top().kids.push(<span key={key++}>{f.kids}</span>); }
  return stack[0].kids;
}

/** Reads the events for `body` (debounced) and shows them. */
export function Reader({ body, onWiki, onTask }: { body: string } & Opts) {
  const [evs, setEvs] = useState<{ e: Ev[]; cut: boolean } | null>(null);
  useEffect(() => {
    let live = true;
    const h = window.setTimeout(() => { commands.notesRender(body).then(([e, cut]) => { if (live) setEvs({ e, cut }); }, () => {}); }, evs ? 150 : 0);
    return () => { live = false; clearTimeout(h); };
  }, [body]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!evs) return <p className="uni-empty" role="status">{t("nt.loading")}</p>;
  return <div className="nt-read">{evs.cut && <p className="dv-warn">{t("nt.r.cut")}</p>}{render(evs.e, { onWiki, onTask })}</div>;
}
