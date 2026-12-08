// AI Center views besides the office: sessions table, paged activity stream, providers (capabilities, hook setup
// with preview → confirmation, Ollama connect, launch in a project) and the privacy & permission center.
import { useEffect, useState } from "react";
import { commands, type AiOverview_Serialize as Overview, type AiSession_Serialize as Session, type AiEvent_Serialize as AiEvent, type AiBridgeStatus_Serialize as BridgeS, type ProviderInfo_Serialize as Provider, type HookPlan, type HookAction, type ProviderId, type AiSessionState } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import "../../core/i18n-dev-core";
import { toast } from "../../components/ui";
import { moduleOff } from "../../core/modules";
import { reload, errKey, shortId, providerName } from "../../ai/live";
import { projectsState } from "../../projects/live";
import { Modal } from "../workspaces-live/Modal";
import { StateTag, fmtTime, projectName, STATES } from "./shared";

const mb = (b: number) => `${(b / 1048576).toFixed(b >= 1073741824 ? 0 : 1)} MB`;
const gb = (b: number) => (b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : mb(b));

export function Bridge({ b }: { b: BridgeS }) {
  const ok = b.state === "listening";
  const tip = `${t(ok ? "ail.bridge.listening" : b.reason ?? "ai.reason.bridgeFailed")} · ${t("ail.bridge.counts", { a: b.accepted ?? 0, r: b.rejected ?? 0, d: b.dropped ?? 0 })}${b.lastEvent ? ` · ${t("ail.bridge.last", { when: fmtTime(b.lastEvent) })}` : ""}`;
  return <span className={`ail-bridge${ok ? " is-on" : ""}`} title={tip} tabIndex={0} role="status"><i aria-hidden="true" />{t(ok ? "ail.bridge.listening" : "ail.bridge.unavailable")}</span>;
}

export function SessionsView({ sessions }: { sessions: Session[] }) {
  const [prov, setProv] = useState<ProviderId | "">("");
  const [stf, setStf] = useState<AiSessionState | "">("");
  const rows = sessions.filter((s) => (!prov || s.provider === prov) && (!stf || s.state === stf));
  return <>
    <div className="toolbar" role="toolbar" aria-label={t("ail.filters")}>
      <label className="field"><span className="sr-only">{t("ail.provider")}</span><select value={prov} onChange={(e) => setProv(e.target.value as ProviderId | "")}><option value="">{t("ail.allProviders")}</option>{[...new Set(sessions.map((s) => s.provider))].map((p) => <option key={p} value={p}>{providerName(p)}</option>)}</select></label>
      <label className="field"><span className="sr-only">{t("ail.state")}</span><select value={stf} onChange={(e) => setStf(e.target.value as AiSessionState | "")}><option value="">{t("ail.allStates")}</option>{STATES.map((x) => <option key={x} value={x}>{t(`ail.st.${x}`)}</option>)}</select></label>
      <span className="tblview__sum" role="status">{t("ail.matching", { n: rows.length, total: sessions.length })}</span>
    </div>
    <div className="tblwrap"><table className="dtable"><thead><tr>
      <th scope="col">{t("ail.provider")}</th><th scope="col">{t("ail.state")}</th><th scope="col">{t("ail.project")}</th><th scope="col">{t("ail.dept")}</th>
      <th scope="col">{t("ail.providerSession")}</th><th scope="col">{t("ail.firstSeen")}</th><th scope="col">{t("ail.started")}</th><th scope="col">{t("ail.lastEvent")}</th><th scope="col" className="num">{t("ail.events")}</th>
    </tr></thead><tbody>
      {rows.length ? rows.map((s) => <tr key={s.id} data-key={s.id}>
        <td><a href={`#/ai/office/${s.id}`}><b>{providerName(s.provider)}</b></a></td><td><StateTag s={s.state} /></td>
        <td>{s.projectId ? <a href={`#/projects/${encodeURIComponent(s.projectId)}`}>{projectName(s.projectId)}</a> : "—"}</td>
        <td>{s.dept ? t(`ail.d.${s.dept}`) : <span className="muted">{t("ail.d.none")}</span>}</td>
        <td className="mono" title={s.providerSession ?? undefined}>{shortId(s.providerSession)}</td><td>{fmtTime(s.firstSeen)}</td>
        <td>{s.startedAt ? fmtTime(s.startedAt) : <span className="muted" title={t("ail.startUnknown")}>—</span>}</td><td>{fmtTime(s.lastEvent)}</td><td className="num">{s.events}</td>
      </tr>) : <tr><td colSpan={9}><div className="empty">{t("ail.none")}</div></td></tr>}
    </tbody></table></div>
    <p className="muted">{t("ail.latest")}</p>
  </>;
}

const PAGE = 50;
export function ActivityView({ session }: { session: string }) {
  const sid = /^ais-[0-9a-f]{16}$/.test(session) ? session : null;
  const [rows, setRows] = useState<AiEvent[]>([]);
  const [end, setEnd] = useState(false);
  const [busy, setBusy] = useState(false);
  const load = async (before: number | null) => {
    setBusy(true);
    try { const page = await commands.aiListEvents(before, PAGE, sid); setRows((r) => (before ? [...r, ...page] : page)); setEnd(page.length < PAGE); }
    catch (e) { toast(t(errKey(e))); }
    setBusy(false);
  };
  useEffect(() => { void load(null); }, [sid]); // eslint-disable-line react-hooks/exhaustive-deps
  return <section aria-labelledby="ail-act-h">
    <h2 id="ail-act-h" className="ail-h">{t("ail.act.title")}</h2><p className="muted">{t("ail.act.sub")}</p>
    {sid && <p><span className="tag">{t("ail.act.filtered")} · <span className="mono">{sid}</span></span> <a href="#/ai/activity">{t("ail.act.all")}</a></p>}
    <ol className="ail-stream">{rows.map((e) => <li key={e.id}><time>{fmtTime(e.at)}</time><span>{t(`ail.k.${e.kind}`)}</span>{e.detail && <code>{e.detail}</code>}<a className="mono" href={`#/ai/office/${e.sessionId}`}>{e.sessionId}</a></li>)}</ol>
    {!rows.length && !busy && <div className="empty">{t("ail.act.none")}</div>}
    {rows.length > 0 && (end ? <p className="muted">{t("ail.act.end")}</p> : <button type="button" className="btn btn--sm" disabled={busy} onClick={() => void load(rows[rows.length - 1].id ?? null)}>{t("ail.act.older")}</button>)}
  </section>;
}

function ProcLine({ p }: { p: Provider }) {
  const u = p.processes;
  if (!u) return <span className="muted">{t("ail.p.procUnknown")}</span>;
  if (!u.count) return <span className="muted">{t("ail.p.procNone")}</span>;
  return <span>{t("ail.p.procN", { n: u.count, cpu: u.cpu == null ? "—" : `${u.cpu.toFixed(1)} %`, mem: mb(u.memory ?? 0) })} <small className="muted">· {t("ail.p.procNote")}</small></span>;
}

export function ProvidersView({ ov }: { ov: Overview }) {
  const [plan, setPlan] = useState<HookPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const run = async (f: () => Promise<unknown>) => { setBusy(true); try { await f(); await reload(true); } catch (e) { toast(t(errKey(e))); } setBusy(false); };
  const preview = (id: ProviderId, a: HookAction) => run(async () => setPlan(await commands.aiPlanHooks(id, a)));
  return <>
    <ul className="provs ail-provs">{ov.providers.map((p) => <ProviderCard key={p.id} p={p} busy={busy} run={run} preview={preview} />)}</ul>
    {!moduleOff("developer") && !moduleOff("terminal") && <p className="muted"><a href="#/developer/terminal">{t("dvc.ai.t")}</a> — {t("dvc.ai.d")}</p>}
    {plan && <HookDialog plan={plan} onClose={() => { void commands.aiDiscardPlan(plan.token).catch(() => {}); setPlan(null); }} onDone={() => setPlan(null)} />}
  </>;
}

function ProviderCard({ p, busy, run, preview }: { p: Provider; busy: boolean; run: (f: () => Promise<unknown>) => Promise<void>; preview: (id: ProviderId, a: HookAction) => Promise<void> }) {
  const [proj, setProj] = useState("");
  const hooks = p.integration === "hooks";
  const projects = projectsState().projects.filter((x) => x.status === "available");
  const launch = async () => {
    const pr = projects.find((x) => x.id === proj); if (!pr) return;
    try { await commands.projectsOpen(pr.id, p.id === "claude" ? "claudeCli" : "codexCli"); toast(t("ail.p.launched", { tool: p.name, project: pr.name })); } catch (e) { toast(t(errKey(e))); }
  };
  return <li className="prov" data-key={p.id}>
    <div className="prov__top"><b>{p.name}</b><span className={`ail-conn ail-conn--${p.connection}`}>{t(`ail.c.${p.connection}`)}</span></div>
    {p.reason && <p className="muted">{t(p.reason)}</p>}
    <dl className="sheet__dl ail-dl">
      <div><dt>{t("ail.p.install")}</dt><dd>{t(p.install === "installed" ? "ail.p.installed" : "ail.p.notInstalled")}{p.installKind ? ` · ${t(`ail.p.kind.${p.installKind}`)}` : ""}</dd></div>
      <div><dt>{t("ail.p.integration")}</dt><dd>{t(`ail.int.${p.integration}`)}</dd></div>
      {hooks && <div><dt>{t("ail.p.hooks")}</dt><dd>{t(`ail.h.${p.hooks}`)}</dd></div>}
      <div><dt>{t("ail.p.version")}</dt><dd>{p.version ?? <span className="muted">{t("ail.p.versionUnknown")}</span>}</dd></div>
      {p.capabilities.includes("processDetect") && <div><dt>{t("ail.p.proc")}</dt><dd><ProcLine p={p} /></dd></div>}
      <div><dt>{t("ail.p.usage")}</dt><dd className="muted">{t("ail.p.usageNone")}</dd></div>
    </dl>
    <p className="overline">{t("ail.p.caps")}</p>
    <ul className="ail-caps">{p.capabilities.map((c) => <li key={c}>{t(`ail.cap.${c}`)}</li>)}</ul>
    {p.id === "codex" && <p className="ai-note"><svg className="i" aria-hidden="true"><use href="#i-info" /></svg>{t("ail.p.codexTrust")}</p>}
    {p.ollama && <div className="ail-models"><p className="overline">{t("ail.p.models")}</p>
      {p.ollama.installed.length ? <ul>{p.ollama.installed.map((m) => <li key={m.name}><span>{m.name}</span><span className="num">{gb(m.size ?? 0)}</span></li>)}</ul> : <p className="muted">{t("ail.p.noModels")}</p>}
      <p className="overline">{t("ail.p.loaded")}</p>
      {p.ollama.loaded.length ? <ul>{p.ollama.loaded.map((m) => <li key={m.name}><span>{m.name}</span><span className="num">{gb(m.size ?? 0)}</span></li>)}</ul> : <p className="muted">{t("ail.p.noModels")}</p>}</div>}
    <div className="sheet__acts">
      {hooks && p.hooks !== "installed" && <button type="button" className="btn btn--sm btn--primary" disabled={busy || p.hooks === "unreadable"} onClick={() => void preview(p.id, "install")}>{t("ail.p.install.do")}</button>}
      {hooks && (p.hooks === "installed" || p.hooks === "partial") && <button type="button" className="btn btn--sm" disabled={busy} onClick={() => void preview(p.id, "remove")}>{t("ail.p.remove.do")}</button>}
      {hooks && p.hooks === "installed" && <button type="button" className="btn btn--sm btn--ghost" disabled={busy} onClick={() => void run(() => commands.aiSetObserve(p.id, !p.observe))}>{t(p.observe ? "ail.p.pause" : "ail.p.resume")}</button>}
      {p.id === "ollama" && <button type="button" className="btn btn--sm" disabled={busy} onClick={() => void run(() => commands.aiSetConnect(p.id, !p.connect))}>{t(p.connect ? "ail.p.disconnect" : "ail.p.connect")}</button>}
    </div>
    {(p.id === "claude" || p.id === "codex") && p.install === "installed" && (p.capabilities.includes("launch")
      ? <div className="ail-launch"><p className="overline">{t("ail.p.launch")}</p>
          <label className="field"><span className="sr-only">{t("ail.p.launchPick")}</span><select value={proj} onChange={(e) => setProj(e.target.value)}><option value="">{t("ail.p.launchPick")}</option>{projects.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></label>
          <button type="button" className="btn btn--sm" disabled={!proj} onClick={() => void launch()}>{t("ail.p.launchDo")}</button><small className="muted">{t("ail.p.launchNote")}</small></div>
      : <p className="muted">{t("ail.p.noLaunch")}</p>)}
    <p className="muted ail-small">{t("ail.p.checked", { when: fmtTime(p.verifiedAt) })}</p>
  </li>;
}

function HookDialog({ plan, onClose, onDone }: { plan: HookPlan; onClose: () => void; onDone: () => void }) {
  const [busy, setBusy] = useState(false);
  const name = providerName(plan.provider);
  const apply = async () => {
    setBusy(true);
    try {
      const r = await commands.aiExecuteHooks(plan.token);
      toast(r.backupFile ? t("ail.hk.doneBackup", { n: r.changed, file: r.backupFile }) : t("ail.hk.done", { n: r.changed }));
      onDone(); await reload(true);
    } catch (e) { toast(t(errKey(e))); onDone(); await reload(true); }
  };
  return <Modal id="ailhk" wide title={t(plan.action === "install" ? "ail.hk.install" : "ail.hk.remove", { p: name })} onClose={() => { if (!busy) onClose(); }}>
    <dl className="sheet__dl">
      <div><dt>{t("ail.hk.file")}</dt><dd className="mono">{plan.file}{plan.fileExists ? "" : ` · ${t("ail.hk.new")}`}</dd></div>
      <div><dt>{t("ail.hk.events")}</dt><dd>{plan.events.join(", ")}</dd></div>
      <div><dt>{t("ail.hk.user")}</dt><dd className="num">{plan.userHooks}</dd></div>
      <div><dt>{t("ail.hk.sNow")}</dt><dd className="num">{plan.sHooks}</dd></div>
      {plan.action === "install" && <div><dt>{t("ail.hk.command")}</dt><dd><code className="ail-cmd">{plan.command}</code></dd></div>}
    </dl>
    <p>{t(plan.backup ? "ail.hk.backup" : "ail.hk.noBackup")}</p>
    {plan.action === "install" && <p className="muted">{t("ail.hk.collects")}</p>}
    {plan.needsProviderTrust && <p className="ai-note">{t("ail.p.codexTrust")}</p>}
    <div className="dlg__acts"><button type="button" className="btn btn--ghost" disabled={busy} onClick={onClose}>{t("ail.hk.cancel")}</button>
      <button type="button" className="btn btn--primary" disabled={busy} onClick={() => void apply()}>{t("ail.hk.confirm")}</button></div>
  </Modal>;
}

export function PrivacyView({ ov }: { ov: Overview }) {
  const [busy, setBusy] = useState(false);
  const [ask, setAsk] = useState<ProviderId | "all" | null>(null);
  const run = async (f: () => Promise<unknown>) => { setBusy(true); try { await f(); await reload(); } catch (e) { toast(t(errKey(e))); } setBusy(false); };
  const clear = (p: ProviderId | "all") => run(async () => { const r = await commands.aiClearHistory(p === "all" ? null : p); toast(t("ail.pr.cleared", { n: r.sessions })); setAsk(null); });
  const col = (p: Provider) => (p.integration === "hooks" ? "ail.pr.col.hooks" : p.integration === "localApi" ? "ail.pr.col.ollama" : p.integration === "processOnly" ? "ail.pr.col.process" : "ail.pr.col.none");
  const src = (p: Provider) => (p.integration === "hooks" ? "ail.pr.src.hooks" : p.integration === "localApi" ? "ail.pr.src.local" : p.integration === "processOnly" ? "ail.pr.src.process" : "ail.pr.col.none");
  return <section aria-labelledby="ail-pr-h">
    <h2 id="ail-pr-h" className="ail-h">{t("ail.pr.title")}</h2>
    <p className="overline">{t("ail.pr.defaults")}</p>
    <ul className="ail-defaults">{["prompt", "files", "tasks", "creds", "telemetry"].map((k) => <li key={k}>{t(`ail.pr.def.${k}`)}</li>)}</ul>
    <div className="tblwrap"><table className="dtable"><thead><tr><th scope="col">{t("ail.pr.provider")}</th><th scope="col">{t("ail.pr.connected")}</th><th scope="col">{t("ail.pr.collected")}</th><th scope="col">{t("ail.pr.stored")}</th><th scope="col">{t("ail.pr.source")}</th><th scope="col">{t("ail.pr.actions")}</th></tr></thead>
      <tbody>{ov.providers.map((p) => <tr key={p.id}>
        <td><b>{p.name}</b></td><td>{t(`ail.c.${p.connection}`)}</td><td>{t(col(p))}</td>
        <td>{t(p.integration === "hooks" ? "ail.pr.store.sessions" : "ail.pr.store.none")}</td><td>{t(src(p))}</td>
        <td className="ail-acts">{p.integration === "hooks" && <>
          {p.hooks === "installed" && <button type="button" className="btn btn--sm btn--ghost" disabled={busy} onClick={() => void run(() => commands.aiSetObserve(p.id, !p.observe))}>{t(p.observe ? "ail.p.pause" : "ail.p.resume")}</button>}
          {(p.hooks === "installed" || p.hooks === "partial") && <a className="btn btn--sm btn--ghost" href="#/ai/providers">{t("ail.p.remove.do")}</a>}
          <button type="button" className="btn btn--sm btn--ghost" disabled={busy} onClick={() => setAsk(p.id)}>{t("ail.pr.clearP")}</button></>}
          {p.id === "ollama" && p.connect && <button type="button" className="btn btn--sm btn--ghost" disabled={busy} onClick={() => void run(() => commands.aiSetConnect(p.id, false))}>{t("ail.p.disconnect")}</button>}</td>
      </tr>)}</tbody></table></div>
    <div className="ail-retention">
      <label className="field"><span>{t("ail.pr.retention")}</span><select value={ov.privacy.retentionDays} disabled={busy} onChange={(e) => void run(() => commands.aiSetRetention(Number(e.target.value)))}>
        {[...new Set([1, 7, 14, 30, 90, ov.privacy.retentionDays])].sort((a, b) => a - b).map((d) => <option key={d} value={d}>{t("ail.pr.days", { n: d })}</option>)}</select></label>
      <span className="muted">{t("ail.pr.counts", { s: ov.privacy.sessions, e: ov.privacy.events })}</span>
      <button type="button" className="btn btn--sm" disabled={busy || !ov.privacy.sessions} onClick={() => setAsk("all")}>{t("ail.pr.clearAll")}</button>
    </div>
    {ask && <Modal id="ailclr" title={ask === "all" ? t("ail.pr.clearAll") : `${t("ail.pr.clearP")} · ${providerName(ask)}`} onClose={() => setAsk(null)}>
      <p>{t("ail.pr.clearQ")}</p>
      <div className="dlg__acts"><button type="button" className="btn btn--ghost" onClick={() => setAsk(null)}>{t("ail.no")}</button><button type="button" className="btn btn--primary" disabled={busy} onClick={() => void clear(ask)}>{t("ail.yes")}</button></div>
    </Modal>}
  </section>;
}
