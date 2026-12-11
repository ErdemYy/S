// Phase 26 — saved work sessions of one project (Project Details › Overview). Links into Session Studio only.
import { useEffect, useState } from "react";
import "../../core/i18n-ses-core";
import { commands, type SesSummary_Serialize as SesSummary } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { moduleOff } from "../../core/modules";

export function ProjectSessions({ id }: { id: string }) {
  const [l, setL] = useState<SesSummary[] | null>(null);
  useEffect(() => {
    let dead = false;
    if (!moduleOff("sessions")) commands.sessionList().then((v) => { if (!dead) setL(v.filter((s) => s.projectId === id && !s.archived && !s.template && !s.damaged)); }, () => {});
    return () => { dead = true; };
  }, [id]);
  if (!l) return null;
  return <section className="uni-resume" aria-label={t("sesc.proj.title")}><h2>{t("sesc.proj.title")}</h2>
    {l.length === 0 ? <p className="muted">{t("sesc.proj.none")}</p> : <ul>{l.slice(0, 5).map((s) => <li key={s.id}><a href={`#/sessions/session/${s.id}`}>{s.name}</a> · <a href={`#/sessions/preview/${s.id}`}>{t("sesc.proj.prepare")}</a></li>)}</ul>}
    <p><a href={`#/sessions/capture/${id}`}>{t("sesc.proj.new")}</a></p></section>;
}
