// Phase 23 — Vision Studio (ADR-0034/0035). Native only, loaded on first visit. #/vision/<view>[/<request>].
// The picture lives in Rust; the Studio asks for it when a view needs it and tells Rust when the user left.
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import "../../core/i18n-vis";
// provider errors (asl.err.*) come from the shared Assistant adapters
import "../../core/i18n-asl";
import "../../styles/center.css";
import "../../styles/developer.css";
import "../../styles/vision.css";
import { commands } from "../../ipc/bindings";
import { hasKey, t } from "../../core/i18n";
import { store } from "../../core/store";
import type { Route } from "../../core/router";
import { toast } from "../../components/ui";
import { onVis, visState } from "../../core/vision";
import { onProjects } from "../../projects/live";
import { Capture, History, NoImage, Prefs, Privacy, Text, Workspace, setWanted } from "./views";
import { Ask } from "./ask";
import { change } from "./ui";
import { VIEWS, type View } from "./rules";

function Studio({ route }: { route: Route }) {
  const [, tick] = useState(0);
  useEffect(() => { const a = onVis(() => tick((x) => x + 1)); const b = onProjects(() => tick((x) => x + 1)); const c = store.subscribe((_, ch) => { if (ch.includes("lang")) tick((x) => x + 1); }); return () => { a(); b(); c(); }; }, []);
  useEffect(() => {
    let off: (() => void) | null = null; let gone = false;
    void commands.visionVisit(true).catch(() => {});
    void listen<string>("vision://error", (e) => toast(hasKey(e.payload) ? t(e.payload) : t("vis.err.generic"))).then((f) => { if (gone) f(); else off = f; }).catch(() => {});
    return () => { gone = true; off?.(); void commands.visionVisit(false).catch(() => {}); };
  }, []);
  const s = visState(); const asked = route.params.view;
  const view = ((VIEWS as readonly string[]).includes(asked) ? asked : s?.image ? "image" : "capture") as View;
  if (view === "capture" && route.params.sel) setWanted(route.params.sel);
  useEffect(() => { document.querySelector(".dv-tabs [aria-current]")?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [view]);
  return <section className="uni dv vs" data-view={view} data-phase={s?.phase}><header className="in-head"><p className="overline">{t("vis.kicker")}</p><h1 lang="en">{t("nav.vision")}</h1><p className="in-head__sub">{t("vis.sub")}</p></header>
    {!s ? <p className="uni-empty" role="status">{t("vis.loading")}</p> : !s.settings.enabled ? <div className="lstate"><h2>{t("vis.on.t")}</h2><p>{t("vis.on.d")}</p><ul className="vs-list">{["once", "out", "disk"].map((k) => <li key={k}>{t(`vis.pr.${k}`)}</li>)}</ul><button type="button" className="btn btn--primary" data-on onClick={() => void change(commands.visionSetSettings({ ...s.settings, enabled: true }))}>{t("vis.on.b")}</button></div> : <>
      <nav className="in-tabs uni-tabs dv-tabs" aria-label={t("nav.vision")}>{VIEWS.map((v) => <a key={v} className="in-tab" href={`#/vision/${v}`} aria-current={v === view ? "page" : undefined}>{t(`vis.v.${v}`)}</a>)}</nav>
      <div className="uni-body" tabIndex={-1}>{view === "capture" ? <Capture s={s} /> : view === "history" ? <History s={s} /> : view === "settings" ? <Prefs s={s} /> : view === "privacy" ? <Privacy s={s} />
        : view === "ask" || view === "code" || view === "ui" || view === "translate" ? <Ask key={view} s={s} view={view} />
        : !s.image ? <NoImage /> : view === "text" ? <Text key={s.image.id} s={s} auto={route.params.sel === "read"} /> : <Workspace key={s.image.id} s={s} />}</div></>}
  </section>;
}

export function mountVision(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host); const draw = (r: Route) => root.render(<StrictMode><Studio route={r} /></StrictMode>);
  draw(route);
  return { update: draw, destroy() { root.unmount(); host.remove(); } };
}
