// Live Knowledge — Knowledge Universe (Phase 08, ADR-0018). Keeps the approved page (head, search, type glyphs,
// relation line patterns, graph stage with detail sheet) and adds the real engine: sources the user granted,
// a local keyword index, documents, notes and a bounded graph of stated relationships.
// - Nothing is read until the user picks a folder/file (or a project) and confirms the preview of what S will read.
// - Search is local SQLite FTS5 keyword search (Turkish-aware). It is not semantic and not AI; the UI says so.
// - Document text is shown as plain text and snippets as text + <mark>; notes use the safe Markdown renderer.
import { useState } from "react";
import { commands, type SourcePlan_Serialize as Plan, type KnowledgeSource_Serialize as Source } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import type { Route } from "../../core/router";
import { startIndex, cancelIndex, indexing, errKey, touched, fmtDate, fmtNum } from "../../knowledge/live";
import { bytes } from "../../storage/live";
import { Confirm, PlanDialog } from "./dialogs";
import { useKnowledge, kindLabel, Glyph } from "./shared";
import { SearchView, DocumentsView } from "./Search";
import { GraphView } from "./Graph";
import { NotesView } from "./Notes";

export const VIEWS = ["overview", "search", "documents", "graph", "notes", "sources"] as const;
export type View = (typeof VIEWS)[number];

export function Knowledge({ route }: { route: Route }) {
  const s = useKnowledge();
  const view: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "overview";
  const sel = route.params.sel || "";
  const [plan, setPlan] = useState<Plan | null>(null);
  const ov = s.overview;

  async function pick(kind: "folder" | "file") {
    try {
      const p = kind === "folder" ? await commands.knowledgePickFolder() : await commands.knowledgePickFile();
      if (p) setPlan(p);
    } catch (e) { toast(t(errKey(e))); }
  }

  return <div className="know kl">
    <header className="in-head"><p className="overline">{t("kn.kicker")}</p><h1>{t("kn.title")}</h1><p className="in-head__sub">{t("kl.sub")}</p>
      <div className="in-head__tools"><span className="kl-live" title={t("kl.localNote")}>{t("kl.local")}</span>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => void pick("folder")}>{t("kl.addFolder")}</button>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => void pick("file")}>{t("kl.addFile")}</button></div>
    </header>
    <nav className="in-tabs" aria-label={t("kl.views")}>{VIEWS.map((x) => <a key={x} className="in-tab" href={`#/knowledge/${x}`} aria-current={x === view ? "page" : undefined}>{t(`kl.v.${x}`)}</a>)}</nav>
    <IndexBar />
    {!s.loaded ? <p className="muted" role="status">{t("kl.loading")}</p>
      : s.error || !ov ? <div className="empty" role="alert">{t(s.error ?? "errors.knowledge.db")}</div>
      : !ov.available && view !== "notes" && view !== "sources" ? <div className="empty" role="alert">{t(ov.reason ?? "errors.knowledge.indexUnavailable")}</div>
      : view === "overview" ? <Overview onPick={pick} />
      : view === "search" ? <SearchView initial={sel} />
      : view === "documents" ? <DocumentsView sel={sel} />
      : view === "graph" ? <GraphView sel={sel} />
      : view === "notes" ? <NotesView sel={sel} />
      : <SourcesView onPick={pick} />}
    {plan && <PlanDialog plan={plan} onClose={() => setPlan(null)} />}
  </div>;
}

/** Progress of the running job (polled), with cancel. Hidden when idle. */
function IndexBar() {
  const s = useKnowledge(); const st = s.status;
  if (st.phase === "idle") return s.lastResult && s.lastResult !== "ok" ? <p className="kl-result" role="status">{t(`kl.result.${s.lastResult}`)}</p> : null;
  const src = s.overview?.sources.find((x) => x.id === st.sourceId);
  return <div className="kl-bar" role="status" aria-live="polite">
    <span className="kl-dot" aria-hidden="true" />
    <span>{t(st.phase === "discovering" ? "kl.ph.discovering" : "kl.ph.extracting")}{src ? ` · ${src.label}` : ""}</span>
    <span className="muted">{t("kl.progress", { p: fmtNum(st.processed), d: fmtNum(st.discovered), i: fmtNum(st.indexed), u: fmtNum(st.unchanged), s: fmtNum(st.skipped), f: fmtNum(st.failed) })}</span>
    <button type="button" className="btn btn--sm btn--ghost" disabled={st.cancelling} onClick={() => void cancelIndex()}>{t(st.cancelling ? "kl.cancelling" : "kl.cancel")}</button>
  </div>;
}

function Overview({ onPick }: { onPick: (k: "folder" | "file") => void }) {
  const s = useKnowledge(); const ov = s.overview!;
  if (!ov.sources.length) return <div className="kl-empty">
    <h2>{t("kl.empty.title")}</h2><p>{t("kl.empty.body")}</p>
    <ul className="kl-points"><li>{t("kl.empty.p1")}</li><li>{t("kl.empty.p2")}</li><li>{t("kl.empty.p3")}</li></ul>
    <div className="kl-acts"><button type="button" className="btn btn--primary" onClick={() => onPick("folder")}>{t("kl.addFolder")}</button><button type="button" className="btn btn--ghost" onClick={() => onPick("file")}>{t("kl.addFile")}</button><a className="btn btn--ghost" href="#/projects">{t("kl.fromProject")}</a></div>
    <p className="muted">{t("kl.notesAnyway")} <a href="#/knowledge/notes">{t("kl.v.notes")}</a></p>
  </div>;
  const L = ov.limits;
  return <div className="kl-ov">
    <dl className="kl-stats">
      {([["kl.st.docs", fmtNum(ov.docs)], ["kl.st.indexed", fmtNum(ov.indexed)], ["kl.st.notIndexed", ov.failed ? `${fmtNum(Math.max(0, ov.docs - ov.indexed))} · ${t("kl.st.errors", { n: fmtNum(ov.failed) })}` : fmtNum(Math.max(0, ov.docs - ov.indexed))], ["kl.st.notes", fmtNum(ov.notes)], ["kl.st.tags", fmtNum(ov.tags)], ["kl.st.size", bytes(ov.indexBytes)], ["kl.st.last", fmtDate(ov.lastIndexed)]] as const).map(([k, v]) => <div key={k}><dt>{t(k)}</dt><dd>{v}</dd></div>)}
    </dl>
    <div className="kl-cols">
      <section aria-labelledby="kl-rec"><h2 id="kl-rec">{t("kl.recent")}</h2>
        {ov.recent.length ? <ul className="kl-list">{ov.recent.map((d) => <li key={d.id}><a href={`#/knowledge/documents/${d.id}`}><Glyph kind={d.category === "adr" ? "adr" : "document"} /><b>{d.title ?? d.name}</b></a><small className="muted">{kindLabel(d.kind)} · {fmtDate(d.mtime)}</small></li>)}</ul> : <p className="muted">{t("kl.noneYet")}</p>}
      </section>
      <section aria-labelledby="kl-fav"><h2 id="kl-fav">{t("kl.favorites")}</h2>
        {ov.favoriteNotes.length ? <ul className="kl-list">{ov.favoriteNotes.map((n) => <li key={n.id}><a href={`#/knowledge/notes/${n.id}`}><Glyph kind="note" /><b>{n.title}</b></a><small className="muted">{fmtDate(n.updatedAt)}</small></li>)}</ul> : <p className="muted">{t("kl.noFav")}</p>}
      </section>
    </div>
    <details className="kl-limits"><summary>{t("kl.limits")}</summary>
      <p>{t("kl.limitsBody", { docs: fmtNum(L.maxDocsPerSource), mb: L.maxFileMb, chars: fmtNum(L.maxTextChars), idx: L.maxIndexMb, s: L.parseTimeoutS, w: L.workers })}</p>
      <p className="muted">{t("kl.localNote")}</p></details>
  </div>;
}

function SourcesView({ onPick }: { onPick: (k: "folder" | "file") => void }) {
  const s = useKnowledge(); const ov = s.overview!;
  const [remove, setRemove] = useState<Source | null>(null);
  const [clear, setClear] = useState(false);
  const busy = indexing();
  async function index(id: number | null) { try { await startIndex(id); } catch (e) { toast(t(errKey(e))); } }
  return <div className="kl-src">
    <p className="kl-lead">{t("kl.src.lead")}</p>
    <div className="kl-acts"><button type="button" className="btn btn--sm btn--ghost" onClick={() => onPick("folder")}>{t("kl.addFolder")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => onPick("file")}>{t("kl.addFile")}</button>
      <button type="button" className="btn btn--sm btn--primary" disabled={busy || !ov.sources.length} onClick={() => void index(null)}>{t("kl.indexAll")}</button></div>
    {ov.sources.length ? <div className="tblwrap"><table className="dtable"><caption className="sr-only">{t("kl.v.sources")}</caption>
      <thead><tr><th scope="col">{t("kl.src.name")}</th><th scope="col">{t("kl.src.scope")}</th><th scope="col" className="num">{t("kl.st.docs")}</th><th scope="col" className="num">{t("kl.st.indexed")}</th><th scope="col">{t("kl.st.last")}</th><th scope="col"><span className="sr-only">{t("kl.actions")}</span></th></tr></thead>
      <tbody>{ov.sources.map((x) => <tr key={x.id}>
        <td><b>{x.label}</b><small className="muted kl-loc">{x.location}</small>{!x.available && <small className="kl-warn">{t("kl.src.unavailable")}</small>}</td>
        <td>{t(`kl.scope.${x.scope}`)}{x.projectName ? <small className="muted"> · {x.projectName}</small> : null}</td>
        <td className="num">{fmtNum(x.docs)}</td><td className="num">{fmtNum(x.indexed)}{x.failed ? <small className="kl-warn"> · {t("kl.src.failed", { n: x.failed })}</small> : null}</td>
        <td>{fmtDate(x.lastIndexed)}{x.lastResult && x.lastResult !== "ok" ? <small className="muted"> · {t(`kl.result.${x.lastResult}`)}</small> : null}</td>
        <td className="kl-row-acts"><button type="button" className="btn btn--sm btn--ghost" disabled={busy || !x.available} onClick={() => void index(x.id)}>{t("kl.index")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => setRemove(x)}>{t("kl.src.remove")}</button></td>
      </tr>)}</tbody></table></div> : <div className="empty">{t("kl.src.none")}</div>}
    <section className="kl-privacy" aria-labelledby="kl-priv"><h2 id="kl-priv">{t("kl.priv.title")}</h2>
      <ul><li>{t("kl.priv.p1")}</li><li>{t("kl.priv.p2")}</li><li>{t("kl.priv.p3")}</li><li>{t("kl.priv.p4")}</li></ul>
      <p className="muted">{t("kl.set.index", { size: bytes(ov.indexBytes) })}</p>
      <button type="button" className="btn btn--sm btn--ghost" disabled={busy || !ov.available} onClick={() => setClear(true)}>{t("kl.set.clear")}</button></section>
    {remove && <Confirm title={t("kl.src.removeT", { name: remove.label })} body={t("kl.src.removeB")} action={t("kl.src.remove")} onClose={() => setRemove(null)}
      onOk={async () => { const n = await commands.knowledgeRemoveSource(remove.id); toast(t("kl.src.removed", { n })); touched(); }} />}
    {clear && <Confirm title={t("kl.clear.t")} body={t("kl.clear.b")} action={t("kl.clear.ok")} onClose={() => setClear(false)}
      onOk={async () => { const n = await commands.knowledgeClearIndex(); toast(t("kl.clear.done", { n })); touched(); }} />}
  </div>;
}

