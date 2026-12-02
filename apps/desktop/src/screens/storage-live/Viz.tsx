// Treemap and sunburst of the approved File Universe, now drawn from real scan nodes. Both read the same
// `StorageNode` (children sorted by size; small ones merged into "others"), so their totals always agree.
// Names come from the user's disk: they are rendered as React text only (escaped), never as markup.
import { useState } from "react";
import type { StorageNode_Serialize as SNode } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { bytes, size, pct, GROUP, type Basis } from "../../storage/live";

type Rect = { x: number; y: number; w: number; h: number };
/** Squarified treemap (Bruls et al.); one rect per value, input order. */
export function squarify(values: number[], r: Rect): Rect[] {
  const total = values.reduce((a, b) => a + b, 0); const out: Rect[] = new Array(values.length);
  if (!total || r.w <= 0 || r.h <= 0) return values.map(() => ({ ...r, w: 0, h: 0 }));
  const idx = values.map((v, i) => [v, i] as const).filter(([v]) => v > 0).sort((a, b) => b[0] - a[0]);
  values.forEach((v, i) => { if (v <= 0) out[i] = { x: r.x, y: r.y, w: 0, h: 0 }; });
  const scale = (r.w * r.h) / total; let rect = { ...r }; let row: (readonly [number, number])[] = [];
  const worst = (rw: (readonly [number, number])[], side: number) => { const s = rw.reduce((a, [v]) => a + v * scale, 0); const mx = Math.max(...rw.map(([v]) => v * scale)), mn = Math.min(...rw.map(([v]) => v * scale)); return Math.max((side * side * mx) / (s * s), (s * s) / (side * side * mn)); };
  const layout = (rw: (readonly [number, number])[]) => {
    const s = rw.reduce((a, [v]) => a + v * scale, 0); const horiz = rect.w >= rect.h; const side = horiz ? rect.h : rect.w; const thick = s / side; let off = 0;
    rw.forEach(([v, i]) => { const len = (v * scale) / thick; out[i] = horiz ? { x: rect.x, y: rect.y + off, w: thick, h: len } : { x: rect.x + off, y: rect.y, w: len, h: thick }; off += len; });
    rect = horiz ? { x: rect.x + thick, y: rect.y, w: rect.w - thick, h: rect.h } : { x: rect.x, y: rect.y + thick, w: rect.w, h: rect.h - thick };
  };
  for (const item of idx) { const side = Math.min(rect.w, rect.h); if (!row.length || worst([...row, item], side) <= worst(row, side)) row.push(item); else { layout(row); row = [item]; } }
  if (row.length) layout(row);
  return out;
}

export function nodeName(n: SNode): string {
  if (n.kind === "otherFiles") return t("sl.otherFiles", { n: n.files });
  if (n.kind === "others") return t("sl.others");
  if (n.kind === "unscanned") return t("sl.unscanned");
  return n.name;
}
export const tileClass = (n: SNode) => (n.kind === "unscanned" ? "tm-unscanned" : `tm-${GROUP[n.category]}`);
const navigable = (n: SNode) => n.kind === "dir" && n.id != null && n.hasChildren;

export interface VizProps {
  node: SNode; basis: Basis; dim: (n: SNode) => boolean; selected: number | null;
  onZoom: (id: number) => void; onPick: (n: SNode) => void;
}

function Tip({ tip }: { tip: { n: SNode; parent: number; x: number; y: number } | null }) {
  if (!tip) return null;
  const { n } = tip; const s = size(n.sizes, "allocated"); const l = n.sizes.logical ?? 0;
  return <div className="viz-tip" role="tooltip" style={{ left: tip.x, top: tip.y }}>
    <b>{nodeName(n)}</b>
    <span>{t("sl.sizeLine", { l: bytes(l), a: n.sizes.allocated != null ? bytes(s) : t("sl.na") })}</span>
    <span>{pct(size(n.sizes, "allocated"), tip.parent)} {t("st.ofParent")}</span>
    {n.kind !== "unscanned" && <span>{t(`sl.cat.${n.category}`)}{n.artifact ? ` · ${t(`sl.art.${n.artifact}`)}` : ""}{n.protected ? ` · ${t("sl.protected")}` : ""}</span>}
    {n.denied && <span>{t("sl.deniedTip")}</span>}
    {n.kind === "unscanned" && <span>{t("sl.unscannedTip")}</span>}
  </div>;
}

function useTip() {
  const [tip, setTip] = useState<{ n: SNode; parent: number; x: number; y: number } | null>(null);
  const move = (e: React.PointerEvent, n: SNode, parent: number) => {
    const wrap = (e.currentTarget as Element).closest(".tmap-wrap, .sun-wrap")!.getBoundingClientRect();
    setTip({ n, parent, x: Math.min(wrap.width - 260, e.clientX - wrap.left + 14), y: e.clientY - wrap.top + 14 });
  };
  return { tip, move, clear: () => setTip(null) };
}

function Pill({ x, y, name, sz, maxW }: { x: number; y: number; name: string; sz: string; maxW: number }) {
  const lim = Math.floor((maxW - 14) / 6.6); const n = name.length > lim ? name.slice(0, Math.max(3, lim - 1)) + "…" : name;
  const w = Math.min(maxW, Math.max(n.length, sz.length) * 6.6 + 14);
  return <g className="tm-pill" aria-hidden="true"><rect x={x} y={y} width={w} height={34} rx={6} /><text x={x + 7} y={y + 14}>{n}</text><text className="tm-num" x={x + 7} y={y + 28}>{sz}</text></g>;
}

/** Two levels: the folder's children, each with its own children nested inside. */
export function Treemap({ node, basis, dim, selected, onZoom, onPick }: VizProps) {
  const W = 1000, H = 460; const { tip, move, clear } = useTip();
  const total = size(node.sizes, basis);
  const kids = node.children.filter((k) => size(k.sizes, basis) > 0);
  const rects = squarify(kids.map((k) => size(k.sizes, basis)), { x: 0, y: 0, w: W, h: H });
  const act = (k: SNode) => (navigable(k) ? onZoom(k.id!) : onPick(k));
  return <div className="tmap-wrap" onPointerLeave={clear}>
    <svg className="tmap" viewBox={`0 0 ${W} ${H}`} role="group" aria-label={t("st.mapLabel", { name: node.name })}>
      <defs><pattern id="hatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="8" height="8" className="hatch-bg" /><line x1="0" y1="0" x2="0" y2="8" className="hatch-ln" /></pattern></defs>
      {kids.map((k, i) => {
        const r = rects[i]; if (r.w < 1 || r.h < 1) return null;
        const big = r.w > 90 && r.h > 46; const nav = navigable(k);
        const label = `${nodeName(k)}, ${bytes(size(k.sizes, basis))}, ${pct(size(k.sizes, basis), total)}${nav ? `. ${t("st.zoomIn")}` : ""}`;
        const inner = k.children.filter((c) => size(c.sizes, basis) > 0);
        const nested = inner.length > 0 && r.w > 40 && r.h > 40;
        const ir = { x: r.x + 3, y: r.y + (big ? 26 : 3), w: r.w - 6, h: r.h - (big ? 29 : 6) };
        const rr = nested ? squarify(inner.map((c) => size(c.sizes, basis)), ir) : [];
        return <g key={`${k.kind}-${k.id ?? i}`} className={`tm-node${dim(k) ? " is-dim" : ""}`} role={nav ? "button" : "img"} tabIndex={nav ? 0 : undefined} aria-label={label} data-node={k.id ?? undefined}
          onClick={() => act(k)} onKeyDown={(e) => { if (nav && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); onZoom(k.id!); } }}
          onPointerMove={(e) => move(e, k, total)}>
          {nested ? <>
            <rect className="tm-frame" x={r.x} y={r.y} width={r.w} height={r.h} />
            {inner.map((c, j) => { const q = rr[j]; if (q.w < 1 || q.h < 1) return null;
              return <g key={`${c.kind}-${c.id ?? j}`} onPointerMove={(e) => { e.stopPropagation(); move(e, c, size(k.sizes, basis)); }}>
                <rect className={`tm-cell ${tileClass(c)}${dim(c) ? " is-dim" : ""}${selected != null && c.id === selected ? " is-picked" : ""}${c.denied ? " tm-denied" : ""}`} x={q.x + 1} y={q.y + 1} width={Math.max(0, q.w - 2)} height={Math.max(0, q.h - 2)} rx={3} />
                {q.w > 80 && q.h > 30 && <Pill x={q.x + 5} y={q.y + 5} name={nodeName(c)} sz={bytes(size(c.sizes, basis))} maxW={q.w - 10} />}
              </g>; })}
          </> : <rect className={`tm-cell ${tileClass(k)}${selected != null && k.id === selected ? " is-picked" : ""}${k.denied ? " tm-denied" : ""}`} x={r.x + 1} y={r.y + 1} width={Math.max(0, r.w - 2)} height={Math.max(0, r.h - 2)} rx={4} />}
          {big && <text className="tm-label" x={r.x + 9} y={r.y + 18}>{nodeName(k)} <tspan className="tm-num">{bytes(size(k.sizes, basis))} · {pct(size(k.sizes, basis), total)}</tspan></text>}
        </g>;
      })}
    </svg>
    <Tip tip={tip} />
  </div>;
}

/** Three rings from the current folder. */
export function Sunburst({ node, basis, dim, selected, onZoom, onUp, side }: VizProps & { onUp: (() => void) | null; side: React.ReactNode }) {
  const S = 520, C = S / 2, R0 = 70, RW = 58; const { tip, move, clear } = useTip();
  const arc = (a0: number, a1: number, r0: number, r1: number) => { const large = a1 - a0 > Math.PI ? 1 : 0; const p = (a: number, r: number) => `${C + r * Math.sin(a)} ${C - r * Math.cos(a)}`;
    return `M${p(a0, r1)} A${r1} ${r1} 0 ${large} 1 ${p(a1, r1)} L${p(a1, r0)} A${r0} ${r0} 0 ${large} 0 ${p(a0, r0)}Z`; };
  const paths: React.ReactNode[] = [];
  const walk = (n: SNode, a0: number, a1: number, depth: number) => {
    const tot = size(n.sizes, basis); if (!n.children.length || depth > 3 || tot <= 0) return; let a = a0;
    n.children.filter((c) => size(c.sizes, basis) > 0).forEach((c, i) => {
      const span = ((a1 - a0) * size(c.sizes, basis)) / tot; const pad = span > 0.02 ? 0.004 : 0;
      const nav = depth === 1 && navigable(c);
      if (span > 0.003) paths.push(<path key={`${depth}-${c.id ?? `x${i}`}-${a.toFixed(4)}`} className={`sb-arc ${tileClass(c)}${dim(c) ? " is-dim" : ""}${selected != null && c.id === selected ? " is-picked" : ""}`}
        d={arc(a + pad, a + span - pad, R0 + (depth - 1) * RW + 2, R0 + depth * RW)} role={nav ? "button" : undefined} tabIndex={nav ? 0 : undefined}
        aria-label={nav ? `${nodeName(c)}, ${bytes(size(c.sizes, basis))}. ${t("st.zoomIn")}` : undefined}
        onClick={() => { if (navigable(c)) onZoom(c.id!); }} onKeyDown={(e) => { if (nav && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); onZoom(c.id!); } }}
        onPointerMove={(e) => move(e, c, tot)} />);
      walk(c, a, a + span, depth + 1); a += span;
    });
  };
  walk(node, 0, Math.PI * 2, 1);
  const nm = node.name.length > 16 ? node.name.slice(0, 15) + "…" : node.name;
  return <div className="sun-wrap" onPointerLeave={clear}>
    <svg className="sun" viewBox={`0 0 ${S} ${S}`} role="group" aria-label={t("st.ringsLabel", { name: node.name })}>
      {paths}
      <g className="sb-center" role={onUp ? "button" : undefined} tabIndex={onUp ? 0 : undefined} aria-label={onUp ? t("st.up") : undefined}
        onClick={() => onUp?.()} onKeyDown={(e) => { if (onUp && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); onUp(); } }}>
        <circle cx={C} cy={C} r={R0 - 4} /><text x={C} y={C - 4} textAnchor="middle" className="sb-name">{nm}</text><text x={C} y={C + 16} textAnchor="middle" className="sb-size">{bytes(size(node.sizes, basis))}</text>
      </g>
    </svg>
    <Tip tip={tip} />
    <div className="sun-side">{side}</div>
  </div>;
}

export function ChildList({ node, basis, dim, onZoom, onPick }: Omit<VizProps, "selected">) {
  const tot = size(node.sizes, basis);
  return <ol className="clist">{node.children.map((k, i) => <li key={`${k.kind}-${k.id ?? i}`}>
    <button type="button" className={dim(k) ? "is-dim" : ""} onClick={() => (navigable(k) ? onZoom(k.id!) : onPick(k))}>
      <span className={`sw sw--${k.kind === "unscanned" ? "system" : GROUP[k.category]}`} aria-hidden="true" />
      <span className="clist__n">{nodeName(k)}</span><span className="num">{bytes(size(k.sizes, basis))}</span><span className="clist__p num">{pct(size(k.sizes, basis), tot)}</span>
    </button></li>)}</ol>;
}
