// Live S Assistant (Phase 11, ADR-0012): a React root inside the mount(view, route) → { update, destroy } contract.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../core/i18n-as";
import "../../core/i18n-asl";
import "../../core/i18n-uni";
import "../../core/i18n-ctl";
import "../../core/i18n-orch";
import "../../core/i18n-voice";
import "../../styles/assistant.css";
import "../../styles/assistant-live.css";
import type { Route } from "../../core/router";
import { Assistant } from "./Assistant";

export function mountAssistantLive(view: HTMLElement, route: Route) {
  const host = document.createElement("div"); host.className = "react-host"; view.append(host);
  const root = createRoot(host);
  const draw = (r: Route) => root.render(<StrictMode><Assistant route={r} /></StrictMode>);
  draw(route);
  return { update(r: Route) { draw(r); }, destroy() { root.unmount(); host.remove(); } };
}
