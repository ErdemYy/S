// Live Projects gallery (Phase 04): the approved cinematic gallery layout (pg-head, shelves, posters, list view)
// bound to S's real project records. Empty / first-use state when no folder has been chosen. No demo projects.
import { useEffect, useMemo, useState } from "react";
import type { ProjectSummary, Tech } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { router } from "../../core/router";
import { store } from "../../core/store";
import { transition } from "../../core/motion";
import { toast, openMenu } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { subscribe as subscribeTelemetry } from "../../system/telemetry";
import { cancelScan, errKey, kindOf, onProjects, pickRoot, projectsState, refreshRunning, removeRoot, rescan, stackOf, TECH_LABEL, update, type Kind, type LiveProjects } from "../../projects/live";
import { Cover, GitBadge, RtBadge, since, Status, TechTags } from "./ui";

type Sort = "name" | "interaction" | "scan";
interface F { q: string; tech: Set<Tech>; kind: Kind | ""; git: "" | "repo" | "noRepo" | "modified" | "clean"; run: "" | "verified"; cat: string; sort: Sort; archived: boolean }
const filter: F = { q: "", tech: new Set(), kind: "", git: "", run: "", cat: "", sort: "interaction", archived: false }; // session only
const norm = (s: string) => s.toLocaleLowerCase("tr-TR");

function useProjects(): LiveProjects {
  const [, setN] = useState(0);
  useEffect(() => onProjects(() => setN((n) => n + 1)), []);
  return projectsState();
}

export function Gallery() {
  const st = useProjects();
  const [, force] = useState(0);
  const rerender = () => force((n) => n + 1);
  const [view, setView] = useState(store.get().projectsView);
  const [showRoots, setShowRoots] = useState(false);
  // runtime filter needs the shared process/port/Docker caches; subscribed only while this screen is mounted
  useEffect(() => {
    const off = subscribeTelemetry("projects", ["processes", "ports", "docker"], "slow");
    const tick = () => void refreshRunning();
    const first = window.setTimeout(tick, 2500); const iv = window.setInterval(tick, 10000);
    return () => { off(); clearTimeout(first); clearInterval(iv); };
  }, []);
  useEffect(() => { const off = store.subscribe((s, ch) => { if (ch.includes("projectsView")) setView(s.projectsView); if (ch.includes("lang")) rerender(); }); return () => { off(); }; }, []);

  const visible = useMemo(() => {
    const q = norm(filter.q.trim());
    let l = st.projects.filter((p) => !p.hidden && (filter.archived || !p.archived));
    if (q) l = l.filter((p) => norm(`${p.name} ${p.description ?? ""} ${stackOf(p.techs).map((x) => TECH_LABEL[x]).join(" ")} ${p.category}`).includes(q));
    if (filter.tech.size) l = l.filter((p) => p.techs.some((x) => filter.tech.has(x)));
    if (filter.kind) l = l.filter((p) => kindOf(p.techs) === filter.kind);
    if (filter.git === "repo" || filter.git === "noRepo") l = l.filter((p) => (filter.git === "repo") === p.hasGit);
    else if (filter.git) l = l.filter((p) => p.git?.state === filter.git);
    if (filter.run) l = l.filter((p) => st.running.get(p.id) === "running" || st.running.get(p.id) === "partial");
    if (filter.cat) l = l.filter((p) => p.category === filter.cat);
    const by = filter.sort;
    return [...l].sort((a, b) => by === "name" ? a.name.localeCompare(b.name, "tr") : by === "scan" ? (b.lastScan ?? 0) - (a.lastScan ?? 0) : (b.lastInteraction ?? 0) - (a.lastInteraction ?? 0) || a.name.localeCompare(b.name, "tr"));
  }, [st.projects, st.running, filter.q, filter.tech.size, filter.kind, filter.git, filter.run, filter.cat, filter.sort, filter.archived, ...[...filter.tech]]);

  const techs = useMemo(() => [...new Set(st.projects.flatMap((p) => stackOf(p.techs)))].sort((a, b) => TECH_LABEL[a].localeCompare(TECH_LABEL[b])), [st.projects]);
  const cats = useMemo(() => [...new Set(st.projects.map((p) => p.category).filter(Boolean))].sort(), [st.projects]);
  const filtering = !!(filter.q || filter.tech.size || filter.kind || filter.git || filter.run || filter.cat);

  const act = async (f: () => Promise<unknown>) => { try { await f(); } catch (e) { toast(t(errKey(e))); } };
  const add = (kind: "single" | "parent") => act(async () => { const r = await pickRoot(kind); if (r) toast(t(kind === "single" ? "pl.root.single" : "pl.root.parent") + " · " + r.path); });
  const open = (p: ProjectSummary) => transition(() => router.go(`#/projects/${p.id}`));
  const fav = (p: ProjectSummary) => act(async () => { await update(p.id, { favorite: !p.favorite }); toast(`${t(p.favorite ? "pl.fav.remove" : "pl.fav.add")}: ${p.name}`); });
  const menu = (p: ProjectSummary, at: { x: number; y: number }, from: HTMLElement) => openMenu([
    { label: t("pl.open"), icon: "projects", hint: "Enter", run: () => open(p) },
    { label: t(p.favorite ? "pl.fav.remove" : "pl.fav.add"), icon: "star", hint: "F", run: () => void fav(p) },
    { label: t(p.archived ? "pl.unarchive" : "pl.archive"), icon: "file", separatorBefore: true, run: () => void act(() => update(p.id, { archived: !p.archived })) },
    { label: t("pl.hide"), icon: "eye", run: () => void act(() => update(p.id, { hidden: true })) },
  ], at, from);

  if (!st.loaded) return <div className="lstate" role="status" aria-busy="true"><div className="skel"><i></i><i></i><i></i></div></div>;
  const scanning = st.scan.phase !== "idle";

  const head = (
    <header className="pg-head">
      <h1 className="pg-title">{t("pl.title")}<small>{t("pl.count", { n: st.projects.filter((p) => !p.hidden).length })}</small></h1>
      <div className="pg-tools">
        {st.roots.length > 0 && <label className="field"><svg className="i" aria-hidden="true"><use href="#i-search" /></svg><span className="sr-only">{t("pl.searchLabel")}</span>
          <input type="search" id="pq" value={filter.q} placeholder={t("pl.search")} onChange={(e) => { filter.q = e.target.value; rerender(); }} /></label>}
        {st.roots.length > 0 && <div className="seg" role="radiogroup" aria-label={t("pl.view.gallery")}>
          {(["gallery", "list"] as const).map((v) => <button key={v} type="button" role="radio" aria-checked={view === v} data-tip={t(`pl.view.${v}`)} aria-label={t(`pl.view.${v}`)} onClick={() => store.set({ projectsView: v })}>
            <svg className="i" aria-hidden="true" style={{ ["--i" as string]: "16px" }}><use href={v === "gallery" ? "#i-grid" : "#i-list"} /></svg></button>)}
        </div>}
        <button type="button" className="btn btn--sm" data-tip={t("pl.addRoot.tip")} onClick={() => void add("parent")}><svg className="i" aria-hidden="true"><use href="#i-plus" /></svg>{t("pl.addRoot")}</button>
        <button type="button" className="btn btn--sm btn--primary" data-tip={t("pl.addProject.tip")} onClick={() => void add("single")}><svg className="i" aria-hidden="true"><use href="#i-plus" /></svg>{t("pl.addProject")}</button>
      </div>
    </header>
  );

  const scanBar = scanning && (
    <div className="pscan" role="status" aria-live="polite">
      <span className="pscan__dot" aria-hidden="true"></span>
      <span>{st.scan.phase === "discovering" ? t("pl.scanning", { dirs: st.scan.dirsVisited, found: st.scan.found }) : t("pl.updating", { found: st.scan.found })}</span>
      <button type="button" className="btn btn--ghost btn--sm" onClick={() => void act(cancelScan)}>{t("pl.cancel")}</button>
    </div>
  );

  if (!st.roots.length) {
    return <div className="pg pg--live">{head}{scanBar}
      <section className="pfirst" aria-labelledby="pfirst-t">
        <h2 id="pfirst-t">{t("pl.first.t")}</h2><p>{t("pl.first.d")}</p>
        <div className="pfirst__acts">
          <button type="button" className="btn btn--primary" onClick={() => void add("single")}>{t("pl.addProject")}</button>
          <button type="button" className="btn" onClick={() => void add("parent")}>{t("pl.addRoot")}</button>
        </div>
        <p className="muted pfirst__note">{t("pl.first.privacy")}</p>
      </section>
      {st.error && <p className="muted" role="alert">{t(st.error)}</p>}
    </div>;
  }

  const favs = visible.filter((p) => p.favorite && !p.archived);
  const posters = (list: ProjectSummary[]) => <div className="posters" data-grid>{list.map((p) => <Poster key={p.id} p={p} rt={st.running.get(p.id)} onOpen={open} onFav={fav} onMenu={menu} />)}</div>;

  return <div className="pg pg--live">
    {head}{scanBar}
    <div className="pg-filters" role="group" aria-label={t("pl.kind")}>
      {techs.map((x) => <button key={x} type="button" className="chip" data-tech={x} aria-pressed={filter.tech.has(x)} onClick={() => { filter.tech.has(x) ? filter.tech.delete(x) : filter.tech.add(x); rerender(); }}>{TECH_LABEL[x]}</button>)}
      {techs.length > 0 && <span className="sep" aria-hidden="true"></span>}
      <Select id="pkind" label={t("pl.kind")} value={filter.kind} onChange={(v) => { filter.kind = v as Kind | ""; rerender(); }} options={(["game", "web", "backend", "desktop", "mobile", "native", "unknown"] as Kind[]).map((k) => [k, t(`pl.kind.${k}`)])} />
      <Select id="pgit" label={t("pl.git")} value={filter.git} onChange={(v) => { filter.git = v as F["git"]; rerender(); }} options={[["repo", t("pl.git.repo")], ["noRepo", t("pl.git.noRepo")], ["modified", t("pl.git.modified")], ["clean", t("pl.git.clean")]]} />
      <Select id="prun" label={t("pl.run")} value={filter.run} onChange={(v) => { filter.run = v as F["run"]; rerender(); }} options={[["verified", t("pl.run.verified")]]} />
      {cats.length > 0 && <Select id="pcat" label={t("pl.cat")} value={filter.cat} onChange={(v) => { filter.cat = v; rerender(); }} options={cats.map((c) => [c, c])} />}
      <label className="field"><span className="sr-only">{t("pl.sort")}</span><select id="psort" value={filter.sort} onChange={(e) => { filter.sort = e.target.value as Sort; rerender(); }}>
        {(["interaction", "name", "scan"] as Sort[]).map((s) => <option key={s} value={s}>{t("pl.sort")}: {t(`pl.sort.${s}`)}</option>)}</select></label>
      <label className="pcheck"><input type="checkbox" checked={filter.archived} onChange={(e) => { filter.archived = e.target.checked; rerender(); }} />{t("pl.showArchived")}</label>
      {filtering && <button type="button" className="btn btn--ghost btn--sm" onClick={() => { filter.q = ""; filter.tech.clear(); filter.kind = ""; filter.git = ""; filter.run = ""; filter.cat = ""; rerender(); }}>{t("pl.clear")}</button>}
      <span className="sep" aria-hidden="true"></span>
      <button type="button" className="btn btn--ghost btn--sm" disabled={scanning} onClick={() => void act(() => rescan(null))}><svg className="i" aria-hidden="true"><use href="#i-reset" /></svg>{t("pl.rescan")}</button>
      <button type="button" className="btn btn--ghost btn--sm" aria-expanded={showRoots} onClick={() => setShowRoots((v) => !v)}>{t("pl.roots")} · {st.roots.length}</button>
      <span className="proto-chip proto-chip--live" data-tip={t("pl.liveTip")} tabIndex={0}>{t("pl.live")}</span>
    </div>
    {showRoots && <Roots st={st} act={act} />}
    {!visible.length ? <div className="empty"><p>{filtering ? t("pl.none") : t("pl.scanDone", { n: 0 })}</p>{filtering && <button type="button" className="btn" onClick={() => { filter.q = ""; filter.tech.clear(); filter.kind = ""; filter.git = ""; filter.run = ""; filter.cat = ""; rerender(); }}>{t("pl.clear")}</button>}</div>
      : view === "list" ? <section className="shelf" aria-labelledby="sh-all"><div className="shelf__head"><h3 id="sh-all">{t("pl.allProjects")}</h3></div><ListView list={visible} st={st} onOpen={open} onFav={fav} /></section>
      : <>
        {!filtering && favs.length > 0 && <section className="shelf" aria-labelledby="sh-fav"><div className="shelf__head"><h3 id="sh-fav">{t("pl.favorites")}</h3></div>{posters(favs)}</section>}
        <section className="shelf" aria-labelledby="sh-all"><div className="shelf__head"><h3 id="sh-all">{t("pl.allProjects")}</h3></div>{posters(visible)}</section>
      </>}
  </div>;
}

function Select({ id, label, value, onChange, options }: { id: string; label: string; value: string; onChange: (v: string) => void; options: [string, string][] }) {
  return <label className="field"><span className="sr-only">{label}</span><select id={id} value={value} onChange={(e) => onChange(e.target.value)}>
    <option value="">{label}: {t("pl.all")}</option>{options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select></label>;
}

function Poster({ p, rt, onOpen, onFav, onMenu }: { p: ProjectSummary; rt: ReturnType<LiveProjects["running"]["get"]>; onOpen: (p: ProjectSummary) => void; onFav: (p: ProjectSummary) => void; onMenu: (p: ProjectSummary, at: { x: number; y: number }, el: HTMLElement) => void }) {
  const last = since(p.lastInteraction);
  return <article className={`poster${p.archived ? " is-archived" : ""}`} data-id={p.id} tabIndex={0} role="link" aria-label={`${p.name} — ${t(`pl.st.${p.status}`)}`}
    onClick={() => onOpen(p)} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); onOpen(p); } else if (e.key.toLowerCase() === "f" && !e.ctrlKey && !e.altKey) { e.preventDefault(); onFav(p); } else if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) { e.preventDefault(); const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); onMenu(p, { x: r.left + 16, y: r.top + 40 }, e.currentTarget as HTMLElement); } }}
    onContextMenu={(e) => { e.preventDefault(); onMenu(p, { x: e.clientX, y: e.clientY }, e.currentTarget as HTMLElement); }}>
    <div className="poster__art"><Cover id={p.id} name={p.name} techs={p.techs} />
      <button type="button" className="poster__fav" aria-pressed={p.favorite} aria-label={`${t(p.favorite ? "pl.fav.remove" : "pl.fav.add")}: ${p.name}`} tabIndex={-1} onClick={(e) => { e.stopPropagation(); onFav(p); }}><svg className="i" aria-hidden="true"><use href="#i-star" /></svg></button></div>
    <div className="poster__name"><b>{p.name}</b><span>{last ?? t("pl.never")}</span></div>
    <div className="poster__meta"><Status s={p.status} /><RtBadge s={rt} /><TechTags techs={p.techs} max={3} /><GitBadge g={p.git} /></div>
  </article>;
}

function ListView({ list, st, onOpen, onFav }: { list: ProjectSummary[]; st: LiveProjects; onOpen: (p: ProjectSummary) => void; onFav: (p: ProjectSummary) => void }) {
  return <table className="plist"><thead><tr><th scope="col">{t("pl.col.name")}</th><th scope="col">{t("pl.col.status")}</th><th scope="col">{t("pl.col.stack")}</th><th scope="col">{t("pl.col.last")}</th><th scope="col"><span className="sr-only">{t("pl.favorites")}</span></th></tr></thead>
    <tbody>{list.map((p) => <tr key={p.id} className="row poster" data-id={p.id} tabIndex={0} role="link" aria-label={p.name} onClick={() => onOpen(p)} onKeyDown={(e) => { if (e.key === "Enter") onOpen(p); }}>
      <td><span className="pname"><span className="pname__mono" aria-hidden="true">{(p.name[0] ?? "?").toLocaleUpperCase("tr-TR")}</span>{p.name}</span></td>
      <td><Status s={p.status} /> <RtBadge s={st.running.get(p.id)} /> <GitBadge g={p.git} /></td><td><span className="tags"><TechTags techs={p.techs} max={4} /></span></td>
      <td className="num muted">{since(p.lastInteraction) ?? "—"}</td>
      <td><button type="button" className="btn btn--ghost btn--icon btn--sm" aria-pressed={p.favorite} aria-label={`${t(p.favorite ? "pl.fav.remove" : "pl.fav.add")}: ${p.name}`} onClick={(e) => { e.stopPropagation(); onFav(p); }}><svg className="i" aria-hidden="true"><use href="#i-star" /></svg></button></td></tr>)}</tbody></table>;
}

function Roots({ st, act }: { st: LiveProjects; act: (f: () => Promise<unknown>) => Promise<void> }) {
  return <section className="proots" aria-label={t("pl.roots")}>
    <ul role="list">{st.roots.map((r) => <li key={r.id} className={r.available ? "" : "is-missing"}>
      <div className="proots__main"><b className="mono">{r.path}</b><span className="muted">{t(r.kind === "single" ? "pl.root.single" : "pl.root.parent")}{!r.available && ` · ${t("pl.root.unavailable")}`}</span>
        <span className="muted">{r.last ? t("pl.root.report", { dirs: r.last.dirsVisited, found: r.last.projects, ms: r.last.ms }) : t("pl.root.never")}{r.last && r.last.skippedReparse > 0 && ` · ${t("pl.root.skipped", { n: r.last.skippedReparse })}`}
          {r.last && (r.last.cancelled || r.last.timedOut || r.last.truncated) && ` · ${t("pl.scanPartial", { why: t(r.last.cancelled ? "pl.why.cancelled" : r.last.timedOut ? "pl.why.timedOut" : "pl.why.truncated") })}`}</span></div>
      <div className="proots__acts"><button type="button" className="btn btn--ghost btn--sm" disabled={st.scan.phase !== "idle"} onClick={() => void act(() => rescan(r.id))}>{t("pl.rescan")}</button>
        <button type="button" className="btn btn--ghost btn--sm" onClick={() => void act(async () => { if (await confirmDialog({ title: t("pl.root.removeQ"), body: t("pl.root.removeD"), confirm: t("pl.root.remove") })) await removeRoot(r.id); })}>{t("pl.root.remove")}</button></div>
    </li>)}</ul>
  </section>;
}
