// Notes view (Phase 08): personal notes stored only in S's database. Markdown body (rendered by the safe
// renderer: no HTML, no scripts, no navigable external links), tags, favourites, optional project, [[wiki links]],
// links to documents and backlinks. Deleting a note removes only S's record; no file is ever written or deleted.
import { useEffect, useMemo, useState } from "react";
import { commands, type NoteSummary_Serialize as Summary, type NoteDetail_Serialize as Detail, type SearchHit_Serialize as Hit } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { router } from "../../core/router";
import { errKey, generation, touched, fmtDate } from "../../knowledge/live";
import { useKnowledge, Glyph, projectName, projectList } from "./shared";
import { Markdown } from "./markdown";
import { Confirm } from "./dialogs";
import { moduleOff } from "../../core/modules";
import "../../core/i18n-not-core";

interface Draft { title: string; body: string; projectId: string; favorite: boolean; tags: string }
const EMPTY: Draft = { title: "", body: "", projectId: "", favorite: false, tags: "" };

export function NotesView({ sel }: { sel: string }) {
  useKnowledge();
  const [list, setList] = useState<Summary[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [fav, setFav] = useState(false);
  const [project, setProject] = useState("");
  const [filter, setFilter] = useState("");
  const gen = generation();
  useEffect(() => {
    let live = true;
    commands.knowledgeListNotes(project || null, fav ? true : null, null).then((x) => { if (live) { setList(x); setErr(null); } }, (e) => { if (live) setErr(errKey(e)); });
    return () => { live = false; };
  }, [fav, project, gen]);
  const shown = useMemo(() => { const f = filter.trim().toLocaleLowerCase(); return (list ?? []).filter((n) => !f || n.title.toLocaleLowerCase().includes(f) || n.tags.some((x) => x.toLocaleLowerCase().includes(f))); }, [list, filter]);
  const id = sel === "new" ? "new" : Number(sel) > 0 ? Number(sel) : null;
  return <div className="kl-notes">
    <aside className="kl-notes__list" aria-label={t("kl.v.notes")}>
      <div className="kl-acts"><a className="btn btn--sm btn--primary" href="#/knowledge/notes/new">{t("kl.newNote")}</a></div>
      <label className="field"><span className="sr-only">{t("kl.filterNotes")}</span><input type="search" value={filter} maxLength={100} placeholder={t("kl.filterNotes")} onChange={(e) => setFilter(e.target.value)} /></label>
      <div className="kl-acts"><label className="kl-check"><input type="checkbox" checked={fav} onChange={(e) => setFav(e.target.checked)} /> {t("kl.onlyFav")}</label>
        <label className="field"><span className="sr-only">{t("kn.project")}</span><select value={project} onChange={(e) => setProject(e.target.value)}><option value="">{t("kn.allProjects")}</option>{projectList().map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label></div>
      {err ? <div className="empty" role="alert">{t(err)}</div> : !list ? <p className="muted" role="status">{t("kl.loading")}</p> : !shown.length ? <p className="muted">{t("kl.noNotes")}</p>
        : <ul className="kl-list">{shown.map((n) => <li key={n.id} className={n.id === id ? "is-sel" : ""}><a href={`#/knowledge/notes/${n.id}`} aria-current={n.id === id ? "true" : undefined}><Glyph kind="note" /><b>{n.title}</b>{n.favorite && <span className="kl-fav" aria-label={t("kl.favorite")}>★</span>}</a>
          <small className="muted">{fmtDate(n.updatedAt)}{n.projectId ? ` · ${projectName(n.projectId)}` : ""}{n.tags.length ? ` · ${n.tags.join(", ")}` : ""}</small></li>)}</ul>}
    </aside>
    <section className="kl-notes__ed">{id == null ? <div className="empty">{t("kl.pickNote")}</div> : <Editor key={String(id)} id={id} />}</section>
  </div>;
}

function Editor({ id }: { id: number | "new" }) {
  const [d, setD] = useState<Detail | null>(null);
  const [draft, setDraft] = useState<Draft>(EMPTY);
  const [dirty, setDirty] = useState(false);
  const [tab, setTab] = useState<"edit" | "preview">(id === "new" ? "edit" : "preview");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [del, setDel] = useState(false);
  const gen = generation();
  useEffect(() => {
    if (id === "new") { setD(null); setDraft(EMPTY); return; }
    let live = true;
    commands.knowledgeGetNote(id).then((x) => { if (!live) return; setD(x); if (!dirty) setDraft({ title: x.note.title, body: x.body, projectId: x.note.projectId ?? "", favorite: x.note.favorite, tags: x.note.tags.join(", ") }); setErr(null); }, (e) => { if (live) setErr(errKey(e)); });
    return () => { live = false; };
  }, [id, gen]); // eslint-disable-line react-hooks/exhaustive-deps
  const upd = (p: Partial<Draft>) => { setDraft((x) => ({ ...x, ...p })); setDirty(true); };
  async function save() {
    setBusy(true);
    const input = { title: draft.title, body: draft.body, projectId: draft.projectId || null, favorite: draft.favorite, tags: draft.tags.split(",").map((x) => x.trim()).filter(Boolean) };
    try {
      const r = id === "new" ? await commands.knowledgeCreateNote(input) : await commands.knowledgeUpdateNote(id, input);
      setDirty(false); setD(r); toast(t("kl.saved")); touched();
      if (id === "new") router.go(`#/knowledge/notes/${r.note.id}`, { replace: true });
    } catch (e) { toast(t(errKey(e))); }
    setBusy(false);
  }
  const onWiki = (title: string) => {
    const l = d?.links.find((x) => x.origin === "wiki" && x.title === title);
    if (l?.targetId) router.go(`#/knowledge/notes/${l.targetId}`);
    else { toast(t("kl.wikiMissing", { title })); }
  };
  if (err) return <div className="empty" role="alert">{t(err)}</div>;
  if (id !== "new" && !d) return <p className="muted" role="status">{t("kl.loading")}</p>;
  return <div className="kl-ed">
    <label className="field field--xl kl-ed__title"><span className="sr-only">{t("kl.noteTitle")}</span><input value={draft.title} maxLength={200} placeholder={t("kl.noteTitle")} onChange={(e) => upd({ title: e.target.value })} /></label>
    <div className="kl-acts">
      <div className="seg" role="radiogroup" aria-label={t("kl.mode")}>{(["edit", "preview"] as const).map((x) => <button key={x} type="button" role="radio" aria-checked={tab === x} onClick={() => setTab(x)}>{t(`kl.mode.${x}`)}</button>)}</div>
      <label className="kl-check"><input type="checkbox" checked={draft.favorite} onChange={(e) => upd({ favorite: e.target.checked })} /> {t("kl.favorite")}</label>
      <label className="field"><span className="sr-only">{t("kn.project")}</span><select value={draft.projectId} onChange={(e) => upd({ projectId: e.target.value })}><option value="">{t("kl.noProject")}</option>{projectList().map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
    </div>
    {tab === "edit" ? <label className="field kl-ed__body"><span className="sr-only">{t("kl.noteBody")}</span><textarea value={draft.body} maxLength={200000} rows={16} placeholder={t("kl.bodyPh")} onChange={(e) => upd({ body: e.target.value })} /></label>
      : <div className="kl-ed__preview" tabIndex={0} aria-label={t("kl.mode.preview")}>{draft.body.trim() ? <Markdown text={draft.body} onWiki={onWiki} /> : <p className="muted">{t("kl.emptyBody")}</p>}</div>}
    <label className="kl-tags"><span>{t("kl.tags")}</span><span className="field"><input value={draft.tags} maxLength={500} placeholder={t("kl.tagsPh")} onChange={(e) => upd({ tags: e.target.value })} /></span></label>
    <div className="kl-acts"><button type="button" className="btn btn--primary" disabled={busy || !draft.title.trim() || (!dirty && id !== "new")} onClick={() => void save()}>{t("kl.save")}</button>
      {id !== "new" && <button type="button" className="btn btn--ghost" onClick={() => setDel(true)}>{t("kl.delete")}</button>}
      {dirty && <span className="muted kl-small">{t("kl.unsaved")}</span>}</div>
    <p className="muted kl-small">{t("kl.noteNote")}{id !== "new" && !moduleOff("notes") && <> <a href={`#/notes/note/${id}`}>{t("ntc.kn.open")}</a></>}</p>
    {d && <Links d={d} />}
    {del && id !== "new" && <Confirm title={t("kl.delT", { title: draft.title })} body={t("kl.delB")} action={t("kl.delete")} onClose={() => setDel(false)}
      onOk={async () => { await commands.knowledgeDeleteNote(id); touched(); router.go("#/knowledge/notes", { replace: true }); }} />}
  </div>;
}

function Links({ d }: { d: Detail }) {
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  useEffect(() => {
    const text = q.trim(); if (text.length < 2) { setHits([]); return; }
    let live = true;
    const h = window.setTimeout(() => {
      commands.knowledgeSearch({ text, scope: "all", projectId: null, kind: null, tag: null, sourceId: null, from: null, to: null, offset: 0, limit: 6 })
        .then((r) => { if (live) setHits(r.hits.filter((x) => !(x.kind === "note" && x.id === d.note.id))); }, () => { if (live) setHits([]); });
    }, 200);
    return () => { live = false; clearTimeout(h); };
  }, [q, d.note.id]);
  async function link(h: Hit) {
    try { await commands.knowledgeLink(d.note.id, h.kind === "note" ? "note" : "document", h.id); setQ(""); touched(); toast(t("kl.linked")); } catch (e) { toast(t(errKey(e))); }
  }
  async function unlink(linkId: number) { try { await commands.knowledgeUnlink(linkId); touched(); } catch (e) { toast(t(errKey(e))); } }
  const goto = (kind: "note" | "document", id: number | null) => (id ? `#/knowledge/${kind === "note" ? "notes" : "documents"}/${id}` : undefined);
  return <section className="kl-links" aria-labelledby="kll-h"><h2 id="kll-h">{t("kl.links")}</h2>
    {d.links.length ? <ul className="kn-rlist">{d.links.map((l, i) => <li key={`${l.origin}${l.id}${i}`}><span className="kl-linkrow">
      {goto(l.kind, l.targetId) ? <a href={goto(l.kind, l.targetId)}><Glyph kind={l.kind === "note" ? "note" : "document"} /><b>{l.title}</b></a> : <span><Glyph kind={l.kind === "note" ? "note" : "document"} /><b>{l.title}</b></span>}
      <small className="muted">{t(`kl.origin.${l.origin}`)}{l.broken ? ` · ${t("kl.broken")}` : ""}</small>
      {l.origin === "user" && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void unlink(l.id)}>{t("kl.unlink")}</button>}</span></li>)}</ul> : <p className="muted">{t("kl.noLinks")}</p>}
    <label className="field"><span>{t("kl.addLink")}</span><input type="search" value={q} maxLength={200} placeholder={t("kl.addLinkPh")} onChange={(e) => setQ(e.target.value)} /></label>
    {hits.length > 0 && <ul className="kl-list">{hits.map((h) => <li key={`${h.kind}${h.id}`}><button type="button" className="linkbtn" onClick={() => void link(h)}><Glyph kind={h.kind === "note" ? "note" : "document"} /> {h.title}</button></li>)}</ul>}
    <p className="overline">{t("kl.backlinks", { n: d.backlinks.length })}</p>
    {d.backlinks.length ? <ul className="kl-list">{d.backlinks.map((b) => <li key={`${b.id}-${b.linkId}`}><a href={`#/knowledge/notes/${b.id}`}><Glyph kind="note" /><b>{b.title}</b></a></li>)}</ul> : <p className="muted">{t("kl.noBacklinks")}</p>}
  </section>;
}
