// Processes (virtualised, read-only), Services and Ports — live tables.
import { useEffect, useMemo, useRef, useState } from "react";
import { t } from "../../core/i18n";
import { processDetail, refresh } from "../../system/telemetry";
import { bytes, pct, numFmt } from "../../system/format";
import { defaultQuery, filterSort, groupRows, totals, procKey, kindOf, type ProcQuery, type SortKey } from "../../system/procs";
import type { ProcRow, ProcessDetail, PortRow } from "../../system/types";
import { L, useTopics, useNow, Val, ViewState } from "./ui";

const pq: ProcQuery = defaultQuery();
const ROW_H = 38; const WINDOW = 60;

export function Processes({ sel }: { sel: string }) {
  const s = useTopics("system", ["processes", "ports", "cpu"], "live");
  const now = useNow(); const l = L();
  const [q, setQ] = useState<ProcQuery>({ ...pq });
  const [open, setOpen] = useState<ProcRow | null>(null);
  const [scroll, setScroll] = useState(0);
  const wrap = useRef<HTMLDivElement>(null);
  const set = (p: Partial<ProcQuery>) => { const n = { ...q, ...p }; Object.assign(pq, n); setQ(n); };
  const f = s.processes;
  const rows = useMemo(() => (f ? filterSort(f.procs, q) : []), [f, q]);
  const groups = useMemo(() => (q.grouped ? groupRows(rows) : null), [rows, q.grouped]);
  const apps = useMemo(() => [...new Set((f?.procs ?? []).map((p) => p.group))].sort((a, b) => a.localeCompare(b, "tr")), [f]);
  // deep link #/system/processes/<pid>
  useEffect(() => { if (sel && f) { const p = f.procs.find((x) => String(x.pid) === sel); if (p) setOpen(p); } }, [sel, f]);
  if (!f) return <ViewState kind="loading" title={t("sys.st.loading")} />;
  if (f.status !== "AVAILABLE") return <ViewState kind={f.status === "UNAVAILABLE" ? "unavailable" : "error"} title={t(f.status === "UNAVAILABLE" ? "sys.st.unavailable" : "sys.st.error")} body={f.reason ? t(f.reason) : undefined} action={f.reason === "sys.reason.disabledByUser" ? <a className="btn btn--sm" href="#/settings/system">{t("sys.toSettings")}</a> : undefined} />;
  const tot = totals(rows);
  const th = (k: SortKey, label: string, num = false, tip?: string) => { const cur = q.sort === k;
    return <th scope="col" aria-sort={cur ? (q.dir < 0 ? "descending" : "ascending") : "none"} className={num ? "num" : ""}><button type="button" {...(tip ? { "data-tip": tip } : {})} onClick={() => set(cur ? { dir: (q.dir === 1 ? -1 : 1) as 1 | -1 } : { sort: k, dir: k === "name" || k === "group" ? 1 : -1 })}>{label}{cur ? <span aria-hidden="true">{q.dir < 0 ? " ↓" : " ↑"}</span> : null}</button></th>; };
  const row = (p: ProcRow) => <tr key={procKey(p)} data-key={p.pid} className={open && procKey(open) === procKey(p) ? "is-sel" : sel === String(p.pid) ? "is-hl" : ""} onClick={() => setOpen(p)} style={{ height: ROW_H }}>
    <td><button type="button" className="linkish mono" onClick={(e) => { e.stopPropagation(); setOpen(p); }}><b>{p.name}</b></button>{p.suspended ? <> <span className="tag">{t("sys.p.suspended")}</span></> : null}</td>
    <td className="cell-clip">{p.group}</td><td className="num mono">{p.pid}</td>
    <td className="num">{p.cpu == null ? <span className="avv avv--warming" data-tip={t("sys.reason.warmingUp")} tabIndex={0}>{t("sys.st.warming")}</span> : <>{pct(p.cpu, l, p.cpu < 10 ? 1 : 0)}<span className="meter meter--row" aria-hidden="true"><i style={{ ["--p" as string]: `${Math.min(100, p.cpu * 5)}%` }} /></span></>}</td>
    <td className="num">{bytes(p.privateWs ?? 0, l)}</td><td className="num muted">{numFmt(p.threads, l)}</td>
    <td>{t(kindOf(p) === "system" ? "sys.p.k.system" : "sys.p.k.user")}</td></tr>;
  // windowing: only rows near the viewport are in the DOM (300+ processes stay cheap to update every 2 s)
  let body: React.ReactNode;
  if (groups) {
    body = groups.map((g) => [<tr key={`g-${g.name}`} className="grp"><th scope="rowgroup" colSpan={3}>{g.name} <span className="muted">· {g.rows.length}</span></th><td className="num">{g.cpu == null ? "—" : pct(g.cpu, l, 1)}</td><td className="num">{bytes(g.privateWs, l)}</td><td colSpan={2} /></tr>, ...g.rows.map(row)]);
  } else {
    const first = Math.max(0, Math.floor(scroll / ROW_H) - 10); const last = Math.min(rows.length, first + WINDOW);
    body = <>{first > 0 ? <tr aria-hidden="true" style={{ height: first * ROW_H }}><td colSpan={7} /></tr> : null}{rows.slice(first, last).map(row)}{last < rows.length ? <tr aria-hidden="true" style={{ height: (rows.length - last) * ROW_H }}><td colSpan={7} /></tr> : null}</>;
  }
  return <div className="tblview procview">
    <div className="toolbar" role="toolbar" aria-label={t("sys.p.tools")}>
      <label className="field"><svg className="i" aria-hidden="true"><use href="#i-search" /></svg><input id="pq" type="search" value={q.q} placeholder={t("sys.p.search")} aria-label={t("sys.p.search")} onChange={(e) => set({ q: e.target.value })} /></label>
      <label className="field"><span className="sr-only">{t("sys.p.app")}</span><select id="papp" value={q.group} onChange={(e) => set({ group: e.target.value })}><option value="">{t("sys.p.allApps")}</option>{apps.map((a) => <option key={a}>{a}</option>)}</select></label>
      <div className="seg" role="radiogroup" aria-label={t("sys.p.kind")}>{(["all", "user", "system"] as const).map((k) => <button key={k} type="button" role="radio" aria-checked={q.kind === k} onClick={() => set({ kind: k })}>{t(`sys.p.k.${k}`)}</button>)}</div>
      <label className="chk"><input type="checkbox" id="pgroup" checked={q.grouped} onChange={(e) => set({ grouped: e.target.checked })} /> {t("sys.p.group")}</label></div>
    <p className="tblview__sum" role="status">{t("sys.p.live.summary", { n: tot.n, cpu: tot.cpu == null ? "—" : pct(tot.cpu, l, 1), mem: bytes(tot.privateWs, l) })}{tot.warming ? ` · ${t("sys.p.warming", { n: tot.warming })}` : ""} · <span className="muted">{t("sys.m.util")} <Val m={s.cpu?.totalTime} now={now} /></span></p>
    <div className="procview__body">
      <div className="tblwrap tblwrap--scroll" ref={wrap} onScroll={(e) => setScroll((e.target as HTMLElement).scrollTop)}>
        <table className="dtable"><caption className="sr-only">{t("sys.v.processes")}</caption>
          <thead><tr>{th("name", t("sys.p.name"))}{th("group", t("sys.p.app"))}{th("pid", "PID", true)}{th("cpu", "CPU", true, t("sys.x.procCpu"))}{th("privateWs", t("sys.p.privateWs"), true, t("sys.p.privateWsTip"))}{th("threads", t("sys.p.threads"), true)}<th scope="col">{t("sys.p.kind")}</th></tr></thead>
          <tbody>{rows.length ? body : <tr><td colSpan={7}><div className="empty">{t("sys.p.none")} <button type="button" className="btn btn--sm" onClick={() => set({ q: "", group: "", kind: "all" })}>{t("projects.clear")}</button></div></td></tr>}</tbody></table></div>
      {open ? <ProcDetail p={open} ports={(s.ports?.ports ?? []).filter((x) => x.pid === open.pid)} alive={!!f.procs.find((x) => procKey(x) === procKey(open))} onClose={() => setOpen(null)} /> : null}
    </div>
    <p className="muted">{t("sys.p.readOnly")} {t("sys.x.procCpu")}</p></div>;
}

function ProcDetail({ p, ports, alive, onClose }: { p: ProcRow; ports: PortRow[]; alive: boolean; onClose: () => void }) {
  const [d, setD] = useState<ProcessDetail | null>(null); const [gone, setGone] = useState(false); const l = L();
  useEffect(() => { let dead = false; setD(null); setGone(false);
    processDetail(p.pid, p.start ?? 0).then((x) => { if (!dead) setD(x); }).catch(() => { if (!dead) setGone(true); });
    return () => { dead = true; }; }, [p.pid, p.start]);
  const kv = (k: string, v: React.ReactNode) => <div><dt>{t(k)}</dt><dd>{v ?? <span className="muted">—</span>}</dd></div>;
  return <aside className="pdetail" aria-labelledby="pd-h">
    <div className="pdetail__top"><p className="overline">{t("sys.p.detail")}</p><button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("sys.p.close")} onClick={onClose}><svg className="i" aria-hidden="true"><use href="#i-close" /></svg></button></div>
    <h2 id="pd-h" className="mono">{p.name}</h2><p className="muted">{p.group} · PID {p.pid}</p>
    {gone || !alive ? <p className="plan2d__warn">{t("sys.p.gone")}</p> : null}
    {d && d.access !== "AVAILABLE" ? <p className="muted">{t("sys.p.accessLimited")}</p> : null}
    <dl className="sheet__dl">
      {kv("sys.p.path", d?.path ? <span className="mono pdetail__path">{d.path}</span> : null)}
      {kv("sys.p.company", d?.company)}{kv("sys.p.version", d?.version)}{kv("sys.p.owner", d?.owner)}
      {kv("sys.p.started", p.start ? new Date(p.start).toLocaleString(l === "tr" ? "tr-TR" : "en-GB") : null)}
      {kv("sys.p.parent", p.ppid ? <a href={`#/system/processes/${p.ppid}`}>PID {p.ppid}</a> : null)}
      {kv("sys.p.session", `${p.session}`)}
      {kv("sys.p.ws", bytes(p.workingSet ?? 0, l))}{kv("sys.p.privateBytes", bytes(p.privateBytes ?? 0, l))}{kv("sys.p.handles", numFmt(p.handles, l))}
      {kv("sys.p.ports", ports.length ? ports.map((x) => <a key={`${x.proto}${x.addr}${x.port}`} className="mono" href={`#/system/ports/${x.port}`}>{x.proto}:{x.port} </a>) : null)}
      {kv("sys.p.project", <span className="muted">{t("sys.p.projectUnknown")}</span>)}
    </dl></aside>;
}

const sq = { q: "", f: "all" as "all" | "running" | "stopped" };
export function Services({ sel }: { sel: string }) {
  const s = useTopics("system", ["services"], "live");
  const [q, setQ] = useState({ ...sq });
  const f = s.services;
  if (!f) return <ViewState kind="loading" title={t("sys.st.loading")} />;
  if (f.status !== "AVAILABLE") return <ViewState kind={f.status === "UNAVAILABLE" ? "unavailable" : "error"} title={t(f.status === "UNAVAILABLE" ? "sys.st.unavailable" : "sys.st.error")} body={f.reason ? t(f.reason) : undefined} />;
  const nq = q.q.trim().toLocaleLowerCase("tr");
  const rows = f.services.filter((x) => (!nq || `${x.name} ${x.display}`.toLocaleLowerCase("tr").includes(nq)) && (q.f === "all" || (q.f === "running" ? x.state === "running" : x.state !== "running")));
  const up = (p: Partial<typeof sq>) => { const n = { ...q, ...p }; Object.assign(sq, n); setQ(n); };
  return <div className="tblview">
    <div className="toolbar" role="toolbar"><label className="field"><svg className="i" aria-hidden="true"><use href="#i-search" /></svg><input type="search" value={q.q} placeholder={t("sys.s.search")} aria-label={t("sys.s.search")} onChange={(e) => up({ q: e.target.value })} /></label>
      <div className="seg" role="radiogroup" aria-label={t("projects.col.status")}>{(["all", "running", "stopped"] as const).map((k) => <button key={k} type="button" role="radio" aria-checked={q.f === k} onClick={() => up({ f: k })}>{t(`sys.s.f.${k}`)}</button>)}</div>
      <button type="button" className="btn btn--ghost btn--sm" onClick={() => void refresh("services")}>{t("sys.refresh")}</button></div>
    <p className="tblview__sum" role="status">{t("sys.s.live.summary", { run: f.services.filter((x) => x.state === "running").length, n: f.services.length })}</p>
    <div className="tblwrap tblwrap--scroll"><table className="dtable"><caption className="sr-only">{t("sys.v.services")}</caption><thead><tr><th scope="col">{t("sys.s.name")}</th><th scope="col">{t("projects.col.status")}</th><th scope="col">{t("sys.s.startType")}</th><th scope="col">{t("sys.s.kind")}</th><th scope="col">{t("sys.s.category")}</th><th scope="col" className="num">PID</th></tr></thead>
      <tbody>{rows.map((x) => <tr key={x.name} data-key={x.name} className={sel === x.name ? "is-hl" : ""}><td><b>{x.display}</b><small className="mono muted">{x.name}</small></td>
        <td><span className={`state state--${x.state === "running" ? "on" : "off"}`}>{t(`sys.s.state.${x.state}`)}</span></td><td>{t(`sys.s.start.${x.start}`)}</td><td>{t(`sys.s.kind.${x.kind}`)}</td><td>{t(`sys.s.cat.${x.category}`)}</td>
        <td className="num mono">{x.pid ? <a href={`#/system/processes/${x.pid}`}>{x.pid}</a> : "—"}</td></tr>)}</tbody></table></div>
    <p className="muted">{t("sys.s.readOnly")}</p></div>;
}

const oq = { q: "", proto: "all" as "all" | "tcp" | "udp" };
export function Ports({ sel }: { sel: string }) {
  const s = useTopics("system", ["ports"], "live");
  const [q, setQ] = useState({ ...oq });
  const f = s.ports;
  if (!f) return <ViewState kind="loading" title={t("sys.st.loading")} />;
  if (f.status !== "AVAILABLE") return <ViewState kind={f.status === "UNAVAILABLE" ? "unavailable" : "error"} title={t(f.status === "UNAVAILABLE" ? "sys.st.unavailable" : "sys.st.error")} body={f.reason ? t(f.reason) : undefined} />;
  const nq = q.q.trim().toLocaleLowerCase("tr");
  const rows = f.ports.filter((p) => (q.proto === "all" || p.proto === q.proto) && (!nq || `${p.port} ${p.addr} ${p.process ?? ""} ${p.pid}`.toLocaleLowerCase("tr").includes(nq)));
  const up = (p: Partial<typeof oq>) => { const n = { ...q, ...p }; Object.assign(oq, n); setQ(n); };
  return <div className="tblview">
    <div className="toolbar" role="toolbar"><label className="field"><svg className="i" aria-hidden="true"><use href="#i-search" /></svg><input type="search" value={q.q} placeholder={t("sys.o.search")} aria-label={t("sys.o.search")} onChange={(e) => up({ q: e.target.value })} /></label>
      <div className="seg" role="radiogroup" aria-label={t("sys.o.proto")}>{(["all", "tcp", "udp"] as const).map((k) => <button key={k} type="button" role="radio" aria-checked={q.proto === k} onClick={() => up({ proto: k })}>{k === "all" ? t("sys.o.f.all") : k.toUpperCase()}</button>)}</div></div>
    <p className="tblview__sum" role="status">{t("sys.o.summary", { tcp: f.ports.filter((p) => p.proto === "tcp").length, udp: f.ports.filter((p) => p.proto === "udp").length })}</p>
    <div className="tblwrap tblwrap--scroll"><table className="dtable"><caption className="sr-only">{t("sys.v.ports")}</caption><thead><tr><th scope="col" className="num">Port</th><th scope="col">{t("sys.o.proto")}</th><th scope="col">{t("sys.o.addr")}</th><th scope="col">{t("sys.o.bind")}</th><th scope="col">{t("sys.o.process")}</th><th scope="col" className="num">PID</th><th scope="col" className="num">{t("sys.o.conn")}</th></tr></thead>
      <tbody>{rows.map((p) => <tr key={`${p.proto}${p.addr}${p.port}${p.pid}`} data-key={p.port} className={sel === String(p.port) ? "is-hl" : ""}><td className="num mono"><b>{p.port}</b></td><td>{p.proto.toUpperCase()}{p.ipv6 ? "6" : ""}</td><td className="mono">{p.addr}</td>
        <td>{t(`sys.o.bind.${p.bind}`)}</td><td>{p.process ?? <span className="muted">—</span>}</td><td className="num mono"><a href={`#/system/processes/${p.pid}`}>{p.pid}</a></td><td className="num">{p.proto === "tcp" ? p.connections : "—"}</td></tr>)}</tbody></table></div>
    <p className="muted">{t("sys.o.live.note")}</p></div>;
}
