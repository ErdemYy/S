// Phase 26 — S Session Studio (ADR-0038). Native only, loaded on first visit. #/sessions/<view>[/<id or selection>].
// Reads S's session records when a view opens and again when Rust reports a change; nothing polls. Every restore is
// behind a preview the user approved.
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-ses";
import "../../core/i18n-workspaces";
import "../../styles/center.css";
import "../../styles/developer.css";
import "../../styles/vision.css";
import "../../styles/research.css";
import "../../styles/session.css";
import { t } from "../../core/i18n";
import { store } from "../../core/store";
import type { Route } from "../../core/router";
import { onSes, onSesChanged, sesState } from "../../core/session";
import { onProjects } from "../../projects/live";
import { Compare, Details, Editor, History, Library, Overview, Continue, Recovery, SettingsView, Templates } from "./views";
import { Capture } from "./capture";
import { Preview, RunView } from "./restore";

const TOP = ["home", "continue", "list", "capture", "templates", "history", "recovery", "settings"] as const;
const ONE = ["session", "edit", "preview", "compare"] as const;
export const SES_ID = /^se[0-9a-f]{16}$/;

function Studio({ route }: { route: Route }) {
  const [, tick] = useState(0); const [changes, setChanges] = useState(0);
  useEffect(() => {
    const a = onSes(() => tick((x) => x + 1)); const b = onProjects(() => tick((x) => x + 1));
    const c = store.subscribe((_, ch) => { if (ch.includes("lang")) tick((x) => x + 1); });
    const d = onSesChanged(() => setChanges((x) => x + 1));
    return () => { a(); b(); c(); d(); };
  }, []);
  const s = sesState(); const v = route.params.view || "home"; const sel = route.params.sel || "";
  const id = SES_ID.test(sel) ? sel : "";
  const inOne = (ONE as readonly string[]).includes(v) && (id || v === "preview");
  const view = inOne || (TOP as readonly string[]).includes(v) || v === "run" ? v : "home";
  useEffect(() => { document.querySelector(".dv-tabs [aria-current]")?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [view]);
  return <section className="uni dv vs rs se" data-view={view}><header className="in-head"><p className="overline">{t("ses.kicker")}</p><h1 lang="en">{t("nav.sessions")}</h1><p className="in-head__sub">{t("ses.sub")}</p></header>
    {!s ? <p className="uni-empty" role="status">{t("ses.loading")}</p> : <>
      <nav className="in-tabs uni-tabs dv-tabs" aria-label={t("nav.sessions")}>{TOP.map((x) => <a key={x} className="in-tab" href={`#/sessions/${x}`} aria-current={x === view ? "page" : undefined}>{t(`ses.v.${x}`)}{x === "recovery" && s.interrupted.length > 0 ? ` (${s.interrupted.length})` : ""}</a>)}</nav>
      {inOne && id && <nav className="in-tabs uni-tabs rs-sub" aria-label={t("ses.v.one")}>{ONE.map((x) => <a key={x} className="in-tab" href={`#/sessions/${x}/${id}`} aria-current={x === view ? "page" : undefined}>{t(`ses.v.${x}`)}</a>)}</nav>}
      <div className="uni-body" tabIndex={-1}>{
        view === "continue" ? <Continue s={s} tick={changes} />
          : view === "list" ? <Library tick={changes} />
          : view === "capture" ? <Capture key={sel} sel={sel} />
          : view === "templates" ? <Templates tick={changes} />
          : view === "history" ? <History id={id || null} tick={changes} />
          : view === "recovery" ? <Recovery s={s} />
          : view === "settings" ? <SettingsView s={s} />
          : view === "session" ? <Details key={id} id={id} tick={changes} />
          : view === "edit" ? <Editor key={id} id={id} />
          : view === "compare" ? <Compare key={id} id={id} />
          : view === "preview" ? <Preview key={sel} sel={sel} />
          : view === "run" ? <RunView tick={changes} />
          : <Overview s={s} tick={changes} />}</div></>}
  </section>;
}

export function mountSessions(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host); const draw = (r: Route) => root.render(<StrictMode><Studio route={r} /></StrictMode>);
  draw(route);
  return { update: draw, destroy() { root.unmount(); host.remove(); } };
}
