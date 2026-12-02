// Create / edit a workspace: name, description, room, project link, apps (only apps found on this computer), launch
// and "with project" flags, focus preference. Layout slots are kept as they are (edited in Layout Studio).
// Custom programs are added through the native file dialog → Rust vetting → confirmation → add (never a typed path).
import { useEffect, useState } from "react";
import { commands, type RegisteredApp, type Room, type Workspace, type WsApp } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { esc } from "../../core/dom";
import { projectsState, onProjects } from "../../projects/live";
import { errKey, reload, appKey, sameApp, ROOMS } from "../../workspaces/live";
import { Modal } from "./Modal";

export function Editor({ ws, room, projectId, onClose, onSaved }: { ws: Workspace | null; room: Room; projectId?: string | null; onClose: () => void; onSaved: (id: string) => void }) {
  const [apps, setApps] = useState<RegisteredApp[] | null>(null);
  const [name, setName] = useState(ws?.name ?? t("wl.new.name", { room: t(`ws.${room}`) }));
  const [desc, setDesc] = useState(ws?.description ?? "");
  const [cat, setCat] = useState<Room>(ws?.category ?? room);
  const [proj, setProj] = useState<string>(ws?.project?.id ?? projectId ?? "");
  const [sel, setSel] = useState<WsApp[]>(ws?.spec?.apps ?? []);
  const [focusOn, setFocusOn] = useState(ws?.spec?.focus.start ?? false);
  const [minutes, setMinutes] = useState(ws?.spec?.focus.minutes ?? 25);
  const [busy, setBusy] = useState(false);
  const [, setTick] = useState(0);

  const loadApps = () => commands.workspacesListApps().then(setApps, (e) => toast(t(errKey(e))));
  useEffect(() => { void loadApps(); return onProjects(() => setTick((n) => n + 1)); }, []);
  const projects = projectsState().projects.filter((p) => !p.hidden);

  const has = (a: RegisteredApp) => sel.some((x) => sameApp(x.app, a.app));
  const toggle = (a: RegisteredApp) => setSel((s) => (s.some((x) => sameApp(x.app, a.app)) ? s.filter((x) => !sameApp(x.app, a.app)) : [...s, { app: a.app, withProject: false, launch: true, slot: null }]));
  const patch = (a: RegisteredApp, p: Partial<WsApp>) => setSel((s) => s.map((x) => (sameApp(x.app, a.app) ? { ...x, ...p } : x)));

  const pick = async () => {
    let c; try { c = await commands.workspacesPickApp(); } catch (e) { toast(t(errKey(e))); return; }
    if (!c) return;
    if (!(await confirmDialog({ title: t("we.pickQ", { name: c.name }), body: `<p>${esc(t("we.pickD", { loc: c.location }))}</p>`, confirm: t("we.pickOk") }))) return;
    try { const ref = await commands.workspacesAddApp(c.token); await loadApps(); setSel((s) => (s.some((x) => sameApp(x.app, ref)) ? s : [...s, { app: ref, withProject: false, launch: true, slot: null }])); } catch (e) { toast(t(errKey(e))); }
  };

  const save = async () => {
    setBusy(true);
    const spec = { v: ws?.spec?.v ?? 1, apps: sel.map((a) => ({ ...a, withProject: a.withProject && !!proj })), preset: ws?.spec?.preset ?? null, focus: { start: focusOn, minutes } };
    try {
      const id = await commands.workspacesSave(ws?.id ?? null, { name: name.trim(), description: desc, category: cat, projectId: proj || null, spec }, ws?.revision ?? null);
      await reload(); toast(t("we.saved")); onSaved(id);
    } catch (e) { toast(t(errKey(e))); } finally { setBusy(false); }
  };

  const list = apps ?? [];
  // apps already in the workspace stay visible even when no longer found (so they can be removed)
  const shown = [...list.filter((a) => a.status === "available" || has(a)), ...sel.filter((x) => !list.some((a) => sameApp(a.app, x.app))).map((x): RegisteredApp => ({ app: x.app, label: appKey(x.app), status: "notInstalled", source: null, location: null, console: false, ai: false, projectTool: false, windows: null }))];

  return <Modal title={t(ws ? "we.title.edit" : "we.title.new")} onClose={onClose} wide id="we">
    <div className="wform">
      <label><span>{t("we.name")}</span><input value={name} maxLength={80} onChange={(e) => setName(e.target.value)} /></label>
      <label><span>{t("we.desc")}</span><textarea value={desc} maxLength={500} rows={2} onChange={(e) => setDesc(e.target.value)} /></label>
      <div className="wform__row">
        <label><span>{t("we.room")}</span><select value={cat} onChange={(e) => setCat(e.target.value as Room)}>{ROOMS.map((r) => <option key={r} value={r} lang="en">{t(`ws.${r}`)}</option>)}</select></label>
        <label><span>{t("we.project")}</span><select value={proj} onChange={(e) => setProj(e.target.value)}><option value="">{t("wl.proj.none")}</option>
          {proj && !projects.some((p) => p.id === proj) && <option value={proj}>{ws?.project?.name ?? t("wl.proj.missing")}</option>}
          {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
      </div>
      <fieldset className="wform__apps"><legend>{t("we.apps")}</legend><p className="muted">{t("we.apps.d")}</p>
        {apps === null ? <p className="muted" role="status">…</p> : shown.length === 0 ? <p className="muted">{t("we.empty")}</p> :
          <ul>{shown.map((a) => { const on = has(a); const x = sel.find((s) => sameApp(s.app, a.app)); return <li key={appKey(a.app)} className={on ? "is-on" : ""}>
            <label className="pcheck"><input type="checkbox" checked={on} onChange={() => toggle(a)} disabled={!on && a.status !== "available"} /><b>{a.label}</b></label>
            <span className="muted">{a.status !== "available" ? t(`wl.app.${a.status}`) : a.console ? t("wl.app.console") : a.location ?? ""}{a.ai ? ` · ${t("wl.app.ai")}` : ""}</span>
            {on && x && <span className="wform__flags">
              <label className="pcheck"><input type="checkbox" checked={x.launch} onChange={(e) => patch(a, { launch: e.target.checked })} />{t("we.launch")}</label>
              {a.projectTool && <label className="pcheck"><input type="checkbox" checked={x.withProject} disabled={!proj} onChange={(e) => patch(a, { withProject: e.target.checked })} />{t("we.withProject")}</label>}
            </span>}</li>; })}</ul>}
        <button type="button" className="btn btn--sm" onClick={() => void pick()} disabled={sel.length >= 12}>{t("we.pick")}</button>
      </fieldset>
      <div className="wform__row">
        <label className="pcheck"><input type="checkbox" checked={focusOn} onChange={(e) => setFocusOn(e.target.checked)} />{t("we.focus")}</label>
        <label><span>{t("we.focus.min")}</span><select value={minutes} disabled={!focusOn} onChange={(e) => setMinutes(Number(e.target.value))}>{[25, 50].map((m) => <option key={m} value={m}>{t("we.minutes", { n: m })}</option>)}</select></label>
      </div>
    </div>
    <div className="dlg__acts"><button type="button" className="btn" onClick={onClose}>{t("we.cancel")}</button><button type="button" className="btn btn--primary" disabled={busy || !name.trim()} onClick={() => void save()}>{t("we.save")}</button></div>
  </Modal>;
}
