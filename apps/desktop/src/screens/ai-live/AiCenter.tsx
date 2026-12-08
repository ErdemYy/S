// Live AI Center — Intelligence Office (Phase 07, ADR-0012). Keeps the approved layout (.aic: header, view tabs,
// office floor with directory + side sheet, 3D/2D) and replaces the demo scenario with real, observed sessions.
// - A desk shows a session only when the provider's official hook events say so; a running process never puts
//   anyone at a desk. Departments are the user's choice (otherwise the session sits in the meeting room).
// - The 3D floor is built once per language/mode; events update stations in place (no rebuilds per event).
//   Only "working" animates, at ≤ 12 fps, never with reduced motion; the runtime stops rendering when hidden.
// - Untrusted strings (provider session ids, tool names) are rendered as React text, never as HTML.
import { askByVoice } from "../../components/voice-entry";
import { useEffect, useMemo, useRef, useState } from "react";
import { commands, type AiDept, type AiSession_Serialize as Session, type AiSessionState, type ProviderId } from "../../ipc/bindings";
import { t, lang } from "../../core/i18n";
import { store } from "../../core/store";
import { reduced } from "../../core/motion";
import { toast } from "../../components/ui";
import type { Route } from "../../core/router";
import { onAi, aiState, reload, visual, errKey, shortId, providerName } from "../../ai/live";
import { onProjects } from "../../projects/live";
import { subscribe as subscribeTelemetry } from "../../system/telemetry";
import type { RuntimeApi } from "../../three/runtime";
import type { OfficeBuild, OState, ZoneKind } from "../../three/office";
import { SessionsView, ActivityView, ProvidersView, PrivacyView, Bridge } from "./Views";
import { DEPTS, STATES, StateTag, fmtTime, projectName } from "./shared";
import { TasksView, ReviewView, TeamsView } from "./Tasks";
import { onTasks, tasksState } from "../../ai/tasks";

export const VIEWS = ["office", "tasks", "review", "teams", "sessions", "activity", "providers", "privacy"] as const;
export type View = (typeof VIEWS)[number];
const KIND: Record<AiDept, ZoneKind> = { design: "design", frontend: "frontend", backend: "backend", game3d: "game", qa: "qa", security: "infra", research: "research", devops: "planning" };
const LOBBY = 6;

export function useAi() {
  const [, set] = useState(0);
  useEffect(() => onAi(() => set((x) => x + 1)), []);
  useEffect(() => onProjects(() => set((x) => x + 1)), []);
  useEffect(() => { const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) set((x) => x + 1); }); return () => { off(); }; }, []);
  return aiState();
}

const oState = (s: Session): OState => (s.state === "testing" ? "testing" : (visual(s.state) as OState));

/** Desks per department (2) and lobby seats (6); most recent first; ended sessions leave the floor. */
function allocate(list: Session[]) {
  const live = list.filter((s) => s.state !== "disconnected").sort((a, b) => (b.lastEvent ?? 0) - (a.lastEvent ?? 0));
  const desks = new Map<string, Session>(); const lobby: Session[] = []; const over: Record<string, number> = {};
  for (const s of live) {
    if (s.dept) {
      const free = [1, 2].map((i) => `${s.dept}-${i}`).find((id) => !desks.has(id));
      if (free) desks.set(free, s); else over[s.dept] = (over[s.dept] ?? 0) + 1;
    } else if (lobby.length < LOBBY) lobby.push(s); else over.lobby = (over.lobby ?? 0) + 1;
  }
  return { desks, lobby, over };
}

export function AiCenter({ route }: { route: Route }) {
  const s = useAi();
  const view: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "office";
  const viewRef = useRef(view); viewRef.current = view;
  // process attribution: the System Engine samples processes only while the AI Center is open
  useEffect(() => {
    let last = 0;
    return subscribeTelemetry("ai", ["processes"], "slow", (_st, changed) => {
      if (viewRef.current !== "providers" || !changed.includes("processes") || Date.now() - last < 5000) return;
      last = Date.now(); void reload();
    });
  }, []);
  const ov = s.overview;
  return <div className="aic ail">
    <header className="in-head"><p className="overline">{t("ail.kicker")}</p><h1>{t("ail.title")}</h1><p className="in-head__sub">{t("ail.sub")}</p>
      <div className="in-head__tools">{ov && <Bridge b={ov.bridge} />}<button type="button" className="btn btn--sm btn--ghost" onClick={() => void reload(true)}>{t("ail.refresh")}</button>
        {/* Phase 19: the shared voice entry (existing S Voice engine → Assistant) */}
        <button type="button" className="btn btn--sm btn--ghost uni-voice" title={t("uni.voice.d")} onClick={askByVoice}><svg className="i" aria-hidden="true"><use href="#i-mic" /></svg><span>{t("uni.voice.ask")}</span></button></div>
    </header>
    <nav className="in-tabs" aria-label={t("ail.views")}>{VIEWS.map((x) => <a key={x} className="in-tab" href={`#/ai/${x}`} aria-current={x === view ? "page" : undefined}>{t(`ail.v.${x}`)}</a>)}</nav>
    {!s.loaded ? <p className="muted" role="status">{t("ail.loading")}</p>
      : s.error || !ov ? <div className="empty" role="alert">{t(s.error ?? "errors.ai.db")}</div>
      : view === "office" ? <Office sessions={ov.sessions} sel0={route.params.sel ?? ""} connected={ov.providers.some((p) => p.connection === "connected")} />
      : view === "tasks" ? <TasksView sel={route.params.sel ?? ""} />
      : view === "review" ? <ReviewView />
      : view === "teams" ? <TeamsView />
      : view === "sessions" ? <SessionsView sessions={ov.sessions} />
      : view === "activity" ? <ActivityView session={route.params.sel ?? ""} />
      : view === "providers" ? <ProvidersView ov={ov} />
      : <PrivacyView ov={ov} />}
  </div>;
}

let mode3d: "3d" | "2d" = "3d"; let labelsOn = true; let animOn = true;

function Office({ sessions, sel0, connected }: { sessions: Session[]; sel0: string; connected: boolean }) {
  const [prov, setProv] = useState<ProviderId | "">("");
  const [stf, setStf] = useState<AiSessionState | "">("");
  const [sel, setSel] = useState(sel0);
  const [mode, setMode] = useState(mode3d);
  const [labels, setLabels] = useState(labelsOn);
  const [anim, setAnim] = useState(animOn);
  const [webgl, setWebgl] = useState(true);
  const [ready, setReady] = useState(false);
  const stage = useRef<HTMLDivElement>(null);
  const rt = useRef<RuntimeApi | null>(null); const office = useRef<OfficeBuild | null>(null);
  useEffect(() => setSel(sel0), [sel0]);
  const match = (x: Session) => (!prov || x.provider === prov) && (!stf || x.state === stf);
  const shown = useMemo(() => sessions.filter(match), [sessions, prov, stf]); // eslint-disable-line react-hooks/exhaustive-deps
  const alloc = useMemo(() => allocate(shown), [shown]);
  const stationOf = (id: string) => { for (const [k, v] of alloc.desks) if (v.id === id) return k; const i = alloc.lobby.findIndex((x) => x.id === id); return i >= 0 ? `lobby-${i + 1}` : null; };
  const atStation = (st: string) => (st.startsWith("lobby-") ? alloc.lobby[Number(st.slice(6)) - 1] : alloc.desks.get(st));
  const selSession = sel.startsWith("ais-") ? sessions.find((x) => x.id === sel) : sel.startsWith("st:") ? atStation(sel.slice(3)) : undefined;
  const lng = lang();

  // build the floor once per mode/language; data updates below change stations in place
  useEffect(() => {
    if (mode !== "3d" || !stage.current) return;
    let dead = false; setReady(false);
    void Promise.all([import("../../three/runtime"), import("../../three/office")]).then(([{ createRuntime, webglAvailable }, { buildOffice }]) => {
      if (dead || !stage.current) return;
      if (!webglAvailable()) { setWebgl(false); setMode("2d"); return; }
      try {
        const o = buildOffice({
          depts: DEPTS.map((d) => ({ id: d, kind: KIND[d], label: t(`ail.d.${d}`) })),
          stations: DEPTS.flatMap((d) => [1, 2].map((i) => ({ id: `${d}-${i}`, dept: d, state: null }))),
          lobby: Array.from({ length: LOBBY }, (_, i) => ({ id: `lobby-${i + 1}`, state: null })),
        });
        const r = createRuntime(stage.current, o.def, { reduced, label: t("ail.sceneLabel"), name: "office" });
        office.current = o; rt.current = r;
        r.setLabels(labelsOn); r.onSelect((id) => setSel(id ?? ""));
        setReady(true);
      } catch { setWebgl(false); setMode("2d"); }
    });
    return () => { dead = true; rt.current?.destroy(); rt.current = null; office.current = null; setReady(false); };
  }, [mode, lng]);

  // apply the current allocation to the stations (in place)
  useEffect(() => {
    const o = office.current, r = rt.current; if (!o || !r || !ready) return;
    let changed = false;
    for (const d of DEPTS) for (const i of [1, 2]) { const id = `${d}-${i}`; const x = alloc.desks.get(id); changed = o.setState(id, x ? oState(x) : null) || changed; }
    for (let i = 1; i <= LOBBY; i++) { const x = alloc.lobby[i - 1]; changed = o.setState(`lobby-${i}`, x ? oState(x) : null) || changed; }
    if (changed) r.invalidate();
    // the render loop runs only while a session on the floor is really working (events say so)
    const working = [...alloc.desks.values(), ...alloc.lobby].some((x) => x.state === "working");
    r.setAnimating(anim && !reduced() && working);
  }, [alloc, ready, anim]);
  useEffect(() => { const st = selSession ? stationOf(selSession.id) : null; rt.current?.select(sel.startsWith("dept:") ? sel : st ? `st:${st}` : null); }, [sel, ready]); // eslint-disable-line react-hooks/exhaustive-deps

  const pick = (v: string) => setSel(v);
  const provIds = [...new Set(sessions.map((x) => x.provider))];
  // sessions whose provider reported it is waiting for the user (e.g. a permission prompt in the CLI) — real hook state only
  const waiting = sessions.filter((x) => x.state === "waitingForUser").length;
  if (!sessions.length && !connected) return <div className="empty ail-onboard"><h2>{t("ail.onboard.title")}</h2><p>{t("ail.onboard.d")}</p><a className="btn btn--primary" href="#/ai/providers">{t("ail.onboard.go")}</a></div>;
  return <>
    <div className="toolbar" role="toolbar" aria-label={t("ail.filters")}>
      <label className="field"><span className="sr-only">{t("ail.provider")}</span><select value={prov} onChange={(e) => setProv(e.target.value as ProviderId | "")}><option value="">{t("ail.allProviders")}</option>{provIds.map((p) => <option key={p} value={p}>{providerName(p)}</option>)}</select></label>
      <label className="field"><span className="sr-only">{t("ail.state")}</span><select value={stf} onChange={(e) => setStf(e.target.value as AiSessionState | "")}><option value="">{t("ail.allStates")}</option>{STATES.map((x) => <option key={x} value={x}>{t(`ail.st.${x}`)}</option>)}</select></label>
      <span className="tblview__sum" role="status">{t("ail.matching", { n: shown.length, total: sessions.length })}</span>
      {waiting > 0 && <a className="ail-waiting" href="#/ai/sessions" title={t("ail.waitingTip")}><i className="dot dot--waiting" aria-hidden="true" />{t("ail.waitingN", { n: waiting })}</a>}
    </div>
    <div className="office">
      <div className="stage3d__view office__stage" data-theme="dark">
        {mode === "3d" ? <div ref={stage} className="ail-stage">{!ready && <div className="ws-loading" role="status">{t("ws.loading")}</div>}</div> : <Office2d alloc={alloc} sel={sel} pick={pick} webgl={webgl} />}
        <div className="stage3d__bar"><div className="glassbar">
          <div className="seg" role="radiogroup" aria-label={t("ws.viewMode")}>
            <button type="button" role="radio" aria-checked={mode === "3d"} disabled={!webgl} onClick={() => { mode3d = "3d"; setMode("3d"); }}>3D</button>
            <button type="button" role="radio" aria-checked={mode === "2d"} onClick={() => { mode3d = "2d"; setMode("2d"); }}>2D</button>
          </div>
          {mode === "3d" && <>
            <span className="glassbar__sep" aria-hidden="true" />
            <button type="button" className="btn btn--ghost btn--sm" aria-pressed={labels} onClick={() => { labelsOn = !labels; setLabels(labelsOn); rt.current?.setLabels(labelsOn); }}>{t("sys.hw.labels")}</button>
            <button type="button" className="btn btn--ghost btn--sm" aria-pressed={anim && !reduced()} disabled={reduced()} title={reduced() ? t("ai.animReduced") : undefined} onClick={() => { animOn = !anim; setAnim(animOn); }}>{t("ai.anim")}</button>
            <span className="glassbar__sep" aria-hidden="true" />
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.zoomOut")} onClick={() => rt.current?.zoom(1.25)}><svg className="i" aria-hidden="true"><use href="#i-minus" /></svg></button>
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.zoomIn")} onClick={() => rt.current?.zoom(0.8)}><svg className="i" aria-hidden="true"><use href="#i-plus" /></svg></button>
            <button type="button" className="btn btn--ghost btn--sm" onClick={() => rt.current?.reset()}>{t("ws.reset")}</button>
          </>}
        </div></div>
        <Directory alloc={alloc} sel={sel} pick={pick} />
        <Panel s={selSession} sel={sel} onFocus={mode === "3d" ? () => { const st = selSession ? stationOf(selSession.id) : null; if (st) rt.current?.focus(`st:${st}`); else if (sel.startsWith("dept:")) rt.current?.focus(sel); } : undefined} />
        {mode === "3d" && <p className="ctl-hint">{t("ws.controls")} · {t("ws.keys")}</p>}
      </div>
    </div>
  </>;
}

type Alloc = ReturnType<typeof allocate>;
function Directory({ alloc, sel, pick }: { alloc: Alloc; sel: string; pick: (v: string) => void }) {
  const dots = (list: (Session | undefined)[]) => list.filter(Boolean).map((x) => <i key={x!.id} className={`dot dot--${visual(x!.state)}`} title={t(`ail.st.${x!.state}`)} />);
  return <nav className="floor-dir" aria-label={t("ail.floor")}><p className="overline">{t("ail.floor")}</p><ul>
    {DEPTS.map((d) => <li key={d}><button type="button" aria-pressed={sel === `dept:${d}`} onClick={() => pick(`dept:${d}`)}><span>{t(`ail.d.${d}`)}</span><span className="floor-dir__n">{dots([alloc.desks.get(`${d}-1`), alloc.desks.get(`${d}-2`)])}{alloc.over[d] ? <small>{t("ail.more", { n: alloc.over[d] })}</small> : null}</span></button></li>)}
    <li><button type="button" aria-pressed={sel === "dept:lobby"} onClick={() => pick("dept:lobby")}><span>{t("ail.lobby")}</span><span className="floor-dir__n">{dots(alloc.lobby)}{alloc.over.lobby ? <small>{t("ail.more", { n: alloc.over.lobby })}</small> : null}</span></button></li>
  </ul></nav>;
}

function Office2d({ alloc, sel, pick, webgl }: { alloc: Alloc; sel: string; pick: (v: string) => void; webgl: boolean }) {
  const row = (st: string, label: string, x?: Session) => <li key={st}><button type="button" aria-pressed={sel === `st:${st}` || (!!x && sel === x.id)} onClick={() => pick(x ? x.id : `st:${st}`)}>
    <b>{label}</b>{x ? <><StateTag s={x.state} /><span>{providerName(x.provider)}{x.projectId ? ` · ${projectName(x.projectId)}` : ""}</span></> : <span className="muted">{t("ail.empty")}</span>}</button></li>;
  return <div className="office2d">{!webgl && <p className="plan2d__warn">{t("ws.webglMissing")}</p>}
    {DEPTS.map((d) => <section key={d} className="o2d-dept" aria-labelledby={`o2d-${d}`}><h3 id={`o2d-${d}`}>{t(`ail.d.${d}`)}</h3><ul>{[1, 2].map((i) => row(`${d}-${i}`, t("ail.station", { n: i }), alloc.desks.get(`${d}-${i}`)))}</ul></section>)}
    <section className="o2d-dept" aria-labelledby="o2d-lobby"><h3 id="o2d-lobby">{t("ail.lobby")}</h3><ul>{alloc.lobby.length ? alloc.lobby.map((x, i) => row(`lobby-${i + 1}`, t("ail.seat", { n: i + 1 }), x)) : <li className="muted">{t("ail.empty")}</li>}</ul></section>
  </div>;
}

function Panel({ s, sel, onFocus }: { s?: Session; sel: string; onFocus?: () => void }) {
  const [busy, setBusy] = useState(false);
  const [, setSeq] = useState(0);
  useEffect(() => onTasks(() => setSeq((x) => x + 1)), []);
  if (sel.startsWith("dept:")) {
    const d = sel.slice(5);
    // Phase 15: S-orchestrated tasks of this department (engine state only; "working" needs a recent provider event)
    const ds = tasksState().overview?.depts.find((x) => x.dept === d);
    return <aside className="sheet ai-panel" aria-labelledby="aip-h"><p className="overline">{t("ail.dept")}</p><h2 id="aip-h">{d === "lobby" ? t("ail.lobby") : t(`ail.d.${d}`)}</h2>
      <p className="sheet__spec">{d === "lobby" ? t("ail.deptHelp") : t(`ail.dept.d.${d}`)}</p>
      {ds && <dl className="sheet__dl">
        <div><dt>{t("ot.sum.active")}</dt><dd className="num">{ds.active.length}</dd></div>
        <div><dt>{t("ot.col.queue")}</dt><dd className="num">{ds.pending}</dd></div>
        <div><dt>{t("ot.sum.approval")}</dt><dd className="num">{ds.awaitingApproval}</dd></div>
        <div><dt>{t("ot.st.completed")} / {t("ot.st.failed")}</dt><dd className="num">{ds.completed} / {ds.failed}</dd></div>
      </dl>}
      {ds && <a className="btn btn--sm btn--ghost" href="#/ai/tasks">{t("ail.v.tasks")}</a>}
      {onFocus && <div className="sheet__acts"><button type="button" className="btn btn--sm" onClick={onFocus}>{t("ail.focus")}</button></div>}</aside>;
  }
  if (!s) return <aside className="sheet ai-panel"><p className="overline">{t("ail.session")}</p><h2>{t("ail.pickTitle")}</h2><p className="sheet__spec">{t("ail.pickD")}</p>
    <ul className="tlegend">{STATES.map((x) => <li key={x}><StateTag s={x} /><small>{t(x === "working" ? "ail.animMoves" : "ail.animStill")}</small></li>)}</ul></aside>;
  const run = async (f: () => Promise<unknown>) => { setBusy(true); try { await f(); } catch (e) { toast(t(errKey(e))); } setBusy(false); };
  const ended = s.state === "disconnected";
  return <aside className="sheet ai-panel" aria-labelledby="aip-h"><p className="overline">{t("ail.session")}</p><h2 id="aip-h">{providerName(s.provider)}</h2><p className="sheet__spec"><StateTag s={s.state} /></p>
    <dl className="sheet__dl">
      <div><dt>{t("ail.project")}</dt><dd>{s.projectId ? <a href={`#/projects/${encodeURIComponent(s.projectId)}`}>{projectName(s.projectId)}</a> : <span className="muted">{t("ail.noProject")}</span>}</dd></div>
      <div><dt>{t("ail.providerSession")}</dt><dd className="mono" title={s.providerSession ?? undefined}>{shortId(s.providerSession)}</dd></div>
      <div><dt>{t("ail.sId")}</dt><dd className="mono">{s.id}</dd></div>
      <div><dt>{t("ail.evidence")}</dt><dd>{t("ail.ev.hook")}</dd></div>
      <div><dt>{t("ail.firstSeen")}</dt><dd>{fmtTime(s.firstSeen)}</dd></div>
      <div><dt>{t("ail.started")}</dt><dd>{s.startedAt ? fmtTime(s.startedAt) : <span className="muted">{t("ail.startUnknown")}</span>}</dd></div>
      <div><dt>{t("ail.lastEvent")}</dt><dd>{fmtTime(s.lastEvent)}</dd></div>
      {s.endedAt && <div><dt>{t("ail.ended")}</dt><dd>{fmtTime(s.endedAt)}</dd></div>}
      <div><dt>{t("ail.events")}</dt><dd className="num">{s.events}</dd></div>
    </dl>
    <label className="field ail-field"><span>{t("ail.dept")}</span>
      <select value={s.dept ?? ""} disabled={busy} onChange={(e) => void run(() => commands.aiSetDepartment(s.id, (e.target.value || null) as AiDept | null))}>
        <option value="">{t("ail.d.none")}</option>{DEPTS.map((d) => <option key={d} value={d}>{t(`ail.d.${d}`)}</option>)}</select>
      <small className="muted">{t("ail.deptHelp")}</small></label>
    <label className="ail-check"><input type="checkbox" checked={s.userTesting} disabled={busy || ended} onChange={(e) => void run(() => commands.aiSetTesting(s.id, e.target.checked))} /> {t("ail.testing")}<small className="muted"> · {t("ail.testingHelp")}</small></label>
    <div className="sheet__acts">{onFocus && <button type="button" className="btn btn--sm" onClick={onFocus}>{t("ail.focus")}</button>}<a className="btn btn--sm btn--ghost" href={`#/ai/activity/${s.id}`}>{t("ail.showActivity")}</a>{/^[A-Za-z0-9._-]{1,64}$/.test(s.id) && <a className="btn btn--sm btn--ghost" href={`#/atlas/node/${encodeURIComponent(`ais:${s.id}`)}`}>{t("ail.inAtlas")}</a>}</div>
  </aside>;
}
