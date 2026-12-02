// Live Workspaces screen (Phase 05, native; ADR-0012 controlled React migration). Keeps the approved spatial
// layout and classes (.ws, .rooms, .stage3d, .inspector, .plan2d, .ws-opens) and the existing three.js Development
// diorama; the demo launch set below the stage is replaced by S's real workspace records for the room.
// Rendering: the scene renders on change only (devScene), is created lazily, destroyed when leaving the room or the
// 3D view, and a 2D list offers every function without WebGL. No polling: data comes from user actions and Rust
// progress events.
import { useEffect, useRef, useState } from "react";
import { commands, type AppRef, type Room, type Template, type Workspace } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { store } from "../../core/store";
import { router, type Route } from "../../core/router";
import { reduced, transition } from "../../core/motion";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { esc } from "../../core/dom";
import { errKey as projErr } from "../../projects/live";
import type { SceneApi } from "../../three/devScene";
import { activate, cancelRun, errKey, onWorkspaces, reload, running, workspacesState, appKey, ROOMS, type RoomId } from "../../workspaces/live";
import { since } from "../projects-live/ui";
import { Editor } from "./Editor";
import { LayoutStudio } from "./LayoutStudio";
import { Snapshots } from "./Snapshots";

const OBJ3D = ["monitorMain", "monitorSide", "keyboard", "pc", "lamp", "mug", "chair"] as const;
type Obj = (typeof OBJ3D)[number] | "ai";
const OBJS: Obj[] = [...OBJ3D, "ai"];
const DECOR = new Set<Obj>(["lamp", "chair"]);
let viewMode: "3d" | "2d" = "3d";

function useLive() {
  const [, set] = useState(0);
  useEffect(() => onWorkspaces(() => set((n) => n + 1)), []);
  useEffect(() => { const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) set((n) => n + 1); }); return () => { off(); }; }, []);
  return workspacesState();
}

const go = (room: string, ws = "", pane = "", replace = false) => router.go(`#/workspaces/${room}${ws ? `/${ws}${pane ? `/${pane}` : ""}` : ""}`, { replace });

export function Workspaces({ route }: { route: Route }) {
  const st = useLive();
  const room = ((ROOMS as readonly string[]).includes(route.params.room) ? route.params.room : "development") as RoomId;
  const [archived, setArchived] = useState(false);
  const inRoom = st.list.filter((w) => w.category === room && (archived || !w.archived));
  const sel = inRoom.find((w) => w.id === route.params.ws) ?? inRoom.find((w) => w.current) ?? inRoom.find((w) => !w.archived) ?? null;
  const pane = route.params.pane;
  const paneWs = route.params.ws ? st.list.find((w) => w.id === route.params.ws) ?? null : null;
  const close = () => go(room, paneWs?.id ?? sel?.id ?? "", "", true);

  return <div className="ws ws--live">
    <div className="ws__intro">
      <h1>{t("ws.title")}</h1><p>{t("ws.lede")}</p>
      <ul className="rooms">{ROOMS.map((r) => { const n = st.list.filter((w) => w.category === r && !w.archived).length; return <li key={r}><a className="room" href={`#/workspaces/${r}`} aria-current={r === room ? "true" : undefined}
        onClick={(e) => { e.preventDefault(); if (r !== room) transition(() => go(r)); }}>
        <img src={`concepts/${r}.webp`} alt="" loading="lazy" decoding="async" /><span className="room__txt"><b lang="en">{t(`ws.${r}`)}</b><span>{n ? `${n} · ` : ""}{t(`ws.d.${r}`)}</span></span></a></li>; })}</ul>
    </div>
    <section className="stage3d" aria-labelledby="stage-title">
      <Stage room={room} ws={sel} />
      <LivePanel room={room} list={inRoom} sel={sel} archived={archived} setArchived={setArchived} />
    </section>
    {pane === "new" && <Editor ws={null} room={room} projectId={route.params.ws.startsWith("p") ? route.params.ws : null} onClose={() => go(room, "", "", true)} onSaved={(id) => go(room, id, "", true)} />}
    {pane === "edit" && paneWs && <Editor ws={paneWs} room={room} onClose={close} onSaved={(id) => go(paneWs.category, id, "", true)} />}
    {pane === "layout" && paneWs?.spec && <LayoutStudio ws={paneWs} onClose={close} />}
    {pane === "snapshots" && paneWs?.spec && <Snapshots ws={paneWs} onClose={close} />}
  </div>;
}

// ── stage: 3D diorama (Development) or concept image, with the object inspector ──
function Stage({ room, ws }: { room: RoomId; ws: Workspace | null }) {
  const host = useRef<HTMLDivElement>(null);
  const scene = useRef<SceneApi | null>(null);
  const [mode, setMode] = useState(viewMode);
  const [webgl, setWebgl] = useState(true);
  const [ready, setReady] = useState(false);
  const [sel, setSel] = useState<Obj | null>(null);
  const [lamp, setLamp] = useState(true);
  const dev = room === "development";
  const show3d = dev && mode === "3d" && webgl;

  useEffect(() => {
    if (!show3d || !host.current) return;
    let dead = false; const el = host.current;
    void import("../../three/devScene").then((mod) => {
      if (dead) return;
      if (!mod.webglAvailable()) { setWebgl(false); return; }
      try { scene.current = mod.createScene(el, "development", { reduced, label: t("ws.sceneLabel") }); } catch { setWebgl(false); return; }
      scene.current.onSelect((id) => setSel((id as Obj | null) ?? null));
      setReady(true);
    });
    return () => { dead = true; scene.current?.destroy(); scene.current = null; setReady(false); };
  }, [show3d]);
  useEffect(() => { if (ready && sel && sel !== "ai") scene.current?.select(sel); }, [ready, sel]);

  const pick = (o: Obj) => { const n = o === sel ? null : o; setSel(n); if (scene.current && o !== "ai") scene.current.select(n); };
  const setView = (m: "3d" | "2d") => { viewMode = m; setMode(m); };

  return <div className="stage3d__view" ref={host} data-theme="dark" data-room={room} data-view={dev ? (show3d ? "3d" : "2d") : "concept"}>
    {!dev && <img className="concept" src={`concepts/${room}.webp`} alt={t(`ws.d.${room}`)} decoding="async" />}
    {dev && !show3d && <div className="plan2d">{webgl ? null : <p className="plan2d__warn">{t("ws.webglMissing")}</p>}
      <ul>{OBJS.map((id) => <li key={id}><button type="button" aria-pressed={id === sel} onClick={() => pick(id)}><b>{objName(id)}</b><span>{DECOR.has(id) ? t("wo.none") : objFn(id)}</span></button></li>)}</ul></div>}
    {show3d && !ready && <div className="ws-loading" role="status">{t("ws.loading")}</div>}
    <div className="stage3d__bar">
      <span className="proto-chip stage3d__chip">{t(dev ? "ws.interactive" : "ws.concept")}</span>
      {dev && <div className="glassbar">
        <div className="seg" role="radiogroup" aria-label={t("ws.viewMode")}>
          <button type="button" role="radio" aria-checked={mode === "3d" && webgl} disabled={!webgl} onClick={() => setView("3d")}>{t("ws.view3d")}</button>
          <button type="button" role="radio" aria-checked={!show3d} onClick={() => setView("2d")}>{t("ws.view2d")}</button></div>
        {show3d && <><span className="glassbar__sep" aria-hidden="true"></span>
          <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.zoomOut")} data-tip={t("ws.zoomOut")} onClick={() => scene.current?.zoom(1.25)}><svg className="i" aria-hidden="true"><use href="#i-minus" /></svg></button>
          <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.zoomIn")} data-tip={t("ws.zoomIn")} onClick={() => scene.current?.zoom(0.8)}><svg className="i" aria-hidden="true"><use href="#i-plus" /></svg></button>
          <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.reset")} data-tip={t("ws.reset")} onClick={() => scene.current?.reset()}><svg className="i" aria-hidden="true"><use href="#i-reset" /></svg></button></>}
      </div>}
    </div>
    <div className="stage3d__title"><h2 id="stage-title" lang="en">{t(`ws.${room}`)}</h2><p>{ws ? ws.name : t(`ws.d.${room}`)}</p></div>
    {dev ? <Inspector sel={sel} ws={ws} pick={pick} lamp={lamp} onLamp={() => { setLamp(!lamp); scene.current?.toggleLamp("lamp"); }} onFocusObj={show3d && sel && sel !== "ai" ? () => scene.current?.focus(sel) : null} />
      : <aside className="inspector inspector--concept" aria-label={t(`ws.${room}`)}><p>{t("ws.conceptNote")}</p></aside>}
    {show3d && <p className="ctl-hint">{t("ws.controls")} · {t("ws.keys")}</p>}
  </div>;
}

const objName = (o: Obj) => (o === "ai" ? t("wo.ai") : t(`ws.obj.${o}`));
const objFn = (o: Obj) => (o === "ai" ? t("wo.ai.d") : t(`wo.${o}`));

function Inspector({ sel, ws, pick, lamp, onLamp, onFocusObj }: { sel: Obj | null; ws: Workspace | null; pick: (o: Obj) => void; lamp: boolean; onLamp: () => void; onFocusObj: (() => void) | null }) {
  const proj = ws?.project && ws.project.available ? ws.project : null;
  const openTool = async (tool: "terminal" | "claudeCli" | "codexCli") => {
    if (!proj) return;
    if (tool !== "terminal" && !(await confirmDialog({ title: t("pd.open.aiQ", { tool: tool === "claudeCli" ? "Claude CLI" : "Codex CLI" }), body: `<p>${esc(t("pd.open.aiD"))}</p>`, confirm: t(`pd.open.${tool}`) }))) return;
    try { await commands.projectsOpen(proj.id, tool); toast(t("pd.open.done", { tool: t(`pd.open.${tool}`) })); } catch (e) { toast(t(projErr(e))); }
  };
  const need = (cond: boolean, key: string) => (cond ? null : <p className="muted">{t(key)}</p>);
  let acts: React.ReactNode = null;
  if (sel === "monitorMain") acts = need(!!ws?.spec, "wo.needWs") ?? <button type="button" className="btn btn--sm" onClick={() => go(ws!.category, ws!.id, "layout")}>{t("wo.open.layout")}</button>;
  else if (sel === "monitorSide") acts = need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <a className="btn btn--sm" href={`#/projects/${proj!.id}`}>{t("wo.open.project")}</a>;
  else if (sel === "keyboard") acts = need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <button type="button" className="btn btn--sm" onClick={() => void openTool("terminal")}>{t("wo.open.terminal")}</button>;
  else if (sel === "pc") acts = <a className="btn btn--sm" href="#/system">{t("wo.open.system")}</a>;
  else if (sel === "mug") acts = <a className="btn btn--sm" href="#/focus">{t("wo.open.focus")}</a>;
  else if (sel === "ai") acts = need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <><button type="button" className="btn btn--sm" onClick={() => void openTool("claudeCli")}>{t("pd.open.claudeCli")}</button><button type="button" className="btn btn--sm" onClick={() => void openTool("codexCli")}>{t("pd.open.codexCli")}</button></>;
  else if (sel === "lamp") acts = <button type="button" className="btn btn--sm" aria-pressed={!lamp} onClick={onLamp}>{t(lamp ? "ws.lamp.on" : "ws.lamp.off")}</button>;
  return <aside className="inspector" aria-labelledby="insp-h">
    {sel ? <><p className="overline">{t("wo.fn")}</p><h3 id="insp-h">{objName(sel)}</h3><p>{DECOR.has(sel) ? t("wo.none") : objFn(sel)}</p></> : <><h3 id="insp-h">{t("ws.objects")}</h3><p>{t("ws.selectHint")}</p></>}
    {sel && <div className="acts">{onFocusObj && <button type="button" className="btn btn--sm" onClick={onFocusObj}>{t("ws.focusObj")}</button>}{acts}</div>}
    <ul className="objlist">{OBJS.map((id) => <li key={id}><button type="button" aria-pressed={id === sel} onClick={() => pick(id)}><span>{objName(id)}</span>{DECOR.has(id) ? <small className="muted">{t("wo.decor")}</small> : id === sel ? <span className="live-dot" aria-hidden="true"></span> : null}</button></li>)}</ul>
  </aside>;
}

// ── live workspace panel (replaces the demo launch set below the stage) ──
function LivePanel({ room, list, sel, archived, setArchived }: { room: RoomId; list: Workspace[]; sel: Workspace | null; archived: boolean; setArchived: (b: boolean) => void }) {
  const st = workspacesState();
  const [tpl, setTpl] = useState<Template[] | null>(null);
  useEffect(() => { void commands.workspacesListTemplates().then(setTpl, () => setTpl([])); }, []);
  const tp = tpl?.find((x) => x.room === room);
  const fromTemplate = async () => {
    try { const id = await commands.workspacesCreateFromTemplate(room as Room, t("wl.new.name", { room: t(`ws.${room}`) }), null); await reload(); go(room, id, "edit"); } catch (e) { toast(t(errKey(e))); }
  };
  const run = st.run;

  return <div className="ws-opens wlive">
    <div className="ws-opens__head"><p className="overline">{t("pd.ws")}</p><span className="proto-chip proto-chip--live" data-tip={t("wl.liveTip")} tabIndex={0}>{t("wl.live")}</span>
      <label className="pcheck"><input type="checkbox" checked={archived} onChange={(e) => setArchived(e.target.checked)} />{t("wl.showArchived")}</label></div>
    {run && <Progress />}
    {!st.loaded ? <p className="muted" role="status">…</p> : st.error ? <p className="wplan__warnline" role="alert">{t(st.error)}</p> : list.length === 0 ? <div className="wlive__empty">
      <p><b>{t("wl.room.empty")}</b></p><p className="muted">{t("wl.room.emptyD")}</p>
      {tp && <ul className="wlive__tags">{tp.apps.map((a) => <li key={a.app} className={`tag${a.installed ? "" : " tag--muted"}`}>{a.label}{a.installed ? "" : ` · ${t("wl.app.notInstalled")}`}</li>)}</ul>}
    </div> : <ul className="wlive__list">{list.map((w) => <WsRow key={w.id} w={w} selected={w.id === sel?.id} room={room} busy={running(run)} />)}</ul>}
    <div className="ws-opens__cta">
      {list.length === 0 && tp && <button type="button" className="btn btn--primary" disabled={!tp.apps.some((a) => a.installed)} onClick={() => void fromTemplate()}>{t("wl.new.template")}</button>}
      <button type="button" className="btn" onClick={() => go(room, "", "new")}>{t("wl.new.blank")}</button>
    </div>
  </div>;
}

function WsRow({ w, selected, room, busy }: { w: Workspace; selected: boolean; room: RoomId; busy: boolean }) {
  const ok = !!w.spec;
  const flag = async (f: { favorite?: boolean; archived?: boolean }) => { try { await commands.workspacesSetFlags(w.id, { favorite: f.favorite ?? null, archived: f.archived ?? null }); await reload(); } catch (e) { toast(t(errKey(e))); } };
  const dup = async () => { try { const id = await commands.workspacesDuplicate(w.id, t("wl.copyName", { name: w.name }).slice(0, 80)); await reload(); go(room, id); } catch (e) { toast(t(errKey(e))); } };
  const del = async () => {
    if (!(await confirmDialog({ title: t("wl.deleteQ", { name: w.name }), body: `<p>${esc(t("wl.deleteD"))}</p>`, confirm: t("wl.delete"), danger: true }))) return;
    try { await commands.workspacesDelete(w.id); await reload(); go(room, "", "", true); } catch (e) { toast(t(errKey(e))); }
  };
  const last = w.lastActivated ? t("wl.last", { ago: since(w.lastActivated) ?? "" }) : t("wl.never");
  return <li className={`wlive__ws${selected ? " is-sel" : ""}${w.archived ? " is-archived" : ""}`}>
    <a className="wlive__name" href={`#/workspaces/${room}/${w.id}`} aria-current={selected ? "true" : undefined} onClick={(e) => { e.preventDefault(); go(room, w.id, "", true); }}>
      {w.favorite && <svg className="i wlive__fav" aria-label={t("wl.fav.remove")}><use href="#i-star" /></svg>}<b>{w.name}</b></a>
    <span className="wlive__meta">
      <span className="status" data-wstate={w.state}>{t(`wl.st.${w.state}`)}</span>
      <span className="muted">{last}{w.current ? ` · ${t("wl.current")}` : ""}{w.archived ? ` · ${t("wl.archived")}` : ""}</span>
      {w.project && <a className="tag" href={`#/projects/${w.project.id}`}>{w.project.name ?? t("wl.proj.missing")}{w.project.available ? "" : ` · ${t("wl.proj.unavailable")}`}</a>}
    </span>
    {!ok ? <p className="wplan__warnline">{t("wl.damaged")}</p> : <ul className="wlive__tags">{w.spec!.apps.length === 0 ? <li className="muted">{t("wl.noApps")}</li> : w.spec!.apps.map((a) => <li key={appKey(a.app)} className="tag"><AppLabel a={a.app} />{a.slot ? <svg className="i" aria-label={t("wl.layout")}><use href="#i-grid" /></svg> : null}</li>)}</ul>}
    <span className="wlive__acts">
      {ok && <button type="button" className={`btn btn--sm${selected ? " btn--primary" : ""}`} disabled={busy || w.archived} onClick={() => void activate(w.id)}>{t("wl.activate")}</button>}
      {ok && <button type="button" className="btn btn--sm btn--ghost" onClick={() => go(room, w.id, "layout")}>{t("wl.layout")}</button>}
      {ok && <button type="button" className="btn btn--sm btn--ghost" onClick={() => go(room, w.id, "snapshots")}>{t("wl.snapshots")}</button>}
      {ok && <button type="button" className="btn btn--sm btn--ghost" onClick={() => go(room, w.id, "edit")}>{t("wl.edit")}</button>}
      <button type="button" className="btn btn--sm btn--ghost btn--icon" aria-pressed={w.favorite} aria-label={t(w.favorite ? "wl.fav.remove" : "wl.fav.add")} data-tip={t(w.favorite ? "wl.fav.remove" : "wl.fav.add")} onClick={() => void flag({ favorite: !w.favorite })}><svg className="i" aria-hidden="true"><use href="#i-star" /></svg></button>
      {ok && <button type="button" className="btn btn--sm btn--ghost btn--icon" aria-label={t("wl.duplicate")} data-tip={t("wl.duplicate")} onClick={() => void dup()}><svg className="i" aria-hidden="true"><use href="#i-copy" /></svg></button>}
      <button type="button" className="btn btn--sm btn--ghost" onClick={() => void flag({ archived: !w.archived })}>{t(w.archived ? "wl.unarchive" : "wl.archive")}</button>
      <button type="button" className="btn btn--sm btn--ghost btn--icon" aria-label={t("wl.delete")} data-tip={t("wl.delete")} onClick={() => void del()}><svg className="i" aria-hidden="true"><use href="#i-trash" /></svg></button>
    </span>
  </li>;
}

/** App name from the registry (cached once per screen). */
let appNames: Map<string, string> | null = null; let appLoad: Promise<void> | null = null;
function AppLabel({ a }: { a: AppRef }) {
  const [, set] = useState(0);
  useEffect(() => { if (!appNames && !appLoad) appLoad = commands.workspacesListApps().then((l) => { appNames = new Map(l.map((x) => [appKey(x.app), x.label])); }, () => { appNames = new Map(); }); void appLoad?.then(() => set((n) => n + 1)); }, []);
  return <>{appNames?.get(appKey(a)) ?? (a.kind === "known" ? a.id : "…")}</>;
}
export const resetAppNames = () => { appNames = null; appLoad = null; };

function Progress() {
  const r = workspacesState().run!;
  const live = running(r);
  const done = r.steps.filter((s) => !["pending", "launching", "waiting", "placing"].includes(s.status)).length;
  return <div className="wprog" role="status" aria-live="polite">
    <div className="wprog__head"><b>{t("wl.progress")} · {r.workspaceName}</b><span className="status" data-wstate={r.state}>{t(`wl.st.${r.state}`)}</span><span className="muted num">{done}/{r.steps.length}</span>
      {live && <button type="button" className="btn btn--sm" onClick={() => void cancelRun()}>{t("wl.cancel")}</button>}</div>
    {live && <p className="muted">{t("wl.cancelNote")}</p>}
    <ol className="wprog__steps">{r.steps.map((s) => <li key={s.idx} data-ss={s.status}><b>{s.label}</b><span>{t(`wl.ss.st.${s.status}`)}</span>{s.reason && <span className="muted">{t(s.reason)}</span>}</li>)}</ol>
  </div>;
}
