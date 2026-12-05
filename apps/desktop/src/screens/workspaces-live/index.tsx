// Live Workspaces (Phase 05, ADR-0012): a React root inside the screen's mount(view, route) → { update, destroy }
// contract. destroy() unmounts the root, which runs every effect cleanup (3D scene, event listeners).
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-projects";
import "../../core/i18n-workspaces";
import "../../core/i18n-wr";
import "../../styles/projects-live.css";
import "../../styles/workspaces-live.css";
import type { Route } from "../../core/router";
import { Workspaces } from "./Workspaces";

export function mountWorkspacesLive(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host);
  const draw = (r: Route) => root.render(<StrictMode><Workspaces route={r} /></StrictMode>);
  draw(route);
  return { update(r: Route) { draw(r); }, destroy() { root.unmount(); host.remove(); } };
}
