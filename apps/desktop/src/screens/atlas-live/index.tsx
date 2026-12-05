// Live System Atlas (Phase 12, ADR-0022 / ADR-0012): a React root inside the mount(view, route) → { update, destroy } contract.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-atl";
import "../../styles/atlas-live.css";
import type { Route } from "../../core/router";
import { Atlas } from "./Atlas";

export function mountAtlasLive(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host);
  const draw = (r: Route) => root.render(<StrictMode><Atlas route={r} /></StrictMode>);
  draw(route);
  return { update(r: Route) { draw(r); }, destroy() { root.unmount(); host.remove(); } };
}
