// Input hygiene for values that end up in HTML attributes, CSS selectors or links (Phase 03S).
// Pure module (no DOM, no imports) so it is unit-tested with `node --test`.
// Text content is still escaped at the sink with esc() (core/dom.ts); these checks narrow what may reach it.

/** Strict identifier token: ids, enum values and keys that are placed in attributes or selectors. */
export const SAFE_ID = /^[A-Za-z0-9][A-Za-z0-9._:-]{0,95}$/;
export const isSafeId = (v: unknown): v is string => typeof v === "string" && SAFE_ID.test(v);

/** Numbers placed in attributes (style, SVG path): anything non-finite becomes the fallback, never text. */
export const num = (v: unknown, fallback = 0): number => { const n = Number(v); return Number.isFinite(n) ? n : fallback; };

/** Enum values read back from the DOM or storage: only a listed value passes, anything else → fallback. */
export const oneOf = <T extends string>(v: unknown, allowed: readonly T[], fallback: T): T => ((allowed as readonly unknown[]).includes(v) ? (v as T) : fallback);

/**
 * Only in-app hash routes ("#/…") may become an href; with `external`, an absolute https: URL as well.
 * Everything else (javascript:, data:, file:, vbscript:, http:, protocol-relative, relative paths) → null.
 */
export function safeHref(u: unknown, opts: { external?: boolean } = {}): string | null {
  if (typeof u !== "string") return null;
  const s = u.trim();
  if (/^#\/[^\s"'<>`\\]*$/.test(s)) return s;
  if (opts.external) {
    try {
      const x = new URL(s);
      if (x.protocol === "https:" && !x.username && !x.password) return x.href;
    } catch { /* not an absolute URL */ }
  }
  return null;
}

const clip = (v: unknown, max: number, fallback = ""): string => (typeof v === "string" ? v.slice(0, max) : fallback);
const finite = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);
const isObj = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

interface NodeIn { id: string; spec: string; x: number; y: number; params: Record<string, string | number> }
interface DefIn { id: string; name: string; desc: string; template?: string; nodes: NodeIn[]; edges: { id: string; from: string; to: string }[]; enabled: boolean; updated: number }

/**
 * Saved automation definitions (local storage) are re-validated on load. A definition is dropped when its id is not a
 * safe token or a node uses an unknown spec; node/edge ids must be safe tokens, edges must reference existing nodes,
 * strings are clipped, parameter values are limited to strings and finite numbers.
 */
export function sanitizeAutomationDefs(raw: unknown, specIds: readonly string[], templateIds: readonly string[]): DefIn[] {
  if (!Array.isArray(raw)) return [];
  const out: DefIn[] = [];
  for (const d of raw.slice(0, 200)) {
    if (!isObj(d) || !isSafeId(d.id) || !Array.isArray(d.nodes) || !Array.isArray(d.edges)) continue;
    const nodes: NodeIn[] = [];
    let ok = true;
    for (const n of d.nodes.slice(0, 200)) {
      if (!isObj(n) || !isSafeId(n.id) || typeof n.spec !== "string" || !specIds.includes(n.spec) || !finite(n.x) || !finite(n.y)) { ok = false; break; }
      const params: Record<string, string | number> = {};
      if (isObj(n.params)) for (const [k, v] of Object.entries(n.params)) {
        if (!isSafeId(k)) continue;
        if (typeof v === "string") params[k] = v.slice(0, 80);
        else if (finite(v)) params[k] = v;
      }
      nodes.push({ id: n.id, spec: n.spec, x: n.x, y: n.y, params });
    }
    if (!ok) continue;
    const ids = new Set(nodes.map((n) => n.id));
    const edges = d.edges.filter((e): e is { id: string; from: string; to: string } =>
      isObj(e) && isSafeId(e.id) && isSafeId(e.from) && isSafeId(e.to) && ids.has(e.from) && ids.has(e.to))
      .map((e) => ({ id: e.id, from: e.from, to: e.to }));
    out.push({
      id: d.id, name: clip(d.name, 120), desc: clip(d.desc, 500),
      template: typeof d.template === "string" && templateIds.includes(d.template) ? d.template : undefined,
      nodes, edges, enabled: d.enabled === true, updated: finite(d.updated) ? d.updated : 0,
    });
  }
  return out;
}
