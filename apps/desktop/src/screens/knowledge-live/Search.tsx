// Search and Documents views + document preview sheet (Phase 08). Search is local keyword search (SQLite FTS5,
// Turkish-aware folding); typing searches after a short pause, the last word as a prefix. Results and previews are
// plain text: snippets are segments rendered as text + <mark>, never HTML.
import { useEffect, useRef, useState } from "react";
import { commands, type SearchPage_Serialize as Page, type SearchScope, type DocKind, type DocState, type DocSort, type DocPage_Serialize, type DocDetail_Serialize as Detail } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { router } from "../../core/router";
import { errKey, generation, DOC_KINDS, fmtDate, fmtNum, touched } from "../../knowledge/live";
import { bytes } from "../../storage/live";
import { useKnowledge, Segs, StateTag, kindLabel, Glyph, projectName, projectList } from "./shared";

const SCOPES: SearchScope[] = ["all", "documents", "notes"];
const STATES: DocState[] = ["indexed", "pending", "empty", "noText", "passwordProtected", "corrupt", "unsupported", "tooLarge", "cloudOnly", "sensitive", "timeout", "failed", "denied", "missing"];
const PAGE = 20;

export function SearchView({ initial }: { initial: string }) {
  useKnowledge();
  const [q, setQ] = useState(initial);
  const [scope, setScope] = useState<SearchScope>("all");
  const [kind, setKind] = useState<DocKind | "">("");
  const [project, setProject] = useState("");
  const [page, setPage] = useState<Page | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [offset, setOffset] = useState(0);
  const [doc, setDoc] = useState<number | null>(null);
  const seq = useRef(0);
  const gen = generation();
  useEffect(() => {
    const text = q.trim();
    if (!text) { setPage(null); setErr(null); return; }
    const my = ++seq.current;
    const h = window.setTimeout(async () => {
      try {
        const r = await commands.knowledgeSearch({ text, scope, projectId: project || null, kind: kind || null, tag: null, sourceId: null, from: null, to: null, offset, limit: PAGE });
        if (my === seq.current) { setPage(r); setErr(null); }
      } catch (e) { if (my === seq.current) { setPage(null); setErr(errKey(e)); } }
    }, 180);
    return () => clearTimeout(h);
  }, [q, scope, kind, project, offset, gen]);
  useEffect(() => { setOffset(0); }, [q, scope, kind, project]);
  const open = (kindHit: "document" | "note", id: number) => (kindHit === "note" ? router.go(`#/knowledge/notes/${id}`) : setDoc(id));
  return <div className="kl-search">
    <div className="kn-search"><label className="field field--xl"><svg className="i" aria-hidden="true"><use href="#i-search" /></svg>
      <input type="search" value={q} autoFocus placeholder={t("kl.searchPh")} aria-label={t("kn.search")} aria-describedby="kl-understood" maxLength={200} onChange={(e) => setQ(e.target.value)} /></label>
      <p className="kn-understood" id="kl-understood" role="status">{page ? <>{t("kl.found", { n: fmtNum(page.total), ms: (page.tookMs ?? 0).toFixed(1) })}{page.capped ? ` ${t("kl.capped")}` : ""} · {t("kn.terms")}: <b>{page.terms.join(", ")}</b> </> : null}<span className="muted">— {t("kl.searchNote")}</span></p></div>
    <div className="kn-tools toolbar" role="toolbar" aria-label={t("kn.filters")}>
      <div className="seg" role="radiogroup" aria-label={t("kl.scope")}>{SCOPES.map((x) => <button key={x} type="button" role="radio" aria-checked={scope === x} onClick={() => setScope(x)}>{t(`kl.sc.${x}`)}</button>)}</div>
      <label className="field"><span className="sr-only">{t("kn.type")}</span><select value={kind} disabled={scope === "notes"} onChange={(e) => setKind(e.target.value as DocKind | "")}><option value="">{t("kl.allKinds")}</option>{DOC_KINDS.filter((k) => k !== "other").map((k) => <option key={k} value={k}>{kindLabel(k)}</option>)}</select></label>
      <label className="field"><span className="sr-only">{t("kn.project")}</span><select value={project} onChange={(e) => setProject(e.target.value)}><option value="">{t("kn.allProjects")}</option>{projectList().map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
    </div>
    {err ? <div className="empty" role="alert">{t(err)}</div>
      : !page ? <p className="muted kl-hint">{t("kl.searchHint")}</p>
      : !page.hits.length ? <div className="empty">{t("kn.none")}</div>
      : <><ol className="kl-hits">{page.hits.map((h) => <li key={`${h.kind}${h.id}`}><button type="button" className="kl-hit" onClick={() => open(h.kind, h.id)}>
          <span className="kl-hit__t"><Glyph kind={h.kind === "note" ? "note" : h.category === "adr" ? "adr" : "document"} /><b><Segs segs={h.titleSegs} /></b></span>
          <small className="muted">{h.kind === "note" ? t("kl.cmd.note") : kindLabel(h.docKind ?? "other")}{h.projectId ? ` · ${projectName(h.projectId)}` : ""} · {fmtDate(h.mtime)}</small>
          <span className="kl-snip"><Segs segs={h.snippet} /></span></button></li>)}</ol>
        <Pager offset={offset} total={page.total} size={PAGE} onGo={setOffset} /></>}
    {doc != null && <DocSheet id={doc} onClose={() => setDoc(null)} />}
  </div>;
}

function Pager({ offset, total, size, onGo }: { offset: number; total: number; size: number; onGo: (o: number) => void }) {
  if (total <= size) return null;
  return <div className="kl-pager"><button type="button" className="btn btn--sm btn--ghost" disabled={offset === 0} onClick={() => onGo(Math.max(0, offset - size))}>{t("kl.prev")}</button>
    <span className="muted">{t("kl.range", { a: fmtNum(offset + 1), b: fmtNum(Math.min(total, offset + size)), n: fmtNum(total) })}</span>
    <button type="button" className="btn btn--sm btn--ghost" disabled={offset + size >= total} onClick={() => onGo(offset + size)}>{t("kl.next")}</button></div>;
}

export function DocumentsView({ sel }: { sel: string }) {
  const s = useKnowledge();
  const [kind, setKind] = useState<DocKind | "">("");
  const [state, setState] = useState<DocState | "">("");
  const [source, setSource] = useState(0);
  const [sort, setSort] = useState<DocSort>("recent");
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<DocPage_Serialize | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const doc = Number(sel) > 0 ? Number(sel) : null;
  const gen = generation();
  useEffect(() => {
    let live = true;
    commands.knowledgeListDocuments({ sourceId: source || null, projectId: null, kind: kind || null, state: state || null, tag: null, sort, offset, limit: 50 })
      .then((p) => { if (live) { setPage(p); setErr(null); } }, (e) => { if (live) setErr(errKey(e)); });
    return () => { live = false; };
  }, [kind, state, source, sort, offset, gen]);
  useEffect(() => { setOffset(0); }, [kind, state, source, sort]);
  return <div className="kl-docs">
    <div className="kn-tools toolbar" role="toolbar" aria-label={t("kn.filters")}>
      <label className="field"><span className="sr-only">{t("kl.src.name")}</span><select value={source} onChange={(e) => setSource(Number(e.target.value))}><option value={0}>{t("kl.allSources")}</option>{s.overview?.sources.map((x) => <option key={x.id} value={x.id}>{x.label}</option>)}</select></label>
      <label className="field"><span className="sr-only">{t("kn.type")}</span><select value={kind} onChange={(e) => setKind(e.target.value as DocKind | "")}><option value="">{t("kl.allKinds")}</option>{DOC_KINDS.map((k) => <option key={k} value={k}>{kindLabel(k)}</option>)}</select></label>
      <label className="field"><span className="sr-only">{t("kl.state")}</span><select value={state} onChange={(e) => setState(e.target.value as DocState | "")}><option value="">{t("kl.allStates")}</option>{STATES.map((k) => <option key={k} value={k}>{t(`kl.ds.${k}`)}</option>)}</select></label>
      <div className="seg" role="radiogroup" aria-label={t("kl.sort")}>{(["recent", "name", "size"] as DocSort[]).map((x) => <button key={x} type="button" role="radio" aria-checked={sort === x} onClick={() => setSort(x)}>{t(`kl.sort.${x}`)}</button>)}</div>
    </div>
    {err ? <div className="empty" role="alert">{t(err)}</div> : !page ? <p className="muted" role="status">{t("kl.loading")}</p> : <>
      <div className="tblwrap"><table className="dtable"><caption className="sr-only">{t("kl.v.documents")}</caption>
        <thead><tr><th scope="col">{t("kn.title1")}</th><th scope="col">{t("kn.type")}</th><th scope="col">{t("kl.state")}</th><th scope="col" className="num">{t("kl.size")}</th><th scope="col">{t("kl.modified")}</th></tr></thead>
        <tbody>{page.docs.length ? page.docs.map((d) => <tr key={d.id} className={d.id === doc ? "is-sel" : ""}>
          <td><a className="linkbtn" href={`#/knowledge/documents/${d.id}`}>{d.title ?? d.name}</a><small className="muted kl-loc">{d.relPath}</small></td>
          <td><Glyph kind={d.category === "adr" ? "adr" : "document"} /> {kindLabel(d.kind)}</td><td><StateTag s={d.state} /></td>
          <td className="num">{bytes(d.size)}</td><td>{fmtDate(d.mtime)}</td></tr>) : <tr><td colSpan={5}><div className="empty">{t("kn.none")}</div></td></tr>}</tbody></table></div>
      <Pager offset={offset} total={page.total} size={50} onGo={setOffset} /></>}
    {doc != null && <DocSheet id={doc} onClose={() => router.go("#/knowledge/documents")} />}
  </div>;
}

/** Document preview: metadata, state, plain-text preview, stated relationships, S-only tags, open/reveal. */
export function DocSheet({ id, onClose }: { id: number; onClose: () => void }) {
  const [d, setD] = useState<Detail | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [tags, setTags] = useState("");
  const gen = generation();
  useEffect(() => {
    let live = true;
    commands.knowledgeGetDocument(id).then((x) => { if (live) { setD(x); setTags(x.doc.tags.join(", ")); setErr(null); } }, (e) => { if (live) setErr(errKey(e)); });
    return () => { live = false; };
  }, [id, gen]);
  useEffect(() => { const k = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); }; window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k); }, [onClose]);
  const act = async (f: () => Promise<unknown>) => { try { await f(); } catch (e) { toast(t(errKey(e))); } };
  async function saveTags() {
    const list = tags.split(",").map((x) => x.trim()).filter(Boolean);
    await act(async () => { const r = await commands.knowledgeSetDocTags(id, list); setTags(r.join(", ")); toast(t("kl.saved")); touched(); });
  }
  const m = d?.meta;
  return <aside className="sheet kn-panel kl-sheet" aria-labelledby="kld-h">
    <div className="kl-sheet__head"><p className="overline">{t("kl.doc")}</p><button type="button" className="btn btn--ghost btn--sm" onClick={onClose}>{t("kl.close")}</button></div>
    {err ? <div className="empty" role="alert">{t(err)}</div> : !d ? <p className="muted" role="status">{t("kl.loading")}</p> : <>
      <h2 id="kld-h">{d.doc.title ?? d.doc.name}</h2>
      <p className="muted kl-loc">{d.sourceLabel} / {d.doc.relPath}</p>
      <p><StateTag s={d.doc.state} /> <span className="muted">{kindLabel(d.doc.kind)} · {bytes(d.doc.size)} · {fmtDate(d.doc.mtime)}{d.doc.projectId ? ` · ${projectName(d.doc.projectId)}` : ""}</span></p>
      {m && (m.pages != null || m.slides != null || m.sheets != null || m.words != null) && <p className="muted">{[m.pages != null && t("kl.meta.pages", { n: m.pages }), m.slides != null && t("kl.meta.slides", { n: m.slides }), m.sheets != null && t("kl.meta.sheets", { n: m.sheets }), m.words != null && t("kl.meta.words", { n: fmtNum(m.words) })].filter(Boolean).join(" · ")}</p>}
      {d.doc.state !== "indexed" && <p className="kl-why">{t(`kl.why.${d.doc.state}`)}</p>}
      <div className="kl-acts">{d.canOpen && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void act(() => commands.knowledgeOpenDocument(id))}>{t("kl.open")}</button>}
        {d.canOpen && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void act(() => commands.knowledgeRevealDocument(id))}>{t("kl.reveal")}</button>}
        <a className="btn btn--sm btn--ghost" href={`#/assistant/doc/${id}`}>{t("kl.askAssistant")}</a></div>
      {d.preview != null && <><p className="overline">{t("kl.preview")}{d.doc.truncated || d.previewTruncated ? ` · ${t("kl.truncated")}` : ""}</p><pre className="kl-text" tabIndex={0}>{d.preview}</pre></>}
      {(d.refs.length > 0 || d.backrefs.length > 0) && <><p className="overline">{t("kn.relations", { n: d.refs.length + d.backrefs.length })}</p>
        <ul className="kn-rlist">{d.refs.map((r) => <li key={`o${r.id}`}><a href={`#/knowledge/documents/${r.id}`}><span className="kn-rtype"><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" className="kl kl--references" /></svg>{t("kl.rel.refers")}</span><b>{r.name}</b></a></li>)}
          {d.backrefs.map((r) => <li key={`i${r.id}`}><a href={`#/knowledge/documents/${r.id}`}><span className="kn-rtype"><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" className="kl kl--references" /></svg>{t("kl.rel.referredBy")}</span><b>{r.name}</b></a></li>)}</ul></>}
      {d.notes.length > 0 && <><p className="overline">{t("kl.linkedNotes")}</p><ul className="kn-rlist">{d.notes.map((n) => <li key={n.linkId}><a href={`#/knowledge/notes/${n.id}`}><span className="kn-rtype"><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" className="kl kl--implements" /></svg>{t("kl.rel.links")}</span><b>{n.title}</b></a></li>)}</ul></>}
      <label className="field kl-tags"><span>{t("kl.tags")}</span><input value={tags} maxLength={500} onChange={(e) => setTags(e.target.value)} placeholder={t("kl.tagsPh")} /></label>
      <div className="kl-acts"><button type="button" className="btn btn--sm btn--ghost" onClick={() => void saveTags()}>{t("kl.saveTags")}</button></div>
      <p className="muted kl-small">{t("kl.tagsNote")}</p>
    </>}
  </aside>;
}
