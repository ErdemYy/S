// Phase 12 — live Unified System Atlas (ADR-0022, ADR-0012 controlled React migration of the approved Atlas).
// The UI never receives the whole graph: it asks `atlas_get_graph` for a bounded view (layers, search, a node's
// neighbourhood or a project's mission view, ≤ 600 nodes, the rest collapsed into counted groups). The layout is the
// shared deterministic force engine, computed once per graph *shape* (a refresh with the same nodes keeps positions);
// no animation loop, nothing renders while the screen is hidden. Selection details come from `atlas_get_node`.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { commands, type AtlasView_Serialize as V, type AtlasNodeDetail_Serialize as D, type AtlasLayer, type AtlasNode_Serialize as N, type AtlasQuery_Deserialize as Q } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { router, type Route } from "../../core/router";
import { panzoom, type PanZoom } from "../../components/panzoom";
import { forceLayout } from "../../components/forceLayout";
import { subscribe } from "../../system/telemetry";
import { LAYERS, ICON, RADIUS, off, nodeHref, when, label, relSentence, Icon, EvLine, isAtlasId } from "./shared";

const W = 1600, H = 900, CX = W / 2, CY = H / 2;
type Mode = "map" | "list";

/** Each layer's sector anchor on an ellipse around the computer (the approved ring/sector reading of the map). */
const ANCHOR: Record<AtlasLayer, { x: number; y: number }> = Object.fromEntries(LAYERS.map((l, i) => {
  const a = (i / LAYERS.length) * Math.PI * 2 - Math.PI / 2;
  return [l, { x: CX + Math.cos(a) * W * 0.29, y: CY + Math.sin(a) * H * 0.36 }];
})) as Record<AtlasLayer, { x: number; y: number }>;

const errKey = (e: unknown) => { const k = (e as { messageKey?: string })?.messageKey; return typeof k === "string" && /^errors\.atlas\.[a-zA-Z]+$/.test(k) ? k : "atl.err"; };

function scopeOf(r: Route): { focus: string | null; project: string | null; mode: Mode } {
  const raw = (() => { try { return decodeURIComponent(r.params.sel || ""); } catch { return ""; } })();
  if (r.params.view === "node" && isAtlasId(raw)) return { focus: raw, project: null, mode: "map" };
  if (r.params.view === "project" && /^[A-Za-z0-9._-]{1,64}$/.test(raw)) return { focus: null, project: raw, mode: "map" };
  return { focus: null, project: null, mode: r.params.view === "list" ? "list" : "map" };
}

export function Atlas({ route }: { route: Route }) {
  const scope = scopeOf(route);
  const [mode, setMode] = useState<Mode>(scope.mode);
  const [layers, setLayers] = useState<AtlasLayer[]>([]);
  const [search, setSearch] = useState(""); const [q, setQ] = useState("");
  const [idle, setIdle] = useState(true);
  const [depth, setDepth] = useState(1);
  const [v, setV] = useState<V | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [sel, setSel] = useState<string>(scope.focus ?? "");
  const [det, setDet] = useState<D | null>(null);
  const [detErr, setDetErr] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  const svg = useRef<SVGSVGElement>(null); const world = useRef<SVGGElement>(null); const pz = useRef<PanZoom | null>(null);
  const selT0 = useRef(0);

  useEffect(() => { setMode(scope.mode); if (scope.focus) setSel(scope.focus); }, [route.params.view, route.params.sel]); // eslint-disable-line react-hooks/exhaustive-deps
  // debounced search
  useEffect(() => { const h = window.setTimeout(() => setQ(search.trim()), 250); return () => clearTimeout(h); }, [search]);
  // the runtime layer comes from the System Engine's cache: keep its topics sampled (slow) while the Atlas is open;
  // a change refreshes the view at most every 5 s
  useEffect(() => {
    let last = 0, pend = 0;
    const offSub = subscribe("atlas", ["inventory", "network", "disk", "processes", "services", "ports", "docker", "wsl"], "slow", () => {
      if (pend) return; const wait = Math.max(0, 5000 - (Date.now() - last));
      pend = window.setTimeout(() => { pend = 0; last = Date.now(); setTick((x) => x + 1); }, wait);
    });
    return () => { clearTimeout(pend); offSub(); };
  }, []);

  const query: Q = useMemo(() => ({ layers, search: q || null, focus: scope.focus, depth: scope.focus ? depth : null, projectId: scope.project, includeIdle: idle, limit: 400 }), [layers, q, scope.focus, scope.project, depth, idle]);
  useEffect(() => {
    let live = true;
    commands.atlasGetGraph(query).then((x) => { if (live) { setV(x); setErr(null); } }, (e) => { if (live) setErr(errKey(e)); });
    return () => { live = false; };
  }, [query, tick]);

  // layout once per graph shape (ids), so a periodic refresh does not move the map
  const shape = useMemo(() => (v ? `${v.nodes.map((n) => n.id).join(",")}|${v.edges.map((e) => e.id).join(",")}` : ""), [v]);
  // the overview's computer, an explored node or the mission's project sits at the centre; layers keep their sectors
  const centre = (n: N) => (scope.focus ? n.id === scope.focus : scope.project ? n.kind === "project" && n.projectId === scope.project : n.kind === "computer");
  const { pos, ms } = useMemo(() => {
    const t0 = performance.now();
    if (!v) return { pos: new Map<string, { x: number; y: number }>(), ms: 0 };
    const nodes = v.nodes;
    const p = forceLayout(nodes.map((n) => n.id), v.edges.map((e) => [e.from, e.to] as const), {
      w: W, h: H, pad: [60, 60, 70, 50], gravity: [0.05, 0.05], fit: false,
      anchor: (i) => (centre(nodes[i]) ? { x: CX, y: CY } : ANCHOR[nodes[i].layer]),
      fixed: (i) => centre(nodes[i]),
    });
    return { pos: p, ms: performance.now() - t0 };
  }, [shape]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (mode !== "map" || !svg.current || !world.current) return;
    pz.current = panzoom(svg.current, world.current, { min: 0.35, max: 5 });
    return () => { pz.current?.destroy(); pz.current = null; };
  }, [mode, shape]);

  const byId = useMemo(() => new Map((v?.nodes ?? []).map((n) => [n.id, n])), [v]);
  // the selection may disappear after a refresh (process ended, permission revoked): drop it honestly
  useEffect(() => { if (sel && v && !byId.has(sel) && !det) setSel(""); }, [v]); // eslint-disable-line react-hooks/exhaustive-deps
  const selNode = sel ? byId.get(sel) : undefined;
  useEffect(() => {
    setDet(null); setDetErr(null);
    if (!sel || !selNode || selNode.kind === "group") return;
    let live = true;
    commands.atlasGetNode(sel).then((d) => { if (live) { setDet(d); if (svg.current && selT0.current) svg.current.dataset.selMs = (performance.now() - selT0.current).toFixed(1); } }, (e) => { if (live) setDetErr(errKey(e)); });
    return () => { live = false; };
  }, [sel, tick]); // eslint-disable-line react-hooks/exhaustive-deps

  const nb = useMemo(() => { const s = new Set<string>(); if (sel) v?.edges.forEach((e) => { if (e.from === sel) s.add(e.to); if (e.to === sel) s.add(e.from); }); return s; }, [v, sel]);
  const lit = (id: string) => !sel || id === sel || nb.has(id);
  const pick = useCallback((id: string) => { selT0.current = performance.now(); setSel((s) => (s === id ? "" : id)); }, []);
  const explore = (id: string) => router.go(`#/atlas/node/${encodeURIComponent(id)}`);
  const back = () => { setSel(""); router.go("#/atlas"); };

  const labels = useMemo(() => {
    const cand = (v?.nodes ?? []).map((n) => ({ n, pr: n.id === sel ? 0 : nb.has(n.id) ? 1 : n.kind === "computer" || n.kind === "project" || n.kind === "group" ? 2 : n.kind === "workspace" || n.kind === "hardware" || n.kind === "aiProvider" || n.kind === "workflow" ? 3 : n.state === "live" ? 4 : 6 }))
      .filter((c) => lit(c.n.id)).sort((a, b) => a.pr - b.pr).slice(0, 150);
    const placed: { x: number; y: number; w: number; h: number }[] = []; const out: { n: N; x: number; y: number }[] = [];
    for (const { n } of cand) {
      const p = pos.get(n.id); if (!p) continue; const text = label(n).slice(0, 34); const w = text.length * 6.6 + 10, h = 16; const bx = { x: p.x - w / 2, y: p.y + RADIUS(n.kind) + 4, w, h };
      if (placed.some((b) => !(bx.x + bx.w < b.x || b.x + b.w < bx.x || bx.y + bx.h < b.y || b.y + b.h < bx.y))) continue;
      placed.push(bx); out.push({ n, x: p.x, y: bx.y + 12 });
    }
    return out;
  }, [v, sel, nb, pos]); // eslint-disable-line react-hooks/exhaustive-deps

  const order = useMemo(() => (v?.nodes ?? []).slice().sort((a, b) => (pos.get(a.id)?.x ?? 0) - (pos.get(b.id)?.x ?? 0)), [v, pos]);
  const onKey = (e: React.KeyboardEvent) => {
    if (!order.length) return;
    const i = order.findIndex((n) => n.id === sel);
    if (e.key === "ArrowRight" || e.key === "ArrowDown") { e.preventDefault(); pick(order[(i + 1) % order.length].id); }
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") { e.preventDefault(); pick(order[(i - 1 + order.length) % order.length].id); }
    else if (e.key === "Enter" && selNode) { const h = nodeHref(selNode); if (h) router.go(h); }
    else if ((e.key === "f" || e.key === "F") && selNode && selNode.kind !== "group") { e.preventDefault(); explore(selNode.id); }
    else if (e.key === "Escape") { if (sel) { e.preventDefault(); setSel(""); } else if (scope.focus || scope.project) back(); }
    else if ((e.key === "+" || e.key === "=") && pz.current) pz.current.zoom(1.25); else if (e.key === "-" && pz.current) pz.current.zoom(0.8); else if (e.key === "0" && pz.current) pz.current.reset();
  };
  const centerSel = () => { const p = sel ? pos.get(sel) : undefined; if (p && pz.current) pz.current.center(p.x, p.y); };
  const toggleLayer = (l: AtlasLayer) => setLayers((s) => (s.includes(l) ? s.filter((x) => x !== l) : [...s, l]));
  const scopeName = scope.focus ? (byId.get(scope.focus) ? label(byId.get(scope.focus)!) : scope.focus) : scope.project ? (v?.nodes.find((n) => n.kind === "project" && n.projectId === scope.project)?.name ?? scope.project) : null;
  const linfo = new Map((v?.layers ?? []).map((l) => [l.layer, l]));

  return <div className="atlas atl">
    <header className="in-head"><p className="overline">{t("atl.kicker")}</p><h1>{t(scope.project ? "atl.mission" : "atl.title")}</h1><p className="in-head__sub">{t(scope.project ? "atl.missionD" : "atl.sub")}</p>
      <div className="in-head__tools"><span className="proto-chip proto-chip--live" tabIndex={0} title={t("atl.liveTip")}>{t("atl.live")}</span>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => setTick((x) => x + 1)}><Icon id="reset" />{t("atl.refresh")}</button></div></header>

    <div className="toolbar atl-tools" role="toolbar" aria-label={t("atl.layers")}>
      <div className="atl-layers" role="group" aria-label={t("atl.layers")}>
        <button type="button" className="chip" aria-pressed={!layers.length} onClick={() => setLayers([])}>{t("atl.all")}</button>
        {LAYERS.map((l) => { const li = linfo.get(l); return <button key={l} type="button" className={`chip atl-lchip atl-ls--${li?.state ?? "live"}`} aria-pressed={layers.includes(l)} onClick={() => toggleLayer(l)} title={li && li.state !== "live" ? `${t(`atl.ls.${li.state}`)}${li.reason ? ` — ${t(li.reason)}` : ""}` : undefined}>
          {t(`atl.l.${l}`)}<small>{li ? (li.state === "live" || li.state === "empty" ? li.nodes : t(`atl.ls.${li.state}`)) : ""}</small></button>; })}
      </div>
      <label className="field atl-search"><span className="sr-only">{t("atl.search")}</span><input type="search" value={search} maxLength={80} placeholder={t("atl.searchPh")} onChange={(e) => setSearch(e.target.value)} /></label>
      <label className="chk"><input type="checkbox" checked={idle} onChange={(e) => setIdle(e.target.checked)} /> {t("atl.idle")}</label>
      <div className="seg" role="radiogroup" aria-label={t("atl.map")}>
        {(["map", "list"] as Mode[]).map((m) => <button key={m} type="button" role="radio" aria-checked={mode === m} onClick={() => setMode(m)}>{t(`atl.${m}`)}</button>)}
      </div>
    </div>

    {scopeName && <p className="atl-scope"><button type="button" className="btn btn--sm btn--ghost" onClick={back}><Icon id="arrow-left" />{t("atl.back")}</button>
      <b>{scope.focus ? t("atl.focusing", { name: scopeName }) : scopeName}</b>
      {scope.focus && <label className="field atl-depth"><span>{t("atl.depth")}</span><select value={depth} onChange={(e) => setDepth(Number(e.target.value) === 2 ? 2 : Number(e.target.value) === 3 ? 3 : 1)}>{[1, 2, 3].map((d) => <option key={d} value={d}>{d}</option>)}</select></label>}</p>}

    <ul className="at-key" aria-label={t("atl.evidence")}>
      {(["declared", "observed", "inferred"] as const).map((ev) => <li key={ev}><EvLine ev={ev} />{t(`atl.e.${ev}`)}</li>)}
      <li><EvLine ev="observed" stale />{t("atl.stale")}</li>
      <li><span className="at-dot at-dot--off" aria-hidden="true" />{t("atl.s.idle")}</li>
    </ul>

    {err ? <div className="empty" role="alert">{t(err)}</div> : !v ? <p className="muted" role="status">{t("atl.loading")}</p> : <>
      <p className="muted atl-status" role="status" data-build-ms={(v.buildMs ?? 0).toFixed(1)} data-query-ms={(v.queryMs ?? 0).toFixed(1)} data-layout-ms={ms.toFixed(1)}>
        {t("atl.totals", { n: v.nodes.length, e: v.edges.length, ms: ((v.buildMs ?? 0) + (v.queryMs ?? 0)).toFixed(0) })} · {t("atl.updated", { t: when(v.builtAt) })}{v.truncated ? ` · ${t("atl.truncated", { n: v.hidden })}` : ""}</p>
      {!v.nodes.length ? <div className="empty">{t("atl.empty")}</div> : mode === "map" ?
        <div className="at-stage atl-stage" data-theme="dark">
          <svg ref={svg} className="at-svg" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMinYMid meet" role="application" tabIndex={0} aria-label={t("atl.mapLabel", { n: v.nodes.length })} aria-describedby="atl-help" onKeyDown={onKey}
            data-nodes={v.nodes.length} data-edges={v.edges.length}
            onClick={(e) => { const k = (e.target as Element).closest("[data-aid]"); const id = k?.getAttribute("data-aid"); if (id) pick(id); else setSel(""); }}>
            <g ref={world}>
              {!scope.focus && !scope.project && <g aria-hidden="true">{LAYERS.filter((l) => !layers.length || layers.includes(l)).map((l) => <text key={l} className="at-sectorl" x={ANCHOR[l].x} y={ANCHOR[l].y < CY ? 28 + (ANCHOR[l].y < CY * 0.5 ? 0 : 0) : H - 16} textAnchor="middle" opacity={0.7}>{t(`atl.l.${l}`)}</text>)}</g>}
              <g>{v.edges.map((e) => { const a = pos.get(e.from), b = pos.get(e.to); if (!a || !b) return null; const on = !!sel && (e.from === sel || e.to === sel);
                const mx = (a.x + b.x) / 2 + (b.y - a.y) * 0.08, my = (a.y + b.y) / 2 - (b.x - a.x) * 0.08;
                return <path key={e.id} className={`al al--${e.evidence}${e.stale ? " is-stale" : ""}${sel && !on ? " is-dim" : ""}${on ? " is-on" : ""}`} d={`M${a.x.toFixed(1)} ${a.y.toFixed(1)} Q${mx.toFixed(1)} ${my.toFixed(1)} ${b.x.toFixed(1)} ${b.y.toFixed(1)}`} />; })}</g>
              <g>{v.nodes.map((n) => { const p = pos.get(n.id); if (!p) return null; const r = RADIUS(n.kind);
                return <g key={n.id} className={`at-node at-${n.kind} atl-st--${n.state}${off(n.state) ? " is-off" : ""}${lit(n.id) ? "" : " is-dim"}${n.id === sel ? " is-sel" : ""}`} data-aid={n.id} data-kind={n.kind} data-nopan>
                  <title>{`${label(n)} · ${t(`atl.k.${n.kind}`)} · ${t(`atl.s.${n.state}`)}`}</title>
                  <circle cx={p.x} cy={p.y} r={r} /><use href={`#i-${ICON[n.kind]}`} x={p.x - r * 0.55} y={p.y - r * 0.55} width={r * 1.1} height={r * 1.1} className="at-ico" />
                  {n.state === "live" && n.kind !== "computer" && <circle className="atl-live" cx={p.x + r * 0.75} cy={p.y - r * 0.75} r={2.6} />}</g>; })}</g>
              <g>{labels.map(({ n, x, y }) => <text key={n.id} className="at-label atl-label" x={x} y={y} textAnchor="middle">{label(n).slice(0, 34)}</text>)}</g>
            </g>
          </svg>
          <div className="kn-ctl glassbar">
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("atl.zoomOut")} title={t("atl.zoomOut")} onClick={() => pz.current?.zoom(0.8)}><Icon id="minus" /></button>
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("atl.zoomIn")} title={t("atl.zoomIn")} onClick={() => pz.current?.zoom(1.25)}><Icon id="plus" /></button>
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("atl.reset")} title={t("atl.reset")} onClick={() => pz.current?.reset()}><Icon id="reset" /></button>
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("atl.focusSel")} title={t("atl.focusSel")} disabled={!sel} onClick={centerSel}><Icon id="eye" /></button>
          </div>
          <p className="kn-help" id="atl-help">{t("atl.help")}</p>
          <Panel sel={sel} node={selNode} det={det} err={detErr} byId={byId} onPick={pick} onExplore={explore} onClear={() => setSel("")} />
        </div>
        : <ListView v={v} sel={sel} onPick={pick}>{sel && <div className="at-list-detail"><Panel sel={sel} node={selNode} det={det} err={detErr} byId={byId} onPick={pick} onExplore={explore} onClear={() => setSel("")} /></div>}</ListView>}
    </>}
  </div>;
}

function Panel({ sel, node, det, err, byId, onPick, onExplore, onClear }: { sel: string; node: N | undefined; det: D | null; err: string | null; byId: Map<string, N>; onPick: (id: string) => void; onExplore: (id: string) => void; onClear: () => void }) {
  if (!sel || !node) return <aside className="sheet at-panel atl-panel"><p className="overline">{t("atl.source")}</p><h2>{t("atl.pick")}</h2><p className="sheet__spec">{t("atl.pickD")}</p></aside>;
  if (node.kind === "group") return <aside className="sheet at-panel atl-panel" aria-labelledby="atl-ph"><p className="overline">{t("atl.k.group")}</p><h2 id="atl-ph">{label(node)}</h2>
    <p className="sheet__spec">{t("atl.groupD", { n: node.count ?? 0, kind: t(`atl.k.${node.name}`) })}</p>
    <div className="sheet__acts"><button type="button" className="btn btn--sm btn--ghost" onClick={onClear}>{t("atl.clear")}</button></div></aside>;
  const n = det?.node ?? node; const h = nodeHref(n);
  const nbs = new Map([...(det?.neighbors ?? []).map((x) => [x.id, x] as const), ...byId]);
  return <aside className="sheet at-panel atl-panel" aria-labelledby="atl-ph" aria-live="polite">
    <p className="overline">{t(`atl.k.${n.kind}`)} · {t(`atl.m.${n.module}`)}</p><h2 id="atl-ph">{label(n)}</h2>
    <dl className="sheet__dl atl-dl">
      <div><dt>{t("atl.state")}</dt><dd><span className={`state state--${n.state === "live" ? "on" : "off"}`}>{t(`atl.s.${n.state}`)}</span></dd></div>
      <div><dt>{t("atl.observed")}</dt><dd>{when(n.observedAt)}</dd></div>
      <div><dt>{t("atl.confidence")}</dt><dd>{t(`atl.c.${n.confidence}`)}</dd></div>
      {n.facts.filter((f) => f.v).map((f) => <div key={f.k}><dt>{t(f.k)}</dt><dd>{f.v}</dd></div>)}
    </dl>
    {err ? <p className="muted" role="alert">{t(err)}</p> : !det ? <p className="muted" role="status">{t("atl.loading")}</p> : <>
      <p className="overline">{t("atl.rels", { n: det.edges.length })}</p>
      {!det.edges.length ? <p className="muted">{t("atl.noRels")}</p> : <ul className="at-rlist atl-rlist">{det.edges.slice(0, 80).map((e) => { const o = e.from === n.id ? e.to : e.from;
        return <li key={e.id}><button type="button" onClick={() => onPick(o)}>
          <span className="at-ev"><EvLine ev={e.evidence} stale={e.stale} />{t(`atl.e.${e.evidence}`)} · {t(`atl.c.${e.confidence}`)}{e.stale ? ` · ${t("atl.stale")}` : ""}</span>
          <b>{relSentence(e, n.id, nbs.get(o))}</b>
          <small>{t("atl.basis")}: {t(e.basis)} · {t(`atl.m.${e.module}`)}{e.observedAt != null ? ` · ${when(e.observedAt)}` : ""}</small></button></li>; })}</ul>}
    </>}
    <div className="sheet__acts">{h && <a className="btn btn--sm btn--primary" href={h}>{t("atl.open")}</a>}
      <button type="button" className="btn btn--sm" onClick={() => onExplore(n.id)}>{t("atl.explore")}</button>
      <button type="button" className="btn btn--sm btn--ghost" onClick={onClear}>{t("atl.clear")}</button></div>
  </aside>;
}

/** Accessible 2D alternative: the same bounded view as grouped lists (layer → kind). */
function ListView({ v, sel, onPick, children }: { v: V; sel: string; onPick: (id: string) => void; children?: React.ReactNode }) {
  const deg = new Map<string, number>(); v.edges.forEach((e) => { deg.set(e.from, (deg.get(e.from) ?? 0) + 1); deg.set(e.to, (deg.get(e.to) ?? 0) + 1); });
  return <>
    <div className="at-list atl-list">{LAYERS.map((l) => { const ns = v.nodes.filter((n) => n.layer === l); if (!ns.length) return null;
      return <section key={l} aria-labelledby={`atl-l-${l}`}><h3 id={`atl-l-${l}`} className="h-sec">{t(`atl.l.${l}`)} · {ns.length}</h3>
        <ul>{ns.map((n) => <li key={n.id}><button type="button" aria-pressed={n.id === sel} className={off(n.state) ? "is-off" : ""} onClick={() => onPick(n.id)}>
          <b>{label(n)}</b><span>{t(`atl.k.${n.kind}`)} · {t(`atl.s.${n.state}`)} · {t("atl.rels", { n: deg.get(n.id) ?? 0 })}</span></button></li>)}</ul></section>; })}</div>
    {children}
  </>;
}
