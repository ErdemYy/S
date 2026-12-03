// Graph view (Phase 08): the approved Knowledge Universe stage with real, stated relationships only — membership,
// verified Markdown references, user links, [[wiki links]] and tags. The engine caps the graph (≤ 600 nodes,
// priority: projects, sources, tags, ADRs, notes, then best-connected documents) and says when it is truncated.
// The layout is computed once per data set (deterministic, no animation loop); nothing renders while hidden.
import { useEffect, useMemo, useRef, useState } from "react";
import { commands, type KnowledgeGraph_Serialize as G, type GraphNodeKind, type GraphRel, type GraphNode_Serialize as N } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { router } from "../../core/router";
import { panzoom, type PanZoom } from "../../components/panzoom";
import { errKey, generation, NODE_KINDS, fmtNum } from "../../knowledge/live";
import { useKnowledge, shapePath, Glyph, projectList, StateTag } from "./shared";

const RELS: GraphRel[] = ["contains", "references", "links", "tagged"];
/** line pattern classes of the approved legend */
const LINE: Record<GraphRel, string> = { contains: "contains", references: "references", links: "implements", tagged: "about" };
const R: Record<GraphNodeKind, number> = { project: 13, source: 11, tag: 10, adr: 9, document: 8, note: 8 };
const W = 1600, H = 760;

/** Deterministic force layout (Fruchterman–Reingold style) from an evenly spread sunflower start. Spring pull is
 *  shared by a node's degree and each step is capped, so hub-and-spoke data (one source with hundreds of
 *  documents) spreads out instead of collapsing; iterations scale down with size to stay within a frame budget. */
function layout(g: G): Map<string, { x: number; y: number }> {
  const n = g.nodes.length; if (!n) return new Map();
  const GA = Math.PI * (3 - Math.sqrt(5));
  const P = g.nodes.map((_, i) => { const r = Math.sqrt((i + 0.5) / n); return { x: W / 2 + Math.cos(i * GA) * r * W * 0.4, y: H / 2 + Math.sin(i * GA) * r * H * 0.4, vx: 0, vy: 0 }; });
  const idx = new Map(g.nodes.map((v, i) => [v.id, i]));
  const E = g.edges.map((e) => [idx.get(e.a), idx.get(e.b)] as const).filter((x): x is readonly [number, number] => x[0] != null && x[1] != null && x[0] !== x[1]);
  const deg = new Array<number>(n).fill(0); for (const [a, b] of E) { deg[a]++; deg[b]++; }
  const iters = Math.max(40, Math.min(300, Math.round(6_000_000 / Math.max(1, n * n))));
  const k = Math.sqrt((W * H) / n) * 0.8; // ideal distance
  for (let it = 0; it < iters; it++) {
    const maxStep = Math.max(2, k * 0.6 * (1 - it / iters));
    for (const p of P) { p.vx = 0; p.vy = 0; }
    for (let i = 0; i < n; i++) for (let j = i + 1; j < n; j++) {
      let dx = P[j].x - P[i].x, dy = P[j].y - P[i].y; let d2 = dx * dx + dy * dy;
      if (d2 < 1e-4) { const a = (((i * 7 + j * 13) % 360) * Math.PI) / 180; dx = Math.cos(a) * 0.01; dy = Math.sin(a) * 0.01; d2 = 1e-4; }
      const d = Math.sqrt(d2); const f = (k * k) / Math.max(d, 1);
      P[i].vx -= (dx / d) * f; P[i].vy -= (dy / d) * f; P[j].vx += (dx / d) * f; P[j].vy += (dy / d) * f;
    }
    for (const [a, b] of E) {
      const dx = P[b].x - P[a].x, dy = P[b].y - P[a].y; const d = Math.max(0.01, Math.hypot(dx, dy)); const f = (d * d) / k;
      P[a].vx += ((dx / d) * f) / deg[a]; P[a].vy += ((dy / d) * f) / deg[a]; P[b].vx -= ((dx / d) * f) / deg[b]; P[b].vy -= ((dy / d) * f) / deg[b];
    }
    for (const p of P) { p.vx += (W / 2 - p.x) * 0.02; p.vy += (H / 2 - p.y) * 0.03; const m = Math.hypot(p.vx, p.vy); const s = m > maxStep ? maxStep / m : 1; p.x += p.vx * s; p.y += p.vy * s; }
  }
  const xs = P.map((p) => p.x), ys = P.map((p) => p.y); const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
  const fx = (v: number) => 70 + ((v - x0) / Math.max(1, x1 - x0)) * (W - 70 - 380), fy = (v: number) => 56 + ((v - y0) / Math.max(1, y1 - y0)) * (H - 56 - 70);
  return new Map(g.nodes.map((v, i) => [v.id, { x: fx(P[i].x), y: fy(P[i].y) }]));
}

function href(n: N): string | null {
  if (n.kind === "document" || n.kind === "adr") return `#/knowledge/documents/${n.refId}`;
  if (n.kind === "note") return `#/knowledge/notes/${n.refId}`;
  if (n.kind === "project" && n.projectId) return `#/projects/${encodeURIComponent(n.projectId)}`;
  if (n.kind === "source") return "#/knowledge/sources";
  return null;
}

export function GraphView({ sel: initialSel }: { sel: string }) {
  useKnowledge();
  const [project, setProject] = useState("");
  const [g, setG] = useState<G | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [kinds, setKinds] = useState<Set<GraphNodeKind>>(new Set(NODE_KINDS));
  const [rels, setRels] = useState<Set<GraphRel>>(new Set(RELS));
  const [sel, setSel] = useState(initialSel);
  const svg = useRef<SVGSVGElement>(null); const world = useRef<SVGGElement>(null); const pz = useRef<PanZoom | null>(null);
  const gen = generation();
  useEffect(() => {
    let live = true;
    commands.knowledgeGetGraph(project || null, 600).then((x) => { if (live) { setG(x); setErr(null); } }, (e) => { if (live) setErr(errKey(e)); });
    return () => { live = false; };
  }, [project, gen]);
  const { pos, ms } = useMemo(() => { const t0 = performance.now(); const p = g ? layout(g) : new Map<string, { x: number; y: number }>(); return { pos: p, ms: performance.now() - t0 }; }, [g]);
  useEffect(() => {
    if (!svg.current || !world.current) return;
    pz.current = panzoom(svg.current, world.current, { min: 0.4, max: 4 });
    return () => { pz.current?.destroy(); pz.current = null; };
  }, [g]);

  const vis = useMemo(() => new Set((g?.nodes ?? []).filter((n) => kinds.has(n.kind)).map((n) => n.id)), [g, kinds]);
  const edges = useMemo(() => (g?.edges ?? []).filter((e) => rels.has(e.rel) && vis.has(e.a) && vis.has(e.b)), [g, rels, vis]);
  const byId = useMemo(() => new Map((g?.nodes ?? []).map((n) => [n.id, n])), [g]);
  const nb = useMemo(() => { const s = new Set<string>(); if (sel) edges.forEach((e) => { if (e.a === sel) s.add(e.b); if (e.b === sel) s.add(e.a); }); return s; }, [edges, sel]);
  const lit = (id: string) => !sel || id === sel || nb.has(id);
  const labels = useMemo(() => {
    const nodes = (g?.nodes ?? []).filter((n) => vis.has(n.id));
    const cand = nodes.map((n) => ({ n, pr: n.id === sel ? 0 : nb.has(n.id) ? 1 : n.kind === "project" || n.kind === "source" || n.kind === "tag" ? 2 : n.kind === "adr" ? 3 : n.degree >= 4 ? 4 : 9 })).filter((c) => c.pr < 9 && lit(c.n.id)).sort((a, b) => a.pr - b.pr).slice(0, 160);
    const placed: { x: number; y: number; w: number; h: number }[] = []; const out: { n: N; x: number; y: number }[] = [];
    for (const { n } of cand) {
      const p = pos.get(n.id); if (!p) continue; const text = n.label.slice(0, 40); const w = text.length * 6.4 + 10, h = 16; const bx = { x: p.x - w / 2, y: p.y + R[n.kind] + 4, w, h };
      if (placed.some((b) => !(bx.x + bx.w < b.x || b.x + b.w < bx.x || bx.y + bx.h < b.y || b.y + b.h < bx.y))) continue;
      placed.push(bx); out.push({ n, x: p.x, y: bx.y + 12 });
    }
    return out;
  }, [g, vis, sel, nb, pos]);

  const toggle = <T,>(set: Set<T>, v: T, upd: (s: Set<T>) => void) => { const s = new Set(set); if (s.has(v)) { if (s.size > 1) s.delete(v); } else s.add(v); upd(s); };
  const order = useMemo(() => (g?.nodes ?? []).filter((n) => vis.has(n.id)).sort((a, b) => (pos.get(a.id)?.x ?? 0) - (pos.get(b.id)?.x ?? 0)), [g, vis, pos]);
  const onKey = (e: React.KeyboardEvent) => {
    if (!order.length) return;
    const i = order.findIndex((n) => n.id === sel);
    if (e.key === "ArrowRight" || e.key === "ArrowDown") { e.preventDefault(); setSel(order[(i + 1) % order.length].id); }
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") { e.preventDefault(); setSel(order[(i - 1 + order.length) % order.length].id); }
    else if (e.key === "Enter" && sel) { const n = byId.get(sel); const h = n && href(n); if (h) router.go(h); }
    else if (e.key === "Escape" && sel) { e.preventDefault(); setSel(""); }
    else if ((e.key === "+" || e.key === "=") && pz.current) pz.current.zoom(1.25); else if (e.key === "-" && pz.current) pz.current.zoom(0.8); else if (e.key === "0" && pz.current) pz.current.reset();
  };
  const selNode = sel ? byId.get(sel) : undefined;
  const selRels = selNode ? edges.filter((e) => e.a === sel || e.b === sel) : [];

  return <div className="kl-graph">
    <div className="kn-tools toolbar" role="toolbar" aria-label={t("kn.filters")}>
      <div className="kn-types" role="group" aria-label={t("kn.types")}>{NODE_KINDS.map((k) => <button key={k} type="button" className="chip kn-tchip" aria-pressed={kinds.has(k)} onClick={() => toggle(kinds, k, setKinds)}><Glyph kind={k} />{t(`kl.nk.${k}`)}</button>)}</div>
      <label className="field"><span className="sr-only">{t("kn.project")}</span><select value={project} onChange={(e) => { setProject(e.target.value); setSel(""); }}><option value="">{t("kn.allProjects")}</option>{projectList().map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
    </div>
    <div className="kn-rels" role="group" aria-label={t("kn.rels")}>{RELS.map((r) => <button key={r} type="button" className="chip kn-rchip" aria-pressed={rels.has(r)} onClick={() => toggle(rels, r, setRels)}><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" className={`kl kl--${LINE[r]}`} /></svg>{t(`kl.gr.${r}`)}</button>)}</div>
    {err ? <div className="empty" role="alert">{t(err)}</div> : !g ? <p className="muted" role="status">{t("kl.loading")}</p> : !g.nodes.length ? <div className="empty">{t("kl.graphEmpty")}</div> : <>
      <p className="muted kl-small" role="status">{t("kl.graphInfo", { n: fmtNum(vis.size), e: fmtNum(edges.length) })}{g.truncated ? ` ${t("kl.graphCut", { total: fmtNum(g.totalNodes) })}` : ""} · {t("kl.layoutMs", { ms: ms.toFixed(0) })}</p>
      <div className="kn-stage">
        <svg ref={svg} className="kn-svg" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMinYMid meet" role="application" tabIndex={0} aria-label={t("kn.graphLabel", { n: vis.size, e: edges.length })} aria-describedby="kl-help" onKeyDown={onKey}
          onClick={(e) => { const k = (e.target as Element).closest("[data-kid]"); setSel(k ? (k.getAttribute("data-kid") === sel ? "" : k.getAttribute("data-kid")!) : ""); }}>
          <g ref={world}>
            <g className="kn-edges">{edges.map((e, i) => { const a = pos.get(e.a), b = pos.get(e.b); if (!a || !b) return null; const on = sel && (e.a === sel || e.b === sel); return <line key={i} className={`kl kl--${LINE[e.rel]}${sel && !(lit(e.a) && lit(e.b)) ? " is-dim" : ""}${on ? " is-on" : ""}`} x1={a.x} y1={a.y} x2={b.x} y2={b.y} />; })}</g>
            <g className="kn-nodes">{g.nodes.filter((n) => vis.has(n.id)).map((n) => { const p = pos.get(n.id)!; return <g key={n.id} className={`kn-node kl-n-${n.kind}${lit(n.id) ? "" : " is-dim"}${n.id === sel ? " is-sel" : ""}${n.state && n.state !== "indexed" ? " kl-n-off" : ""}`} transform={`translate(${p.x} ${p.y})`} data-kid={n.id} data-nopan=""><title>{`${n.label} · ${t(`kl.nk.${n.kind}`)}`}</title>{shapePath(n.kind, R[n.kind])}</g>; })}</g>
            <g className="kn-labels">{labels.map(({ n, x, y }) => <text key={n.id} className={`kn-label${n.id === sel ? " is-sel" : ""}`} x={x} y={y} textAnchor="middle">{n.label.slice(0, 40)}</text>)}</g>
          </g>
        </svg>
        <div className="kn-ctl glassbar"><button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.zoomOut")} onClick={() => pz.current?.zoom(0.8)}><svg className="i" aria-hidden="true"><use href="#i-minus" /></svg></button><button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.zoomIn")} onClick={() => pz.current?.zoom(1.25)}><svg className="i" aria-hidden="true"><use href="#i-plus" /></svg></button><button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("kn.resetView")} onClick={() => pz.current?.reset()}><svg className="i" aria-hidden="true"><use href="#i-reset" /></svg></button></div>
        <p className="kn-help" id="kl-help">{t("kl.graphHelp")}</p>
        {!selNode ? <aside className="sheet kn-panel"><p className="overline">{t("kn.detail")}</p><h2>{t("kn.pick")}</h2><p className="sheet__spec">{t("kl.graphPick")}</p>
          <ul className="kn-legend">{NODE_KINDS.map((k) => <li key={k}><Glyph kind={k} />{t(`kl.nk.${k}`)}</li>)}</ul></aside>
          : <aside className="sheet kn-panel" aria-labelledby="klg-h"><p className="overline">{t(`kl.nk.${selNode.kind}`)}</p><h2 id="klg-h">{selNode.label}</h2>
            {selNode.state && <p><StateTag s={selNode.state} /></p>}
            <p className="overline">{t("kn.relations", { n: selRels.length })}</p>
            <ul className="kn-rlist">{selRels.slice(0, 60).map((e, i) => { const o = byId.get(e.a === sel ? e.b : e.a)!; const a = byId.get(e.a)!, b = byId.get(e.b)!;
              return <li key={i}><button type="button" onClick={() => setSel(o.id)}><span className="kn-rtype"><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" className={`kl kl--${LINE[e.rel]}`} /></svg>{t(`kl.gr.${e.rel}`)}</span><b>{o.label}</b><small>{t(`kl.why.g.${e.rel}`, { a: a.label, b: b.label })} · {t(`kl.origin.${e.origin}`)}</small></button></li>; })}</ul>
            <div className="sheet__acts">{href(selNode) && <a className="btn btn--sm btn--primary" href={href(selNode)!}>{t("kl.openItem")}</a>}<button type="button" className="btn btn--sm btn--ghost" onClick={() => setSel("")}>{t("kn.clearSel")}</button></div></aside>}
      </div></>}
  </div>;
}
