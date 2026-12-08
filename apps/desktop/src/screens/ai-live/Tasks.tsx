// Phase 15 — AI Task Studio inside the approved AI Center (ADR-0025). New tabs only (Tasks, Review, Teams); the
// office, sessions, activity, providers and privacy views are unchanged.
// - Nothing runs from here without the plan dialog: the user sees the exact prompt, provider, project, access, who
//   enforces it, the argument list (paths hidden), limits and notes, then approves once (single-use token).
// - AI text, provider claims and S-verified evidence are shown apart. "All tests passed" in a summary is AI text.
// - Every string from a task, provider or result is rendered as React text (never HTML). No progress is invented.
import { useEffect, useMemo, useState } from "react";
import {
  commands, type AiTask_Serialize as Task, type AiTaskDraft_Deserialize as Draft, type AiExecPlan_Serialize as ExecPlan,
  type AiWorkspacePlan as WsPlan, type AiStopPlan as StopPlan, type AiTaskDetail_Serialize as Detail, type AiTaskType,
  type AiTaskScope, type AiTaskGate, type AiDept, type ProviderId, type AiRegistry_Serialize as Registry,
  type AiAgentProfile_Serialize as Agent, type AiTeam_Serialize as Team, type AiTaskSettings, type AiReviewCenter_Serialize as Review,
  type AiDiff, type AiProviderCaps_Serialize as Caps, type AiTaskState, type AiDepKind,
} from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { pageHidden } from "../../core/visibility";
import { toast } from "../../components/ui";
import { onTasks, tasksState, reload, errKey, isLive, isDone, LIVE, QUEUE, DONE, visualOf, elapsed } from "../../ai/tasks";
import { projectsState, onProjects } from "../../projects/live";
import { Modal } from "../workspaces-live/Modal";
import { DEPTS, fmtTime, projectName } from "./shared";
import "../../core/i18n-orch";

const TYPES: AiTaskType[] = ["codeReview", "research", "documentation", "frontend", "backend", "testing", "securityReview", "gameDev", "design", "general"];
const GATES: AiTaskGate[] = ["auto", "review", "manual"];
const ID = /^(tk|ag|tm)[0-9a-f]{16}$/;

function useTasks() {
  const [, set] = useState(0);
  useEffect(() => onTasks(() => set((x) => x + 1)), []);
  useEffect(() => onProjects(() => set((x) => x + 1)), []);
  return tasksState();
}

async function attempt<T>(f: () => Promise<T>, ok?: string): Promise<T | undefined> {
  try { const r = await f(); if (ok) toast(t(ok)); return r; } catch (e) { toast(t(errKey(e))); return undefined; }
}

export function TaskState({ s }: { s: AiTaskState }) {
  return <span className={`tstate tstate--${visualOf(s)}`}><i aria-hidden="true" />{t(`ot.st.${s}`)}</span>;
}

const capsOf = (p: ProviderId) => tasksState().overview?.providers.find((c) => c.provider === p);
const pname = (p: ProviderId) => capsOf(p)?.name ?? p;

// ── Tasks view ──

export function TasksView({ sel }: { sel: string }) {
  const s = useTasks();
  const [mode, setMode] = useState<"board" | "list">("board");
  const [picked, setPicked] = useState<string[]>([]);
  const [plan, setPlan] = useState<ExecPlan | null>(null);
  const ov = s.overview;
  if (!s.loaded) return <p className="muted" role="status">{t("ot.loading")}</p>;
  if (s.error || !ov) return <div className="empty" role="alert">{t(s.error ?? "orch.e.invalid")}</div>;
  if (sel === "new" || sel.startsWith("edit/")) {
    const id = sel.startsWith("edit/") ? sel.slice(5) : "";
    const task = id ? ov.tasks.find((x) => x.id === id) : undefined;
    return <TaskForm key={sel} task={task} />;
  }
  if (ID.test(sel)) return <TaskDetail id={sel} />;
  const toggle = (id: string) => setPicked((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id].slice(-12)));
  const askPlan = async (ids: string[]) => { const p = await attempt(() => commands.orchPlanTasks(ids)); if (p) { setPlan(p); void reload(); } };
  return <section className="ot" aria-labelledby="ot-h">
    <h2 id="ot-h" className="ail-h">{t("ot.kicker")}</h2>
    <p className="muted">{t("ot.sub")}</p>
    {ov.memoryOnly && <p className="ai-note" role="status">{t("ot.memoryOnly")}</p>}
    {ov.paused.map((p) => <p key={p} className="ai-note ot-paused" role="status">{t("ot.paused", { p: pname(p) })}
      <button type="button" className="btn btn--sm btn--ghost" onClick={() => void attempt(async () => { await commands.orchResumeProvider(p); await reload(); })}>{t("ot.resume")}</button></p>)}
    <dl className="ot-sum">
      <div><dt>{t("ot.sum.active")}</dt><dd className="num">{ov.active}</dd></div>
      <div><dt>{t("ot.sum.approval")}</dt><dd className="num">{ov.awaitingApproval}</dd></div>
      <div><dt>{t("ot.sum.waiting")}</dt><dd className="num">{ov.waitingUser}</dd></div>
      <div><dt>{t("ot.sum.today")}</dt><dd className="num">{ov.started24h} / {ov.settings.limits.dailyTasks}</dd></div>
    </dl>
    <div className="toolbar" role="toolbar" aria-label={t("ot.kicker")}>
      <a className="btn btn--primary btn--sm" href="#/ai/tasks/new">{t("ot.new")}</a>
      <div className="seg" role="radiogroup" aria-label={t("ot.board")}>
        <button type="button" role="radio" aria-checked={mode === "board"} onClick={() => setMode("board")}>{t("ot.board")}</button>
        <button type="button" role="radio" aria-checked={mode === "list"} onClick={() => setMode("list")}>{t("ot.list")}</button>
      </div>
      {picked.length > 0 && <>
        <button type="button" className="btn btn--sm" onClick={() => void askPlan(picked)}>{t("ot.planSel", { n: picked.length })}</button>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => setPicked([])}>{t("ot.clearSel")}</button></>}
    </div>
    {!ov.tasks.length ? <div className="empty">{t("ot.empty")}</div>
      : mode === "board" ? <Board tasks={ov.tasks} picked={picked} toggle={toggle} />
      : <TaskTable tasks={ov.tasks} picked={picked} toggle={toggle} />}
    <Providers caps={ov.providers} />
    {plan && <PlanDialog plan={plan} onClose={() => { setPlan(null); setPicked([]); void reload(); }} />}
  </section>;
}

function Board({ tasks, picked, toggle }: { tasks: Task[]; picked: string[]; toggle: (id: string) => void }) {
  const cols: [string, (x: Task) => boolean][] = [
    ["draft", (x) => x.state === "draft"],
    ["approval", (x) => x.state === "awaitingApproval"],
    ["queue", (x) => QUEUE.includes(x.state)],
    ["live", (x) => LIVE.includes(x.state)],
    ["done", (x) => DONE.includes(x.state)],
  ];
  return <div className="ot-board">{cols.map(([k, f]) => {
    const list = tasks.filter(f);
    return <section key={k} className="ot-col" aria-labelledby={`ot-c-${k}`}>
      <h3 id={`ot-c-${k}`}>{t(`ot.col.${k}`)} <small className="num">{list.length}</small></h3>
      {list.length ? <ul>{list.slice(0, 40).map((x) => <li key={x.id}><Card task={x} picked={picked.includes(x.id)} toggle={toggle} /></li>)}</ul> : <p className="muted ail-small">{t("ot.emptyCol")}</p>}
    </section>;
  })}</div>;
}

function Card({ task: x, picked, toggle }: { task: Task; picked: boolean; toggle: (id: string) => void }) {
  return <article className={`ot-card${picked ? " is-picked" : ""}`}>
    <header>{x.state === "draft" && <input type="checkbox" checked={picked} onChange={() => toggle(x.id)} aria-label={x.title} />}<a href={`#/ai/tasks/${x.id}`}>{x.title}</a></header>
    <p><TaskState s={x.state} /> · {pname(x.provider)}{x.projectId ? ` · ${projectName(x.projectId)}` : ""}</p>
    {x.waiting && <p className="muted ail-small">{t(x.waiting)}</p>}
    {x.error && <p className="ail-small ot-err">{t(`orch.err.${x.error}`)}</p>}
    {x.review === "pending" && <p className="ail-small">{t("ot.rv.pending")}</p>}
    {x.origin !== "user" && <p className="ail-small muted">{t(`ot.origin.${x.origin}`)}</p>}
  </article>;
}

function TaskTable({ tasks, picked, toggle }: { tasks: Task[]; picked: string[]; toggle: (id: string) => void }) {
  return <div className="tblwrap"><table className="dtable"><thead><tr><th scope="col"><span className="sr-only">{t("ot.planSel", { n: "" })}</span></th><th scope="col">{t("ot.f.title")}</th><th scope="col">{t("ot.d.state")}</th><th scope="col">{t("ot.d.provider")}</th><th scope="col">{t("ot.d.project")}</th><th scope="col">{t("ot.d.type")}</th><th scope="col">{t("ot.d.elapsed")}</th><th scope="col">{t("ot.d.created")}</th></tr></thead>
    <tbody>{tasks.map((x) => <tr key={x.id}>
      <td>{x.state === "draft" && <input type="checkbox" checked={picked.includes(x.id)} onChange={() => toggle(x.id)} aria-label={x.title} />}</td>
      <td><a href={`#/ai/tasks/${x.id}`}>{x.title}</a></td><td><TaskState s={x.state} /></td><td>{pname(x.provider)}</td>
      <td>{x.projectId ? projectName(x.projectId) : "—"}</td><td>{t(`ot.ty.${x.taskType}`)}</td><td className="num">{elapsed(x) ?? "—"}</td><td>{fmtTime(x.createdAt)}</td>
    </tr>)}</tbody></table></div>;
}

function Providers({ caps }: { caps: Caps[] }) {
  const copyKeys = (c: Caps) => c.setup.map((k) => t(k)).join(" ");
  return <details className="ot-provs"><summary>{t("ot.providers")}</summary>
    <ul>{caps.map((c) => <li key={c.provider}>
      <b>{c.name}</b> · {t(`ot.lvl.${c.level}`)} · {t(c.dispatch ? "ot.dispatch" : "ot.noDispatch")}
      {c.synthetic && <span className="mock-badge" title={t("ot.syntheticD")}>{t("ot.synthetic")}</span>}
      {c.version && <span className="muted"> · {t("ot.version")} <span lang="en">{c.version}</span></span>}
      {c.reason && <span className="muted"> · {t(c.reason)}</span>}
      <br /><small className="muted">{t("ot.sc.readOnly")}: {t(`ot.enf.${c.readOnly}`)} · {t("ot.sc.workspaceWrite")}: {t(`ot.enf.${c.workspaceWrite}`)}</small>
      {c.setup.length > 0 && <><br /><small className="muted">{t("ot.setup")}: {copyKeys(c)}</small></>}
    </li>)}</ul>
  </details>;
}

// ── Draft form ──

/** Installed provider S does not run tasks for but whose own interactive session the user can use (copy the task). */
const manual = (c: Caps) => c.installed && c.level === "launchOnly";

function TaskForm({ task }: { task?: Task }) {
  const ov = tasksState().overview!;
  const [reg, setReg] = useState<Registry | null>(null);
  useEffect(() => { void attempt(() => commands.orchListRegistry()).then((r) => r && setReg(r)); }, []);
  const dispatchable = ov.providers.filter((c) => c.dispatch);
  const [d, setD] = useState<Draft>(() => task ? {
    id: task.id, title: task.title, objective: task.objective, instructions: task.instructions, provider: task.provider, agentId: task.agentId,
    model: task.model, projectId: task.projectId, dept: task.dept, taskType: task.taskType, scope: task.scope, deps: task.deps, gate: task.gate, maxMinutes: task.maxMinutes,
  } : { title: "", objective: "", instructions: "", provider: dispatchable[0]?.provider ?? "claude", agentId: null, model: null, projectId: null, dept: null, taskType: "codeReview", scope: "readOnly", deps: [], gate: "auto", maxMinutes: 0 });
  const [busy, setBusy] = useState(false);
  const up = (p: Partial<Draft>) => setD((x) => ({ ...x, ...p }));
  const caps = capsOf(d.provider);
  const writeOk = caps?.workspaceWrite !== "notEnforced" && !!d.projectId;
  const others = ov.tasks.filter((x) => x.id !== d.id && !isDone(x));
  const projects = projectsState().projects;
  const save = async () => {
    setBusy(true);
    const r = await attempt(() => commands.orchSetDraft({ ...d, model: d.model?.trim() || null }), "ot.f.saved");
    setBusy(false);
    if (r) { await reload(); location.hash = `#/ai/tasks/${r.id}`; }
  };
  return <section className="ot-form" aria-labelledby="otf-h">
    <p><a href="#/ai/tasks">← {t("ot.d.back")}</a></p>
    <h2 id="otf-h" className="ail-h">{task ? t("ot.a.edit") : t("ot.new")}</h2>
    {task && <p className="ai-note">{t("ot.f.editNote")}</p>}
    <div className="ot-grid">
      <label className="field"><span>{t("ot.f.title")}</span><input value={d.title} maxLength={120} onChange={(e) => up({ title: e.target.value })} /></label>
      <label className="field"><span>{t("ot.f.provider")}</span><select value={d.provider} onChange={(e) => up({ provider: e.target.value as ProviderId, scope: "readOnly" })}>
        {ov.providers.map((c) => <option key={c.provider} value={c.provider} disabled={!c.dispatch && !(manual(c) && !task)}>{c.name}{c.dispatch ? "" : ` — ${t(manual(c) ? "ot.manualOnly" : c.reason ?? "ot.noDispatch")}`}</option>)}</select></label>
      <label className="field"><span>{t("ot.f.agent")}</span><select value={d.agentId ?? ""} onChange={(e) => {
        const a = reg?.agents.find((x) => x.id === e.target.value);
        up(a ? { agentId: a.id, provider: a.provider, dept: a.dept, model: a.model, scope: a.defaultScope === "workspaceWrite" && d.projectId ? "workspaceWrite" : "readOnly" } : { agentId: null });
      }}><option value="">{t("ot.f.noAgent")}</option>{reg?.agents.filter((a) => a.enabled).map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select></label>
      <label className="field"><span>{t("ot.f.model")}</span><input value={d.model ?? ""} maxLength={64} placeholder={t("ot.f.modelHint")} lang="en" onChange={(e) => up({ model: e.target.value })} /></label>
      <label className="field"><span>{t("ot.f.project")}</span><select value={d.projectId ?? ""} onChange={(e) => up({ projectId: e.target.value || null, scope: e.target.value ? d.scope : "readOnly" })}>
        <option value="">{t("ot.f.noProject")}</option>{projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
      <label className="field"><span>{t("ot.f.type")}</span><select value={d.taskType} onChange={(e) => up({ taskType: e.target.value as AiTaskType })}>{TYPES.map((x) => <option key={x} value={x}>{t(`ot.ty.${x}`)}</option>)}</select></label>
      <label className="field"><span>{t("ot.f.dept")}</span><select value={d.dept ?? ""} onChange={(e) => up({ dept: (e.target.value || null) as AiDept | null })}><option value="">—</option>{DEPTS.map((x) => <option key={x} value={x}>{t(`ail.d.${x}`)}</option>)}</select></label>
      <label className="field"><span>{t("ot.f.minutes")}</span><input type="number" min={0} max={ov.settings.limits.maxMinutes} value={d.maxMinutes} onChange={(e) => up({ maxMinutes: Math.max(0, Math.min(240, Number(e.target.value) || 0)) })} /></label>
    </div>
    <fieldset className="ot-scope"><legend>{t("ot.f.scope")}</legend>
      {(["readOnly", "workspaceWrite"] as AiTaskScope[]).map((sc) => {
        const enf = sc === "readOnly" ? caps?.readOnly : caps?.workspaceWrite;
        const off = enf === "notEnforced" || (sc === "workspaceWrite" && !writeOk);
        return <label key={sc} className="ail-check"><input type="radio" name="ot-scope" checked={d.scope === sc} disabled={off} onChange={() => up({ scope: sc })} /> <b>{t(`ot.sc.${sc}`)}</b>
          <small className="muted"> · {t(`ot.sc.${sc}D`)}{enf ? ` · ${t(`ot.enf.${enf}`)}` : ""}</small></label>;
      })}
    </fieldset>
    <label className="field ail-field"><span>{t("ot.f.objective")}</span><textarea rows={2} maxLength={2000} value={d.objective} onChange={(e) => up({ objective: e.target.value })} /></label>
    <label className="field ail-field"><span>{t("ot.f.instructions")}</span><textarea rows={8} maxLength={16000} value={d.instructions} onChange={(e) => up({ instructions: e.target.value })} /></label>
    <fieldset className="ot-deps"><legend>{t("ot.f.deps")}</legend>
      {d.deps.map((dep, i) => <div key={i} className="ot-dep">
        <select value={dep.task} onChange={(e) => up({ deps: d.deps.map((x, j) => (j === i ? { ...x, task: e.target.value } : x)) })}>{others.map((o) => <option key={o.id} value={o.id}>{o.title}</option>)}</select>
        <select value={dep.kind} onChange={(e) => up({ deps: d.deps.map((x, j) => (j === i ? { ...x, kind: e.target.value as AiDepKind } : x)) })}>
          <option value="afterSuccess">{t("ot.dep.afterSuccess")}</option><option value="afterFailure">{t("ot.dep.afterFailure")}</option></select>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => up({ deps: d.deps.filter((_, j) => j !== i) })}>{t("ot.t.remove")}</button></div>)}
      {others.length > 0 && d.deps.length < 8 && <button type="button" className="btn btn--sm btn--ghost" onClick={() => up({ deps: [...d.deps, { task: others[0].id, kind: "afterSuccess" }] })}>{t("ot.f.addDep")}</button>}
      <label className="field"><span>{t("ot.f.gate")}</span><select value={d.gate} onChange={(e) => up({ gate: e.target.value as AiTaskGate })}>{GATES.map((g) => <option key={g} value={g}>{t(`ot.gate.${g}`)}</option>)}</select></label>
    </fieldset>
    {caps && !caps.dispatch && manual(caps) && <p className="ai-note" role="note">{t(caps.reason ?? "ot.noDispatch")} {caps.setup.map((k) => t(k)).join(" ")}</p>}
    <div className="sheet__acts"><a className="btn btn--ghost" href={task ? `#/ai/tasks/${task.id}` : "#/ai/tasks"}>{t("ot.f.cancel")}</a>
      {caps && !caps.dispatch && manual(caps)
        // fail-closed provider (e.g. Codex, ORC-03): S runs nothing; the user copies the task into the provider's own
        // interactive session, which asks for its own approvals
        ? <button type="button" className="btn btn--primary" disabled={!d.title.trim() || !d.instructions.trim()} onClick={() => void navigator.clipboard.writeText(`${d.title}

${d.objective}

${d.instructions}`).then(() => toast(t("ot.copied")), () => toast(t("ot.copyFailed")))}>{t("ot.copyTask")}</button>
        : <button type="button" className="btn btn--primary" disabled={busy || !d.title.trim() || !d.instructions.trim() || !caps?.dispatch} onClick={() => void save()}>{t("ot.f.save")}</button>}</div>
  </section>;
}

// ── Detail ──

function TaskDetail({ id }: { id: string }) {
  const s = useTasks();
  const [d, setD] = useState<Detail | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [plan, setPlan] = useState<ExecPlan | null>(null);
  const [ws, setWs] = useState<WsPlan | null>(null);
  const [stop, setStop] = useState<StopPlan | null>(null);
  const [diff, setDiff] = useState<AiDiff | null>(null);
  const [, tick] = useState(0);
  useEffect(() => {
    let dead = false;
    commands.orchGetTask(id).then((r) => { if (!dead) { setD(r); setErr(null); } }).catch((e) => { if (!dead) setErr(errKey(e)); });
    return () => { dead = true; };
  }, [id, s.seq]);
  // elapsed time counts locally from the engine's start time (1 s) only while the task is live
  // Phase 19: the elapsed-time ticker does no work while the window is hidden / minimised
  useEffect(() => { if (!d || !isLive(d.task)) return; const h = setInterval(() => { if (!pageHidden()) tick((x) => x + 1); }, 1000); return () => clearInterval(h); }, [d]);
  if (err) return <div className="empty" role="alert">{t(err)} <a href="#/ai/tasks">{t("ot.d.back")}</a></div>;
  if (!d) return <p className="muted" role="status">{t("ot.loading")}</p>;
  const x = d.task;
  const act = async (f: () => Promise<unknown>, ok?: string) => { await attempt(f, ok); await reload(); };
  const copy = async () => { try { await navigator.clipboard.writeText(`${x.title}\n\n${x.objective}\n\n${x.instructions}`); toast(t("ot.copied")); } catch { toast(t("ot.copyFailed")); } };
  const u = x.usage;
  const r = d.result;
  return <section className="ot-detail" aria-labelledby="otd-h">
    <p><a href="#/ai/tasks">← {t("ot.d.back")}</a></p>
    <h2 id="otd-h" className="ail-h">{x.title}</h2>
    <p><TaskState s={x.state} />{x.cancelRequested && <span className="muted"> · {t("orch.w.cancelling")}</span>}{x.waiting && <span className="muted"> · {t(x.waiting)}</span>}{x.error && <span className="ot-err"> · {t(`orch.err.${x.error}`)}</span>}</p>
    <div className="sheet__acts">
      {x.state === "draft" && <>
        <button type="button" className="btn btn--primary btn--sm" onClick={() => void attempt(() => commands.orchPlanTasks([x.id])).then((p) => { if (p) setPlan(p); void reload(); })}>{t("ot.a.plan")}</button>
        <a className="btn btn--sm" href={`#/ai/tasks/edit/${x.id}`}>{t("ot.a.edit")}</a>
        {x.scope === "workspaceWrite" && !x.workspace && <button type="button" className="btn btn--sm" onClick={() => void attempt(() => commands.orchPlanWorkspace(x.id)).then((p) => p && setWs(p))}>{t("ot.a.prepareWs")}</button>}
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => void act(() => commands.orchDeleteTask(x.id), "ot.a.deleted").then(() => { location.hash = "#/ai/tasks"; })}>{t("ot.a.delete")}</button></>}
      {x.state === "waitingForUser" && x.waiting === "orch.w.manual" && <button type="button" className="btn btn--primary btn--sm" onClick={() => void act(() => commands.orchStartGated(x.id))}>{t("ot.a.start")}</button>}
      {!isDone(x) && x.state !== "draft" && !x.cancelRequested && <button type="button" className="btn btn--sm" onClick={() => void act(() => commands.orchCancelTask(x.id), isLive(x) ? "ot.a.cancelSent" : undefined)}>{t("ot.a.cancel")}</button>}
      {d.canStop && <button type="button" className="btn btn--sm" onClick={() => void attempt(() => commands.orchPlanStop(x.id)).then((p) => p && setStop(p))}>{t("ot.a.stop")}</button>}
      {isDone(x) && !x.contentDropped && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void act(() => commands.orchCreateCopy(x.id, false), "ot.f.saved")}>{t("ot.a.copy")}</button>}
      {d.canResume && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void act(() => commands.orchCreateCopy(x.id, true), "ot.f.saved")}>{t("ot.a.resume")}</button>}
      {!x.contentDropped && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void copy()}>{t("ot.copyTask")}</button>}
    </div>
    <dl className="sheet__dl ot-dl">
      <div><dt>{t("ot.d.provider")}</dt><dd>{pname(x.provider)}{x.model && <span lang="en"> · {x.model}</span>}</dd></div>
      <div><dt>{t("ot.d.project")}</dt><dd>{x.projectId ? <a href={`#/projects/${encodeURIComponent(x.projectId)}`}>{d.project ?? projectName(x.projectId)}</a> : t("ot.f.noProject")}</dd></div>
      <div><dt>{t("ot.d.type")}</dt><dd>{t(`ot.ty.${x.taskType}`)}{x.dept ? ` · ${t(`ail.d.${x.dept}`)}` : ""}</dd></div>
      <div><dt>{t("ot.d.scope")}</dt><dd>{t(`ot.sc.${x.scope}`)}</dd></div>
      <div><dt>{t("ot.d.workspace")}</dt><dd>{!x.workspace ? t(x.scope === "readOnly" ? "ot.d.wsProject" : "ot.d.wsNone") : x.workspace.kind === "project" ? t("ot.d.wsProject")
        : <><span lang="en" className="mono">{x.workspace.branch}</span> · <span className="mono">{x.workspace.base.slice(0, 10)}</span> · <span className="mono">{x.workspace.folder}</span></>}</dd></div>
      <div><dt>{t("ot.d.approval")}</dt><dd>{t(`ot.ap.${x.approval}`)} · {t("ot.d.version")} {x.version}</dd></div>
      <div><dt>{t("ot.d.origin")}</dt><dd>{t(`ot.origin.${x.origin}`)}</dd></div>
      <div><dt>{t("ot.d.created")}</dt><dd>{fmtTime(x.createdAt)}</dd></div>
      {x.startedAt && <div><dt>{t("ot.d.started")}</dt><dd>{fmtTime(x.startedAt)} · {elapsed(x)}</dd></div>}
      {x.endedAt && <div><dt>{t("ot.d.ended")}</dt><dd>{fmtTime(x.endedAt)}</dd></div>}
      {x.exitCode !== null && <div><dt>{t("ot.d.exit")}</dt><dd className="num">{x.exitCode}</dd></div>}
      {x.sessionId && <div><dt>{t("ot.d.session")}</dt><dd className="mono">{x.sessionId}</dd></div>}
      <div><dt>{t("ot.d.usage")}</dt><dd>{u && (u.inputTokens !== null || u.outputTokens !== null) ? <>
        {t("ot.d.tokens", { i: u.inputTokens ?? "—", o: u.outputTokens ?? "—" })}{u.cachedInputTokens ? ` · ${t("ot.d.cached", { n: u.cachedInputTokens })}` : ""}{u.turns ? ` · ${t("ot.d.turns", { n: u.turns })}` : ""}
        {u.providerCostEstimateUsd !== null && <><br /><small className="muted">{t("ot.d.cost", { v: u.providerCostEstimateUsd.toFixed(4) })}</small></>}</> : <span className="muted">{t("ot.d.noUsage")}</span>}</dd></div>
    </dl>
    {x.deps.length > 0 && <p className="muted">{t("ot.f.deps")}: {x.deps.map((dp) => <a key={dp.task} href={`#/ai/tasks/${dp.task}`}>{s.overview?.tasks.find((o) => o.id === dp.task)?.title ?? dp.task} ({t(`ot.dep.${dp.kind}`)})</a>)} · {t(`ot.gate.${x.gate}`)}</p>}
    {d.dependents.length > 0 && <p className="muted">{t("ot.d.dependents")}: {d.dependents.map((o) => <a key={o} href={`#/ai/tasks/${o}`}>{s.overview?.tasks.find((y) => y.id === o)?.title ?? o} </a>)}</p>}
    <h3 className="ot-h3">{t("ot.d.instructions")}</h3>
    {x.contentDropped ? <p className="muted">{t("ot.d.contentDropped")}</p> : <pre className="ot-pre">{x.objective ? `${x.objective}\n\n` : ""}{x.instructions}</pre>}
    <h3 className="ot-h3">{t("ot.d.live")}</h3>
    {d.events.length ? <ol className="ail-stream ot-events" aria-live="polite">{d.events.slice(-60).map((e, i) => <li key={i}><time>{fmtTime(e.at)}</time><span>{e.kind === "policy" && e.text.startsWith("orch.pv.") ? t(e.text.split(":")[0], { x: e.text.split(":").slice(1).join(":") }) : e.text}</span><span className="muted" lang="en">{e.kind}</span><span /></li>)}</ol>
      : <p className="muted">{x.lastEvent?.startsWith("orch.pv.") ? t(x.lastEvent.split(":")[0], { x: x.lastEvent.split(":").slice(1).join(":") }) : x.lastEvent ?? t("ot.d.noEvents")}</p>}
    {r && <>
      <h3 className="ot-h3">{t("ot.d.result")}</h3>
      <section className="ot-ai" aria-label={t("ot.d.aiText")}><p className="overline">{t("ot.d.aiText")}</p><pre className="ot-pre">{r.summary}</pre>{r.summaryTruncated && <p className="muted ail-small">{t("ot.d.truncated")}</p>}
        <p className="ail-small">{t("ot.d.providerSuccess")}: {r.providerSuccess === null ? t("ot.d.unknown") : t(r.providerSuccess ? "ot.d.yes" : "ot.d.no")}</p>
        {r.claimedFiles.length > 0 && <><p className="overline">{t("ot.d.claimed")}</p><ul className="ot-files">{r.claimedFiles.map((f) => <li key={f} className="mono">{f}</li>)}</ul></>}
      </section>
      <section className="ot-evidence" aria-label={t("ot.d.evidence")}><p className="overline">{t("ot.d.evidence")}</p>
        <p className="ail-small">{t("ot.d.exit")}: {r.exitCode ?? "—"}</p>
        <p className="overline">{t("ot.d.changed")}</p>
        {r.changedFiles.length ? <ul className="ot-files">{r.changedFiles.map((f, i) => <li key={f.path}><span className="mono">{f.status} {f.path}</span>{f.added !== null && <span className="num muted"> +{f.added} −{f.removed ?? 0}</span>}
          {x.workspace?.kind === "worktree" && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void attempt(() => commands.orchOpenFile(x.id, i))}>{t("ot.d.reveal")}</button>}</li>)}</ul>
          : <p className="muted ail-small">{t("ot.d.noChanges")}</p>}
        {x.workspace?.kind === "worktree" && <button type="button" className="btn btn--sm btn--ghost" onClick={() => { if (diff) setDiff(null); else void attempt(() => commands.orchGetDiff(x.id)).then((v) => v && setDiff(v)); }}>{t(diff ? "ot.d.hideDiff" : "ot.d.diff")}</button>}
        {diff && <><pre className="ot-pre ot-diff">{diff.patch}</pre>{diff.truncated && <p className="muted ail-small">{t("ot.d.diffTrunc")}</p>}
          {diff.untracked.length > 0 && <p className="ail-small">{t("ot.d.untracked")}: <span className="mono">{diff.untracked.join(", ")}</span></p>}</>}
        {r.permissionDenials.length > 0 && <p className="ail-small">{t("ot.d.denied")}: <span lang="en">{r.permissionDenials.join(", ")}</span></p>}
        <p className="overline">{t("ot.d.tests")}</p><p className="muted ail-small">{r.verifiedTests.length ? r.verifiedTests.join(", ") : t("ot.d.noTests")}</p>
      </section>
      {x.review && <div className="sheet__acts"><span>{t(`ot.rv.${x.review}`)}</span>
        {x.review !== "accepted" && <button type="button" className="btn btn--sm" onClick={() => void act(() => commands.orchSetReview(x.id, "accepted"))}>{t("ot.a.accept")}</button>}
        {x.review !== "rejected" && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void act(() => commands.orchSetReview(x.id, "rejected"))}>{t("ot.a.reject")}</button>}</div>}
      {d.integration.length > 0 && <><h3 className="ot-h3">{t("ot.d.integration")}</h3><ul className="ail-defaults">{d.integration.map((k) => <li key={k}>{t(k)}</li>)}</ul></>}
    </>}
    {plan && <PlanDialog plan={plan} onClose={() => { setPlan(null); void reload(); }} />}
    {ws && <WsDialog plan={ws} onClose={() => { setWs(null); void reload(); }} />}
    {stop && <StopDialog plan={stop} onClose={() => { setStop(null); void reload(); }} />}
  </section>;
}

// ── Dialogs (plan → single-use token → execute) ──

function useCountdown(expiresAt: number | null) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => { const h = setInterval(() => setNow(Date.now()), 1000); return () => clearInterval(h); }, []);
  return expiresAt ? Math.max(0, Math.round((expiresAt - now) / 1000)) : null;
}

export function PlanDialog({ plan, onClose }: { plan: ExecPlan; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  const left = useCountdown(plan.expiresAt);
  const close = async () => { if (busy) return; await commands.orchRejectPlan(plan.token).catch(() => undefined); toast(t("ot.p.rejected")); onClose(); };
  const go = async () => { setBusy(true); await attempt(() => commands.orchExecuteTasks(plan.token), "ot.p.approved"); onClose(); };
  return <Modal id="otp" wide title={t("ot.p.title")} onClose={() => void close()}>
    <p>{t("ot.p.intro")}</p>
    {plan.origin !== "user" && <p className="ai-note">{t("orch.w.proposedBy")}</p>}
    <ol className="ot-plan">{plan.tasks.map((x) => <li key={x.id}>
      <h3>{x.title}</h3>
      {x.synthetic && <span className="mock-badge">{t("ot.synthetic")}</span>}
      <dl className="sheet__dl">
        <div><dt>{t("ot.d.provider")}</dt><dd>{x.providerName}{x.model && <span lang="en"> · {x.model}</span>} · <span className="mono" lang="en">{x.executable}</span></dd></div>
        <div><dt>{t("ot.d.project")}</dt><dd>{x.project ?? t("ot.f.noProject")}</dd></div>
        <div><dt>{t("ot.d.scope")}</dt><dd>{t(`ot.sc.${x.scope}`)} · {t("ot.p.enforced")}: {t(`ot.enf.${x.enforcedBy}`)}</dd></div>
        <div><dt>{t("ot.d.workspace")}</dt><dd>{x.workspace.kind === "project" ? t("ot.d.wsProject") : <><span className="mono" lang="en">{x.workspace.branch}</span> · <span className="mono">{x.workspace.folder}</span></>}</dd></div>
        <div><dt>{t("ot.p.access")}</dt><dd><ul className="ail-defaults">{x.access.map((k) => <li key={k}>{t(k)}</li>)}</ul></dd></div>
        <div><dt>{t("ot.p.deps")}</dt><dd>{x.deps.length ? x.deps.map((dp) => `${plan.tasks.find((o) => o.id === dp.task)?.title ?? dp.task} (${t(`ot.dep.${dp.kind}`)})`).join(", ") : "—"} · {t(`ot.gate.${x.gate}`)}</dd></div>
        <div><dt>{t("ot.d.elapsed")}</dt><dd>{t("ot.p.limits", { m: x.timeoutMin, t: x.maxTurns })}</dd></div>
        {x.resume && <div><dt>{t("ot.p.resume")}</dt><dd className="mono">{x.resume}</dd></div>}
        <div><dt>{t("ot.p.argv")}</dt><dd><code className="ail-cmd" lang="en">{x.argv.join(" ")}</code></dd></div>
      </dl>
      {x.warnings.length > 0 && <ul className="ot-warn">{x.warnings.map((w) => <li key={w}>{t(w)}</li>)}</ul>}
      <details><summary>{t("ot.p.prompt")}</summary><pre className="ot-pre">{x.prompt}</pre></details>
    </li>)}</ol>
    <ul className="ail-defaults">{plan.notes.map((k) => <li key={k}>{t(k)}</li>)}</ul>
    {left !== null && <p className="muted ail-small" role="timer">{t("ot.p.expires", { s: left })}</p>}
    <div className="dlg__acts"><button type="button" className="btn btn--ghost" disabled={busy} onClick={() => void close()}>{t("ot.p.reject")}</button>
      <button type="button" className="btn btn--primary" disabled={busy || left === 0} onClick={() => void go()}>{t("ot.p.approve")}</button></div>
  </Modal>;
}

function WsDialog({ plan, onClose }: { plan: WsPlan; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  return <Modal id="otw" title={t("ot.p.wsTitle")} onClose={() => { if (!busy) { void commands.orchRejectPlan(plan.token).catch(() => undefined); onClose(); } }}>
    <dl className="sheet__dl">
      <div><dt>{t("ot.d.project")}</dt><dd>{plan.project}</dd></div>
      <div><dt>{t("ot.p.wsBranch")}</dt><dd className="mono" lang="en">{plan.branch}</dd></div>
      <div><dt>{t("ot.p.wsBase")}</dt><dd className="mono">{plan.base}</dd></div>
      <div><dt>{t("ot.p.wsFolder")}</dt><dd className="mono">{plan.folder}</dd></div>
    </dl>
    <ul className="ail-defaults">{plan.notes.map((k) => <li key={k}>{t(k)}</li>)}</ul>
    <div className="dlg__acts"><button type="button" className="btn btn--ghost" disabled={busy} onClick={() => { void commands.orchRejectPlan(plan.token).catch(() => undefined); onClose(); }}>{t("ot.f.cancel")}</button>
      <button type="button" className="btn btn--primary" disabled={busy} onClick={() => { setBusy(true); void attempt(() => commands.orchExecuteWorkspace(plan.token), "ot.p.wsDone").then(onClose); }}>{t("ot.p.wsCreate")}</button></div>
  </Modal>;
}

function StopDialog({ plan, onClose }: { plan: StopPlan; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  return <Modal id="ots" title={t("ot.p.stopTitle")} onClose={() => { if (!busy) { void commands.orchRejectPlan(plan.token).catch(() => undefined); onClose(); } }}>
    <p><b>{plan.title}</b></p><p>{t("ot.p.stopD")}</p>
    <div className="dlg__acts"><button type="button" className="btn btn--ghost" disabled={busy} onClick={() => { void commands.orchRejectPlan(plan.token).catch(() => undefined); onClose(); }}>{t("ot.f.cancel")}</button>
      <button type="button" className="btn btn--primary" disabled={busy} onClick={() => { setBusy(true); void attempt(() => commands.orchExecuteStop(plan.token)).then(onClose); }}>{t("ot.p.stopGo")}</button></div>
  </Modal>;
}

// ── Review Center ──

export function ReviewView() {
  const s = useTasks();
  const [rc, setRc] = useState<Review | null>(null);
  useEffect(() => { void attempt(() => commands.orchGetReview()).then((r) => r && setRc(r)); }, [s.seq]);
  if (!rc) return <p className="muted" role="status">{t("ot.loading")}</p>;
  return <section aria-labelledby="otr-h">
    <h2 id="otr-h" className="ail-h">{t("ot.r.title")}</h2><p className="muted">{t("ot.r.d")}</p>
    {rc.conflicts.length > 0 && <div className="ai-note" role="status"><p className="overline">{t("ot.r.conflicts")}</p><ul>{rc.conflicts.map((c) => <li key={c.path}>{t("ot.r.conflictD", { p: c.path, n: c.tasks.length })}</li>)}</ul></div>}
    {!rc.tasks.length ? <div className="empty">{t("ot.r.empty")}</div> : <ul className="ot-review">{rc.tasks.map((x) => <li key={x.id}>
      <a href={`#/ai/tasks/${x.id}`}><b>{x.title}</b></a> <TaskState s={x.state} /> · {pname(x.provider)} · {t(`ot.rv.${x.review ?? "pending"}`)}
      <span className="ail-acts">
        {x.review !== "accepted" && <button type="button" className="btn btn--sm" onClick={() => void attempt(() => commands.orchSetReview(x.id, "accepted")).then(() => reload())}>{t("ot.a.accept")}</button>}
        {x.review !== "rejected" && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void attempt(() => commands.orchSetReview(x.id, "rejected")).then(() => reload())}>{t("ot.a.reject")}</button>}
      </span></li>)}</ul>}
  </section>;
}

// ── Teams, agents, settings ──

export function TeamsView() {
  const s = useTasks();
  const [reg, setReg] = useState<Registry | null>(null);
  const load = () => void attempt(() => commands.orchListRegistry()).then((r) => r && setReg(r));
  useEffect(load, []);
  const ov = s.overview;
  if (!reg || !ov) return <p className="muted" role="status">{t("ot.loading")}</p>;
  return <div className="ot-teams">
    <Agents reg={reg} caps={ov.providers} reload={load} />
    <Teams reg={reg} reload={load} />
    <SettingsForm settings={ov.settings} timeline={reg.timeline} reload={load} />
  </div>;
}

function blankAgent(p: ProviderId): Agent {
  return { id: "", name: "", provider: p, dept: "backend", preferredTypes: [], defaultScope: "readOnly", model: null, maxConcurrent: 1, enabled: true };
}

function Agents({ reg, caps, reload: re }: { reg: Registry; caps: Caps[]; reload: () => void }) {
  const disp = caps.filter((c) => c.dispatch);
  const [edit, setEdit] = useState<Agent | null>(null);
  return <section aria-labelledby="ota-h"><h2 id="ota-h" className="ail-h">{t("ot.t.agents")}</h2><p className="muted">{t("ot.t.agentsD")}</p>
    {reg.agents.length ? <ul className="ot-review">{reg.agents.map((a) => <li key={a.id}><b>{a.name}</b> · {pname(a.provider)} · {t(`ail.d.${a.dept}`)} · {t(`ot.sc.${a.defaultScope}`)}{!a.enabled && ` · ${t("ot.st.unknown")}`}
      <span className="ail-acts"><button type="button" className="btn btn--sm btn--ghost" onClick={() => setEdit(a)}>{t("ot.a.edit")}</button>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => void attempt(() => commands.orchDeleteAgent(a.id)).then(re)}>{t("ot.t.remove")}</button></span></li>)}</ul>
      : <p className="muted">{t("ot.t.noAgents")}</p>}
    {disp.length > 0 && <button type="button" className="btn btn--sm" onClick={() => setEdit(blankAgent(disp[0].provider))}>{t("ot.t.newAgent")}</button>}
    {edit && <Modal id="ota" title={edit.id ? edit.name : t("ot.t.newAgent")} onClose={() => setEdit(null)}>
      <label className="field ail-field"><span>{t("ot.t.name")}</span><input value={edit.name} maxLength={60} onChange={(e) => setEdit({ ...edit, name: e.target.value })} /></label>
      <label className="field ail-field"><span>{t("ot.f.provider")}</span><select value={edit.provider} onChange={(e) => setEdit({ ...edit, provider: e.target.value as ProviderId })}>{disp.map((c) => <option key={c.provider} value={c.provider}>{c.name}</option>)}</select></label>
      <label className="field ail-field"><span>{t("ot.f.dept")}</span><select value={edit.dept} onChange={(e) => setEdit({ ...edit, dept: e.target.value as AiDept })}>{DEPTS.map((x) => <option key={x} value={x}>{t(`ail.d.${x}`)}</option>)}</select></label>
      <label className="field ail-field"><span>{t("ot.f.model")}</span><input value={edit.model ?? ""} maxLength={64} lang="en" onChange={(e) => setEdit({ ...edit, model: e.target.value || null })} /></label>
      <label className="field ail-field"><span>{t("ot.t.defaultScope")}</span><select value={edit.defaultScope} onChange={(e) => setEdit({ ...edit, defaultScope: e.target.value as AiTaskScope })}><option value="readOnly">{t("ot.sc.readOnly")}</option><option value="workspaceWrite">{t("ot.sc.workspaceWrite")}</option></select></label>
      <label className="field ail-field"><span>{t("ot.t.maxConc")}</span><input type="number" min={1} max={3} value={edit.maxConcurrent} onChange={(e) => setEdit({ ...edit, maxConcurrent: Math.max(1, Math.min(3, Number(e.target.value) || 1)) })} /></label>
      <fieldset><legend>{t("ot.t.preferred")}</legend>{TYPES.map((ty) => <label key={ty} className="ail-check"><input type="checkbox" checked={edit.preferredTypes.includes(ty)} onChange={(e) => setEdit({ ...edit, preferredTypes: e.target.checked ? [...edit.preferredTypes, ty] : edit.preferredTypes.filter((x) => x !== ty) })} /> {t(`ot.ty.${ty}`)}</label>)}</fieldset>
      <label className="ail-check"><input type="checkbox" checked={edit.enabled} onChange={(e) => setEdit({ ...edit, enabled: e.target.checked })} /> {t("ot.t.enabled")}</label>
      <div className="dlg__acts"><button type="button" className="btn btn--ghost" onClick={() => setEdit(null)}>{t("ot.f.cancel")}</button>
        <button type="button" className="btn btn--primary" disabled={!edit.name.trim()} onClick={() => void attempt(() => commands.orchSetAgent(edit), "ot.t.saved").then((r) => { if (r) { setEdit(null); re(); } })}>{t("ot.t.save")}</button></div>
    </Modal>}
  </section>;
}

function Teams({ reg, reload: re }: { reg: Registry; reload: () => void }) {
  const [use, setUse] = useState<Team | null>(null);
  const [obj, setObj] = useState("");
  const [proj, setProj] = useState("");
  const [seq, setSeq] = useState(true);
  const projects = projectsState().projects;
  const agentName = (id: string | null) => (id ? reg.agents.find((a) => a.id === id)?.name ?? id : t("ot.t.unassigned"));
  const assign = async (team: Team, i: number, agentId: string) => {
    const next = { ...team, roles: team.roles.map((r, j) => (j === i ? { ...r, agentId: agentId || null } : r)) };
    await attempt(() => commands.orchSetTeam(next), "ot.t.saved"); re();
  };
  return <section aria-labelledby="ott-h"><h2 id="ott-h" className="ail-h">{t("ot.t.teams")}</h2><p className="muted">{t("ot.t.teamsD")}</p>
    {reg.teams.map((tm) => <article key={tm.id} className="ot-team"><h3>{tm.name}</h3>
      <ul>{tm.roles.map((r, i) => <li key={i}>{r.role} · {t(`ot.ty.${r.taskType}`)} · <select aria-label={`${t("ot.t.role")}: ${r.role}`} value={r.agentId ?? ""} onChange={(e) => void assign(tm, i, e.target.value)}>
        <option value="">{t("ot.t.unassigned")}</option>{reg.agents.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select></li>)}</ul>
      <div className="ail-acts"><button type="button" className="btn btn--sm" disabled={!tm.roles.some((r) => r.agentId)} onClick={() => setUse(tm)}>{t("ot.t.draftsFor")}</button>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => void attempt(() => commands.orchDeleteTeam(tm.id)).then(re)}>{t("ot.t.remove")}</button></div>
      <small className="muted">{tm.roles.map((r) => `${r.role}: ${agentName(r.agentId)}`).join(" · ")}</small>
    </article>)}
    <p className="overline">{t("ot.t.templates")}</p>
    <ul className="ot-review">{reg.templates.map((tm) => <li key={tm.name}><b>{tm.name}</b> · {tm.roles.map((r) => r.role).join(", ")}
      <span className="ail-acts"><button type="button" className="btn btn--sm btn--ghost" onClick={() => void attempt(() => commands.orchSetTeam({ ...tm, id: "" }), "ot.t.saved").then(re)}>{t("ot.t.useTemplate")}</button></span></li>)}</ul>
    {use && <Modal id="otd" title={`${t("ot.t.draftsFor")} · ${use.name}`} onClose={() => setUse(null)}>
      <label className="field ail-field"><span>{t("ot.t.objective")}</span><textarea rows={3} maxLength={2000} value={obj} onChange={(e) => setObj(e.target.value)} /></label>
      <label className="field ail-field"><span>{t("ot.f.project")}</span><select value={proj} onChange={(e) => setProj(e.target.value)}><option value="">{t("ot.f.noProject")}</option>{projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
      <label className="ail-check"><input type="checkbox" checked={seq} onChange={(e) => setSeq(e.target.checked)} /> {t("ot.t.sequential")}</label>
      <div className="dlg__acts"><button type="button" className="btn btn--ghost" onClick={() => setUse(null)}>{t("ot.f.cancel")}</button>
        <button type="button" className="btn btn--primary" disabled={!obj.trim()} onClick={() => void attempt(() => commands.orchCreateTeamDrafts(use.id, obj, proj || null, seq)).then((r) => { if (r) { toast(t("ot.t.created", { n: r.length })); setUse(null); void reload(); location.hash = "#/ai/tasks"; } })}>{t("ot.t.create")}</button></div>
    </Modal>}
  </section>;
}

function SettingsForm({ settings, timeline, reload: re }: { settings: AiTaskSettings; timeline: boolean; reload: () => void }) {
  const [s, setS] = useState(settings);
  const [tl, setTl] = useState(timeline);
  const [clear, setClear] = useState<{ token: string; count: number } | null>(null);
  const lim = (k: keyof AiTaskSettings["limits"], lo: number, hi: number) => <label className="field"><span>{t(`ot.s.${({ maxConcurrent: "maxConcurrent", perProvider: "perProvider", dailyTasks: "daily", maxMinutes: "maxMinutes", maxChainDepth: "depth", maxTurns: "turns" } as const)[k]}`)}</span>
    <input type="number" min={lo} max={hi} value={s.limits[k]} onChange={(e) => setS({ ...s, limits: { ...s.limits, [k]: Math.max(lo, Math.min(hi, Number(e.target.value) || lo)) } })} /></label>;
  const dirty = useMemo(() => JSON.stringify(s) !== JSON.stringify(settings) || tl !== timeline, [s, tl, settings, timeline]);
  return <section aria-labelledby="ots-h"><h2 id="ots-h" className="ail-h">{t("ot.s.title")}</h2>
    <div className="ot-grid">{lim("maxConcurrent", 1, 4)}{lim("perProvider", 1, 3)}{lim("dailyTasks", 1, 200)}{lim("maxMinutes", 5, 240)}{lim("maxChainDepth", 1, 8)}{lim("maxTurns", 5, 200)}</div>
    <p className="muted ail-small">{t("ot.s.quota")}</p>
    <label className="ail-check"><input type="checkbox" checked={s.privacy.keepContent} onChange={(e) => setS({ ...s, privacy: { ...s.privacy, keepContent: e.target.checked } })} /> {t("ot.s.keepContent")}</label>
    <label className="ail-check"><input type="checkbox" checked={s.privacy.keepEvents} onChange={(e) => setS({ ...s, privacy: { ...s.privacy, keepEvents: e.target.checked } })} /> {t("ot.s.keepEvents")}</label>
    <label className="ail-check"><input type="checkbox" checked={tl} onChange={(e) => setTl(e.target.checked)} /> {t("ot.s.timeline")}</label>
    <label className="field"><span>{t("ot.s.retention")}</span><input type="number" min={1} max={365} value={s.privacy.retentionDays} onChange={(e) => setS({ ...s, privacy: { ...s.privacy, retentionDays: Math.max(1, Math.min(365, Number(e.target.value) || 1)) } })} /></label>
    <div className="sheet__acts"><button type="button" className="btn btn--primary btn--sm" disabled={!dirty} onClick={() => void attempt(() => commands.orchSetSettings(s, tl), "ot.s.saved").then(() => { void reload(); re(); })}>{t("ot.s.save")}</button>
      <button type="button" className="btn btn--sm btn--ghost" onClick={() => void attempt(() => commands.orchPlanClear()).then((p) => p && setClear(p))}>{t("ot.s.clear")}</button></div>
    {clear && <Modal id="otc" title={t("ot.p.clearTitle")} onClose={() => { void commands.orchRejectPlan(clear.token).catch(() => undefined); setClear(null); }}>
      <p>{t("ot.p.clearD", { n: clear.count })}</p>
      <div className="dlg__acts"><button type="button" className="btn btn--ghost" onClick={() => setClear(null)}>{t("ot.f.cancel")}</button>
        <button type="button" className="btn btn--primary" disabled={!clear.count} onClick={() => void attempt(() => commands.orchExecuteClear(clear.token)).then((n) => { if (n !== undefined) toast(t("ot.p.cleared", { n })); setClear(null); void reload(); })}>{t("ot.p.clearGo")}</button></div>
    </Modal>}
  </section>;
}
