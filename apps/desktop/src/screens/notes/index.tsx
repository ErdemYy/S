// Phase 27 — S Note Studio (ADR-0039). Native only, loaded on first visit: #/notes/<view>[/<id>].
// Sidebar (views, spaces, folders) · list (one page at a time) · the open note. Nothing polls: lists are read when a
// view opens and again when Rust reports a change. Hidden views are not mounted.
import { StrictMode, useEffect, useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-not";
import "../../styles/center.css";
import "../../styles/developer.css";
import "../../styles/vision.css";
import "../../styles/research.css";
import "../../styles/notes.css";
import { commands, type NtView, type NtStatus_Serialize as Status, type NtSort } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { store } from "../../core/store";
import type { Route } from "../../core/router";
import { notesState, onNotes, onNotesChanged, openToday } from "../../core/notes";
import { onProjects } from "../../projects/live";
import { Editor } from "./editor";
import { Daily, Graph, Home, ImportExport, SettingsView, Tags, Templates, Trash, SpaceDialog, FolderDialog } from "./views";
import { Empty, Icon, Loading, Row, act, go, useRead } from "./ui";

const LISTS: Record<string, NtView> = { all: "all", favorites: "favorites", pinned: "pinned", archived: "archived", trash: "trash", daily: "daily" };
const PAGES = ["home", "daily", "templates", "tags", "graph", "trash", "settings", "files"] as const;

function Studio({ route }: { route: Route }) {
  const [, tick] = useState(0); const [changes, setChanges] = useState(0);
  const [focus, setFocus] = useState(false);
  useEffect(() => {
    const a = onNotes(() => tick((x) => x + 1)); const b = onProjects(() => tick((x) => x + 1));
    const c = store.subscribe((_, ch) => { if (ch.includes("lang")) tick((x) => x + 1); });
    const d = onNotesChanged(() => setChanges((x) => x + 1));
    return () => { a(); b(); c(); d(); };
  }, []);
  useEffect(() => { if (focus) document.documentElement.dataset.noteFocus = "1"; else delete document.documentElement.dataset.noteFocus; return () => { delete document.documentElement.dataset.noteFocus; }; }, [focus]);
  const s = notesState();
  const v = route.params.view || "home"; const sel = route.params.sel || "";
  const noteId = v === "note" && /^\d+$/.test(sel) ? Number(sel) : 0;
  if (!s) return <section className="nt"><p className="uni-empty" role="status">{t("nt.loading")}</p></section>;
  const listView = v in LISTS || v === "space" || v === "folder" || v === "tag" || v === "project" || v === "note" || v === "search";
  return <section className={`uni dv vs rs nt${focus ? " nt--focus" : ""}`} data-view={v}>
    {!focus && <header className="in-head nt-head"><p className="overline">{t("nt.kicker")}</p><h1 lang="en">{t("nav.notes")}</h1></header>}
    <div className="nt-grid">
      {!focus && <Sidebar s={s} v={v} sel={sel} />}
      {listView && !focus && <List s={s} v={v} sel={sel} open={noteId} tick={changes} />}
      <div className="nt-pane">{
        v === "note" ? (noteId ? <Editor key={noteId} id={noteId} focus={focus} setFocus={setFocus} /> : <Empty title={t("nt.pick.t")} text={t("nt.pick.d")} />)
          : listView ? <Empty title={t("nt.pick.t")} text={t("nt.pick.d")}><NewButton s={s} v={v} sel={sel} /></Empty>
          : v === "daily" ? <Daily tick={changes} />
          : v === "templates" ? <Templates tick={changes} />
          : v === "tags" ? <Tags s={s} />
          : v === "graph" ? <Graph key={sel} sel={sel} s={s} tick={changes} />
          : v === "trash" ? <Trash tick={changes} />
          : v === "settings" ? <SettingsView s={s} />
          : v === "files" ? <ImportExport s={s} />
          : (PAGES as readonly string[]).includes(v) || v === "home" ? <Home s={s} tick={changes} />
          : <Home s={s} tick={changes} />}</div>
    </div>
  </section>;
}

async function newNote(s: Status, v: string, sel: string) {
  const space = v === "space" ? sel : v === "folder" ? s.folders.find((f) => f.id === sel)?.spaceId ?? null : null;
  const id = await act(commands.notesCreate({ title: t("nt.untitled"), body: "", spaceId: space, folderId: v === "folder" ? sel : null, projectId: v === "project" ? sel : null, tags: v === "tag" ? [sel] : [], sources: [] }));
  if (id) go(`#/notes/note/${id}`);
}
const NewButton = ({ s, v, sel }: { s: Status; v: string; sel: string }) => <button type="button" className="btn btn--primary" data-new onClick={() => void newNote(s, v, sel)}>{t("nt.new")}</button>;

function Sidebar({ s, v, sel }: { s: Status; v: string; sel: string }) {
  const [space, setSpace] = useState<string | "new" | null>(null);
  const [folder, setFolder] = useState<{ space: string; parent: string | null; id?: string } | null>(null);
  const link = (view: string, label: string, n?: number, icon?: string) => <li><a href={`#/notes/${view}`} aria-current={v === view.split("/")[0] && (!view.includes("/") || sel === view.split("/").slice(1).join("/")) ? "page" : undefined}>{icon && <Icon id={icon} />}<span>{label}</span>{n != null && <small>{n}</small>}</a></li>;
  const kids = (sp: string, parent: string | null, depth: number): ReactNode[] => s.folders.filter((f) => f.spaceId === sp && f.parentId === parent).map((f) => <li key={f.id} style={{ ["--d" as string]: depth }}>
    <a href={`#/notes/folder/${f.id}`} aria-current={v === "folder" && sel === f.id ? "page" : undefined}><span>{f.name}</span><small>{f.notes}</small></a>
    <button type="button" className="nt-mini" aria-label={t("nt.f.edit", { t: f.name })} onClick={() => setFolder({ space: sp, parent: f.parentId, id: f.id })}>…</button>
    {depth < 7 && <ul>{kids(sp, f.id, depth + 1)}</ul>}</li>);
  return <nav className="nt-nav" aria-label={t("nav.notes")}>
    <div className="dv-acts"><button type="button" className="btn btn--sm btn--primary" data-new onClick={() => void newNote(s, v, sel)}>{t("nt.new")}</button><button type="button" className="btn btn--sm" data-today onClick={() => void act(openToday()).then((id) => { if (id) go(`#/notes/note/${id}`); })}>{t("nt.today")}</button></div>
    <ul className="nt-views">
      {link("home", t("nt.v.home"))}{link("all", t("nt.v.all"), s.all)}{link("favorites", t("nt.v.favorites"), s.favorites)}{link("pinned", t("nt.v.pinned"), s.pinned)}
      {link("daily", t("nt.v.daily"), s.daily)}{link("templates", t("nt.v.templates"))}{link("tags", t("nt.v.tags"), s.tags.length)}{link("graph", t("nt.v.graph"))}
      {link("archived", t("nt.v.archived"), s.archived)}{link("trash", t("nt.v.trash"), s.trash)}{link("files", t("nt.v.files"))}{link("settings", t("nt.v.settings"))}
    </ul>
    <h2 className="nt-nav__h">{t("nt.v.spaces")}<button type="button" className="nt-mini" aria-label={t("nt.sp.new")} onClick={() => setSpace("new")}>+</button></h2>
    {!s.spaces.length ? <p className="uni-meta">{t("nt.sp.none")}</p> : <ul className="nt-tree">{s.spaces.map((x) => <li key={x.id} data-c={x.color}>
      <a href={`#/notes/space/${x.id}`} aria-current={v === "space" && sel === x.id ? "page" : undefined}><span className="nt-dot" /><span>{x.name}</span><small>{x.notes}</small></a>
      <button type="button" className="nt-mini" aria-label={t("nt.sp.edit", { t: x.name })} onClick={() => setSpace(x.id)}>…</button>
      <button type="button" className="nt-mini" aria-label={t("nt.f.new")} onClick={() => setFolder({ space: x.id, parent: null })}>+</button>
      <ul>{kids(x.id, null, 1)}</ul></li>)}</ul>}
    {space && <SpaceDialog s={s} id={space === "new" ? null : space} onClose={() => setSpace(null)} />}
    {folder && <FolderDialog s={s} {...folder} onClose={() => setFolder(null)} />}
  </nav>;
}

const SORTS: NtSort[] = ["updated", "created", "title"];
function List({ s, v, sel, open, tick }: { s: Status; v: string; sel: string; open: number; tick: number }) {
  const [text, setText] = useState(""); const [q, setQ] = useState("");
  const [sort, setSort] = useState<NtSort>("updated"); const [pages, setPages] = useState(1);
  const [ctx] = useState(() => ({ v, sel }));
  // a note opened from a list keeps that list on screen
  const lv = v === "note" ? ctx.v : v; const lsel = v === "note" ? ctx.sel : sel;
  useEffect(() => { const h = window.setTimeout(() => setQ(text.trim()), 220); return () => clearTimeout(h); }, [text]);
  useEffect(() => setPages(1), [lv, lsel, q, sort]);
  const view: NtView = LISTS[lv] ?? "all";
  const l = useRead(() => commands.notesList({ view, spaceId: lv === "space" ? lsel : null, folderId: lv === "folder" ? lsel : null, projectId: lv === "project" ? lsel : null, tag: lv === "tag" ? lsel : null, from: null, to: null, sort, offset: 0, limit: Math.min(100, 50 * pages), text: q }), `${view}|${lv}|${lsel}|${q}|${sort}|${pages}|${tick}`);
  const name = lv === "space" ? s.spaces.find((x) => x.id === lsel)?.name : lv === "folder" ? s.folders.find((x) => x.id === lsel)?.name : lv === "tag" ? `#${lsel}` : t(`nt.v.${lv === "note" || lv === "project" || lv === "search" ? "all" : lv}`);
  return <aside className="nt-list" aria-label={name ?? t("nt.v.all")}>
    <h2>{name}</h2>
    <label className="field"><span className="sr-only">{t("nt.search")}</span><input type="search" value={text} maxLength={200} placeholder={t("nt.searchPh")} onChange={(e) => setText(e.target.value)} /></label>
    <label className="field nt-sort"><span>{t("nt.sort")}</span><select value={sort} onChange={(e) => setSort(e.target.value as NtSort)}>{SORTS.map((x) => <option key={x} value={x}>{t(`nt.sort.${x}`)}</option>)}</select></label>
    {!l.data ? <Loading e={l.err} /> : !l.data.items.length ? <p className="uni-empty">{q ? t("nt.noHits") : t("nt.empty")}</p> : <>
      <p className="uni-meta" role="status">{t(q ? "nt.hits" : "nt.count.list", { n: l.data.total })}{l.data.capped ? ` · ${t("nt.capped")}` : ""}</p>
      <ul className="nt-rows">{l.data.items.map((n) => <Row key={n.id} n={n} sel={n.id === open} href={`#/notes/note/${n.id}`} />)}</ul>
      {l.data.items.length < Math.min(l.data.total, 100) && <button type="button" className="btn btn--sm" onClick={() => setPages((p) => p + 1)}>{t("nt.more")}</button>}
      {l.data.total > 100 && <p className="uni-meta">{t("nt.narrow")}</p>}</>}
  </aside>;
}

export function mountNotes(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host); const draw = (r: Route) => root.render(<StrictMode><Studio route={r} /></StrictMode>);
  draw(route);
  return { update: draw, destroy() { root.unmount(); host.remove(); } };
}
