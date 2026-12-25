// Phase 27 — notes linked to one project (Project Details › Overview). Titles and links into Note Studio only.
import { useEffect, useState } from "react";
import "../../core/i18n-not-core";
import { commands, type NtSummary_Serialize as Summary } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { moduleOff } from "../../core/modules";
import { router } from "../../core/router";

export function ProjectNotes({ id }: { id: string }) {
  const [l, setL] = useState<{ items: Summary[]; total: number } | null>(null);
  useEffect(() => {
    let dead = false;
    if (!moduleOff("notes")) commands.notesList({ view: "all", spaceId: null, folderId: null, projectId: id, tag: null, from: null, to: null, sort: "updated", offset: 0, limit: 5, text: "" }).then((v) => { if (!dead) setL(v); }, () => {});
    return () => { dead = true; };
  }, [id]);
  if (!l) return null;
  const add = () => void commands.notesCreate({ title: t("nt.untitled") === "nt.untitled" ? "Not" : t("nt.untitled"), body: "", spaceId: null, folderId: null, projectId: id, tags: [], sources: [] }).then((n) => router.go(`#/notes/note/${n}`), () => {});
  return <section className="uni-resume" aria-label={t("ntc.proj.t")}><h2>{t("ntc.proj.t")}</h2>
    {l.items.length === 0 ? <p className="muted">{t("ntc.proj.none")}</p> : <ul>{l.items.map((n) => <li key={n.id}><a href={`#/notes/note/${n.id}`}>{n.title}</a></li>)}</ul>}
    <p><button type="button" className="linkbtn" onClick={add}>{t("ntc.proj.new")}</button>{l.total > 5 && <> · <a href={`#/notes/project/${encodeURIComponent(id)}`}>{t("ntc.proj.all")} ({l.total})</a></>}</p></section>;
}
