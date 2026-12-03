// Helpers shared by the live Knowledge views: the state hook, node/type glyphs (identity by shape, never colour
// alone), highlighted snippet segments (plain text + <mark>, never HTML) and small labels.
import { useEffect, useState } from "react";
import type { DocKind, DocState, GraphNodeKind, Seg } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { store } from "../../core/store";
import { onKnowledge, knowledgeState } from "../../knowledge/live";
import { onProjects, projectsState } from "../../projects/live";

export function useKnowledge() {
  const [, set] = useState(0);
  useEffect(() => onKnowledge(() => set((x) => x + 1)), []);
  useEffect(() => onProjects(() => set((x) => x + 1)), []);
  useEffect(() => { const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) set((x) => x + 1); }); return () => { off(); }; }, []);
  return knowledgeState();
}

export const projectName = (id: string | null | undefined) => (id ? projectsState().projects.find((p) => p.id === id)?.name ?? id : null);
export const projectList = () => projectsState().projects.map((p) => ({ id: p.id, name: p.name }));

/** Shape per graph node kind (same silhouettes as the approved Knowledge Universe). */
export function shapePath(kind: GraphNodeKind, r: number) {
  switch (kind) {
    case "project": return <rect x={-r} y={-r} width={2 * r} height={2 * r} rx={r * 0.35} />;
    case "document": return <path d={`M${-r * 0.75} ${-r}h${r * 1.05}l${r * 0.45} ${r * 0.45}v${r * 1.55}h${-r * 1.5}Z`} />;
    case "note": return <circle r={r * 0.9} />;
    case "adr": return <path d={`M${-r} ${-r * 0.5}L0 ${-r}L${r} ${-r * 0.5}V${r * 0.5}L0 ${r}L${-r} ${r * 0.5}Z`} />;
    case "tag": return <><circle r={r} className="ring" /><circle r={r * 0.38} /></>;
    case "source": return <path d={`M0 ${-r}L${r * 0.95} ${r * 0.75}H${-r * 0.95}Z`} />;
  }
}
export function Glyph({ kind }: { kind: GraphNodeKind }) {
  return <svg viewBox="-14 -14 28 28" className="kn-glyph" aria-hidden="true">{shapePath(kind, 9)}</svg>;
}
export const docGlyph = (k: DocKind | null | undefined): GraphNodeKind => (k ? "document" : "note");

export function Segs({ segs }: { segs: Seg[] }) {
  return <>{segs.map((s, i) => (s.hit ? <mark key={i}>{s.text}</mark> : <span key={i}>{s.text}</span>))}</>;
}

const BAD: DocState[] = ["corrupt", "failed", "timeout", "denied"];
const WARN: DocState[] = ["sensitive", "passwordProtected", "tooLarge", "cloudOnly", "missing", "noText"];
export function StateTag({ s }: { s: DocState }) {
  const tone = s === "indexed" ? "ok" : BAD.includes(s) ? "bad" : WARN.includes(s) ? "warn" : "muted";
  return <span className={`kl-state kl-state--${tone}`}>{t(`kl.ds.${s}`)}</span>;
}
export const kindLabel = (k: DocKind) => t(`kl.dk.${k}`);
