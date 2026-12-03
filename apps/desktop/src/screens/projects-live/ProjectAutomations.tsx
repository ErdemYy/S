// Project Details → automations that reference this project (Phase 09). Read from the shared automation cache (no
// extra IPC, no polling); renders nothing until the engine answers. "Run" is offered only for valid, manually
// triggered workflows; any step that changes something outside S still asks for its own approval.
import { useEffect, useState } from "react";
import { t } from "../../core/i18n";
import { onAuto, autoState, runWorkflow } from "../../automation/live";

export function ProjectAutomations({ id }: { id: string }) {
  const [, set] = useState(0);
  useEffect(() => onAuto(() => set((x) => x + 1)), []);
  const st = autoState(); if (!st.overview) return null;
  const list = st.workflows.filter((w) => w.projects.includes(id)).slice(0, 5);
  return <section className="pws" aria-labelledby="pau-h">
    <h3 className="overline" id="pau-h">{t("au.prj.title")}</h3>
    {!list.length ? <p className="muted">{t("au.prj.none")}</p>
      : <ul className="pws__list">{list.map((w) => <li key={w.id}><a href={`#/automations/editor/${w.id}`}>{w.name}</a>
          {w.trigger === "manual" && w.valid && !w.damaged
            ? <button type="button" className="btn btn--sm btn--ghost" onClick={() => void runWorkflow(w.id, w.name)}>{t("au.prj.run")}</button>
            : <span className="muted">{t(w.enabled ? "au.prj.on" : "au.prj.off")}</span>}</li>)}</ul>}
    <a className="btn btn--sm btn--ghost" href="#/automations">{t("nav.automations")}</a>
  </section>;
}
