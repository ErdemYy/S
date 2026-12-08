// Phase 22 — Developer Hub (ADR-0033). Native only, loaded on first visit. #/developer/<view>[/<project id>].
// A view reads its data when it opens and on Refresh; nothing polls and leaving the screen drops everything.
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-dev";
import "../../core/i18n-bkp-core";
import "../../styles/center.css";
import "../../styles/developer.css";
import { t } from "../../core/i18n";
import { store } from "../../core/store";
import { router, type Route } from "../../core/router";
import { onDev } from "../../core/developer";
import { onProjects, projectsState } from "../../projects/live";
import { Empty } from "./ui";
import { Deps, Environment, Graph, Overview, Runtimes } from "./project";
import { Git, Github } from "./git";
import { Runs, Services, Tests } from "./runs";
import { Docker, Terminals, Tools, Wsl } from "./platform";

export const VIEWS = ["overview", "env", "git", "github", "runs", "tests", "services", "terminal", "tools", "runtimes", "deps", "docker", "wsl", "graph"] as const;
type View = (typeof VIEWS)[number];
const PER_PROJECT: View[] = ["overview", "env", "git", "github", "runs", "runtimes", "deps", "graph"];
/** The project chosen last, for this run of S only. */
let last = "";

function Hub({ route }: { route: Route }) {
  const [, tick] = useState(0);
  useEffect(() => { const a = onProjects(() => tick((x) => x + 1)); const b = onDev(() => tick((x) => x + 1)); const c = store.subscribe((_, ch) => { if (ch.includes("lang")) tick((x) => x + 1); }); return () => { a(); b(); c(); }; }, []);
  const view = ((VIEWS as readonly string[]).includes(route.params.view) ? route.params.view : "overview") as View;
  const ps = projectsState(); const all = ps.projects.filter((p) => !p.hidden && !p.archived);
  const want = route.params.sel || last; const id = all.find((p) => p.id === want)?.id ?? all[0]?.id ?? "";
  if (route.params.sel && id) last = id;
  const names = new Map(ps.projects.map((p) => [p.id, p.name])); const per = PER_PROJECT.includes(view);
  useEffect(() => { document.querySelector(".dv-tabs [aria-current]")?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [view]);
  return <section className="uni dv" data-view={view}><header className="in-head"><p className="overline">{t("dev.kicker")}</p><h1>{t("nav.developer")}</h1><p className="in-head__sub">{t("dev.sub")}</p></header>
    <nav className="in-tabs uni-tabs dv-tabs" aria-label={t("nav.developer")}>{VIEWS.map((v) => <a key={v} className="in-tab" href={`#/developer/${v}${PER_PROJECT.includes(v) && id ? `/${id}` : ""}`} aria-current={v === view ? "page" : undefined}>{t(`dev.v.${v}`)}</a>)}</nav>
    {per && all.length > 0 && <label className="dv-pick">{t("dev.project")}<select value={id} onChange={(e) => { last = e.target.value; router.go(`#/developer/${view}/${e.target.value}`, { replace: true }); }}>{all.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>}
    <div className="uni-body" tabIndex={-1}>{per && !id ? (ps.loaded ? <Empty title={t("dev.noProjects.t")} text={t("dev.noProjects.d")}><a className="btn btn--primary" href="#/projects">{t("dev.noProjects.b")}</a></Empty> : <p className="uni-empty" role="status">{t("dev.loading")}</p>)
      : view === "overview" ? <Overview key={id} id={id} /> : view === "env" ? <Environment key={id} id={id} /> : view === "git" ? <Git key={id} id={id} /> : view === "github" ? <Github key={id} id={id} />
      : view === "runs" ? <Runs key={id} id={id} /> : view === "runtimes" ? <Runtimes key={id} id={id} /> : view === "deps" ? <Deps key={id} id={id} /> : view === "graph" ? <Graph key={id} id={id} />
      : view === "tests" ? <Tests names={names} /> : view === "services" ? <Services names={names} /> : view === "docker" ? <Docker /> : view === "wsl" ? <Wsl /> : view === "tools" ? <Tools /> : <Terminals projects={all.map((p) => [p.id, p.name])} initial={route.params.sel && id ? id : ""} />}</div>
  </section>;
}

export function mountDeveloper(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host); const draw = (r: Route) => root.render(<StrictMode><Hub route={r} /></StrictMode>);
  draw(route);
  return { update: draw, destroy() { root.unmount(); host.remove(); } };
}
