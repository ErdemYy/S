// Project Details → Project Mission Atlas (Phase 12C, ADR-0022). The unified Atlas engine's mission view of this
// project: only relations S can verify (records, hook events, runtime evidence, knowledge grants, scans, Focus).
// Each item navigates to its own module; no file contents, no guessed links (probable ones are labelled).
import { useEffect, useState } from "react";
import "../../core/i18n-atl";
import { commands, type AtlasView_Serialize as V, type AtlasNodeKind, type AtlasNode_Serialize as N, type AtlasEdge_Serialize as E } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { ICON, label, nodeHref, off, when } from "../atlas-live/shared";

const KINDS: AtlasNodeKind[] = ["workspace", "application", "process", "port", "container", "service", "aiSession", "aiTask", "document", "note", "storageSummary", "workflow", "execution", "focus", "volume"];
const PER = 8;

export function ProjectAtlas({ id }: { id: string }) {
  const [v, setV] = useState<V | null>(null); const [err, setErr] = useState(false);
  useEffect(() => {
    let live = true;
    commands.atlasGetGraph({ layers: [], search: null, focus: null, depth: null, projectId: id, includeIdle: true, limit: 240 })
      .then((x) => { if (live) { setV(x); setErr(false); } }, () => { if (live) setErr(true); });
    return () => { live = false; };
  }, [id]);
  const self = v?.nodes.find((n) => n.kind === "project" && n.projectId === id);
  const direct = new Map<string, E>(); v?.edges.forEach((e) => { if (self && (e.from === self.id || e.to === self.id)) direct.set(e.from === self.id ? e.to : e.from, e); });
  const groups = KINDS.map((k) => ({ k, ns: (v?.nodes ?? []).filter((n) => n.kind === k), more: v?.nodes.find((n) => n.kind === "group" && n.name === k)?.count ?? 0 })).filter((g) => g.ns.length || g.more);
  const item = (n: N) => { const h = nodeHref(n); const e = direct.get(n.id); const probable = e && e.confidence !== "certain";
    const body = <><svg className="i" aria-hidden="true"><use href={`#i-${ICON[n.kind]}`} /></svg><span>{label(n)}</span>{probable && <small className="patl-prob">{t(`atl.c.${e!.confidence}`)}</small>}</>;
    const tip = `${t(`atl.k.${n.kind}`)} · ${t(`atl.s.${n.state}`)}${e ? ` · ${t(e.basis)}` : ""}${n.observedAt != null ? ` · ${when(n.observedAt)}` : ""}`;
    return <li key={n.id} className={off(n.state) ? "is-off" : ""}>{h ? <a href={h} title={tip}>{body}</a> : <span title={tip}>{body}</span>}</li>; };
  return <section className="pws patl" aria-labelledby="patl-h">
    <h3 className="overline" id="patl-h">{t("atl.mission")}</h3>
    {err ? <p className="muted" role="alert">{t("atl.err")}</p> : !v ? <p className="muted" role="status">{t("atl.loading")}</p> : !groups.length ? <p className="muted">{t("atl.missionNone")}</p> : <>
      <p className="muted">{t("atl.missionD")}</p>
      <dl className="patl-grid">{groups.map((g) => <div key={g.k}><dt>{t(`atl.k.${g.k}`)} · {g.ns.length + g.more}</dt>
        <dd><ul>{g.ns.slice(0, PER).map(item)}</ul>{g.ns.length + g.more > PER && <small className="muted">+{g.ns.length + g.more - Math.min(PER, g.ns.length)}</small>}</dd></div>)}</dl>
    </>}
    <p><a className="btn btn--sm btn--ghost" href={`#/atlas/project/${encodeURIComponent(id)}`}>{t("atl.missionOpen")}</a></p>
  </section>;
}
