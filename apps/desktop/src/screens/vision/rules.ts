// Pure rules of the Vision Studio (unit-tested; no DOM, no IPC).
export interface Pt { x: number; y: number }
export interface Box { x: number; y: number; w: number; h: number }

export const VIEWS = ["capture", "image", "text", "ask", "code", "ui", "translate", "history", "settings", "privacy"] as const;
export type View = (typeof VIEWS)[number];

/** What the user asked for (Assistant, voice) → the page that continues after a picture exists. */
export const TASKS: Record<string, View> = { explain: "ask", summary: "ask", region: "ask", error: "code", ui: "ui", translate: "translate", ocr: "text" };
/** The analysis preselected for such a request. */
export const TASK_KIND: Record<string, string> = { explain: "explain", summary: "summary", region: "explain", error: "error", ui: "ui", translate: "translate" };

/** Rectangle between two corners, whole pixels, inside the image. null = too small to mean anything. */
export function boxOf(a: Pt, b: Pt, w: number, h: number, min = 3): Box | null {
  const c = (v: number, m: number) => Math.round(Math.min(Math.max(v, 0), m));
  const x = c(Math.min(a.x, b.x), w); const y = c(Math.min(a.y, b.y), h);
  const r = { x, y, w: c(Math.max(a.x, b.x), w) - x, h: c(Math.max(a.y, b.y), h) - y };
  return r.w >= min && r.h >= min ? r : null;
}
/** Grows a recognised rectangle a little, so that a mask also covers the edges of the letters. */
export function pad(r: Box, w: number, h: number, by = 3): Box {
  const x = Math.max(0, r.x - by); const y = Math.max(0, r.y - by);
  return { x, y, w: Math.min(w, r.x + r.w + by) - x, h: Math.min(h, r.y + r.h + by) - y };
}
export const ZOOMS = [0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4];
export function zoomStep(z: number, dir: 1 | -1): number {
  return dir > 0 ? ZOOMS.find((v) => v > z + 0.001) ?? ZOOMS[ZOOMS.length - 1] : [...ZOOMS].reverse().find((v) => v < z - 0.001) ?? ZOOMS[0];
}
/** Lines grouped into blocks, in the order Rust put them. */
export function blocks<T extends { block: number }>(lines: T[]): T[][] {
  const out: T[][] = [];
  for (const l of lines) { const last = out[out.length - 1]; if (last && last[0].block === l.block) last.push(l); else out.push([l]); }
  return out;
}
/** Case-insensitive search that treats Turkish i/ı the way a user expects: both spellings match. */
const fold = (s: string) => s.toLocaleLowerCase("tr").replace(/ı/g, "i").normalize("NFC");
export const matches = (text: string, q: string) => !!q.trim() && fold(text).includes(fold(q.trim()));
/** The part of an answer that fits a field with a limit, cut at a character, not inside one. */
export const cut = (s: string, n: number) => { const c = [...s]; return c.length > n ? `${c.slice(0, n - 1).join("")}…` : s; };
