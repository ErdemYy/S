// Session Studio › restore: the preview the user approves, and the run with its separately approved steps.
// #/sessions/preview/<session id>[/<revision>] · /last · /<project id> (the newest session of a project)
import { useEffect, useRef, useState } from "react";
import { commands, type SesCategory, type SesPlan_Serialize as SesPlan, type SesPlanStep_Serialize as SesPlanStep, type SesPoint_Serialize as SesPoint, type SesRun_Serialize as SesRun, type SesStepPlan } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { safeHref } from "../../core/safe";
import { refreshSes, takeResume } from "../../core/session";
import { Empty, Facts, Loading, Note, Sec, act, err, go, ok, useRead } from "./ui";
import { reason } from "./views";

const CATS: SesCategory[] = ["apps", "browser", "terminals", "services", "ai", "knowledge", "research", "focus"];

/** The session a link means. */
async function target(sel: string): Promise<SesPoint | null> {
  const [id, rev] = sel.split("/");
  if (/^se[0-9a-f]{16}$/.test(id)) return { id, revision: rev && /^\d{1,6}$/.test(rev) ? Number(rev) : null };
  const l = (await commands.sessionList()).filter((x) => !x.archived && !x.template && !x.damaged && (id === "last" || !id || x.projectId === id));
  const at = (x: (typeof l)[number]) => Math.max(x.updatedAt ?? 0, x.lastRestored ?? 0);
  l.sort((a, b) => at(b) - at(a));
  return l[0] ? { id: l[0].id, revision: null } : null;
}

export function Preview({ sel }: { sel: string }) {
  const [plan, setPlan] = useState<SesPlan | null>(null); const [fail, setFail] = useState<string | null>(null); const [empty, setEmpty] = useState(false); const [busy, setBusy] = useState(false);
  const [off, setOff] = useState<Set<string>>(new Set()); const [pick, setPick] = useState<Record<string, string>>({}); const [ai, setAi] = useState<Set<string>>(new Set());
  const point = useRef<SesPoint | null>(null); const resume = useRef<string | null>(null); const seq = useRef(0);
  const load = async (ex: Set<string>) => {
    if (!point.current) return;
    const my = ++seq.current; setBusy(true);
    try { const p = await commands.sessionPrepareRestore(point.current, [...ex], resume.current); if (my !== seq.current) return; setPlan(p); setFail(null); setPick({}); setAi(new Set()); if (resume.current) setOff(new Set(p.steps.filter((x) => !x.selected).map((x) => x.key))); }
    catch (e) { if (my === seq.current) { setPlan(null); setFail(err(e)); } }
    if (my === seq.current) setBusy(false);
  };
  useEffect(() => {
    let dead = false;
    void target(sel).then((p) => { if (dead) return; if (!p) { setEmpty(true); return; } point.current = p; resume.current ??= takeResume(p.id); void load(new Set()); }, (e) => { if (!dead) setFail(err(e)); });
    return () => { dead = true; seq.current++; void commands.sessionDropRestore().catch(() => {}); };
  }, [sel]);
  if (empty) return <Empty title={t("ses.none.title")} text={t("ses.none.text")}><a className="btn btn--primary" href="#/sessions/capture">{t("ses.v.capture")}</a></Empty>;
  if (!plan) return <><Loading e={fail} />{fail && <button type="button" className="btn" onClick={() => void load(off)}>{t("ses.pv.again")}</button>}</>;
  const toggle = (keys: string[], on: boolean) => { const n = new Set(off); for (const k of keys) if (on) n.delete(k); else n.add(k); setOff(n); void load(n); };
  const usable = (s: SesPlanStep) => s.ready !== "unavailable";
  const run = async () => {
    const my = plan; setBusy(true);
    const r = await act(commands.sessionRestore({ token: my.token, digest: my.digest, choices: Object.entries(pick).filter(([, w]) => w).map(([key, window]) => ({ key, window })), ai: [...ai] }));
    setBusy(false);
    if (r) { void refreshSes(); go("#/sessions/run"); } else void load(off);
  };
  const doing = plan.steps.filter((x) => x.selected && usable(x));
  return <>
    <Sec title={plan.name} aside={plan.ofRevision !== null ? <small>{t("ses.rev.n", { n: plan.ofRevision })}</small> : undefined}>
      {plan.notes.nextSteps && <p className="se-next se-next--big">{plan.notes.nextSteps}</p>}
      {resume.current && <p className="uni-note">{t("ses.rc.resume")}</p>}
      {plan.warnings.map((w) => <p key={w} className="dv-warn">{reason(w) || w}</p>)}
    </Sec>
    {plan.steps.length === 0 && <p className="uni-empty">{t("ses.pv.nothing")}</p>}
    {CATS.map((c) => { const steps = plan.steps.filter((x) => x.category === c); if (!steps.length) return null; const on = steps.some((x) => x.selected);
      return <fieldset key={c} className="se-edit se-cat"><legend><label className="se-check"><input type="checkbox" checked={on} disabled={busy} onChange={(e) => toggle(steps.map((x) => x.key), e.target.checked)} />{t(`ses.c.${c}`)}</label></legend>
        <small className="vs-hint">{t(`ses.pv.${c}`)}</small>
        <ul className="se-plan">{steps.map((x) => <li key={x.key} data-ready={x.ready} data-on={x.selected || undefined}>
          <label className="se-check"><input type="checkbox" checked={x.selected} disabled={busy} onChange={(e) => toggle([x.key], e.target.checked)} /><span>{x.label}</span></label>
          <span className="se-act">{x.ready === "ready" ? t(`ses.a.${x.action}`) : t(`ses.rd.${x.ready}`)}</span>
          {x.reason && <small>{reason(x.reason)}</small>}
          {x.details.length > 0 && <ul className="se-det">{x.details.map((d, i) => <li key={i}><b>{t(`ses.dt.${d.k}`)}</b> {d.v && <span className={d.k === "tab" || d.k === "program" || d.k === "args" || d.k === "folder" ? "mono" : undefined}>{d.v}</span>}</li>)}</ul>}
          {x.candidates.length > 0 && <label className="vs-q">{t("ses.pv.choose")}<select value={pick[x.key] ?? ""} onChange={(e) => setPick({ ...pick, [x.key]: e.target.value })}><option value="">{t("ses.pv.chooseNone")}</option>{x.candidates.map((w) => <option key={w.token} value={w.token}>{w.label}</option>)}</select></label>}
          {x.ai && <label className="se-check"><input type="checkbox" checked={ai.has(x.key)} onChange={(e) => { const n = new Set(ai); if (e.target.checked) n.add(x.key); else n.delete(x.key); setAi(n); }} /><span>{t("ses.pv.aiApp")}</span></label>}
        </li>)}</ul></fieldset>; })}
    <Note>{t("ses.pv.note")}</Note>
    <div className="dv-acts se-bar"><span className="se-meta" role="status">{t("ses.pv.total", { n: doing.length })}{plan.memoryLoad !== null ? ` · ${t("ses.pv.memory", { n: plan.memoryLoad })}` : ""}</span><a className="btn" href="#/sessions">{t("ses.cancel")}</a><button type="button" className="btn btn--primary" disabled={busy || plan.steps.every((x) => !x.selected)} onClick={() => void run()}>{t("ses.pv.go")}</button></div>
  </>;
}

// ── the run ──
export function RunView({ tick }: { tick: number }) {
  const r = useRead(() => commands.sessionGetRun(), String(tick)); const [ask, setAsk] = useState<SesStepPlan | null>(null); const [busy, setBusy] = useState(false);
  const x: SesRun | null = r.data;
  useEffect(() => { if (ask && x && !x.steps.some((s) => s.key === ask.key && s.state === "awaitingApproval")) setAsk(null); }, [x, ask]);
  if (!x) return r.err ? <Loading e={r.err} /> : <Empty title={t("ses.run.none")} text={t("ses.run.none.d")}><a className="btn" href="#/sessions">{t("ses.v.home")}</a></Empty>;
  const open = x.state === "running" || x.state === "awaitingApproval"; const waiting = x.steps.some((s) => s.state === "awaitingApproval");
  const prepare = async (k: string) => { setBusy(true); const p = await act(commands.sessionPrepareStep(x.id, k)); setBusy(false); if (p) setAsk(p); };
  const yes = async () => { if (!ask) return; const tk = ask.token; setAsk(null); setBusy(true); await act(commands.sessionRunStep(tk)); setBusy(false); r.reload(); };
  const skip = async (k: string) => { if (await ok(commands.sessionSkipStep(x.id, k))) r.reload(); };
  return <Sec title={x.name} aside={<span className="rs-stage" data-s={x.state} role="status">{t(`ses.rs.${x.state}`)}</span>}>
    <ol className="se-steps se-steps--run">{x.steps.map((s) => { const h = s.href ? safeHref(s.href) : null; return <li key={s.key} data-s={s.state}>
      <span className="se-st" data-s={s.state}>{t(`ses.ss.${s.state}`)}</span><span>{s.label}</span>
      <small>{[t(`ses.c.${s.category}`), reason(s.reason)].filter(Boolean).join(" · ")}</small>
      <span className="dv-acts">{h && <a className="btn" href={h}>{t("ses.open")}</a>}
        {s.state === "awaitingApproval" && ask?.key !== s.key && <><button type="button" className="btn" disabled={busy || x.state === "running"} onClick={() => void prepare(s.key)}>{t("ses.run.review")}</button><button type="button" className="btn" disabled={x.state === "running"} onClick={() => void skip(s.key)}>{t("ses.run.skip")}</button></>}</span>
      {ask?.key === s.key && <div className="vs-plan rs-consent" role="group" aria-label={t("ses.run.ask", { t: ask.label })} tabIndex={-1} ref={(el) => el?.focus()}><h3>{t("ses.run.ask", { t: ask.label })}</h3>
        <Facts rows={ask.details.map((d) => [t(`ses.dt.${d.k}`), d.v || "✓"])} />{ask.warnings.map((w) => <p key={w} className="dv-warn">{reason(w) || w}</p>)}
        <div className="dv-acts"><button type="button" className="btn" onClick={() => setAsk(null)}>{t("ses.cancel")}</button><button type="button" className="btn btn--primary" onClick={() => void yes()}>{t("ses.run.start")}</button></div></div>}
    </li>; })}</ol>
    {waiting && x.state === "awaitingApproval" && <Note>{t("ses.run.waiting")}</Note>}
    {x.state === "partial" && <Note>{t("ses.run.partial")}</Note>}
    <div className="dv-acts">{open && <button type="button" className="btn" onClick={() => void act(commands.sessionCancelRestore()).then((y) => { if (y) toast(t("ses.run.cancelled")); })}>{t(x.state === "running" ? "ses.run.cancel" : "ses.run.finish")}</button>}{!open && <><a className="btn" href={`#/sessions/session/${x.sessionId}`}>{t("ses.v.session")}</a><a className="btn" href="#/sessions/history">{t("ses.v.history")}</a></>}</div>
    <Note>{t("ses.run.note")}</Note>
  </Sec>;
}
