// Shared React pieces of the live System screen. Values render through <Val>, which never prints a number
// S did not measure (ADR-0007): warming-up, stale, unsupported, permission and unavailable states are explicit.
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { t, lang } from "../../core/i18n";
import { subscribe, live } from "../../system/telemetry";
import { show, ratio, ago, STATUS_KEY, byUnit, numFmt, type Lang } from "../../system/format";
import type { Client, LiveState, Metric, Rate, Topic } from "../../system/types";
import type { HistoryPoint } from "../../ipc/bindings";

export const L = (): Lang => lang() as Lang;

/** Subscribe this component to topics; re-render only when one of them changes. Cleans up on unmount. */
export function useTopics(client: Client, topics: Topic[], rate: Rate): LiveState {
  const [, setV] = useState(0);
  const key = topics.join(",");
  useEffect(() => {
    const mine = key.split(",") as Topic[];
    return subscribe(client, mine, rate, (_s, ch) => { if (ch.some((x) => mine.includes(x))) setV((v) => v + 1); });
  }, [client, rate, key]);
  return live();
}

/** A clock for staleness / "x s ago" text (1 Hz while mounted; cleared on unmount). */
export function useNow(ms = 1000): number {
  const [now, setNow] = useState(Date.now());
  useEffect(() => { const id = window.setInterval(() => setNow(Date.now()), ms); return () => window.clearInterval(id); }, [ms]);
  return now;
}

const ICON: Record<string, string> = { UNSUPPORTED: "unknown", PERMISSION_DENIED: "permission", UNAVAILABLE: "warning", ERROR: "error", WARMING_UP: "clock", LOADING: "clock", STALE: "clock" };
const CLS: Record<string, string> = { UNSUPPORTED: "unknown", PERMISSION_DENIED: "permission", UNAVAILABLE: "unavailable", ERROR: "unavailable", WARMING_UP: "warming", LOADING: "warming" };

/** One measured value with its honest status. */
export function Val({ m, now, fmt, bar }: { m: Metric | undefined; now: number; fmt?: (v: number) => string; bar?: number | null }) {
  const s = show(m, L(), now, fmt);
  if (s.text == null) {
    const why = s.reason ? t(s.reason) : t(s.status === "LOADING" ? "sys.st.loading" : STATUS_KEY[s.status]);
    return <span className={`avv avv--${CLS[s.status] ?? "unavailable"}`} data-tip={why} tabIndex={0} data-status={s.status}>
      <svg className="i" aria-hidden="true"><use href={`#i-${ICON[s.status] ?? "warning"}`} /></svg>{t(s.status === "LOADING" ? "sys.st.loading" : STATUS_KEY[s.status])}</span>;
  }
  return <>
    <span className={`avv${s.status === "STALE" ? " avv--stale" : ""}`} data-status={s.status} {...(s.status === "STALE" ? { "data-tip": t(s.reason ?? "sys.reason.stale"), tabIndex: 0 } : {})}>
      {s.text}{s.status === "STALE" ? <small className="sv-stale"> · {t("sys.st.stale")}</small> : null}</span>
    {bar != null ? <span className="meter" aria-hidden="true"><i style={{ ["--p" as string]: `${Math.round(bar * 100)}%` }} /></span> : null}
  </>;
}

export interface Row { k: string; label: string; m?: Metric; text?: ReactNode; fmt?: (v: number) => string; bar?: number | null }
/** Datasheet list + a "technical detail" disclosure that shows source / time / interval / quality / status. */
export function SheetRows({ rows, now }: { rows: Row[]; now: number }) {
  return <dl className="sheet__dl">{rows.map((r) => <div key={r.k} data-metric={r.k}><dt>{r.label}</dt><dd>{r.text ?? <Val m={r.m} now={now} fmt={r.fmt} bar={r.bar} />}</dd></div>)}</dl>;
}

export function Tech({ rows, now }: { rows: Row[]; now: number }) {
  const ms = rows.filter((r) => r.m);
  if (!ms.length) return null;
  return <details className="tech"><summary>{t("sys.tech")}</summary>
    <table className="tech__t"><thead><tr><th scope="col"><span className="sr-only">{t("sys.tech")}</span></th><th scope="col">{t("sys.t.source")}</th><th scope="col">{t("sys.t.status")}</th><th scope="col">{t("sys.t.at")}</th><th scope="col">{t("sys.t.interval")}</th><th scope="col">{t("sys.t.quality")}</th></tr></thead>
      <tbody>{ms.map((r) => { const m = r.m!; return <tr key={r.k}><th scope="row">{r.label}</th><td>{t(`src.${m.source}`)}</td>
        <td>{t(STATUS_KEY[m.status])}{m.reason ? <small>{t(m.reason)}</small> : null}</td>
        <td>{m.at ? ago(m.at, now, L()) : "—"}</td><td>{m.intervalMs ? `${numFmt(m.intervalMs / 1000, L(), m.intervalMs < 1000 ? 1 : 0)} s` : "—"}</td><td>{t(`q.${m.quality}`)}</td></tr>; })}</tbody></table></details>;
}

export { ratio, byUnit };

/** Full-area state for a view whose source is off / failing (never a silent fallback to demo data). */
export function ViewState({ kind, title, body, action }: { kind: "loading" | "unavailable" | "error" | "empty"; title: string; body?: string; action?: ReactNode }) {
  const icon = kind === "loading" ? null : kind === "empty" ? "info" : kind === "unavailable" ? "permission" : "error";
  return <div className={`lstate lstate--${kind}`} role="status" aria-busy={kind === "loading"}>
    {icon ? <svg className="i" aria-hidden="true"><use href={`#i-${icon}`} /></svg> : <div className="skel"><i /><i /><i /></div>}
    <h3>{title}</h3>{body ? <p>{body}</p> : null}{action}</div>;
}

/** Single-series sparkline (dataviz: 2px line in text ink, faint min–max band, gaps for missing buckets, hover value). */
export function Spark({ points, res, label, fmt }: { points: HistoryPoint[]; res: number; label: string; fmt: (v: number) => string }) {
  const [hover, setHover] = useState<number | null>(null);
  const ref = useRef<SVGSVGElement>(null);
  const W = 260, H = 48, P = 2;
  const geo = useMemo(() => {
    const pts = points.filter((p) => p.avg != null && p.t != null) as { t: number; avg: number; min: number | null; max: number | null }[];
    if (pts.length < 2) return null;
    const t0 = pts[0].t, t1 = pts[pts.length - 1].t;
    const lo = Math.min(0, ...pts.map((p) => p.min ?? p.avg)), hi = Math.max(100, ...pts.map((p) => p.max ?? p.avg));
    const x = (tt: number) => P + ((tt - t0) / Math.max(1, t1 - t0)) * (W - 2 * P);
    const y = (v: number) => H - P - ((v - lo) / Math.max(1e-9, hi - lo)) * (H - 2 * P);
    let line = "", band = "", prev: number | null = null; const segs: { t: number; avg: number; min: number | null; max: number | null }[][] = [];
    for (const p of pts) { if (prev == null || p.t - prev > res * 1000 * 2.5) segs.push([]); segs[segs.length - 1].push(p); prev = p.t; }
    for (const s of segs) {
      line += s.map((p, i) => `${i ? "L" : "M"}${x(p.t).toFixed(1)},${y(p.avg).toFixed(1)}`).join("");
      if (s.length > 1) band += `M${s.map((p) => `${x(p.t).toFixed(1)},${y(p.max ?? p.avg).toFixed(1)}`).join("L")}L${[...s].reverse().map((p) => `${x(p.t).toFixed(1)},${y(p.min ?? p.avg).toFixed(1)}`).join("L")}Z`;
    }
    return { pts, x, y, line, band };
  }, [points, res]);
  if (!geo) return <p className="muted spark__empty">{t("sys.hist.empty")}</p>;
  const avg = geo.pts.reduce((s, p) => s + p.avg, 0) / geo.pts.length;
  const mx = Math.max(...geo.pts.map((p) => p.max ?? p.avg));
  const h = hover != null ? geo.pts[hover] : null;
  return <figure className="spark">
    <svg ref={ref} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`${label}: ⌀ ${fmt(avg)} · max ${fmt(mx)}`}
      onPointerMove={(e) => { const r = ref.current!.getBoundingClientRect(); const fx = ((e.clientX - r.left) / r.width) * W; let best = 0; geo.pts.forEach((p, i) => { if (Math.abs(geo.x(p.t) - fx) < Math.abs(geo.x(geo.pts[best].t) - fx)) best = i; }); setHover(best); }}
      onPointerLeave={() => setHover(null)}>
      <path className="spark__band" d={geo.band} />
      <path className="spark__line" d={geo.line} />
      {h ? <><line className="spark__x" x1={geo.x(h.t)} x2={geo.x(h.t)} y1={0} y2={H} /><circle className="spark__dot" cx={geo.x(h.t)} cy={geo.y(h.avg)} r={3} /></> : null}
    </svg>
    <figcaption className="spark__cap">{h ? `${new Date(h.t).toLocaleTimeString(L() === "tr" ? "tr-TR" : "en-GB", { hour: "2-digit", minute: "2-digit" })} · ${fmt(h.avg)}` : `${fmt(avg)} · max ${fmt(mx)}`}</figcaption>
  </figure>;
}
