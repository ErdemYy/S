// Project Details → AI sessions (Phase 07). Sessions whose hook-reported folder matched this project; read from the
// shared AI cache (no extra IPC, no polling). Renders nothing until the AI engine answers.
import { useEffect, useState } from "react";
import { t } from "../../core/i18n";
import { onAi, aiState, sessionsFor, visual, providerName, shortId } from "../../ai/live";

export function ProjectAi({ id }: { id: string }) {
  const [, set] = useState(0);
  useEffect(() => onAi(() => set((x) => x + 1)), []);
  if (!aiState().overview) return null;
  const list = sessionsFor(id).slice(0, 5);
  return <section className="pws" aria-labelledby="pai-h">
    <h3 className="overline" id="pai-h">{t("ail.pd.title")}</h3>
    {!list.length ? <p className="muted">{t("ail.pd.none")}</p>
      : <ul className="pws__list">{list.map((s) => <li key={s.id}><a href={`#/ai/office/${s.id}`}>{providerName(s.provider)} · <span className="mono">{shortId(s.providerSession)}</span></a>
          <span className={`tstate tstate--${visual(s.state)}`}><i aria-hidden="true" />{t(`ail.st.${s.state}`)}</span></li>)}</ul>}
    <a className="btn btn--sm btn--ghost" href="#/ai/sessions">{t("ail.pd.more")}</a>
  </section>;
}
