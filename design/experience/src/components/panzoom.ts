// Pan & zoom for SVG graph views: wheel zoom at the pointer, drag to pan, programmatic zoom/reset.
// Pure transform on one <g>; no animation loop (reduced-motion safe by construction).
export interface PanZoom { zoom(f: number): void; reset(): void; center(x: number, y: number): void; destroy(): void; scale(): number }
export function panzoom(svg: SVGSVGElement, g: SVGGElement, opts: { min?: number; max?: number; onChange?: () => void } = {}): PanZoom {
  const min = opts.min ?? 0.4, max = opts.max ?? 3.5;
  let k = 1, x = 0, y = 0; let drag: { px: number; py: number; x: number; y: number; moved: boolean } | null = null;
  const vb = () => svg.viewBox.baseVal;
  const apply = () => { g.setAttribute("transform", `translate(${x} ${y}) scale(${k})`); svg.dataset.zoom = k.toFixed(2); opts.onChange?.(); };
  const toSvg = (cx: number, cy: number) => { const r = svg.getBoundingClientRect(); return { sx: vb().x + ((cx - r.left) / r.width) * vb().width, sy: vb().y + ((cy - r.top) / r.height) * vb().height }; };
  const zoomAt = (f: number, sx: number, sy: number) => { const nk = Math.min(max, Math.max(min, k * f)); x = sx - ((sx - x) * nk) / k; y = sy - ((sy - y) * nk) / k; k = nk; apply(); };
  const onWheel = (e: WheelEvent) => { e.preventDefault(); const { sx, sy } = toSvg(e.clientX, e.clientY); zoomAt(e.deltaY < 0 ? 1.15 : 1 / 1.15, sx, sy); };
  const onDown = (e: PointerEvent) => { if (e.button !== 0 || (e.target as Element).closest("[data-nopan]")) return; drag = { px: e.clientX, py: e.clientY, x, y, moved: false }; };
  const onMove = (e: PointerEvent) => {
    if (!drag) return; const r = svg.getBoundingClientRect(); const s = vb().width / r.width;
    const dx = (e.clientX - drag.px) * s, dy = (e.clientY - drag.py) * s; if (Math.hypot(dx, dy) > 3) { drag.moved = true; svg.classList.add("is-panning"); }
    if (drag.moved) { x = drag.x + dx; y = drag.y + dy; apply(); }
  };
  const onUp = (e: PointerEvent) => { if (drag?.moved) { e.preventDefault(); const stop = (c: Event) => c.stopPropagation(); svg.addEventListener("click", stop, true); setTimeout(() => svg.removeEventListener("click", stop, true), 0); /* swallow only the click that ends this drag */ } drag = null; svg.classList.remove("is-panning"); };
  svg.addEventListener("wheel", onWheel, { passive: false }); svg.addEventListener("pointerdown", onDown); window.addEventListener("pointermove", onMove); window.addEventListener("pointerup", onUp);
  apply();
  return {
    zoom(f) { zoomAt(f, vb().x + vb().width / 2, vb().y + vb().height / 2); },
    reset() { k = 1; x = 0; y = 0; apply(); },
    center(px, py) { x = vb().x + vb().width / 2 - px * k; y = vb().y + vb().height / 2 - py * k; apply(); },
    scale: () => k,
    destroy() { svg.removeEventListener("wheel", onWheel); svg.removeEventListener("pointerdown", onDown); window.removeEventListener("pointermove", onMove); window.removeEventListener("pointerup", onUp); },
  };
}
