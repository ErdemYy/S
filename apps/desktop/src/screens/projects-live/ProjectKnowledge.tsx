// Project Details → Knowledge (Phase 08). Registering a project grants no content access: until the user previews and
// confirms a grant (README/docs by default, or the whole folder without code/dependencies), this section only offers
// that choice. With a grant it lists ADRs, reports, recent documents and the project's notes from the local index.
import { useEffect, useState } from "react";
import { commands, type ProjectKnowledge_Serialize as PK, type SourcePlan_Serialize as Plan } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import "../../core/i18n-knowledge";
import "../../styles/knowledge-live.css";
import { onKnowledge, generation, errKey, startIndex, indexing, fmtDate } from "../../knowledge/live";
import { PlanDialog } from "../knowledge-live/dialogs";

export function ProjectKnowledge({ id }: { id: string }) {
  const [, set] = useState(0);
  useEffect(() => onKnowledge(() => set((x) => x + 1)), []);
  const [pk, setPk] = useState<PK | null>(null);
  const [plan, setPlan] = useState<Plan | null>(null);
  const gen = generation();
  useEffect(() => {
    let live = true;
    commands.knowledgeGetProject(id).then((x) => { if (live) setPk(x); }, () => { if (live) setPk(null); });
    return () => { live = false; };
  }, [id, gen]);
  if (!pk) return null;
  async function grant(all: boolean) { try { setPlan(await commands.knowledgePlanProject(id, all)); } catch (e) { toast(t(errKey(e))); } }
  const list = (title: string, docs: PK["recent"]) => docs.length > 0 && <><p className="overline">{title}</p>
    <ul className="pws__list">{docs.slice(0, 6).map((d) => <li key={d.id}><a href={`#/knowledge/documents/${d.id}`}>{d.title ?? d.name}</a><span className="muted">{fmtDate(d.mtime)}</span></li>)}</ul></>;
  return <section className="pws" aria-labelledby="pkn-h">
    <h3 className="overline" id="pkn-h">{t("kl.pd.title")}</h3>
    {!pk.sources.length ? <>
      <p className="muted">{t("kl.pd.noAccess")}</p>
      <div className="kl-acts"><button type="button" className="btn btn--sm btn--ghost" onClick={() => void grant(false)}>{t("kl.pd.grant")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void grant(true)}>{t("kl.pd.grantAll")}</button></div>
    </> : <>
      <p className="muted">{t("kl.home.line", { d: pk.indexed, n: pk.notes.length, when: fmtDate(Math.max(0, ...pk.sources.map((s) => s.lastIndexed ?? 0)) || null) })}</p>
      {list(t("kl.pd.adrs"), pk.adrs)}{list(t("kl.pd.reports"), pk.reports)}{!pk.adrs.length && !pk.reports.length && list(t("kl.pd.recent"), pk.recent)}
      {pk.notes.length > 0 && <><p className="overline">{t("kl.pd.notes")}</p><ul className="pws__list">{pk.notes.slice(0, 5).map((n) => <li key={n.id}><a href={`#/knowledge/notes/${n.id}`}>{n.title}</a><span className="muted">{fmtDate(n.updatedAt)}</span></li>)}</ul></>}
      <div className="kl-acts"><a className="btn btn--sm btn--ghost" href="#/knowledge/documents">{t("kl.pd.open")}</a>
        <button type="button" className="btn btn--sm btn--ghost" disabled={indexing()} onClick={() => void startIndex(pk.sources[0].id).catch((e) => toast(t(errKey(e))))}>{t("kl.pd.index")}</button></div>
    </>}
    {plan && <PlanDialog plan={plan} onClose={() => setPlan(null)} />}
  </section>;
}
