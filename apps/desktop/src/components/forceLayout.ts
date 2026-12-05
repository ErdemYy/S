// Shared deterministic graph layout (Phase 08 Knowledge graph engine, shared with the Phase 12 Atlas).
// Fruchterman–Reingold style from an evenly spread sunflower start. Spring pull is shared by a node's degree and each
// step is capped, so hub-and-spoke data spreads out instead of collapsing; iterations scale down with size to stay
// within a frame budget. No animation loop: computed once per data set. Pure (no DOM) → unit-testable.
export interface LayoutOpts {
  w: number; h: number;
  /** output padding: left, right, top, bottom */
  pad: [number, number, number, number];
  /** optional gravity target per node (default: the centre) — the Atlas pulls each layer toward its sector */
  anchor?: (i: number) => { x: number; y: number };
  /** gravity strength (x, y); the Knowledge graph uses 0.02 / 0.03 */
  gravity?: [number, number];
  /** nodes that stay exactly on their anchor (the Atlas centre: the computer, a focused node or project) */
  fixed?: (i: number) => boolean;
  /** true (default): stretch the result to fill the padded box. false: keep simulation coordinates (so the
   *  anchors keep their meaning, e.g. the Atlas sector labels) and only clamp into the padded box */
  fit?: boolean;
}

export function forceLayout(ids: readonly string[], links: readonly (readonly [string, string])[], o: LayoutOpts): Map<string, { x: number; y: number }> {
  const { w: W, h: H } = o; const n = ids.length; if (!n) return new Map();
  const [gx, gy] = o.gravity ?? [0.02, 0.03];
  const GA = Math.PI * (3 - Math.sqrt(5));
  const P = ids.map((_, i) => {
    const a = o.anchor?.(i);
    const r = Math.sqrt((i + 0.5) / n);
    return a ? { x: a.x + Math.cos(i * GA) * 40, y: a.y + Math.sin(i * GA) * 40, vx: 0, vy: 0 } : { x: W / 2 + Math.cos(i * GA) * r * W * 0.4, y: H / 2 + Math.sin(i * GA) * r * H * 0.4, vx: 0, vy: 0 };
  });
  const idx = new Map(ids.map((v, i) => [v, i]));
  const E = links.map(([a, b]) => [idx.get(a), idx.get(b)] as const).filter((x): x is readonly [number, number] => x[0] != null && x[1] != null && x[0] !== x[1]);
  const deg = new Array<number>(n).fill(0); for (const [a, b] of E) { deg[a]++; deg[b]++; }
  const anchors = o.anchor ? ids.map((_, i) => o.anchor!(i)) : null;
  const fixed = ids.map((_, i) => !!(anchors && o.fixed?.(i)));
  fixed.forEach((f, i) => { if (f) { P[i].x = anchors![i].x; P[i].y = anchors![i].y; } });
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
    for (let i = 0; i < n; i++) {
      if (fixed[i]) continue;
      const p = P[i]; const c = anchors ? anchors[i] : { x: W / 2, y: H / 2 };
      p.vx += (c.x - p.x) * gx; p.vy += (c.y - p.y) * gy; const m = Math.hypot(p.vx, p.vy); const s = m > maxStep ? maxStep / m : 1; p.x += p.vx * s; p.y += p.vy * s;
    }
  }
  const [pl, pr, pt, pb] = o.pad;
  if (o.fit === false) {
    const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
    return new Map(ids.map((v, i) => [v, { x: clamp(P[i].x, pl, W - pr), y: clamp(P[i].y, pt, H - pb) }]));
  }
  const xs = P.map((p) => p.x), ys = P.map((p) => p.y); const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
  const fx = (v: number) => pl + ((v - x0) / Math.max(1, x1 - x0)) * (W - pl - pr), fy = (v: number) => pt + ((v - y0) / Math.max(1, y1 - y0)) * (H - pt - pb);
  return new Map(ids.map((v, i) => [v, { x: fx(P[i].x), y: fy(P[i].y) }]));
}
