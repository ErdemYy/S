// Project Details → linked workspaces (Phase 05). Only S's own records that reference this project id; activation
// goes through the same plan → confirmation path as the Workspaces screen.
import { useEffect, useState } from "react";
import { t } from "../../core/i18n";
import { router } from "../../core/router";
import { activate, onWorkspaces, running, workspacesState } from "../../workspaces/live";

export function ProjectWorkspaces({ id, game }: { id: string; game: boolean }) {
  const [, set] = useState(0);
  useEffect(() => onWorkspaces(() => set((n) => n + 1)), []);
  const st = workspacesState();
  const mine = st.list.filter((w) => w.project?.id === id && !w.archived);
  const busy = running(st.run);
  return <section className="pws" aria-labelledby="pws-h">
    <h3 className="overline" id="pws-h">{t("pd.ws")}</h3>
    {!st.loaded ? null : mine.length === 0 ? <p className="muted">{t("pd.ws.none")}</p> :
      <ul className="pws__list">{mine.map((w) => <li key={w.id}><a href={`#/workspaces/${w.category}/${w.id}`}><b>{w.name}</b></a>
        <span className="status" data-wstate={w.state}>{t(`wl.st.${w.state}`)}</span>
        <button type="button" className="btn btn--sm" disabled={busy || !w.spec} onClick={() => void activate(w.id)}>{t("wl.activate")}</button>
        <button type="button" className="btn btn--sm btn--ghost" disabled={!w.spec} onClick={() => router.go(`#/workspaces/${w.category}/${w.id}/edit`)}>{t("wl.edit")}</button></li>)}</ul>}
    <button type="button" className="btn btn--sm btn--ghost" onClick={() => router.go(`#/workspaces/${game ? "gamedev" : "development"}/${id}/new`)}>{t("pd.ws.create")}</button>
  </section>;
}
