// Phase 25 — Research Studio (ADR-0037). Native only, loaded on first visit. #/research/<view>[/<id or selection>].
// Reads S's research records when a view opens and again when Rust reports a change; nothing polls. Every search and
// every model request is behind a plan or a request the user saw and approved.
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-res";
import "../../styles/center.css";
import "../../styles/developer.css";
import "../../styles/vision.css";
import "../../styles/research.css";
import { t } from "../../core/i18n";
import { store } from "../../core/store";
import type { Route } from "../../core/router";
import { onRes, onResChanged, resState } from "../../core/research";
import { onProjects } from "../../projects/live";
import { Collections, Home, PlanView, Planner, Privacy, Providers, ReportView, SessionView, SessionsView, Sources } from "./views";

const TOP = ["home", "new", "sessions", "collections", "providers", "privacy"] as const;
const ONE = ["session", "plan", "sources", "academic", "developer", "report"] as const;
const ID = /^rs[0-9a-f]{16}$/;

function Studio({ route }: { route: Route }) {
  const [, tick] = useState(0); const [changes, setChanges] = useState(0);
  useEffect(() => {
    const a = onRes(() => tick((x) => x + 1)); const b = onProjects(() => tick((x) => x + 1));
    const c = store.subscribe((_, ch) => { if (ch.includes("lang")) tick((x) => x + 1); });
    const d = onResChanged(() => setChanges((x) => x + 1));
    return () => { a(); b(); c(); d(); };
  }, []);
  const s = resState(); const v = route.params.view || "home"; const sel = route.params.sel || "";
  const id = ID.test(sel) ? sel : "";
  const inOne = (ONE as readonly string[]).includes(v) && id;
  const view = inOne || (TOP as readonly string[]).includes(v) || v === "edit" ? v : "home";
  useEffect(() => { document.querySelector(".dv-tabs [aria-current]")?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [view]);
  return <section className="uni dv vs rs" data-view={view}><header className="in-head"><p className="overline">{t("rs.kicker")}</p><h1 lang="en">{t("nav.research")}</h1><p className="in-head__sub">{t("rs.sub")}</p></header>
    {!s ? <p className="uni-empty" role="status">{t("rs.loading")}</p> : <>
      <nav className="in-tabs uni-tabs dv-tabs" aria-label={t("nav.research")}>{TOP.map((x) => <a key={x} className="in-tab" href={`#/research/${x}`} aria-current={x === view ? "page" : undefined}>{t(`rs.v.${x}`)}</a>)}</nav>
      {inOne && <nav className="in-tabs uni-tabs rs-sub" aria-label={t("rs.v.one")}>{ONE.map((x) => <a key={x} className="in-tab" href={`#/research/${x}/${id}`} aria-current={x === view ? "page" : undefined}>{t(`rs.v.${x}`)}</a>)}</nav>}
      <div className="uni-body" tabIndex={-1}>{
        view === "new" ? <Planner key={sel} s={s} sel={sel} />
          : view === "edit" && id ? <Planner key={id} s={s} editId={id} />
          : view === "plan" ? <PlanView key={`${id}:${changes}`} id={id} />
          : view === "session" ? <SessionView id={id} tick={changes} />
          : view === "sources" ? <Sources key={id} id={id} tick={changes} />
          : view === "academic" ? <Sources key={`a${id}`} id={id} tick={changes} preset="paper" />
          : view === "developer" ? <Sources key={`d${id}`} id={id} tick={changes} preset="repository" />
          : view === "report" ? <ReportView id={id} tick={changes} s={s} />
          : view === "sessions" ? <SessionsView key={sel} collection={/^rc[0-9a-f]{16}$/.test(sel) ? sel : undefined} />
          : view === "collections" ? <Collections />
          : view === "providers" ? <Providers s={s} />
          : view === "privacy" ? <Privacy s={s} />
          : <Home s={s} />}</div></>}
  </section>;
}

export function mountResearch(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host); const draw = (r: Route) => root.render(<StrictMode><Studio route={r} /></StrictMode>);
  draw(route);
  return { update: draw, destroy() { root.unmount(); host.remove(); } };
}
