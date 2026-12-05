// Live Storage — File Universe (Phase 06, ADR-0012). Keeps the approved layout (.stor: header, drive bar, view
// tabs, treemap/sunburst/folders/files/projects/history/cleanup) and adds the scope bar: granted roots, add
// folder / drive / project, scan with the scope shown first, progress, cancel. Real data only; nothing is scanned
// until the user starts it. File names are rendered as text (React escapes them).
import { useEffect, useMemo, useState } from "react";
import { commands, type StorageNode_Serialize as SNode, type TreeView_Serialize, type VolumeInfo_Serialize } from "../../ipc/bindings";
import { useLive, loadView, viewCache, ago2, StateChip } from "./shared";
import { t } from "../../core/i18n";
import { router, type Route } from "../../core/router";
import { toast } from "../../components/ui";
import { reload, selectRoot, activeRoot, explorableScan, startScan, cancelScan, scanning, bytes, size, pct, errKey, GROUP, type Basis, type Group, type Root } from "../../storage/live";
import { onProjects, projectsState } from "../../projects/live";
import { Treemap, Sunburst, ChildList } from "./Viz";
import { FoldersView, FilesView, ProjectsView, HistoryView, CleanView } from "./Views";
import { Modal } from "../workspaces-live/Modal";

export const VIEWS = ["map", "rings", "tree", "files", "projects", "history", "clean"] as const;
export type View = (typeof VIEWS)[number];
const GROUPS: Group[] = ["personal", "rebuild", "system"];

export function Storage({ route }: { route: Route }) {
  const s = useLive();
  const [, bump] = useState(0);
  useEffect(() => onProjects(() => bump((x) => x + 1)), []);
  const view: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "map";
  const node = /^\d{1,9}$/.test(route.params.sel ?? "") ? Number(route.params.sel) : 0;
  const root = activeRoot();
  const scan = explorableScan();
  const [basis, setBasis] = useState<Basis>("allocated");
  const [group, setGroup] = useState<Group | "">("");
  const [q, setQ] = useState("");
  const [picked, setPicked] = useState<SNode | null>(null);
  const [dlg, setDlg] = useState<null | { kind: "scope"; root: Root } | { kind: "volume"; v: VolumeInfo_Serialize } | { kind: "project" } | { kind: "remove"; root: Root }>(null);
  const go = (v: View, n = 0) => router.go(`#/storage/${v}${n ? `/${n}` : ""}`);
  const busy = scanning();
  const o = s.overview;

  const sub = !root ? t("sl.sub.none") : root.last
    ? t("sl.sub", { label: root.label, size: bytes(size(root.last.sizes, basis)), files: root.last.counts.files.toLocaleString(), when: ago2(root.last.finishedAt) })
    : t("sl.sub.unscanned", { label: root.label });

  async function addFolder() {
    try { const r = await commands.storagePickRoot(); if (r) { await reload(); selectRoot(r.id); setDlg({ kind: "scope", root: r }); } }
    catch (e) { toast(t(errKey(e))); }
  }
  async function begin(r: Root) {
    setDlg(null);
    try { viewCache.clear(); await startScan(r.id); toast(t("sl.scanStarted", { label: r.label })); if (node) go(view); }
    catch (e) { toast(t(errKey(e))); }
  }
  const volRoot = (v: VolumeInfo_Serialize) => o?.roots.find((r) => r.kind === "volume" && r.path.toUpperCase() === v.root.toUpperCase()) ?? null;

  return <div className="stor sl">
    <header className="in-head">
      <p className="overline">{t("st.kicker")}</p><h1>{t("st.title")}</h1>
      <p className="in-head__sub">{sub}</p>
      <div className="in-head__tools">
        <span className="proto-chip proto-chip--live" data-tip={t("sl.liveTip")} tabIndex={0}>{t("sl.live")}</span>
        <a className="btn btn--sm btn--ghost" href="#/assistant/about/storage" data-tip={t("ask.assistantTip")}>{t("ask.assistant")}</a>
        {root?.last && <StateChip s={root.last.old && root.last.state === "available" ? "stale" : root.last.state} />}
        <div className="seg" role="radiogroup" aria-label={t("sl.basis")}>
          {(["allocated", "logical"] as Basis[]).map((b) => <button key={b} type="button" role="radio" aria-checked={basis === b} onClick={() => setBasis(b)}>{t(`sl.basis.${b}`)}</button>)}
        </div>
      </div>
    </header>

    {o && <div className="drive" role="group" aria-label={t("st.drives")}>
      {o.volumes.filter((v) => v.kind === "fixed" || v.kind === "removable").map((v) => {
        const used = v.total != null && v.free != null ? v.total - v.free : null; const vr = volRoot(v);
        return <button key={v.root} type="button" className="drive__b" aria-pressed={!!vr && vr.id === s.rootId} disabled={!v.scannable}
          onClick={() => (vr ? selectRoot(vr.id) : setDlg({ kind: "volume", v }))}>
          <b>{v.root.slice(0, 2)}</b><span>{v.label || t(`sl.kind.${v.kind}`)}{v.filesystem ? ` · ${v.filesystem}` : ""}</span>
          <span className="drive__bar" aria-hidden="true"><i style={{ ["--p" as string]: `${used != null && v.total ? (used / v.total) * 100 : 0}%` }} /></span>
          <span className="mono">{v.total != null && v.free != null ? t("st.freeOf", { free: bytes(v.free, 0), cap: bytes(v.total, 0) }) : t("sl.na")}</span>
        </button>;
      })}
    </div>}

    <section className="sl-scope" aria-label={t("sl.scope")}>
      <div className="sl-roots" role="list">
        {o?.roots.map((r) => <span key={r.id} role="listitem" className={`sl-root${r.id === s.rootId ? " is-on" : ""}`}>
          <button type="button" className="sl-root__b" aria-pressed={r.id === s.rootId} onClick={() => { selectRoot(r.id); go(view); }} title={r.path}>
            <span className="sl-root__k">{t(`sl.rk.${r.kind}`)}</span><b>{r.label}</b>
            <small>{r.last ? `${bytes(size(r.last.sizes, basis))} · ${ago2(r.last.finishedAt)}` : t("sl.notScanned")}{r.available ? "" : ` · ${t("sl.missing")}`}</small>
          </button>
          <button type="button" className="sl-root__x" aria-label={t("sl.removeRoot", { label: r.label })} onClick={() => setDlg({ kind: "remove", root: r })}>×</button>
        </span>)}
      </div>
      <div className="sl-actions">
        <button type="button" className="btn btn--sm" onClick={() => void addFolder()} disabled={busy}>{t("sl.addFolder")}</button>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => setDlg({ kind: "project" })} disabled={busy}>{t("sl.addProject")}</button>
        {busy ? <>
          <span className="sl-progress" role="status" aria-live="polite">{t("sl.progress", { files: s.status.files.toLocaleString(), dirs: s.status.dirs.toLocaleString(), size: bytes(s.status.logical), s: Math.round(s.status.elapsedMs / 1000) })}</span>
          <button type="button" className="btn btn--sm" onClick={() => void cancelScan()}>{t("sl.cancel")}</button>
        </> : root && <button type="button" className="btn btn--sm btn--primary" onClick={() => setDlg({ kind: "scope", root })} disabled={!root.available}>{root.last ? t("sl.rescan") : t("sl.scan")}</button>}
      </div>
    </section>

    {s.error && <p className="sl-err" role="alert">{t(s.error)}</p>}

    <nav className="in-tabs" aria-label={t("st.views")}>
      {VIEWS.map((x) => <a key={x} className="in-tab" href={`#/storage/${x}${node && ["map", "rings", "tree", "files"].includes(x) ? `/${node}` : ""}`} aria-current={x === view ? "page" : undefined}>{t(`st.v.${x}`)}</a>)}
    </nav>

    <div id="st-main">
      {view === "projects" ? <ProjectsView basis={basis} onScanProject={async (pid) => { try { const r = await commands.storageAddProject(pid); await reload(); selectRoot(r.id); setDlg({ kind: "scope", root: r }); } catch (e) { toast(t(errKey(e))); } }} />
        : view === "history" ? <HistoryView root={root} volumes={o?.volumes ?? []} basis={basis} />
        : !o?.roots.length ? <Empty onAdd={() => void addFolder()} />
        : !root ? null
        : !scan ? <NotLoaded root={root} busy={busy} onScan={() => setDlg({ kind: "scope", root })} />
        : view === "clean" ? <CleanView scan={scan} basis={basis} capability={o.cleanup} />
        : view === "tree" ? <FoldersView scan={scan} node={node} basis={basis} />
        : view === "files" ? <FilesView scan={scan} node={node} basis={basis} />
        : <Explorer scan={scan} node={node} view={view} basis={basis} group={group} setGroup={setGroup} q={q} setQ={setQ} picked={picked} setPicked={setPicked} go={go} />}
    </div>

    {dlg?.kind === "scope" && <ScopeDialog root={dlg.root} onClose={() => setDlg(null)} onStart={() => void begin(dlg.root)} />}
    {dlg?.kind === "volume" && <Modal title={t("sl.volQ", { v: dlg.v.root })} onClose={() => setDlg(null)} id="slv">
      <p className="dlg__b">{t("sl.volD", { size: bytes((dlg.v.total ?? 0) - (dlg.v.free ?? 0)) })}</p>
      <div className="dlg__acts"><button type="button" className="btn" onClick={() => setDlg(null)}>{t("cmd.risk.cancel")}</button>
        <button type="button" className="btn btn--primary" onClick={async () => { try { const r = await commands.storageAddVolume(dlg.v.root); await reload(); selectRoot(r.id); setDlg({ kind: "scope", root: r }); } catch (e) { toast(t(errKey(e))); setDlg(null); } }}>{t("sl.volAdd")}</button></div>
    </Modal>}
    {dlg?.kind === "project" && <Modal title={t("sl.addProject")} onClose={() => setDlg(null)} id="slp">
      {projectsState().projects.length ? <ul className="sl-plist">{projectsState().projects.filter((p) => !p.hidden).map((p) => <li key={p.id}>
        <button type="button" className="btn btn--ghost btn--sm" onClick={async () => { try { const r = await commands.storageAddProject(p.id); await reload(); selectRoot(r.id); setDlg({ kind: "scope", root: r }); } catch (e) { toast(t(errKey(e))); setDlg(null); } }}>{p.name}</button>
      </li>)}</ul> : <p className="dlg__b">{t("sl.noProjects")}</p>}
      <div className="dlg__acts"><button type="button" className="btn" onClick={() => setDlg(null)}>{t("cmd.risk.cancel")}</button></div>
    </Modal>}
    {dlg?.kind === "remove" && <Modal title={t("sl.removeQ", { label: dlg.root.label })} onClose={() => setDlg(null)} id="slr">
      <p className="dlg__b">{t("sl.removeD")}</p>
      <div className="dlg__acts"><button type="button" className="btn" onClick={() => setDlg(null)}>{t("cmd.risk.cancel")}</button>
        <button type="button" className="btn btn--primary" onClick={async () => { try { await commands.storageRemoveRoot(dlg.root.id); viewCache.clear(); await reload(); toast(t("sl.removed")); } catch (e) { toast(t(errKey(e))); } setDlg(null); }}>{t("sl.remove")}</button></div>
    </Modal>}
  </div>;
}

function Empty({ onAdd }: { onAdd: () => void }) {
  return <div className="lstate lstate--empty" role="status"><h3>{t("sl.empty")}</h3><p>{t("sl.emptyD")}</p>
    <button type="button" className="btn btn--primary btn--sm" onClick={onAdd}>{t("sl.addFolder")}</button></div>;
}

function NotLoaded({ root, busy, onScan }: { root: Root; busy: boolean; onScan: () => void }) {
  return <div className="lstate" role="status">
    <h3>{root.last ? t("sl.summaryOnly") : t("sl.notScanned")}</h3>
    <p>{root.last ? t("sl.summaryOnlyD", { when: ago2(root.last.finishedAt) }) : t("sl.notScannedD")}</p>
    {!busy && <button type="button" className="btn btn--sm" onClick={onScan} disabled={!root.available}>{root.last ? t("sl.rescan") : t("sl.scan")}</button>}
  </div>;
}

/** The scope is shown before any scan starts (what, where, what is skipped, what is stored). */
function ScopeDialog({ root, onClose, onStart }: { root: Root; onClose: () => void; onStart: () => void }) {
  return <Modal title={t("sl.scopeQ", { label: root.label })} onClose={onClose} wide id="sls">
    <p className="dlg__b">{t(`sl.scope.${root.kind}`)}</p>
    <p className="mono sl-path">{root.path}</p>
    <ul className="kv-list">
      <li>{t("sl.scope.meta")}</li><li>{t("sl.scope.links")}</li><li>{t("sl.scope.cloud")}</li><li>{t("sl.scope.denied")}</li><li>{t("sl.scope.stored")}</li>
      {root.kind === "volume" && <li>{t("sl.scope.volume")}</li>}
    </ul>
    <div className="dlg__acts"><button type="button" className="btn" onClick={onClose}>{t("cmd.risk.cancel")}</button>
      <button type="button" className="btn btn--primary" onClick={onStart}>{t("sl.startScan")}</button></div>
  </Modal>;
}

function Crumbs({ v, view, go }: { v: TreeView_Serialize; view: View; go: (v: View, n?: number) => void }) {
  const p = v.path;
  return <nav className="crumbs" aria-label={t("st.path")}><ol>{p.map((c, i) => <li key={c.id}>{i < p.length - 1
    ? <a href={`#/storage/${view}${c.id ? `/${c.id}` : ""}`}>{c.name}</a> : <span aria-current="location">{c.name}</span>}</li>)}</ol>
    {p.length > 1 && <button type="button" className="btn btn--ghost btn--sm" onClick={() => go(view, p[p.length - 2].id)}><svg className="i" aria-hidden="true"><use href="#i-arrow-left" /></svg>{t("st.up")}</button>}
  </nav>;
}

function Explorer({ scan, node, view, basis, group, setGroup, q, setQ, picked, setPicked, go }: {
  scan: number; node: number; view: View; basis: Basis; group: Group | ""; setGroup: (g: Group | "") => void; q: string; setQ: (s: string) => void;
  picked: SNode | null; setPicked: (n: SNode | null) => void; go: (v: View, n?: number) => void;
}) {
  const [v, setV] = useState<TreeView_Serialize | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { let live = true; setErr(null); loadView(scan, node).then((x) => live && setV(x)).catch((e) => live && setErr(errKey(e))); return () => { live = false; }; }, [scan, node]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Backspace" && !(e.target as Element).matches("input,select,textarea") && v && v.path.length > 1) { e.preventDefault(); go(view, v.path[v.path.length - 2].id); } };
    document.addEventListener("keydown", onKey); return () => document.removeEventListener("keydown", onKey);
  }, [v, view]);
  const dim = useMemo(() => (n: SNode) => (group !== "" && (n.kind === "unscanned" || GROUP[n.category] !== group)) || (q !== "" && !n.name.toLocaleLowerCase().includes(q.toLocaleLowerCase())), [group, q]);
  if (err) return <div className="lstate lstate--error" role="status"><p>{t(err)}</p></div>;
  if (!v) return <div className="lstate" role="status" aria-busy="true"><div className="skel"><i /><i /><i /><i /></div></div>;
  const onPick = (n: SNode) => setPicked(n.id != null && picked?.id === n.id ? null : n);
  const filters = <div className="toolbar" role="toolbar" aria-label={t("st.filters")}>
    <label className="field"><svg className="i" aria-hidden="true"><use href="#i-search" /></svg><input type="search" value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("sl.searchHere")} aria-label={t("sl.searchHere")} /></label>
    <div className="seg" role="radiogroup" aria-label={t("st.kind")}>
      <button type="button" role="radio" aria-checked={group === ""} onClick={() => setGroup("")}>{t("projects.all")}</button>
      {GROUPS.map((g) => <button key={g} type="button" role="radio" aria-checked={group === g} onClick={() => setGroup(g)}><span className={`sw sw--${g}`} aria-hidden="true" />{t(`sl.group.${g}`)}</button>)}
    </div>
  </div>;
  const legend = <ul className="legend" aria-label={t("st.legend")}>{GROUPS.map((g) => <li key={g}><span className={`sw sw--${g}`} aria-hidden="true" />{t(`sl.group.${g}`)}</li>)}<li><span className="sw sw--sel" aria-hidden="true" />{t("st.selected")}</li></ul>;
  const tray = picked && <div className="seltray" role="status">
    <span><b>{picked.kind === "dir" || picked.kind === "file" ? picked.name : t(`sl.kind.${picked.kind}`)}</b> · {bytes(size(picked.sizes, basis))}{picked.modified ? ` · ${new Date(picked.modified).toLocaleDateString()}` : ""}</span>
    {picked.id != null && <button type="button" className="btn btn--sm" onClick={() => commands.storageReveal(scan, picked.id!).catch((e) => toast(t(errKey(e))))}>{t("sl.reveal")}</button>}
    <button type="button" className="btn btn--ghost btn--sm" onClick={() => setPicked(null)}>{t("st.unpick")}</button>
  </div>;
  const notes = <p className="sl-note">{v.scan.state !== "available" && <StateChip s={v.scan.state} />} {t("sl.measured", { a: t(`sl.m.${v.scan.measure.allocated}`), h: t(`sl.h.${v.scan.measure.hardlinks}`) })}
    {v.scan.counts.denied ? ` ${t("sl.deniedN", { n: v.scan.counts.denied })}` : ""}{v.scan.counts.reparse ? ` ${t("sl.linksN", { n: v.scan.counts.reparse })}` : ""}{v.scan.counts.cloud ? ` ${t("sl.cloudN", { n: v.scan.counts.cloud, size: bytes(v.scan.counts.cloudLogical) })}` : ""}{v.scan.counts.collapsed ? ` ${t("sl.collapsedN")}` : ""}</p>;
  const up = v.path.length > 1 ? () => go(view, v.path[v.path.length - 2].id) : null;
  return <>
    <Crumbs v={v} view={view} go={go} />{filters}{tray}
    {view === "map" ? <Treemap node={v.node} basis={basis} dim={dim} selected={picked?.id ?? null} onZoom={(id) => go("map", id)} onPick={onPick} />
      : <Sunburst node={v.node} basis={basis} dim={dim} selected={picked?.id ?? null} onZoom={(id) => go("rings", id)} onPick={onPick} onUp={up}
        side={<ChildList node={v.node} basis={basis} dim={dim} onZoom={(id) => go("rings", id)} onPick={onPick} />} />}
    {legend}{notes}
    <p className="sr-only">{t("sl.total", { size: bytes(size(v.node.sizes, basis)), share: pct(size(v.node.sizes, basis), size(v.node.sizes, basis)) })}</p>
  </>;
}
