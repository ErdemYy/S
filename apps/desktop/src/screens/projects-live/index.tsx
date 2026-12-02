// Live Projects + Project Details (Phase 04, ADR-0012): React roots inside each screen's mount(view, route) →
// { update, destroy } contract, like the live System screen. destroy() unmounts the root, which runs every effect
// cleanup (telemetry subscriptions, timers, event listeners). The browser prototype keeps the labelled demo screens.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-projects";
import "../../styles/projects-live.css";
import type { Route } from "../../core/router";
import { Gallery } from "./Gallery";
import { Mission } from "./Mission";

function mountReact(view: HTMLElement, route: Route, render: (r: Route) => React.ReactNode) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host);
  const draw = (r: Route) => root.render(<StrictMode>{render(r)}</StrictMode>);
  draw(route);
  return { update(r: Route) { draw(r); }, destroy() { root.unmount(); host.remove(); } };
}

export const mountProjectsLive = (view: HTMLElement, route: Route) => mountReact(view, route, () => <Gallery />);
export const mountProjectLive = (view: HTMLElement, route: Route) => mountReact(view, route, (r) => <Mission key={r.params.id} route={r} />);
