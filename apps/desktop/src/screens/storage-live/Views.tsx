// Folders, Files, Projects, History and Cleanup views of the live File Universe. Same approved classes as the
// prototype (.ftree, .dtable, .pstore, .hist, .clean). All file/folder names are rendered as text.
import { useEffect, useState } from "react";
import { commands, type StorageNode_Serialize as SNode, type FilePage_Serialize, type ExtStat, type FileSort, type CleanupCandidate_Serialize as Cand, type CleanupPlan_Serialize, type CleanupResult_Serialize, type CleanupCapability, type ProjectStorage_Serialize, type ScanHistoryRow_Serialize, type Comparison_Serialize, type VolumePoint, type VolumeInfo_Serialize, type PlanItem_Serialize, type Risk } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { bytes, size, errKey, GROUP, CATS, reload, type Basis, type Root } from "../../storage/live";
import { loadView, ago2, StateChip } from "./shared";
import { nodeName } from "./Viz";
import { Modal } from "../workspaces-live/Modal";

const date = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleDateString() : "—");
const Loading = () => <div className="lstate" role="status" aria-busy="true"><div className="skel"><i /><i /><i /><i /></div></div>;
const Err = ({ k }: { k: string }) => <div className="lstate lstate--error" role="status"><p>{t(k)}</p></div>;

// ── Folders: expandable tree (lazy, one level per request) ──
function TreeRow({ scan, n, parent, depth, basis }: { scan: number; n: SNode; parent: number; depth: number; basis: Basis }) {
  const [open, setOpen] = useState(depth === 0);
  const [kids, setKids] = useState<SNode[] | null>(depth === 0 ? n.children : null);
  const nav = n.kind === "dir" && n.id != null && n.hasChildren;
  const toggle = async () => {
    if (!open && !kids && n.id != null) { try { setKids((await loadView(scan, n.id, 1)).node.children); } catch (e) { toast(t(errKey(e))); return; } }
    setOpen(!open);
  };
  return <li role="treeitem" aria-expanded={nav ? open : undefined} aria-level={depth + 1}>
    <div className="ftree__row" style={{ ["--d" as string]: depth }}>
      {nav ? <button type="button" className="ftree__tog" aria-expanded={open} aria-label={nodeName(n)} onClick={() => void toggle()}><svg className="i" aria-hidden="true"><use href="#i-chev-right" /></svg></button> : <span className="ftree__tog" aria-hidden="true" />}
      <span className={`sw sw--${n.kind === "unscanned" ? "system" : GROUP[n.category]}`} aria-hidden="true" />
      <span className="ftree__n">{nodeName(n)}{n.artifact ? <small className="sl-tag"> {t(`sl.art.${n.artifact}`)}</small> : null}{n.protected ? <small className="sl-tag"> {t("sl.protected")}</small> : null}{n.denied ? <small className="sl-tag"> {t("sl.denied")}</small> : null}</span>
      <span className="ftree__bar" aria-hidden="true"><i style={{ ["--p" as string]: `${parent > 0 ? (size(n.sizes, basis) / parent) * 100 : 100}%` }} /></span>
      <span className="num">{bytes(size(n.sizes, basis))}</span>
      {nav ? <a className="btn btn--ghost btn--sm" href={`#/storage/map/${n.id}`}>{t("st.openMap")}</a> : <span />}
    </div>
    {open && kids && kids.length > 0 && <ul role="group">{kids.map((k, i) => <TreeRow key={`${k.kind}-${k.id ?? i}`} scan={scan} n={k} parent={size(n.sizes, basis)} depth={depth + 1} basis={basis} />)}</ul>}
  </li>;
}
export function FoldersView({ scan, node, basis }: { scan: number; node: number; basis: Basis }) {
  const [v, setV] = useState<SNode | null>(null); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { let live = true; loadView(scan, node, 1).then((x) => live && setV(x.node)).catch((e) => live && setErr(errKey(e))); return () => { live = false; }; }, [scan, node]);
  if (err) return <Err k={err} />;
  if (!v) return <Loading />;
  return <ul className="ftree" role="tree" aria-label={t("st.v.tree")}><TreeRow scan={scan} n={v} parent={0} depth={0} basis={basis} /></ul>;
}

// ── Files: paged list with search / extension / size / age / folder filters ──
const PAGE = 50;
export function FilesView({ scan, node, basis }: { scan: number; node: number; basis: Basis }) {
  const [search, setSearch] = useState(""); const [ext, setExt] = useState(""); const [min, setMin] = useState(0); const [old, setOld] = useState(0);
  const [folders, setFolders] = useState(false); const [sort, setSort] = useState<FileSort>("size"); const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<FilePage_Serialize | null>(null); const [exts, setExts] = useState<ExtStat[]>([]); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { commands.storageListExtensions(scan).then(setExts).catch(() => setExts([])); }, [scan]);
  useEffect(() => { setOffset(0); }, [search, ext, min, old, folders, sort, node]);
  useEffect(() => {
    let live = true; const h = window.setTimeout(() => {
      commands.storageListFiles(scan, { node, search: search.trim() || null, ext: ext || null, minSize: min || null, olderThanDays: old || null, folders, sort, offset, limit: PAGE })
        .then((p) => { if (live) { setPage(p); setErr(null); } }).catch((e) => live && setErr(errKey(e)));
    }, 180);
    return () => { live = false; clearTimeout(h); };
  }, [scan, node, search, ext, min, old, folders, sort, offset]);
  return <>
    <div className="toolbar" role="toolbar" aria-label={t("st.filters")}>
      <label className="field"><svg className="i" aria-hidden="true"><use href="#i-search" /></svg><input type="search" maxLength={120} value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("st.search")} aria-label={t("st.search")} /></label>
      <label className="field"><span className="sr-only">{t("sl.ext")}</span><select value={ext} onChange={(e) => setExt(e.target.value)} aria-label={t("sl.ext")}>
        <option value="">{t("sl.anyExt")}</option>{exts.map((x) => <option key={x.ext} value={x.ext}>.{x.ext} · {x.files.toLocaleString()} · {bytes(x.logical)}</option>)}</select></label>
      <label className="field"><select value={min} onChange={(e) => setMin(Number(e.target.value))} aria-label={t("st.minSize")}>
        <option value={0}>{t("st.anySize")}</option>{[1, 10, 100, 1024].map((m) => <option key={m} value={m * 1024 * 1024}>≥ {bytes(m * 1024 * 1024, 0)}</option>)}</select></label>
      <label className="field"><select value={old} onChange={(e) => setOld(Number(e.target.value))} aria-label={t("sl.age")}>
        <option value={0}>{t("sl.anyAge")}</option>{[30, 180, 365].map((d) => <option key={d} value={d}>{t("sl.olderThan", { n: d })}</option>)}</select></label>
      <div className="seg" role="radiogroup" aria-label={t("sl.show")}>
        <button type="button" role="radio" aria-checked={!folders} onClick={() => setFolders(false)}>{t("st.v.files")}</button>
        <button type="button" role="radio" aria-checked={folders} onClick={() => setFolders(true)}>{t("st.v.tree")}</button>
      </div>
    </div>
    {err ? <Err k={err} /> : !page ? <Loading /> : <>
      {page.indexNote && <p className="sl-note">{t("sl.indexNote")}</p>}
      <table className="dtable"><thead><tr>
        <th scope="col"><button type="button" onClick={() => setSort("name")} aria-pressed={sort === "name"}>{t("sl.name")}</button></th><th scope="col">{t("sl.folder")}</th><th scope="col">{t("sl.category")}</th>
        <th scope="col" className="num"><button type="button" onClick={() => setSort("size")} aria-pressed={sort === "size"}>{t("st.size")}</button></th>
        <th scope="col"><button type="button" onClick={() => setSort("modified")} aria-pressed={sort === "modified"}>{t("st.modified")}</button></th><th scope="col"><span className="sr-only">{t("sl.reveal")}</span></th>
      </tr></thead><tbody>
        {page.rows.map((r) => <tr key={r.id}>
          <td>{r.name}</td><td className="mono sl-folder">{r.folder || "\\"}</td><td>{t(`sl.cat.${r.category}`)}{r.artifact ? ` · ${t(`sl.art.${r.artifact}`)}` : ""}</td>
          <td className="num">{bytes(size(r.sizes, basis))}</td><td>{date(r.modified)}</td>
          <td><button type="button" className="btn btn--ghost btn--sm" onClick={() => commands.storageReveal(scan, r.id).catch((e) => toast(t(errKey(e))))}>{t("sl.reveal")}</button></td>
        </tr>)}
      </tbody></table>
      {!page.rows.length && <p className="sl-note">{t("st.none")}</p>}
      <div className="sl-pager"><span>{t("sl.pageOf", { from: page.total ? offset + 1 : 0, to: Math.min(offset + PAGE, page.total), total: page.total.toLocaleString() })}</span>
        <button type="button" className="btn btn--sm" disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - PAGE))}>{t("sl.prev")}</button>
        <button type="button" className="btn btn--sm" disabled={offset + PAGE >= page.total} onClick={() => setOffset(offset + PAGE)}>{t("sl.next")}</button></div>
    </>}
  </>;
}

// ── Projects: registered projects that have a scan covering them ──
export function ProjectsView({ basis, onScanProject }: { basis: Basis; onScanProject: (id: string) => void }) {
  const [rows, setRows] = useState<ProjectStorage_Serialize[] | null>(null); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { commands.storageListProjects().then(setRows).catch((e) => setErr(errKey(e))); }, []);
  if (err) return <Err k={err} />;
  if (!rows) return <Loading />;
  if (!rows.length) return <div className="lstate" role="status"><h3>{t("sl.proj.none")}</h3><p>{t("sl.proj.noneD")}</p></div>;
  const max = Math.max(...rows.map((r) => size(r.total, basis)), 1);
  return <><p className="sl-note">{t("st.projNote")}</p><ul className="pstore">{rows.map((p) => {
    const tot = size(p.total, basis); const reb = p.byCategory.filter((c) => GROUP[c.category] === "rebuild").reduce((a, c) => a + (basis === "allocated" && c.allocated != null ? c.allocated : c.logical ?? 0), 0);
    return <li key={p.project.id}>
      <a className="pstore__name" href={`#/projects/${encodeURIComponent(p.project.id)}`}><b>{p.project.name}</b><span>{bytes(tot)} · {t("st.rebuildable", { size: bytes(reb) })} · {ago2(p.measuredAt)}{p.delta != null ? ` · ${p.delta >= 0 ? "+" : "−"}${bytes(Math.abs(p.delta))}` : ""}</span></a>
      <span className="pstore__strip" style={{ ["--w" as string]: `${(tot / max) * 100}%` }} aria-hidden="true">{CATS.map((c) => { const x = p.byCategory.find((b) => b.category === c); const v = x ? (basis === "allocated" && x.allocated != null ? x.allocated : x.logical ?? 0) : 0;
        return v > 0 ? <i key={c} className={`tm-${GROUP[c]}`} style={{ flex: v }} /> : null; })}</span>
      <ul className="pstore__parts">{p.artifacts.slice(0, 4).map((a) => <li key={a.name}><span>{a.artifact ? t(`sl.art.${a.artifact}`) : a.name}</span><span className="num">{bytes(basis === "allocated" && a.allocated != null ? a.allocated : a.logical)}</span></li>)}
        <li><button type="button" className="btn btn--ghost btn--sm" onClick={() => onScanProject(p.project.id)}>{t("sl.rescan")}</button></li></ul>
    </li>; })}</ul></>;
}

// ── History: volume capacity samples + scan summaries + comparison of the last two scans ──
export function HistoryView({ root, volumes, basis }: { root: Root | null; volumes: VolumeInfo_Serialize[]; basis: Basis }) {
  const vols = volumes.filter((v) => v.scannable);
  const [vol, setVol] = useState(vols[0]?.root ?? "");
  const [pts, setPts] = useState<VolumePoint[] | null>(null);
  const [rows, setRows] = useState<ScanHistoryRow_Serialize[] | null>(null);
  const [cmp, setCmp] = useState<Comparison_Serialize | null>(null);
  const [table, setTable] = useState(false);
  useEffect(() => { if (vol) commands.storageVolumeHistory(vol).then(setPts).catch(() => setPts([])); }, [vol]);
  useEffect(() => {
    commands.storageGetHistory(root?.id ?? null).then(setRows).catch(() => setRows([]));
    if (root) commands.storageCompare(root.id).then(setCmp).catch(() => setCmp(null)); else setCmp(null);
  }, [root?.id]);
  const used = (pts ?? []).filter((p) => p.at && p.total != null && p.free != null).map((p) => ({ at: p.at!, u: p.total! - p.free! }));
  const W = 900, H = 220, P = { l: 70, r: 20, t: 16, b: 30 };
  let chart: React.ReactNode = <p className="sl-note">{t("sl.hist.fewSamples")}</p>;
  if (used.length >= 2) {
    const x0 = used[0].at, x1 = used[used.length - 1].at, lo = Math.min(...used.map((p) => p.u)) * 0.98, hi = Math.max(...used.map((p) => p.u)) * 1.02 || 1;
    const x = (a: number) => P.l + ((a - x0) / Math.max(1, x1 - x0)) * (W - P.l - P.r); const y = (v: number) => H - P.b - ((v - lo) / Math.max(1, hi - lo)) * (H - P.t - P.b);
    chart = <svg viewBox={`0 0 ${W} ${H}`} className="hist__svg" role="img" aria-label={t("sl.hist.aria", { v: vol, from: bytes(used[0].u), to: bytes(used[used.length - 1].u) })}>
      {[lo, (lo + hi) / 2, hi].map((v) => <g key={v}><line className="hist__grid" x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} /><text className="hist__ax" x={P.l - 8} y={y(v) + 4} textAnchor="end">{bytes(v, 0)}</text></g>)}
      <text className="hist__ax" x={P.l} y={H - 8}>{date(x0)}</text><text className="hist__ax" x={W - P.r} y={H - 8} textAnchor="end">{date(x1)}</text>
      <path className="hist__line" d={used.map((p, i) => `${i ? "L" : "M"}${x(p.at).toFixed(1)} ${y(p.u).toFixed(1)}`).join("")} />
    </svg>;
  }
  return <>
    <figure className="hist"><figcaption><b>{t("sl.hist.title", { v: vol || "—" })}</b> <span className="muted">{t("sl.hist.sub")}</span>
      {vols.length > 1 && <span className="seg" role="radiogroup" aria-label={t("st.drives")}>{vols.map((v) => <button key={v.root} type="button" role="radio" aria-checked={vol === v.root} onClick={() => setVol(v.root)}>{v.root.slice(0, 2)}</button>)}</span>}</figcaption>
      {chart}
      {used.length > 0 && <button type="button" className="btn btn--ghost btn--sm" aria-expanded={table} onClick={() => setTable(!table)}>{t("st.histTable")}</button>}
      {table && <table className="dtable"><thead><tr><th scope="col">{t("st.day")}</th><th scope="col" className="num">{t("sl.used")}</th></tr></thead><tbody>{used.map((p) => <tr key={p.at}><td>{new Date(p.at).toLocaleString()}</td><td className="num">{bytes(p.u)}</td></tr>)}</tbody></table>}
    </figure>
    {cmp && <section className="sl-cmp" aria-label={t("sl.cmp.title")}><h2>{t("sl.cmp.title")}</h2>
      <p className="sl-note">{t("sl.cmp.sub", { a: date(cmp.before.finishedAt), b: date(cmp.after.finishedAt), d: delta(size(cmp.after.sizes, basis) - size(cmp.before.sizes, basis)) })}</p>
      <table className="dtable"><thead><tr><th scope="col">{t("sl.folder")}</th><th scope="col" className="num">{t("sl.before")}</th><th scope="col" className="num">{t("sl.after")}</th><th scope="col" className="num">{t("sl.change")}</th></tr></thead>
        <tbody>{[...cmp.categories.map((c) => ({ ...c, name: t(`sl.cat.${c.name}`) })), ...cmp.folders].map((c, i) => <tr key={`${c.name}-${i}`}><td>{c.name}</td><td className="num">{bytes(c.before)}</td><td className="num">{bytes(c.after)}</td><td className="num">{delta((c.after ?? 0) - (c.before ?? 0))}</td></tr>)}</tbody></table></section>}
    <section aria-label={t("sl.hist.scans")}><h2>{t("sl.hist.scans")}</h2>
      {!rows ? <Loading /> : !rows.length ? <p className="sl-note">{t("sl.hist.none")}</p> : <table className="dtable"><thead><tr><th scope="col">{t("sl.when")}</th><th scope="col">{t("sl.stateCol")}</th><th scope="col" className="num">{t("st.size")}</th><th scope="col" className="num">{t("sl.files")}</th></tr></thead>
        <tbody>{rows.map((r) => <tr key={r.scanId}><td>{r.finishedAt ? new Date(r.finishedAt).toLocaleString() : "—"}</td><td><StateChip s={r.state} /></td><td className="num">{bytes(size(r.sizes, basis))}</td><td className="num">{r.files.toLocaleString()}</td></tr>)}</tbody></table>}
    </section>
  </>;
}
const delta = (d: number) => `${d >= 0 ? "+" : "−"}${bytes(Math.abs(d))}`;

// ── Cleanup: candidates → plan (backend-verified) → dry-run execute ──
const RISK_CLASS: Record<Risk, string> = { low: "low", caution: "medium", high: "high", protected: "high", unknown: "high" };
const plannable = (c: Cand) => c.risk === "low" || c.risk === "caution";
export function CleanView({ scan, basis, capability }: { scan: number; basis: Basis; capability: CleanupCapability }) {
  const [cands, setCands] = useState<Cand[] | null>(null); const [err, setErr] = useState<string | null>(null);
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [plan, setPlan] = useState<CleanupPlan_Serialize | null>(null); const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<CleanupResult_Serialize | null>(null);
  useEffect(() => { setCands(null); setSel(new Set()); commands.storageListCandidates(scan).then(setCands).catch((e) => setErr(errKey(e))); }, [scan]);
  if (err) return <Err k={err} />;
  if (!cands) return <Loading />;
  const total = cands.filter((c) => sel.has(c.id)).reduce((a, c) => a + size(c.sizes, basis), 0);
  const toggle = (id: number) => { const n = new Set(sel); if (n.has(id)) n.delete(id); else n.add(id); setSel(n); };
  async function preview() {
    setBusy(true);
    try { setPlan(await commands.storagePlanCleanup(scan, [...sel])); } catch (e) { toast(t(errKey(e))); }
    setBusy(false);
  }
  async function close() { if (plan?.token) await commands.storageDiscardPlan(plan.token).catch(() => false); setPlan(null); }
  async function run() {
    if (!plan?.token) return; setBusy(true);
    try { const r = await commands.storageExecuteCleanup(plan.token); setResult(r); setPlan(null); void reload(); } catch (e) { toast(t(errKey(e))); setPlan(null); }
    setBusy(false);
  }
  return <div className="clean">
    <p className="clean__lede">{t("st.cleanLede")}</p>
    <p className="sl-mode" role="note"><b>{t("sl.clean.mode")}</b> {t(capability.reason)}</p>
    {!cands.length ? <div className="lstate" role="status"><h3>{t("sl.clean.none")}</h3><p>{t("sl.clean.noneD")}</p></div> : <>
      <ul className="clean__list">{cands.map((c) => <li key={c.id} className={`clean__item${plannable(c) ? "" : " is-empty"}`}>
        <label><input type="checkbox" checked={sel.has(c.id)} disabled={!plannable(c)} onChange={() => toggle(c.id)} />
          <span className="clean__n"><b>{c.project ? `${c.project.name} · ` : ""}{t(`sl.art.${c.artifact}`)}</b><small className="mono">{c.relPath}</small>
            <small>{c.reasons.map((r) => t(r)).join(" · ")}</small>
            <small>{t(`sl.rbc.${c.rebuild}`)} · {t("sl.filesN", { n: c.files.toLocaleString() })}{c.modified ? ` · ${t("st.modified")}: ${date(c.modified)}` : ""}{c.nested ? ` · ${t("sl.nested")}` : ""}</small></span></label>
        <span className={`risk risk--${RISK_CLASS[c.risk]}`}>{t(`sl.risk.${c.risk}`)}</span>
        <span className="num">{bytes(size(c.sizes, basis))}</span>
      </li>)}</ul>
      <div className="clean__foot"><p>{t("st.cleanTotal", { size: bytes(total) })}</p>
        <button type="button" className="btn btn--primary" disabled={!sel.size || busy} onClick={() => void preview()}>{busy ? t("sl.verifying") : t("st.cleanPreview")}</button></div>
    </>}
    {result && <section className="sl-result" role="status" aria-live="polite"><h2>{t("sl.res.title")}</h2>
      <p>{t("sl.res.body", { n: result.verified, size: bytes(size(result.wouldMove, basis)) })}{result.cancelled ? ` ${t("sl.res.cancelled")}` : ""}</p>
      <PlanList items={result.items} basis={basis} /></section>}
    {plan && <Modal title={t("sl.plan.title")} onClose={() => void close()} wide id="slpl">
      <div className="dlg__b"><p className="dlg__big">{plan.token ? t("sl.plan.gain", { size: bytes(size(plan.total, basis)) }) : t("sl.plan.nothing")}</p>
        <PlanList items={plan.items} basis={basis} />
        <ul className="kv-list">{plan.notes.map((n) => <li key={n}>{t(n)}</li>)}</ul>
        {plan.token && <p className="dlg__note">{t("sl.plan.expires", { s: Math.round(plan.expiresInMs / 1000) })}</p>}</div>
      <div className="dlg__acts"><button type="button" className="btn" onClick={() => void close()}>{t("cmd.risk.cancel")}</button>
        {plan.token && <button type="button" className="btn btn--primary" disabled={busy} onClick={() => void run()}>{t("sl.plan.run")}</button>}</div>
    </Modal>}
  </div>;
}
function PlanList({ items, basis }: { items: PlanItem_Serialize[]; basis: Basis }) {
  return <ul className="dlg__files">{items.map((i) => <li key={i.id}><span><b>{t(`sl.ist.${i.status}`)}</b> · <span className="mono">{i.relPath}</span>
    {i.reasons.length > 0 && <small> — {i.reasons.map((r) => t(r)).join(" · ")}</small>}</span><span className="num">{bytes(size(i.sizes, basis))}</span></li>)}</ul>;
}

