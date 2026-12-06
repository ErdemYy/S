// Project Details → AI sessions (Phase 07). Sessions whose hook-reported folder matched this project; read from the
// shared AI cache (no extra IPC, no polling). Renders nothing until the AI engine answers.
import { useEffect, useState } from "react";
import { t } from "../../core/i18n";
import { onAi, aiState, sessionsFor, visual, providerName, shortId } from "../../ai/live";
import { onTasks, tasksFor, visualOf } from "../../ai/tasks";

export function ProjectAi({ id }: { id: string }) {
  const [, set] = useState(0);
  useEffect(() => onAi(() => set((x) => x + 1)), []);
  useEffect(() => onTasks(() => set((x) => x + 1)), []);
  if (!aiState().overview) return null;
  const tasks = tasksFor(id).slice(0, 5);
  const list = sessionsFor(id).slice(0, 5);
  return <section className="pws" aria-labelledby="pai-h">
    <h3 className="overline" id="pai-h">{t("ail.pd.title")}</h3>
    {!list.length ? <p className="muted">{t("ail.pd.none")}</p>
      : <ul className="pws__list">{list.map((s) => <li key={s.id}><a href={`#/ai/office/${s.id}`}>{providerName(s.provider)} · <span className="mono">{shortId(s.providerSession)}</span></a>
          <span className={`tstate tstate--${visual(s.state)}`}><i aria-hidden="true" />{t(`ail.st.${s.state}`)}</span></li>)}</ul>}
    <a className="btn btn--sm btn--ghost" href="#/ai/sessions">{t("ail.pd.more")}</a>
    {/* Phase 15: S-orchestrated tasks for this project (engine state; titles only) */}
    <h3 className="overline">{t("ot.pd.title")}</h3>
    {!tasks.length ? <p className="muted">{t("ot.pd.none")}</p>
      : <ul className="pws__list">{tasks.map((x) => <li key={x.id}><a href={`#/ai/tasks/${x.id}`}>{x.title}</a>
          <span className={`tstate tstate--${visualOf(x.state)}`}><i aria-hidden="true" />{t(`ot.st.${x.state}`)}</span></li>)}</ul>}
    <a className="btn btn--sm btn--ghost" href="#/ai/tasks">{t("ail.v.tasks")}</a>
  </section>;
}
