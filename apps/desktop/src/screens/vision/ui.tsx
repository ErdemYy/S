// Shared pieces of the Vision Studio: messages, one read when a view opens, and the picture with its edits.
import { useCallback, useEffect, useRef, useState, type PointerEvent as RP, type ReactNode } from "react";
import { commands, type VisEdit, type VisImage, type VisRect, type VisStatus_Serialize as Status } from "../../ipc/bindings";
import { hasKey, t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { setVis } from "../../core/vision";
import { boxOf, zoomStep, type Pt } from "./rules";

export function err(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return k && hasKey(k) ? t(k) : t("vis.err.generic");
}
/** Runs one command; a failure is said once. */
export async function act<T>(p: Promise<T>): Promise<T | null> { try { return await p; } catch (e) { toast(err(e)); return null; } }
export async function change(p: Promise<Status>) { const s = await act(p); if (s) setVis(s); return !!s; }
export async function copy(s: string) { try { await navigator.clipboard.writeText(s); toast(t("vis.copied")); } catch { toast(t("vis.err.copy")); } }

/** One read when the view opens and on request. */
export function useOnce<T>(f: () => Promise<T>, key = ""): { data: T | null; err: string | null; reload: () => void } {
  const [s, set] = useState<{ data: T | null; err: string | null }>({ data: null, err: null }); const seq = useRef(0); const fn = useRef(f); fn.current = f;
  const reload = useCallback(() => { const my = ++seq.current; fn.current().then((data) => { if (my === seq.current) set({ data, err: null }); }, (e) => { if (my === seq.current) set({ data: null, err: err(e) }); }); }, []);
  useEffect(() => { reload(); return () => { seq.current++; }; }, [reload, key]);
  return { ...s, reload };
}
export const Note = ({ children, warn }: { children: ReactNode; warn?: boolean }) => <p className={warn ? "dv-warn" : "uni-note vs-note"}>{children}</p>;

/** The base picture of the current image. Asked for once per image; dropped when the view closes. */
export function usePicture(id: string | undefined) {
  const [p, set] = useState<{ id: string; url: string } | null>(null);
  useEffect(() => {
    if (!id) return; let on = true;
    commands.visionGetView(id).then((url) => { if (on) set({ id, url }); }, (e) => { if (on) toast(err(e)); });
    return () => { on = false; set(null); };
  }, [id]);
  return p && p.id === id ? p.url : null;
}

export type Tool = "hand" | "crop" | "redact" | "box" | "highlight" | "arrow" | "text";
const cropOf = (edits: VisEdit[]): VisRect | null => { let c: VisRect | null = null; for (const e of edits) if (e.kind === "crop") c = e.rect; return c; };

function Mark({ e, u }: { e: VisEdit; u: number }) {
  switch (e.kind) {
    case "redact": return <rect className="vs-m-redact" x={e.rect.x} y={e.rect.y} width={e.rect.w} height={e.rect.h} />;
    case "box": return <rect className="vs-m-box" x={e.rect.x} y={e.rect.y} width={e.rect.w} height={e.rect.h} strokeWidth={u * 3} />;
    case "highlight": return <rect className="vs-m-high" x={e.rect.x} y={e.rect.y} width={e.rect.w} height={e.rect.h} />;
    case "arrow": {
      const a = Math.atan2(e.to.y - e.from.y, e.to.x - e.from.x); const l = u * 16; const p = (d: number) => `${e.to.x - l * Math.cos(a + d)},${e.to.y - l * Math.sin(a + d)}`;
      return <g className="vs-m-box" strokeWidth={u * 3}><line x1={e.from.x} y1={e.from.y} x2={e.to.x} y2={e.to.y} /><polyline points={`${p(0.5)} ${e.to.x},${e.to.y} ${p(-0.5)}`} /></g>;
    }
    case "text": return <text className="vs-m-text" x={e.at.x} y={e.at.y} dominantBaseline="hanging" fontSize={u * 20}>{e.text}</text>;
    default: return null;
  }
}

/** The picture with its edits drawn over it. The edits here are a sketch: Rust renders the real result, which
 *  "Show the exact image" displays. Drawing needs a tool; without one the picture can only be moved. */
export function Stage({ image, url, tool = "hand", lit = [], onEdit, onText }: {
  image: VisImage; url: string | null; tool?: Tool; lit?: VisRect[]; onEdit?: (e: VisEdit) => void; onText?: (at: Pt) => void;
}) {
  const box = useRef<HTMLDivElement>(null); const svg = useRef<SVGSVGElement>(null);
  const [zoom, setZoom] = useState<number | null>(null); const [fit, setFit] = useState(1); const [drag, setDrag] = useState<{ a: Pt; b: Pt } | null>(null);
  const pan = useRef<{ x: number; y: number; l: number; t: number } | null>(null);
  const { w, h } = image; const z = zoom ?? fit; const u = Math.max(1, Math.max(w, h) / 1400);
  useEffect(() => {
    const el = box.current; if (!el) return;
    const on = () => setFit(Math.min(1, Math.max(0.05, (el.clientWidth - 2) / w), Math.max(0.05, (el.clientHeight - 2) / h)));
    on(); const ro = new ResizeObserver(on); ro.observe(el); return () => ro.disconnect();
  }, [w, h]);
  const at = (e: RP): Pt => { const r = svg.current!.getBoundingClientRect(); return { x: ((e.clientX - r.left) / r.width) * w, y: ((e.clientY - r.top) / r.height) * h }; };
  const clamp = (p: Pt): Pt => ({ x: Math.round(Math.min(Math.max(p.x, 0), w - 1)), y: Math.round(Math.min(Math.max(p.y, 0), h - 1)) });
  const down = (e: RP) => {
    if (e.button !== 0) return; e.currentTarget.setPointerCapture(e.pointerId);
    if (tool === "hand") { const b = box.current!; pan.current = { x: e.clientX, y: e.clientY, l: b.scrollLeft, t: b.scrollTop }; return; }
    if (tool === "text") { onText?.(clamp(at(e))); return; }
    const p = at(e); setDrag({ a: p, b: p });
  };
  const move = (e: RP) => {
    const p = pan.current; if (p) { box.current!.scrollLeft = p.l - (e.clientX - p.x); box.current!.scrollTop = p.t - (e.clientY - p.y); return; }
    if (drag) setDrag({ a: drag.a, b: at(e) });
  };
  const up = () => {
    pan.current = null; if (!drag) return; setDrag(null);
    if (tool === "arrow") { const a = clamp(drag.a); const b = clamp(drag.b); if (Math.hypot(a.x - b.x, a.y - b.y) >= 8) onEdit?.({ kind: "arrow", from: a, to: b }); return; }
    const r = boxOf(drag.a, drag.b, w, h); if (r && tool !== "hand" && tool !== "text") onEdit?.({ kind: tool, rect: r });
  };
  const crop = cropOf(image.edits); const live = drag && boxOf(drag.a, drag.b, w, h, 1);
  return <div className="vs-stage">
    <div className="vs-zoom" role="group" aria-label={t("vis.zoom")}>
      <button type="button" className="btn btn--sm" aria-label={t("vis.zoomOut")} onClick={() => setZoom(zoomStep(z, -1))}>−</button>
      <button type="button" className="btn btn--sm" onClick={() => setZoom(null)} aria-pressed={zoom === null}>{t("vis.fit")}</button>
      <button type="button" className="btn btn--sm" onClick={() => setZoom(1)} aria-pressed={zoom === 1}>100%</button>
      <button type="button" className="btn btn--sm" aria-label={t("vis.zoomIn")} onClick={() => setZoom(zoomStep(z, 1))}>+</button>
      <span className="mono" aria-live="polite">{Math.round(z * 100)}%{live ? ` · ${live.w} × ${live.h}` : ""}</span></div>
    <div ref={box} className="vs-canvas" data-tool={tool} tabIndex={0} role="region" aria-label={t("vis.canvas", { w, h })}>
      <svg ref={svg} width={w * z} height={h * z} viewBox={`0 0 ${w} ${h}`} role="img" aria-label={t("vis.picture", { l: image.label })}
        onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={() => { pan.current = null; setDrag(null); }}>
        {url && <image href={url} width={w} height={h} preserveAspectRatio="none" />}
        {image.edits.filter((e) => e.kind !== "redact").map((e, i) => <Mark key={i} e={e} u={u} />)}
        {image.edits.filter((e) => e.kind === "redact").map((e, i) => <Mark key={`r${i}`} e={e} u={u} />)}
        {lit.map((r, i) => <rect key={`l${i}`} className="vs-m-lit" x={r.x} y={r.y} width={r.w} height={r.h} strokeWidth={u * 2} />)}
        {crop && <path className="vs-m-out" fillRule="evenodd" d={`M0 0H${w}V${h}H0ZM${crop.x} ${crop.y}V${crop.y + crop.h}H${crop.x + crop.w}V${crop.y}Z`} />}
        {drag && tool === "arrow" ? <Mark e={{ kind: "arrow", from: drag.a, to: drag.b }} u={u} /> : live && <rect className={`vs-m-live${tool === "redact" ? " is-redact" : ""}`} x={live.x} y={live.y} width={live.w} height={live.h} strokeWidth={u * 2} />}
      </svg></div></div>;
}
