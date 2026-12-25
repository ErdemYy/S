// Live Project Mission Space (Phase 04): the approved details layout (hero, tabs, rail) bound to one real project.
// Git and runtime are fetched on demand (Git cached in Rust; runtime polled only while this screen is visible).
import { useEffect, useRef, useState } from "react";
import { commands, type GitInfo, type ProjectDetail, type RuntimeInfo, type ToolInfo, type ToolId } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { router, type Route } from "../../core/router";
import { transition } from "../../core/motion";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { subscribe as subscribeTelemetry } from "../../system/telemetry";
import { errKey, kindOf, removeProject, setOpened, TECH_LABEL, update } from "../../projects/live";
import { ProjectWorkspaces } from "./ProjectWorkspaces";
import { ProjectStorage } from "./ProjectStorage";
import { ProjectAi } from "./ProjectAi";
import { ProjectFocus } from "./ProjectFocus";
import { ProjectKnowledge } from "./ProjectKnowledge";
import { ProjectAutomations } from "./ProjectAutomations";
import { ProjectDeveloper } from "./ProjectDeveloper";
import { ProjectAtlas } from "./ProjectAtlas";
import { ProjectResume } from "./ProjectResume";
import { ProjectSessions } from "./ProjectSessions";
import { ProjectNotes } from "./ProjectNotes";
import { Conf, Cover, fmtDate, since, Status, TechTags } from "./ui";

const TABS = ["overview", "git", "runtime", "notes", "activity"] as const;
type Tab = (typeof TABS)[number];
const tabOf = (r: Route): Tab => ((TABS as readonly string[]).includes(r.params.tab) ? (r.params.tab as Tab) : "overview");
const AI_TOOLS: ToolId[] = ["claudeCli", "codexCli"];

export function Mission({ route }: { route: Route }) {
  const id = route.params.id; const tab = tabOf(route);
  const [d, setD] = useState<ProjectDetail | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [git, setGit] = useState<GitInfo | null>(null);
  const [rt, setRt] = useState<RuntimeInfo | null>(null);
  const [tools, setTools] = useState<ToolInfo[]>([]);

  useEffect(() => {
    let dead = false; setD(null); setErr(null); setGit(null); setRt(null); setTools([]);
    commands.projectsGet(id).then((x) => { if (dead) return; setD(x); setOpened({ id: x.summary.id, name: x.summary.name }); }, (e) => { if (!dead) setErr(errKey(e)); });
    commands.projectsListTools(id).then((x) => { if (!dead) setTools(x); }, () => {});
    commands.projectsGetGit(id, false).then((x) => { if (!dead) setGit(x); }, () => {});
    return () => { dead = true; };
  }, [id]);
  // runtime: shared System caches (processes, ports, Docker) while this screen is visible; polled every 5 s
  useEffect(() => {
    const off = subscribeTelemetry("projects", ["processes", "ports", "docker"], "normal");
    let dead = false;
    const load = () => commands.projectsGetRuntime(id).then((x) => { if (!dead) setRt(x); }, () => {});
    const first = window.setTimeout(load, 1500); const iv = window.setInterval(() => { if (!document.hidden) void load(); }, 5000);
    return () => { dead = true; off(); clearTimeout(first); clearInterval(iv); };
  }, [id]);

  if (err) return <div className="lstate lstate--error" role="alert"><h3>{t(err)}</h3><p><a className="btn btn--sm" href="#/projects">{t("pd.back")}</a></p></div>;
  if (!d) return <div className="lstate" role="status" aria-busy="true"><div className="skel"><i></i><i></i><i></i></div></div>;
  const s = d.summary;
  const go = (x: Tab) => router.go(`#/projects/${s.id}${x === "overview" ? "" : "/" + x}`, { replace: true });

  const launch = async (tool: ToolInfo) => {
    if (!tool.available) { toast(t(tool.reason ?? "launch.reason.notInstalled")); return; }
    const label = tool.label;
    if (AI_TOOLS.includes(tool.id) && !(await confirmDialog({ title: t("pd.open.aiQ", { tool: label }), body: t("pd.open.aiD"), confirm: t(`pd.open.${tool.id}`) }))) return;
    try { await commands.projectsOpen(s.id, tool.id); toast(t("pd.open.done", { tool: label })); } catch (e) { toast(t(errKey(e))); }
  };

  return <article className="mission mission--live" aria-labelledby="m-title">
    <header className="m-hero"><Cover id={s.id} name={s.name} techs={s.techs} big />
      <div className="m-hero__top"><button type="button" className="btn btn--ghost" onClick={() => transition(() => router.go("#/projects"))}><svg className="i" aria-hidden="true"><use href="#i-arrow-left" /></svg>{t("pd.back")}</button></div>
      <div className="m-hero__body"><div><h1 className="m-title" id="m-title">{s.name}</h1>
        <div className="m-sub"><Status s={s.status} /><span>{s.description ?? t("pd.noDesc")}</span></div></div></div>
    </header>
    <div className="ptools" role="group" aria-label={t("pd.tools")}>
      {tools.map((x) => <button key={x.id} type="button" className={`btn btn--sm${x.id === "folder" ? " btn--primary" : ""}`} aria-disabled={!x.available} data-tip={x.available ? x.label : `${x.label} — ${t(x.reason ?? "launch.reason.notInstalled")}`} onClick={() => void launch(x)}>{t(`pd.open.${x.id}`)}</button>)}
      <a className="btn btn--sm btn--ghost" href={`#/assistant/project/${encodeURIComponent(s.id)}`}>{t("pd.askAssistant")}</a>
    </div>
    <ProjectWorkspaces id={s.id} game={kindOf(s.techs) === "game"} />
    <ProjectStorage id={s.id} />
    <ProjectAi id={s.id} />
    <ProjectFocus id={s.id} />
    <ProjectKnowledge id={s.id} />
    <ProjectDeveloper id={s.id} />
    <ProjectAutomations id={s.id} />
    <ProjectAtlas id={s.id} />
    <div className="m-body"><div>
      <div className="tabs" role="tablist" aria-label={s.name}>{TABS.map((x) => <button key={x} type="button" role="tab" id={`tab-${x}`} aria-controls="panel" aria-selected={x === tab} tabIndex={x === tab ? 0 : -1} onClick={() => go(x)}
        onKeyDown={(e) => { const i = TABS.indexOf(x); const n = e.key === "ArrowRight" ? (i + 1) % TABS.length : e.key === "ArrowLeft" ? (i - 1 + TABS.length) % TABS.length : -1; if (n >= 0) { e.preventDefault(); go(TABS[n]); requestAnimationFrame(() => document.getElementById(`tab-${TABS[n]}`)?.focus()); } }}>{t(`pd.tab.${x}`)}</button>)}</div>
      <div id="panel" role="tabpanel" aria-labelledby={`tab-${tab}`} tabIndex={0}>
        {tab === "overview" && <><ProjectResume id={s.id} /><ProjectSessions id={s.id} /><ProjectNotes id={s.id} /><Overview d={d} /></>}
        {tab === "git" && <GitPanel id={s.id} git={git} onRefresh={() => commands.projectsGetGit(s.id, true).then(setGit, (e) => toast(t(errKey(e))))} />}
        {tab === "runtime" && <RuntimePanel rt={rt} />}
        {tab === "notes" && <Notes d={d} onChange={(nd) => setD(nd)} />}
        {tab === "activity" && <Activity d={d} git={git} />}
      </div></div>
      <aside className="rail" aria-label={s.name}>
        <div><h4>{t("pd.tab.git")}</h4><dl className="kv">
          <dt>{t("pd.git.branch")}</dt><dd>{git ? (git.detached ? t("pd.git.detached") : git.branch ?? "—") : "…"}</dd>
          <dt>{t("pd.git.unstaged")}</dt><dd>{git?.unstaged ?? "—"}</dd>
          <dt>↑ / ↓</dt><dd>{git && git.ahead != null ? `${git.ahead} / ${git.behind ?? 0}` : "—"}</dd></dl></div>
        <div><h4>{t("pd.stack")}</h4><div className="stack"><TechTags techs={s.techs} /></div></div>
        <div><h4>{t("pd.services")}</h4>{rt && rt.ports.length ? <ul className="svc">{rt.ports.map((p) => <li key={`${p.proto}${p.port}${p.pid}`}><span><span className="dot on" aria-hidden="true"></span><span className="mono">:{p.port}</span> <span className="muted">{p.proto}</span></span><Conf c={p.confidence} /></li>)}</ul> : <p className="muted">{t("pd.rt.empty")}</p>}</div>
        <div><h4>{t("pd.path")}</h4><p className="mono muted pmono-wrap">{s.path}</p></div>
        <p className="proto-chip proto-chip--live" style={{ alignSelf: "flex-start" }} data-tip={t("pl.liveTip")} tabIndex={0}>{t("pl.live")}</p>
      </aside></div>
  </article>;
}

function Overview({ d }: { d: ProjectDetail }) {
  const sc = d.scan;
  return <>
    <section className="m-section"><h3>{t("pd.stack")}</h3>
      {sc.evidence.length ? <ul className="pev">{sc.evidence.filter((e) => e.tech !== "git").map((e) => <li key={e.tech}><span className="tag">{TECH_LABEL[e.tech]}</span><span className="muted">{t("pd.evidence")}:</span> <span className="mono">{e.file}</span></li>)}</ul> : <p className="muted">{t("pl.unknownType")}</p>}
      <dl className="kv pkv">
        {sc.languages.length > 0 && <><dt>{t("pd.languages")}</dt><dd>{sc.languages.join(", ")}</dd></>}
        {sc.packageManagers.length > 0 && <><dt>{t("pd.pm")}</dt><dd>{sc.packageManagers.join(", ")}</dd></>}
        {sc.buildSystems.length > 0 && <><dt>{t("pd.build")}</dt><dd>{sc.buildSystems.join(", ")}</dd></>}
      </dl></section>
    <section className="m-section"><h3>{t("pd.structure")}</h3><p className="muted">{t("pd.structure.d", { dirs: sc.topDirs.length, files: sc.topFiles })}</p>
      {sc.topDirs.length > 0 && <p className="pdirs">{sc.topDirs.map((x) => <span key={x} className="tag tag--muted">{x}/</span>)}</p>}
      {sc.components.length > 1 && <><h4 className="pmini">{t("pd.components")}</h4><ul className="svc">{sc.components.map((c) => <li key={c.path}><span className="mono">{c.path || t("pd.root")}</span><span className="tags"><TechTags techs={c.techs} max={4} /></span></li>)}</ul></>}
      {sc.manifests.length > 0 && <><h4 className="pmini">{t("pd.manifests")}</h4><p className="mono muted pmono-wrap">{sc.manifests.join(" · ")}</p></>}
    </section>
  </>;
}

function GitPanel({ id, git, onRefresh }: { id: string; git: GitInfo | null; onRefresh: () => void }) {
  if (!git) return <div className="lstate" role="status" aria-busy="true"><div className="skel"><i></i><i></i></div></div>;
  const a = git.availability;
  if (a === "notRepository") return <section className="m-section"><p className="muted">{t("pd.git.notRepo")}</p></section>;
  if (a === "unsupported" || a === "error") return <section className="m-section"><p className="muted" role="alert">{t(a === "unsupported" ? "pd.git.unsupported" : "pd.git.error")}</p></section>;
  const n = (v: number | null | undefined) => (v == null ? "—" : String(v));
  const openWeb = async (remote: string) => { try { await commands.projectsOpenWeb(id, remote); } catch (e) { toast(t(errKey(e))); } };
  return <>
    <section className="m-section"><h3>{t("pd.tab.git")} <button type="button" className="btn btn--ghost btn--sm" onClick={onRefresh}>{t("pd.git.refresh")}</button></h3>
      {a === "gitNotInstalled" && <p className="muted" role="note">{t("pd.git.noGit")}</p>}
      {a === "restricted" && <p className="pwarn" role="note">{t("pd.git.restricted", { why: git.restricted ?? "" })}</p>}
      {git.operation && <p className="pwarn" role="status">{t(`pd.git.op.${git.operation}`)}</p>}
      <dl className="kv pkv">
        <dt>{t("pd.git.branch")}</dt><dd>{git.detached ? t("pd.git.detached") : git.branch ?? "—"}</dd>
        <dt>{t("pd.git.head")}</dt><dd>{git.head ?? "—"}</dd>
        <dt>{t("pd.git.subject")}</dt><dd className="pwrap">{git.commitSubject ?? "—"}</dd>
        <dt>{t("pd.git.when")}</dt><dd>{fmtDate(git.commitTime)}</dd>
        <dt>{t("pd.git.staged")}</dt><dd>{n(git.staged)}</dd>
        <dt>{t("pd.git.unstaged")}</dt><dd>{n(git.unstaged)}</dd>
        <dt>{t("pd.git.untracked")}</dt><dd>{n(git.untracked)}</dd>
        {git.conflicted ? <><dt>{t("pd.git.conflicted")}</dt><dd>{git.conflicted}</dd></> : null}
        <dt>{t("pd.git.upstream")}</dt><dd>{git.upstream ?? "—"}</dd>
        <dt>{t("pd.git.aheadBehind")}</dt><dd>{git.ahead != null ? `${git.ahead} / ${git.behind ?? 0}` : "—"}</dd>
      </dl>
      {git.upstream && <p className="muted psmall">{git.lastFetch ? t("pd.git.abNote", { when: fmtDate(git.lastFetch) }) : t("pd.git.abNoFetch")}</p>}
    </section>
    {git.remotes.length > 0 && <section className="m-section"><h3>{t("pd.git.remotes")}</h3><ul className="svc">{git.remotes.map((r) => <li key={r.name}>
      <span><b>{r.name}</b> <span className="mono muted">{r.url}</span></span>
      {r.webUrl ? <button type="button" className="btn btn--sm" onClick={() => void openWeb(r.name)}>{t("pd.git.openWeb")}</button> : <span className="muted">{r.provider}</span>}</li>)}</ul>
      <p className="muted psmall">{t("pd.git.providerNote")}</p></section>}
    <p className="muted psmall">{t("pd.git.readOnly")}</p>
  </>;
}

function RuntimePanel({ rt }: { rt: RuntimeInfo | null }) {
  if (!rt) return <div className="lstate" role="status" aria-busy="true"><div className="skel"><i></i><i></i></div></div>;
  return <>
    <section className="m-section"><h3>{t("pd.tab.runtime")} <span className={`prt prt--${rt.state}`}>{t(`pl.rt.${rt.state}`)}</span></h3><p className="muted">{t("pd.rt.d")}</p>
      {rt.gaps.length > 0 && <ul className="pgaps">{rt.gaps.map((g) => <li key={g}>{t(g)}</li>)}</ul>}</section>
    <section className="m-section"><h4 className="pmini">{t("pd.rt.processes")}</h4>{rt.processes.length ? <ul className="svc">{rt.processes.map((p) => <li key={`${p.pid}-${p.start}`}><span><span className="mono">{p.name}</span> <span className="muted">PID {p.pid}</span></span><span><Conf c={p.confidence} /> <span className="muted psmall">{t(p.evidence)}</span></span></li>)}</ul> : <p className="muted">{t("pd.rt.empty")}</p>}</section>
    <section className="m-section"><h4 className="pmini">{t("pd.rt.ports")}</h4>{rt.ports.length ? <ul className="svc">{rt.ports.map((p) => <li key={`${p.proto}${p.port}${p.pid}`}><span className="mono">{p.proto} :{p.port} <span className="muted">({p.bind})</span></span><span><Conf c={p.confidence} /> <span className="muted psmall">{t(p.evidence)}</span></span></li>)}</ul> : <p className="muted">{t("pd.rt.empty")}</p>}</section>
    <section className="m-section"><h4 className="pmini">{t("pd.rt.containers")}</h4>{rt.containers.length ? <ul className="svc">{rt.containers.map((c) => <li key={c.name}><span><span className="mono">{c.name}</span> <span className="muted">{c.state}{c.published.length ? ` · :${c.published.join(", :")}` : ""}</span></span><span><Conf c={c.confidence} /> <span className="muted psmall">{t(c.evidence)}</span></span></li>)}</ul> : <p className="muted">{t("pd.rt.empty")}</p>}</section>
    <p className="muted psmall">{t("pd.rt.cwd")}</p>
  </>;
}

function Notes({ d, onChange }: { d: ProjectDetail; onChange: (d: ProjectDetail) => void }) {
  const [notes, setNotes] = useState(d.notes); const [cat, setCat] = useState(d.summary.category); const [saved, setSaved] = useState(false);
  const timer = useRef(0);
  useEffect(() => () => clearTimeout(timer.current), []);
  const save = (patch: { notes?: string; category?: string }) => {
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => { update(d.summary.id, patch).then(() => { setSaved(true); onChange({ ...d, notes: patch.notes ?? d.notes, summary: { ...d.summary, category: patch.category ?? d.summary.category } }); }, (e) => toast(t(errKey(e)))); }, 500);
  };
  const flag = async (k: "favorite" | "archived" | "hidden") => { try { await update(d.summary.id, { [k]: !d.summary[k] }); onChange({ ...d, summary: { ...d.summary, [k]: !d.summary[k] } }); } catch (e) { toast(t(errKey(e))); } };
  const remove = async () => { if (await confirmDialog({ title: t("pd.removeQ"), body: t("pd.removeD"), confirm: t("pd.remove") })) { try { await removeProject(d.summary.id); router.go("#/projects"); } catch (e) { toast(t(errKey(e))); } } };
  return <>
    <section className="m-section notes"><h3>{t("pd.notes")}</h3><label className="sr-only" htmlFor="pnote">{t("pd.notes")}</label>
      <textarea id="pnote" maxLength={4000} value={notes} placeholder={t("pd.notes.ph")} onChange={(e) => { setNotes(e.target.value); setSaved(false); save({ notes: e.target.value }); }} />
      <p className="muted psmall">{t("pd.notes.d")} {saved && <span role="status">· {t("pd.notes.saved")}</span>}</p></section>
    <section className="m-section"><h3>{t("pd.category")}</h3><label className="field"><span className="sr-only">{t("pd.category")}</span>
      <input id="pcat-in" maxLength={40} value={cat} placeholder={t("pd.category.ph")} onChange={(e) => { setCat(e.target.value); save({ category: e.target.value }); }} /></label></section>
    <section className="m-section"><h3>{t("pd.flags")}</h3><div className="pflags">
      <button type="button" className="btn btn--sm" aria-pressed={d.summary.favorite} onClick={() => void flag("favorite")}>{t(d.summary.favorite ? "pl.fav.remove" : "pl.fav.add")}</button>
      <button type="button" className="btn btn--sm" aria-pressed={d.summary.archived} onClick={() => void flag("archived")}>{t(d.summary.archived ? "pl.unarchive" : "pl.archive")}</button>
      <button type="button" className="btn btn--sm" aria-pressed={d.summary.hidden} onClick={() => void flag("hidden")}>{t("pl.hide")}</button>
      <button type="button" className="btn btn--ghost btn--sm" onClick={() => void remove()}>{t("pd.remove")}</button></div></section>
  </>;
}

function Activity({ d, git }: { d: ProjectDetail; git: GitInfo | null }) {
  return <section className="m-section"><h3>{t("pd.tab.activity")}</h3><dl className="kv pkv">
    <dt>{t("pd.act.lastS")}</dt><dd>{d.summary.lastInteraction ? `${fmtDate(d.summary.lastInteraction)} · ${since(d.summary.lastInteraction)}` : t("pl.never")}</dd>
    <dt>{t("pd.act.lastCommit")}</dt><dd>{fmtDate(git?.commitTime)}</dd>
    <dt>{t("pd.act.firstSeen")}</dt><dd>{fmtDate(d.firstSeen)}</dd>
    <dt>{t("pd.act.lastScan")}</dt><dd>{fmtDate(d.summary.lastScan)}</dd></dl>
    <p className="muted psmall">{t("pd.act.d")}</p></section>;
}

