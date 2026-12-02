// Layout snapshots (Phase 05): save the geometry of windows the user picks (only this workspace's apps; no titles,
// screenshots or content), restore through the same plan → confirmation → execute path. Restoring is a window
// layout restore, never a full application state restore.
import { useEffect, useState } from "react";
import { commands, type Snapshot, type WindowInfo, type Workspace } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { esc } from "../../core/dom";
import { errKey, restore, sameApp } from "../../workspaces/live";
import { fmtDate } from "../projects-live/ui";
import { Modal } from "./Modal";

export function Snapshots({ ws, onClose }: { ws: Workspace; onClose: () => void }) {
  const [snaps, setSnaps] = useState<Snapshot[] | null>(null);
  const [wins, setWins] = useState<WindowInfo[] | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [name, setName] = useState(t("sn.defName", { date: new Date().toLocaleDateString() }));
  const [launch, setLaunch] = useState(false);
  const [busy, setBusy] = useState(false);

  const load = () => commands.workspacesListSnapshots(ws.id).then(setSnaps, (e) => toast(t(errKey(e))));
  const loadWins = () => commands.workspacesListWindows().then((w) => {
    const mine = w.filter((x) => x.app && x.manage === "manageable" && x.state !== "minimized" && (ws.spec?.apps ?? []).some((a) => sameApp(a.app, x.app!)));
    setWins(mine); setPicked(new Set(mine.map((x) => x.token)));
  }, (e) => toast(t(errKey(e))));
  useEffect(() => { void load(); void loadWins(); }, [ws.id]);

  const save = async () => {
    const picks = (wins ?? []).filter((w) => picked.has(w.token) && w.app).map((w) => ({ window: w.token, app: w.app! }));
    setBusy(true);
    try { await commands.workspacesSnapshotSave(ws.id, name.trim() || t("sn.defName", { date: "" }), picks); toast(t("sn.saved")); await load(); } catch (e) { toast(t(errKey(e))); } finally { setBusy(false); }
  };
  const del = async (s: Snapshot) => {
    if (!(await confirmDialog({ title: t("sn.delete"), body: `<p>${esc(s.name)}</p>`, confirm: t("sn.delete"), danger: true }))) return;
    try { await commands.workspacesSnapshotDelete(s.id); await load(); } catch (e) { toast(t(errKey(e))); }
  };
  const doRestore = async (s: Snapshot) => { onClose(); await restore(s.id, launch); };

  return <Modal title={t("sn.title")} onClose={onClose} wide id="sn">
    <p className="dlg__b">{t("sn.lede")}</p>
    <section className="wsnap">
      <h3 className="overline">{t("sn.save")}</h3>
      {wins === null ? <p className="muted" role="status">…</p> : wins.length === 0 ? <p className="muted">{t("sn.none")}</p> : <>
        <label className="wform__inline"><span>{t("sn.name")}</span><input value={name} maxLength={80} onChange={(e) => setName(e.target.value)} /></label>
        <fieldset><legend className="sr-only">{t("sn.pick")}</legend><ul className="wsnap__wins">{wins.map((w, i) => <li key={w.token}><label className="pcheck">
          <input type="checkbox" checked={picked.has(w.token)} onChange={(e) => setPicked((p) => { const n = new Set(p); if (e.target.checked) n.add(w.token); else n.delete(w.token); return n; })} />
          <b>{w.appLabel ?? w.exeName ?? "?"}</b><span className="muted num">{t("wl.plan.cand", { n: i + 1, w: w.frame.w, h: w.frame.h, m: w.monitor != null ? w.monitor + 1 : "?" })}{w.state === "maximized" ? ` · ${t("wl.win.maximized")}` : ""}</span></label></li>)}</ul></fieldset>
        <button type="button" className="btn btn--sm" disabled={busy || picked.size === 0} onClick={() => void save()}>{t("sn.save")}</button></>}
    </section>
    <section className="wsnap">
      <h3 className="overline">{t("sn.title")}</h3>
      <label className="pcheck"><input type="checkbox" checked={launch} onChange={(e) => setLaunch(e.target.checked)} />{t("sn.launchMissing")}</label>
      {snaps === null ? <p className="muted" role="status">…</p> : snaps.length === 0 ? <p className="muted">{t("sn.empty")}</p> :
        <ul className="wsnap__list">{snaps.map((s) => <li key={s.id}><div><b>{s.name}</b><span className="muted">{fmtDate(s.createdAt)} · {s.items ? t("sn.items", { n: s.items.length }) : t("sn.damaged")}</span></div>
          <button type="button" className="btn btn--sm" disabled={!s.items} onClick={() => void doRestore(s)}>{t("sn.restore")}</button>
          <button type="button" className="btn btn--sm btn--ghost btn--icon" aria-label={t("sn.delete")} data-tip={t("sn.delete")} onClick={() => void del(s)}><svg className="i" aria-hidden="true"><use href="#i-trash" /></svg></button></li>)}</ul>}
    </section>
    <div className="dlg__acts"><button type="button" className="btn" onClick={onClose}>{t("we.cancel")}</button></div>
  </Modal>;
}
