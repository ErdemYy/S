// Compact live readouts for vanilla surfaces (Home system line, S Command subtitles, S Island warning).
// They read the shared telemetry state; Home subscribes at the "normal" rate, the others only read.
import { t, lang } from "../core/i18n";
import { esc } from "../core/dom";
import { live, subscribe } from "./telemetry";
import { show, bytes, type Lang } from "./format";
import type { Alert, Metric } from "./types";

const L = () => lang() as Lang;
function v(m: Metric | undefined, fmt?: (x: number) => string): string {
  const s = show(m, L(), Date.now(), fmt);
  if (s.text != null) return esc(s.text);
  const why = s.reason ? t(s.reason) : t(s.status === "LOADING" ? "sys.st.loading" : `sys.st.${s.status === "WARMING_UP" ? "warming" : s.status === "UNSUPPORTED" ? "unsupported" : s.status === "PERMISSION_DENIED" ? "permission" : "unavailable"}`);
  return `<span class="na" data-tip="${esc(why)}" tabindex="0">${esc(s.status === "WARMING_UP" || s.status === "LOADING" ? "…" : t("home.sys.unavailable"))}</span>`;
}

export const activeAlerts = (): Alert[] => (live().health?.alerts ?? []).filter((a) => a.active);

/** Inner HTML of the Home system line, built from live values only. */
export function homeLine(): string {
  const s = live();
  if (s.disabled) return `<b>${esc(t("home.sys.label"))}</b><span class="na">${esc(t("sys.disabled.t"))}</span>`;
  const g = s.gpu?.gpus.find((x) => x.util.value != null && x.util.value > 0) ?? s.gpu?.gpus[0];
  const c = s.disk?.volumes.find((x) => x.kind === "fixed");
  const parts = [
    `<b>${esc(t("home.sys.label"))}</b>`,
    `${esc(t("home.sys.cpu"))} ${v(s.cpu?.total)}`,
    `${esc(t("home.sys.ram"))} ${v(s.memory?.usedPct)}`,
    ...(g ? [`${esc(t("home.sys.gpu"))} ${v(g.util)}`] : []),
    // "home.sys.disk" already reads "C: free"; other system drives are named explicitly
    c && /^c:/i.test(c.root) ? `${esc(t("home.sys.disk"))} ${v(c.free, (x) => bytes(x, L(), 0))}` : `${esc(c?.root ?? t("home.sys.disk"))} ${v(c?.free, (x) => bytes(x, L(), 0))}`,
    `${esc(t("home.sys.temp"))} ${g && g.temp.value != null ? `GPU ${v(g.temp)}` : v(s.cpu?.temp)}`,
  ];
  const n = activeAlerts().length;
  if (n) parts.push(`<a href="#/system" class="sysline__alert">${esc(t("home.sys.alerts", { n }))}</a>`);
  parts.push(`<span class="proto-chip proto-chip--live" data-tip="${esc(t("sys.live.chipTip"))}" tabindex="0">${esc(t("home.sys.liveChip"))}</span>`);
  return parts.join("<span aria-hidden='true'>·</span>");
}

/** Keep `#home-sys` current. Only the line's own HTML is replaced — never the whole Home screen. */
export function mountHomeLine(root: HTMLElement): () => void {
  let last = "";
  const paint = () => { const el = root.querySelector<HTMLElement>("#home-sys"); if (!el) return; const h = homeLine(); if (h !== last) { last = h; el.innerHTML = h; } };
  paint();
  return subscribe("home", ["cpu", "memory", "gpu", "disk", "health"], "normal", (_s, ch) => { if (ch.length) paint(); });
}

/** Short live value for an S Command entry (falls back to the "live" label). */
export function cmdSub(kind: "cpu" | "ram"): string {
  const s = live();
  const m = kind === "cpu" ? s.cpu?.total : s.memory?.usedPct;
  const txt = show(m, L(), Date.now()).text;
  return txt ? `${t("cmd.live")} · ${txt}` : t("cmd.live");
}

/** S Island (prototype capsule) reads the same state: first active alert, or null. */
export function islandWarning(): { v: string; d: string } | null {
  const a = activeAlerts()[0];
  if (!a) return null;
  const th = a.threshold != null ? `%${Math.round(a.threshold)}` : "";
  return { v: t(`sys.h.rule.${a.rule}`, { th, subject: a.subject ?? "" }), d: t("cmd.live") };
}
