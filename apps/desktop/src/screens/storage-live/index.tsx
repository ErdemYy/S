// Live Storage — File Universe (Phase 06, ADR-0012): a React root inside the mount(view, route) → { update, destroy }
// contract. destroy() unmounts the root; the shared storage state stops polling when nothing listens.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-projects";
import "../../core/i18n-storage";
import "../../styles/storage-live.css";
import type { Route } from "../../core/router";
import { Storage } from "./Storage";

export function mountStorageLive(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host);
  const draw = (r: Route) => root.render(<StrictMode><Storage route={r} /></StrictMode>);
  draw(route);
  return { update(r: Route) { draw(r); }, destroy() { root.unmount(); host.remove(); } };
}
