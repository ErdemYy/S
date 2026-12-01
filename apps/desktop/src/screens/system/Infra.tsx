// Health, Network, Docker and WSL views (live, read-only).
import { t } from "../../core/i18n";
import { refresh } from "../../system/telemetry";
import { bytes, pct, rate, numFmt, ago } from "../../system/format";
import type { Alert, Insight, LiveState } from "../../system/types";
import { L, useTopics, useNow, Val, ViewState } from "./ui";

function alertText(a: Alert) {
  const l = L();
  const th = a.threshold != null ? (a.rule === "gpu.temp" ? `${numFmt(a.threshold, l)} °C` : pct(a.threshold, l)) : "";
  return t(`sys.h.rule.${a.rule}`, { th, subject: a.subject ?? "" });
}
function insightText(i: Insight) {
  const l = L();
  const v = i.value == null ? "" : i.kind === "topMemory" ? bytes(i.value, l) : i.kind === "sustainedCpu" || i.kind === "lowDisk" ? pct(i.value, l) : numFmt(i.value, l);
  return t(`sys.i.${i.kind}`, { subject: i.subject, value: v, detail: i.detail ?? "" });
}

/** Alerts + rule-based insights. `compact` = inside the datasheet overview. */
export function HealthPanel({ s, compact }: { s: LiveState; compact?: boolean }) {
  const h = s.health; const now = Date.now();
  if (!h) return null;
  const active = h.alerts.filter((a) => a.active);
  const recent = h.alerts.filter((a) => !a.active).slice(0, compact ? 1 : 5);
  return <section className={`health${compact ? " health--compact" : ""}`} aria-label={t("sys.h.title")}>
    <p className="overline">{t("sys.h.title")}</p>
    {!h.enabled ? <p className="muted">{t("sys.h.off")}</p> : active.length === 0 ? <p className="health__ok"><span className="state state--on">{t("sys.h.none")}</span></p> :
      <ul className="health__list" role="list">{active.map((a) => <li key={a.id} className={`health__a health__a--${a.severity}`}><svg className="i" aria-hidden="true"><use href="#i-warning" /></svg><span>{alertText(a)}</span><small className="muted">{a.since ? ago(a.since, now, L()) : ""}</small></li>)}</ul>}
    {recent.length ? <ul className="health__list health__list--old">{recent.map((a) => <li key={`${a.id}${a.cleared}`}><span className="muted">{alertText(a)} · {t("sys.h.cleared")}</span></li>)}</ul> : null}
    {!compact && h.insights.length ? <><p className="overline" style={{ marginTop: 14 }}>{t("sys.h.insights")}</p>
      <ul className="health__ins">{h.insights.map((i, k) => <li key={k} data-kind={i.kind}>{insightText(i)}</li>)}</ul><p className="muted health__note">{t("sys.i.note")}</p></> : null}
    {compact && h.insights.length ? <ul className="health__ins">{h.insights.filter((i) => i.kind !== "devPorts").slice(0, 3).map((i, k) => <li key={k} data-kind={i.kind}>{insightText(i)}</li>)}</ul> : null}
  </section>;
}

export function Network() {
  const s = useTopics("system", ["network", "health"], "live");
  const now = useNow(); const l = L();
  const n = s.network;
  if (!n) return <ViewState kind="loading" title={t("sys.st.loading")} />;
  if (n.status !== "AVAILABLE") return <ViewState kind="error" title={t("sys.st.error")} body={n.reason ? t(n.reason) : undefined} />;
  const groups: [string, typeof n.adapters][] = [["sys.n.physical", n.adapters.filter((a) => a.kind !== "virtual")], ["sys.n.virtual", n.adapters.filter((a) => a.kind === "virtual")]];
  return <div className="netview netview--live">{groups.map(([k, ads]) => ads.length ? <section key={k}><h2 className="h-sec">{t(k)}</h2>
    <ol className="netpath" aria-label={t(k)}>{ads.map((a) => <li key={a.id} data-key={a.id} className={`netnode${a.connected ? "" : " is-off"}`}>
      <b>{a.name}</b><span className="muted netnode__d">{a.description}</span>
      <span><span className={`state state--${a.connected ? "on" : "off"}`}>{t(a.connected ? "sys.n.connected" : "sys.n.disconnected")}</span> · {t(`sys.n.k.${a.kind}`)}</span>
      <span className="mono">↓ <Val m={a.rx} now={now} /> · ↑ <Val m={a.tx} now={now} /></span>
      <span className="muted">{t("sys.m.link")}: <Val m={a.linkBps} now={now} /></span>
      <span className="muted mono">{t("sys.n.totals")}: {a.rxTotal.value != null ? bytes(a.rxTotal.value, l) : "—"} / {a.txTotal.value != null ? bytes(a.txTotal.value, l) : "—"}</span>
    </li>)}</ol></section> : null)}
    <p className="muted">{t("sys.n.live.note")}</p></div>;
}

export function Docker() {
  const s = useTopics("system", ["docker"], "live");
  const d = s.docker; const l = L();
  if (!d) return <ViewState kind="loading" title={t("sys.st.loading")} />;
  const head = <div className="infra__head"><span className={`state state--${d.state === "running" ? "on" : "off"}`}>{t(`sys.d.state.${d.state}`)}</span>
    {d.version ? <span className="mono muted">{t("sys.d.version")} {d.version}{d.os ? ` · ${d.os}` : ""}</span> : null}
    <button type="button" className="btn btn--ghost btn--sm" onClick={() => void refresh("docker")}>{t("sys.refresh")}</button></div>;
  const ro = <p className="muted">{t("sys.d.readOnly")}</p>;
  if (d.state !== "running") return <div className="dockview">{head}<ViewState kind={d.state === "disabled" || d.state === "permissionDenied" ? "unavailable" : "empty"} title={t(`sys.d.state.${d.state}`)} body={d.reason ? t(d.reason) : undefined} />{ro}</div>;
  const running = d.containers.filter((c) => c.state === "running").length;
  return <div className="dockview">{head}{d.externalContext ? <p className="plan2d__warn">{t("sys.d.external")}</p> : null}
    <section><h2 className="h-sec">{t("sys.d.containers")} · {t("sys.d.running", { n: running })} / {d.containers.length}</h2>
      {d.containers.length ? <ul className="cards">{d.containers.map((c) => <li key={c.id} className="ccard" data-key={c.id}>
        <div className="ccard__top"><b className="mono">{c.name}</b><span className={`state state--${c.state === "running" ? "on" : "off"}`}>{c.state}</span></div>
        <p className="mono muted ccard__img">{c.image}</p><p className="muted">{c.status}</p>
        <p className="mono">{c.ports.some((p) => p.public != null) ? c.ports.filter((p) => p.public != null).map((p) => <a key={`${p.public}${p.proto}`} href={`#/system/ports/${p.public}`}>{p.public}→{p.private}/{p.proto} </a>) : <span className="muted">{t("sys.d.noPorts")}</span>}</p>
      </li>)}</ul> : <p className="muted">{t("sys.d.none")}</p>}<p className="muted">{t("sys.d.resUsage")}</p></section>
    <section><h2 className="h-sec">{t("sys.d.images")} · {bytes(d.images.reduce((a, i) => a + (i.size ?? 0), 0), l)}</h2>
      <ul className="sizelist">{d.images.slice().sort((a, b) => (b.size ?? 0) - (a.size ?? 0)).map((i, k) => <li key={k}><span className="mono">{i.tags[0] ?? "<none>"}</span><span className="num">{bytes(i.size ?? 0, l)}</span></li>)}</ul></section>
    <section><h2 className="h-sec">{t("sys.d.volumes")} · {d.volumes.length}</h2>
      <ul className="sizelist">{d.volumes.map((v) => <li key={v.name}><span className="mono">{v.name.length > 40 ? `${v.name.slice(0, 12)}…${v.name.slice(-8)}` : v.name}</span><span className="muted">{v.driver}</span></li>)}</ul><p className="muted">{t("sys.d.volSize")}</p></section>
    {ro}</div>;
}

export function Wsl() {
  const s = useTopics("system", ["wsl"], "live");
  const w = s.wsl;
  if (!w) return <ViewState kind="loading" title={t("sys.st.loading")} />;
  const head = <div className="infra__head"><span className={`state state--${w.state === "available" ? "on" : "off"}`}>{t(`sys.w.state.${w.state}`)}</span>
    <button type="button" className="btn btn--ghost btn--sm" onClick={() => void refresh("wsl")}>{t("sys.refresh")}</button></div>;
  if (w.state !== "available") return <div className="tblview">{head}<ViewState kind={w.state === "disabled" ? "unavailable" : "empty"} title={t(`sys.w.state.${w.state}`)} body={w.reason ? t(w.reason) : undefined} /></div>;
  return <div className="tblview">{head}{w.distros.length ? <div className="tblwrap"><table className="dtable"><caption className="sr-only">{t("sys.v.wsl")}</caption><thead><tr><th scope="col">{t("sys.w.distro")}</th><th scope="col">{t("projects.col.status")}</th><th scope="col">WSL</th></tr></thead>
    <tbody>{w.distros.map((d) => <tr key={d.name} data-key={d.name}><td><b className="mono">{d.name}</b>{d.default ? <> <span className="tag">{t("sys.w.default")}</span></> : null}</td>
      <td>{d.running == null ? <span className="avv avv--unknown" data-tip={t(w.runningStatus === "ERROR" ? "sys.reason.timeout" : "sys.reason.osError")} tabIndex={0}>{t("sys.w.unknown")}</span> : <span className={`state state--${d.running ? "on" : "off"}`}>{t(d.running ? "sys.w.running" : "sys.w.stopped")}</span>}</td>
      <td>{d.version ?? "—"}</td></tr>)}</tbody></table></div> : <p className="muted">{t("sys.w.none")}</p>}
    <p className="muted">{t("sys.w.readOnly")}</p></div>;
}

export const fmtRate = (v: number) => rate(v, L());
