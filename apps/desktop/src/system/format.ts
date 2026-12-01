// Pure formatting of measured values (unit-tested with node --test; no DOM, no i18n import).
// ADR-0007: a metric without a value is rendered as its status, never as 0.
import type { Metric, MetricStatus, Unit } from "./types.ts";

export type Lang = "tr" | "en";
const loc = (l: Lang) => (l === "tr" ? "tr-TR" : "en-GB");
export const numFmt = (n: number, l: Lang, d = 0) => n.toLocaleString(loc(l), { minimumFractionDigits: d, maximumFractionDigits: d });

/** Binary units (Task Manager also uses 1024-based "GB"). */
export function bytes(n: number, l: Lang, d?: number): string {
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0; let v = Math.abs(n);
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  const digits = d ?? (i === 0 ? 0 : v >= 100 ? 0 : 1);
  return `${numFmt(Math.sign(n) * v, l, digits)} ${u[i]}`;
}
/** Throughput in bytes/s shown as B/s, KB/s … */
export function rate(n: number, l: Lang): string { return `${bytes(n, l)}/s`; }
/** Link speed (bits/s, decimal like Windows: 866,7 Mb/s, 1 Gb/s). */
export function bits(n: number, l: Lang): string {
  const u = ["b/s", "Kb/s", "Mb/s", "Gb/s"]; let i = 0; let v = n;
  while (v >= 1000 && i < u.length - 1) { v /= 1000; i++; }
  return `${numFmt(v, l, Number.isInteger(v) ? 0 : 1)} ${u[i]}`;
}
export function pct(n: number, l: Lang, d = 0): string { return l === "tr" ? `%${numFmt(n, l, d)}` : `${numFmt(n, l, d)}%`; }
export function mhz(n: number, l: Lang): string { return n >= 1000 ? `${numFmt(n / 1000, l, 2)} GHz` : `${numFmt(n, l)} MHz`; }
export function duration(sec: number, l: Lang): string {
  const d = Math.floor(sec / 86400), h = Math.floor((sec % 86400) / 3600), m = Math.floor((sec % 3600) / 60);
  const [dd, hh, mm] = l === "tr" ? ["g", "sa", "dk"] : ["d", "h", "m"];
  return d > 0 ? `${d} ${dd} ${h} ${hh}` : h > 0 ? `${h} ${hh} ${m} ${mm}` : `${m} ${mm}`;
}

export function byUnit(v: number, unit: Unit, l: Lang): string {
  switch (unit) {
    case "percent": return pct(v, l, v < 10 && v > 0 ? 1 : 0);
    case "bytes": return bytes(v, l);
    case "bytesPerSec": return rate(v, l);
    case "bitsPerSec": return bits(v, l);
    case "mhz": return mhz(v, l);
    case "celsius": return `${numFmt(v, l)} °C`;
    case "watts": return `${numFmt(v, l, v < 10 ? 1 : 0)} W`;
    case "milliseconds": return `${numFmt(v, l, v < 10 ? 1 : 0)} ms`;
    case "seconds": return duration(v, l);
    case "count": return numFmt(v, l);
  }
}

/** Status keys → i18n keys (`sys.st.*`). */
export const STATUS_KEY: Record<MetricStatus, string> = {
  AVAILABLE: "sys.st.available", WARMING_UP: "sys.st.warming", STALE: "sys.st.stale", UNSUPPORTED: "sys.st.unsupported",
  PERMISSION_DENIED: "sys.st.permission", UNAVAILABLE: "sys.st.unavailable", ERROR: "sys.st.error",
};

/**
 * The status the UI must show *now*: the frontend also marks a value stale when no fresh frame arrived for
 * 3 intervals (+2 s), e.g. while the window was minimised or the sampler is paused.
 */
export function effectiveStatus(m: Metric | undefined, now: number): MetricStatus | "LOADING" {
  if (!m) return "LOADING";
  if (m.status === "AVAILABLE" && m.at && m.intervalMs > 0 && now - m.at > m.intervalMs * 3 + 2000) return "STALE";
  return m.status;
}

export interface Shown { text: string | null; status: MetricStatus | "LOADING"; reason: string | null }
/** Text for a metric, or null + status when there is no number to show. A real 0 stays "0". */
export function show(m: Metric | undefined, l: Lang, now: number, fmt?: (v: number) => string): Shown {
  const status = effectiveStatus(m, now);
  if (!m || m.value == null || (status !== "AVAILABLE" && status !== "STALE")) return { text: null, status, reason: m?.reason ?? null };
  return { text: fmt ? fmt(m.value) : byUnit(m.value, m.unit, l), status, reason: status === "STALE" ? m.reason ?? "sys.reason.stale" : null };
}

/** Fraction 0..1 for meters, or null (meters never show a value S does not have). */
export function ratio(used: Metric | undefined, total: Metric | undefined): number | null {
  if (!used || !total || used.value == null || total.value == null || total.value <= 0) return null;
  return Math.max(0, Math.min(1, used.value / total.value));
}

export function ago(ms: number, now: number, l: Lang): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 2) return l === "tr" ? "şimdi" : "now";
  if (s < 60) return l === "tr" ? `${s} sn önce` : `${s}s ago`;
  const m = Math.round(s / 60);
  return l === "tr" ? `${m} dk önce` : `${m} min ago`;
}
