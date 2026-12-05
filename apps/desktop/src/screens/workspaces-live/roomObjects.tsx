// Phase 12D — selectable objects of the six Workspaces rooms and what each one really does. Every function goes
// through an existing S capability (workspace activation flow, project tools, routes to S screens); nothing launches
// on selection, AI CLIs need a confirmation, and objects without a real function are labelled decor.
// The same table drives the 3D inspector and the 2D alternative, so both offer exactly the same functions.
import { useEffect, useState } from "react";
import { commands, type KnownApp, type Template, type Workspace } from "../../ipc/bindings";
import { t, lang } from "../../core/i18n";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { esc } from "../../core/dom";
import { errKey as projErr } from "../../projects/live";
import { activate, running, workspacesState, type RoomId } from "../../workspaces/live";
import { live, subscribe } from "../../system/telemetry";
import { show, type Lang } from "../../system/format";
import type { Metric } from "../../system/types";

export type Act = "layout" | "project" | "terminal" | "system" | "focus" | "ai" | "lamp" | "engine" | "editor" | "modeling" | "folder" | "activate"
  | "documents" | "notes" | "plan" | "design" | "relations" | "references" | "apps" | "sysread" | null;
export interface ObjSpec { id: string; act: Act; in3d: boolean }

const o = (id: string, act: Act, in3d = true): ObjSpec => ({ id, act, in3d });
export const ROOM_OBJS: Record<RoomId, ObjSpec[]> = {
  development: [o("monitorMain", "layout"), o("monitorSide", "project"), o("keyboard", "terminal"), o("pc", "system"), o("lamp", "lamp"), o("mug", "focus"), o("chair", null), o("ai", "ai", false)],
  gamedev: [o("engine", "engine"), o("editor", "editor"), o("modeling", "modeling"), o("folder", "folder"), o("activate", "activate"), o("layout", "layout"), o("chair", null)],
  study: [o("library", "documents"), o("notes", "notes"), o("plan", "plan"), o("focus", "focus"), o("lamp", "lamp"), o("armchair", null)],
  creative: [o("design", "design"), o("relations", "relations"), o("references", "references"), o("layout", "layout"), o("lamp", "lamp"), o("swatches", null)],
  gaming: [o("apps", "apps"), o("activate", "activate"), o("system", "sysread"), o("keyboard", null), o("headset", null)],
  personal: [o("apps", "apps"), o("notes", "notes"), o("focus", "focus"), o("activate", "activate"), o("lamp", "lamp")],
};
/** Registered apps an object reports on (status only — S never launches from a selection). */
const APPS: Partial<Record<NonNullable<Act>, KnownApp[]>> = { engine: ["unityHub"], modeling: ["blender"], design: ["figma", "blender"] };

export const objName = (room: RoomId, id: string) => (room === "development" ? (id === "ai" ? t("wo.ai") : t(`ws.obj.${id}`)) : t(`wr.o.${id}`));
export const objFn = (room: RoomId, s: ObjSpec) => (!s.act ? t("wo.none") : room === "development" ? (s.id === "ai" ? t("wo.ai.d") : t(`wo.${s.id}`)) : t(`wr.f.${s.act}`));

/** Room template apps with S's installed check (cached per screen). */
let tplCache: Template[] | null = null;
function useTemplates() {
  const [tp, set] = useState<Template[] | null>(tplCache);
  useEffect(() => { if (!tplCache) void commands.workspacesListTemplates().then((x) => { tplCache = x; set(x); }, () => set([])); }, []);
  return tp;
}

function AppStatus({ room, only }: { room: RoomId; only?: KnownApp[] }) {
  const tp = useTemplates();
  const apps = (tp?.find((x) => x.room === room)?.apps ?? []).filter((a) => !only || only.includes(a.app));
  if (!tp) return <p className="muted" role="status">…</p>;
  if (!apps.length) return <p className="muted">{t("wr.noApps")}</p>;
  return <ul className="wr-apps">{apps.map((a) => <li key={a.app} className={a.installed ? "" : "is-off"}><b>{a.label}</b><span>{t(a.installed ? "wr.app.found" : "wl.app.notInstalled")}</span></li>)}</ul>;
}

/** Read-only system indicators (no tuning, no optimisation, no process control). */
function SysRead() {
  const [, set] = useState(0);
  useEffect(() => subscribe("home", ["cpu", "memory", "gpu"], "normal", (_s, ch) => { if (ch.length) set((n) => n + 1); }), []);
  const s = live(); const L = lang() as Lang; const now = Date.now();
  const v = (m: Metric | undefined) => show(m, L, now).text ?? t("home.sys.unavailable");
  const g = s.gpu?.gpus[0];
  return <dl className="wr-sys"><div><dt>{t("home.sys.cpu")}</dt><dd>{v(s.cpu?.total)}</dd></div><div><dt>{t("home.sys.ram")}</dt><dd>{v(s.memory?.usedPct)}</dd></div>
    {g && <><div><dt>{t("home.sys.gpu")}</dt><dd>{v(g.util)}</dd></div><div><dt>GPU °C</dt><dd>{v(g.temp)}</dd></div></>}
    <p className="muted">{t("wr.sysNote")}</p></dl>;
}

export function ObjActions({ room, spec, ws, go, lamp, onLamp }: { room: RoomId; spec: ObjSpec; ws: Workspace | null; go: (room: string, ws?: string, pane?: string) => void; lamp: boolean; onLamp: () => void }) {
  const proj = ws?.project && ws.project.available ? ws.project : null;
  const need = (cond: boolean, key: string) => (cond ? null : <p className="muted">{t(key)}</p>);
  const tool = async (id: "terminal" | "claudeCli" | "codexCli" | "unity" | "vsCode" | "folder") => {
    if (!proj) return;
    if ((id === "claudeCli" || id === "codexCli") && !(await confirmDialog({ title: t("pd.open.aiQ", { tool: id === "claudeCli" ? "Claude CLI" : "Codex CLI" }), body: `<p>${esc(t("pd.open.aiD"))}</p>`, confirm: t(`pd.open.${id}`) }))) return;
    try { await commands.projectsOpen(proj.id, id); toast(t("pd.open.done", { tool: t(`pd.open.${id}`) })); } catch (e) { toast(t(projErr(e))); }
  };
  const busy = running(workspacesState().run);
  switch (spec.act) {
    case "layout": return need(!!ws?.spec, "wo.needWs") ?? <button type="button" className="btn btn--sm" onClick={() => go(ws!.category, ws!.id, "layout")}>{t("wo.open.layout")}</button>;
    case "project": return need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <a className="btn btn--sm" href={`#/projects/${encodeURIComponent(proj!.id)}`}>{t("wo.open.project")}</a>;
    case "terminal": return need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <button type="button" className="btn btn--sm" onClick={() => void tool("terminal")}>{t("wo.open.terminal")}</button>;
    case "editor": return need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <button type="button" className="btn btn--sm" onClick={() => void tool("vsCode")}>{t("pd.open.vsCode")}</button>;
    case "folder": return need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <button type="button" className="btn btn--sm" onClick={() => void tool("folder")}>{t("pd.open.folder")}</button>;
    case "engine": return <><AppStatus room={room} only={APPS.engine} />{need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <button type="button" className="btn btn--sm" onClick={() => void tool("unity")}>{t("pd.open.unity")}</button>}</>;
    case "modeling": case "design": return <><AppStatus room={room} only={APPS[spec.act]} />{ws?.spec && <button type="button" className="btn btn--sm" onClick={() => go(ws.category, ws.id, "edit")}>{t("wl.edit")}</button>}</>;
    case "apps": return <><AppStatus room={room} />{ws?.spec && <button type="button" className="btn btn--sm" onClick={() => go(ws.category, ws.id, "edit")}>{t("wl.edit")}</button>}</>;
    case "activate": return need(!!ws?.spec, "wo.needWs") ?? <button type="button" className="btn btn--sm btn--primary" disabled={busy || ws!.archived} onClick={() => void activate(ws!.id)}>{t("wl.activate")} · {ws!.name}</button>;
    case "system": return <a className="btn btn--sm" href="#/system">{t("wo.open.system")}</a>;
    case "sysread": return <><SysRead /><a className="btn btn--sm" href="#/system/hardware">{t("wo.open.system")}</a></>;
    case "focus": return <a className="btn btn--sm" href="#/focus">{t("wo.open.focus")}</a>;
    case "plan": return <a className="btn btn--sm" href="#/focus">{t("wr.open.plan")}</a>;
    case "documents": return <a className="btn btn--sm" href="#/knowledge/documents">{t("wr.open.documents")}</a>;
    case "notes": return <a className="btn btn--sm" href="#/knowledge/notes">{t("wr.open.notes")}</a>;
    case "references": return <a className="btn btn--sm" href="#/knowledge/documents">{t("wr.open.references")}</a>;
    case "relations": return need(!!proj, "wo.needProject") ?? <a className="btn btn--sm" href={`#/atlas/project/${encodeURIComponent(proj!.id)}`}>{t("wr.open.relations")}</a>;
    case "ai": return need(!!ws, "wo.needWs") ?? need(!!proj, "wo.needProject") ?? <><button type="button" className="btn btn--sm" onClick={() => void tool("claudeCli")}>{t("pd.open.claudeCli")}</button><button type="button" className="btn btn--sm" onClick={() => void tool("codexCli")}>{t("pd.open.codexCli")}</button></>;
    case "lamp": return <button type="button" className="btn btn--sm" aria-pressed={!lamp} onClick={onLamp}>{t(lamp ? "ws.lamp.on" : "ws.lamp.off")}</button>;
    default: return null;
  }
}
