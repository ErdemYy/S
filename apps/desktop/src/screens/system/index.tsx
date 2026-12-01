// Live System screen (Phase 03, ADR-0012): the first React surface. The React root lives entirely inside this
// screen's mount(view, route) → { update, destroy } contract; router, Dock, Command and every other screen stay
// vanilla TypeScript. destroy() unmounts the root, which runs every effect cleanup: native subscriptions,
// timers, listeners and the WebGL runtime are released (verified in native QA).
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-sys";
import "../../styles/system-live.css";
import { t } from "../../core/i18n";
import { store } from "../../core/store";
import type { Route } from "../../core/router";
import { live, onLive } from "../../system/telemetry";
import { Hardware } from "./Hardware";
import { Processes, Services, Ports } from "./Tables";
import { Network, Docker, Wsl } from "./Infra";
import { ViewState } from "./ui";

const VIEWS = ["hardware", "processes", "services", "network", "ports", "docker", "wsl"] as const;
type View = (typeof VIEWS)[number];
const ICON: Record<View, string> = { hardware: "system", processes: "timeline", services: "automations", network: "sparkline", ports: "app", docker: "cube", wsl: "command" };
const viewOf = (r: Route): View => ((VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "hardware");

function SystemApp({ route }: { route: Route }) {
  const v = viewOf(route); const sel = route.params.sel || "";
  const [, setLang] = useState(0);
  const [state, setState] = useState({ disabled: live().disabled, error: live().error });
  useEffect(() => { const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) setLang((n) => n + 1); }); return () => { off(); }; }, []);
  useEffect(() => onLive((s) => setState((o) => (o.disabled === s.disabled && o.error === s.error ? o : { disabled: s.disabled, error: s.error }))), []);
  let main: React.ReactNode;
  if (state.disabled) main = <ViewState kind="unavailable" title={t("sys.disabled.t")} body={t("sys.disabled.d")} action={<a className="btn btn--sm" href="#/settings">{t("sys.toSettings")}</a>} />;
  else if (state.error) main = <ViewState kind="error" title={t("sys.err.t")} body={t("sys.err.d")} />;
  else main = v === "hardware" ? <Hardware sel={sel} /> : v === "processes" ? <Processes sel={sel} /> : v === "services" ? <Services sel={sel} /> : v === "network" ? <Network /> : v === "ports" ? <Ports sel={sel} /> : v === "docker" ? <Docker /> : <Wsl />;
  return <div className="sys sys--live" data-view={v}>
    <header className="in-head"><p className="overline">{t("sys.kicker")}</p><h1>{t("sys.title")}</h1><p className="in-head__sub">{t("sys.live.sub")}</p>
      <div className="in-head__tools"><span className="proto-chip proto-chip--live" data-tip={t("sys.live.chipTip")} tabIndex={0}>{t("sys.live.chip")}</span></div></header>
    <div className="sys__body"><nav className="sys__rail" aria-label={t("sys.views")}>{VIEWS.map((x) => <a key={x} className="sys__railitem" href={`#/system/${x}`} aria-current={x === v ? "page" : undefined}><svg className="i" aria-hidden="true"><use href={`#i-${ICON[x]}`} /></svg><span>{t(`sys.v.${x}`)}</span></a>)}</nav>
      <section className="sys__main" id="sys-main" aria-label={t(`sys.v.${v}`)}>{main}</section></div></div>;
}

export function mountSystemLive(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host);
  const render = (r: Route) => root.render(<StrictMode><SystemApp route={r} /></StrictMode>);
  render(route);
  return {
    update(r: Route) { render(r); },
    destroy() { root.unmount(); host.remove(); },
  };
}
