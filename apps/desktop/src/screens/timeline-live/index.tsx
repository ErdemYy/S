// Live Timeline (Phase 10, ADR-0012): a React root inside the mount(view, route) → { update, destroy } contract.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-tl";
import "../../core/i18n-fs";
import "../../core/i18n-tlv";
import "../../styles/timeline.css";
import "../../styles/timeline-live.css";
import type { Route } from "../../core/router";
import { Timeline } from "./Timeline";

export function mountTimelineLive(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host);
  const draw = (r: Route) => root.render(<StrictMode><Timeline route={r} /></StrictMode>);
  draw(route);
  return { update(r: Route) { draw(r); }, destroy() { root.unmount(); host.remove(); } };
}
