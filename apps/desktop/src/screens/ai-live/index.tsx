// Live AI Center — Intelligence Office (Phase 07, ADR-0012): a React root inside the mount(view, route) →
// { update, destroy } contract. destroy() unmounts the root (the 3D runtime and listeners are released).
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-projects";
import "../../core/i18n-ai";
import "../../core/i18n-orch";
import "../../styles/ai-live.css";
import type { Route } from "../../core/router";
import { AiCenter } from "./AiCenter";

export function mountAiLive(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host);
  const draw = (r: Route) => root.render(<StrictMode><AiCenter route={r} /></StrictMode>);
  draw(route);
  return { update(r: Route) { draw(r); }, destroy() { root.unmount(); host.remove(); } };
}
