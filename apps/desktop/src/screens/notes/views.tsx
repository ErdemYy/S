// Note Studio views besides the editor: home, daily notes, templates, tags, graph, trash, import/export, settings,
// space and folder dialogs.
import { useEffect, useMemo, useRef, useState } from "react";
import { commands, type NtStatus_Serialize as Status, type NtSettings_Serialize as Settings, type NtImportPlan, type NtFormat, type NtGraph, type NtTemplate_Serialize as Tpl } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { esc } from "../../core/dom";
import { listen } from "@tauri-apps/api/event";
import { forceLayout } from "../../components/forceLayout";
import { panzoom } from "../../components/panzoom";
import { localDay, openToday, refreshNotes, vars } from "../../core/notes";
import { router } from "../../core/router";
import { Dialog, Empty, Loading, Note, Row, Sec, act, day, go, kb, loc, useRead, when } from "./ui";
import { TemplatePicker } from "./editor";

export function Home({ s, tick }: { s: Status; tick: number }) {
  const recent = useRead(() => commands.notesList({ view: "all", spaceId: null, folderId: null, projectId: null, tag: null, from: null, to: null, sort: "updated", offset: 0, limit: 8, text: "" }), String(tick));
  const pinned = useRead(() => commands.notesList({ view: "pinned", spaceId: null, folderId: null, projectId: null, tag: null, from: null, to: null, sort: "updated", offset: 0, limit: 6, text: "" }), String(tick));
  const [quick, setQuick] = useState(""); const [tpl, setTpl] = useState(false);
  const saveQuick = async () => {
    const text = quick.trim(); if (!text) return;
    const first = text.split("\n")[0].replace(/^#+\s*/, "").slice(0, 80) || t("nt.untitled");
    const id = await act(commands.notesCreate({ title: first, body: text, spaceId: null, folderId: null, projectId: null, tags: [], sources: [] }));
    if (id) { setQuick(""); toast(t("nt.saved")); }
  };
  return <div className="nt-home">
    <div className="nt-hero"><div><p className="overline">{day(localDay())}</p><h2>{t("nt.home.t")}</h2><p className="uni-meta">{t("nt.home.counts", { n: s.all, d: s.daily, f: s.favorites })}</p></div>
      <div className="dv-acts"><button type="button" className="btn btn--primary" data-today onClick={() => void act(openToday()).then((id) => { if (id) go(`#/notes/note/${id}`); })}>{t("nt.today")}</button><button type="button" className="btn" onClick={() => setTpl(true)}>{t("nt.home.fromTpl")}</button><a className="btn" href="#/notes/files">{t("nt.v.files")}</a></div></div>
    <Sec title={t("nt.quick")}><label className="field"><span className="sr-only">{t("nt.quick")}</span><textarea data-quick rows={3} maxLength={20000} value={quick} placeholder={t("nt.quickPh")} onChange={(e) => setQuick(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); void saveQuick(); } }} /></label>
      <div className="dv-acts"><button type="button" className="btn btn--sm" disabled={!quick.trim()} onClick={() => void saveQuick()}>{t("nt.quickSave")}</button></div></Sec>
    <div className="nt-two">
      <Sec title={t("nt.home.recent")} aside={<a href="#/notes/all">{t("nt.all", { n: s.all })}</a>}>{!recent.data ? <Loading e={recent.err} /> : !recent.data.items.length ? <Empty title={t("nt.none.t")} text={t("nt.none.d")} /> : <ul className="nt-rows">{recent.data.items.map((n) => <Row key={n.id} n={n} href={`#/notes/note/${n.id}`} />)}</ul>}</Sec>
      <Sec title={t("nt.v.pinned")}>{!pinned.data ? <Loading /> : !pinned.data.items.length ? <p className="uni-empty">{t("nt.home.noPinned")}</p> : <ul className="nt-rows">{pinned.data.items.map((n) => <Row key={n.id} n={n} href={`#/notes/note/${n.id}`} />)}</ul>}</Sec>
    </div>
    <Note>{t("nt.privacy")}</Note>
    {tpl && <TemplatePicker title={t("nt.untitled")} project="" onClose={() => setTpl(false)} onPick={(body) => { setTpl(false); void act(commands.notesCreate({ title: t("nt.untitled"), body, spaceId: null, folderId: null, projectId: null, tags: [], sources: [] })).then((id) => { if (id) go(`#/notes/note/${id}`); }); }} />}
  </div>;
}

export function Daily({ tick }: { tick: number }) {
  const [month, setMonth] = useState(() => localDay().slice(0, 7));
  const l = useRead(() => commands.notesDailyMonth(month), `${month}|${tick}`);
  const [y, m] = month.split("-").map(Number);
  const first = new Date(y, m - 1, 1); const days = new Date(y, m, 0).getDate(); const lead = (first.getDay() + 6) % 7;
  const shift = (n: number) => { const d = new Date(y, m - 1 + n, 1); setMonth(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`); };
  const open = async (d: string) => { const id = await act(commands.notesOpenDaily(d, vars())); if (id) go(`#/notes/note/${id}`); };
  const has = new Map((l.data ?? []).map((x) => [x.day, x.id]));
  const today = localDay();
  const names = Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i).toLocaleDateString(loc(), { weekday: "short" }));
  return <div className="nt-daily">
    <div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => shift(-1)} aria-label={t("nt.d.prev")}>‹</button><h2>{first.toLocaleDateString(loc(), { month: "long", year: "numeric" })}</h2><button type="button" className="btn btn--sm" onClick={() => shift(1)} aria-label={t("nt.d.next")}>›</button><button type="button" className="btn btn--sm btn--primary" onClick={() => void open(today)}>{t("nt.today")}</button></div>
    <table className="nt-cal" aria-label={t("nt.v.daily")}><thead><tr>{names.map((n) => <th key={n} scope="col">{n}</th>)}</tr></thead><tbody>{Array.from({ length: Math.ceil((lead + days) / 7) }, (_, w) => <tr key={w}>{Array.from({ length: 7 }, (_, i) => {
      const n = w * 7 + i - lead + 1; if (n < 1 || n > days) return <td key={i} />;
      const d = `${month}-${String(n).padStart(2, "0")}`; const id = has.get(d);
      return <td key={i} data-has={id ? "1" : undefined} data-today={d === today || undefined}><button type="button" onClick={() => (id ? go(`#/notes/note/${id}`) : void open(d))} aria-label={`${day(d)}${id ? ` · ${t("nt.d.has")}` : ""}`}>{n}</button></td>;
    })}</tr>)}</tbody></table>
    <Note>{t("nt.d.note")}</Note>
    <Sec title={t("nt.d.history")}>{!l.data ? <Loading /> : !l.data.length ? <p className="uni-empty">{t("nt.d.none")}</p> : <ul className="nt-ul">{[...l.data].reverse().map((x) => <li key={x.id}><a href={`#/notes/note/${x.id}`}>{day(x.day)}</a></li>)}</ul>}</Sec>
  </div>;
}

export function Templates({ tick }: { tick: number }) {
  const l = useRead(() => commands.notesListTemplates(), String(tick));
  const [edit, setEdit] = useState<Tpl | "new" | null>(null);
  const use = async (x: Tpl) => {
    const body = await act(commands.notesFillTemplate(x.body, vars(x.name))); if (body == null) return;
    const id = await act(commands.notesCreate({ title: x.name, body, spaceId: null, folderId: null, projectId: null, tags: [], sources: [] })); if (id) go(`#/notes/note/${id}`);
  };
  return <div>
    <div className="dv-acts"><button type="button" className="btn btn--primary btn--sm" onClick={() => setEdit("new")}>{t("nt.tpl.new")}</button></div>
    <Note>{t("nt.tpl.note")}</Note>
    {!l.data ? <Loading e={l.err} /> : <ul className="nt-cards">{l.data.map((x) => <li key={x.id ?? x.base}><h3>{x.name}</h3><p className="uni-meta">{x.id ? (x.base ? t("nt.tpl.changed") : t("nt.tpl.own")) : t("nt.tpl.built")}</p>
      <pre className="nt-tplpre">{x.body.slice(0, 220)}</pre>
      <div className="dv-acts"><button type="button" className="btn btn--sm btn--primary" onClick={() => void use(x)}>{t("nt.tpl.use")}</button><button type="button" className="btn btn--sm" onClick={() => setEdit(x)}>{t("nt.tpl.edit")}</button>
        {x.id && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void act(commands.notesRemoveTemplate(x.id!)).then(() => l.reload())}>{x.base ? t("nt.tpl.reset") : t("nt.tpl.rm")}</button>}</div></li>)}</ul>}
    {edit && <TplDialog x={edit === "new" ? null : edit} onClose={() => { setEdit(null); l.reload(); }} />}
  </div>;
}
function TplDialog({ x, onClose }: { x: Tpl | null; onClose: () => void }) {
  const [name, setName] = useState(x?.name ?? ""); const [body, setBody] = useState(x?.body ?? "");
  const save = async () => { if (await act(commands.notesSaveTemplate({ id: x?.id ?? null, base: x?.id ? null : x?.base ?? null, name, body })) != null) onClose(); };
  return <Dialog title={x ? t("nt.tpl.edit") : t("nt.tpl.new")} onClose={onClose} wide>
    <label className="field"><span>{t("nt.tpl.name")}</span><input value={name} maxLength={60} onChange={(e) => setName(e.target.value)} /></label>
    <label className="field"><span>{t("nt.tpl.body")}</span><textarea rows={14} maxLength={20000} value={body} onChange={(e) => setBody(e.target.value)} /></label>
    <p className="uni-note">{t("nt.tpl.vars")}</p>
    <div className="dlg__acts"><button type="button" className="btn" onClick={onClose}>{t("nt.cancel")}</button><button type="button" className="btn btn--primary" disabled={!name.trim()} onClick={() => void save()}>{t("nt.save")}</button></div></Dialog>;
}

export function Tags({ s }: { s: Status }) {
  if (!s.tags.length) return <Empty title={t("nt.tags.none")} text={t("nt.tags.d")} />;
  return <ul className="nt-tags">{s.tags.map((x) => <li key={x.name}><a href={`#/notes/tag/${encodeURIComponent(x.name)}`}>#{x.name}</a><small>{x.notes}</small></li>)}</ul>;
}

export function Trash({ tick }: { tick: number }) {
  const l = useRead(() => commands.notesList({ view: "trash", spaceId: null, folderId: null, projectId: null, tag: null, from: null, to: null, sort: "updated", offset: 0, limit: 100, text: "" }), String(tick));
  const purge = async (id: number | null) => {
    const p = await act(commands.notesPlanPurge(id)); if (!p) return;
    const yes = await confirmDialog({ title: t(id ? "nt.tr.purgeOne" : "nt.tr.purgeAll", { n: p.titles.length }), body: `<ul>${p.titles.slice(0, 12).map((x) => `<li>${esc(x)}</li>`).join("")}</ul><p>${esc(t("nt.tr.purgeB"))}</p>`, confirm: t("nt.tr.purge"), danger: true, detail: t("nt.tr.disk") });
    if (yes && (await act(commands.notesExecutePurge(p.token))) != null) { toast(t("nt.tr.purged")); l.reload(); }
  };
  return <div>
    <Note>{t("nt.tr.note")}</Note>
    {!l.data ? <Loading e={l.err} /> : !l.data.items.length ? <Empty title={t("nt.tr.empty")} text={t("nt.tr.emptyD")} /> : <>
      <div className="dv-acts"><button type="button" className="btn btn--sm" data-purge-all onClick={() => void purge(null)}>{t("nt.tr.purgeAllBtn")}</button></div>
      <ul className="nt-ul">{l.data.items.map((n) => <li key={n.id}><a href={`#/notes/note/${n.id}`}>{n.title}</a><small>{t("nt.tr.when", { t: when(n.trashedAt) })}</small>
        <span className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void act(commands.notesRestore(n.id)).then(() => { toast(t("nt.restored")); l.reload(); })}>{t("nt.restore")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void purge(n.id)}>{t("nt.tr.purge")}</button></span></li>)}</ul></>}
  </div>;
}

const W = 1200, H = 720;
const R: Record<string, number> = { note: 7, tag: 6, project: 9, document: 6, research: 7, web: 5 };
export function Graph({ sel, s, tick }: { sel: string; s: Status; tick: number }) {
  const note = /^\d+$/.test(sel) ? Number(sel) : 0; const space = sel.startsWith("ns") ? sel : "";
  const g = useRead<NtGraph>(() => commands.notesGetGraph(note ? { kind: "note", id: note } : space ? { kind: "space", id: space } : { kind: "all" }), `${sel}|${tick}`);
  const svg = useRef<SVGSVGElement>(null); const world = useRef<SVGGElement>(null);
  const [hi, setHi] = useState("");
  const pos = useMemo(() => (g.data ? forceLayout(g.data.nodes.map((n) => n.id), g.data.edges.map((e) => [e.a, e.b] as const), { w: W, h: H, pad: [40, 40, 30, 30] }) : new Map()), [g.data]);
  useEffect(() => { if (!svg.current || !world.current) return; const p = panzoom(svg.current, world.current, { min: 0.4, max: 4 }); return () => p.destroy(); }, [g.data]);
  const open = (id: string) => { const n = g.data?.nodes.find((x) => x.id === id); if (!n) return; if (n.kind === "note") go(`#/notes/note/${n.refId}`); else if (n.kind === "tag") go(`#/notes/tag/${encodeURIComponent(n.refId)}`); else if (n.kind === "project") go(`#/projects/${encodeURIComponent(n.refId)}`); else if (n.kind === "research" && n.refId) go(`#/research/session/${n.refId}`); };
  return <div className="nt-graph">
    <div className="dv-acts"><a className="btn btn--sm" href="#/notes/graph" aria-current={!sel ? "page" : undefined}>{t("nt.g.all")}</a>{s.spaces.map((x) => <a key={x.id} className="btn btn--sm btn--ghost" href={`#/notes/graph/${x.id}`} aria-current={sel === x.id ? "page" : undefined}>{x.name}</a>)}</div>
    {!g.data ? <Loading e={g.err} /> : !g.data.nodes.length ? <Empty title={t("nt.g.empty")} text={t("nt.g.emptyD")} /> : <>
      <p className="uni-meta" role="status">{t("nt.g.info", { n: g.data.nodes.length, e: g.data.edges.length })}{g.data.total > g.data.nodes.length ? ` · ${t("nt.g.cut", { n: g.data.total })}` : ""}</p>
      <svg ref={svg} className="kn-svg nt-svg" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("nt.g.label", { n: g.data.nodes.length })}>
        <g ref={world}>
          {g.data.edges.map((e, i) => { const a = pos.get(e.a), b = pos.get(e.b); return a && b ? <line key={i} className="nt-edge" data-rel={e.rel} data-hi={hi && (e.a === hi || e.b === hi) ? "1" : undefined} x1={a.x} y1={a.y} x2={b.x} y2={b.y} /> : null; })}
          {g.data.nodes.map((n) => { const p = pos.get(n.id); if (!p) return null; return <g key={n.id} className="nt-node" data-kind={n.kind} data-center={n.id === `n:${note}` || undefined} transform={`translate(${p.x},${p.y})`} tabIndex={0} role="button" aria-label={`${t(`nt.g.k.${n.kind}`)}: ${n.label}`} onMouseEnter={() => setHi(n.id)} onFocus={() => setHi(n.id)} onClick={() => open(n.id)} onKeyDown={(e) => { if (e.key === "Enter") open(n.id); }}>
            <circle r={R[n.kind] ?? 6} />{(n.degree > 1 || n.kind !== "note" || g.data!.nodes.length < 60) && <text y={-(R[n.kind] ?? 6) - 4} textAnchor="middle">{n.label.slice(0, 32)}</text>}</g>; })}
        </g></svg>
      <ul className="nt-legend">{["note", "tag", "project", "document", "research", "web"].map((k) => <li key={k} data-kind={k}>{t(`nt.g.k.${k}`)}</li>)}</ul>
      <Note>{t("nt.g.note")}</Note></>}
  </div>;
}

export function ImportExport({ s }: { s: Status }) {
  const [plan, setPlan] = useState<NtImportPlan | null>(null);
  const [space, setSpace] = useState(""); const [dups, setDups] = useState<"skip" | "keep">("skip");
  const [prog, setProg] = useState<{ done: number; total: number } | null>(null);
  const [fmt, setFmt] = useState<NtFormat>("markdown"); const [what, setWhat] = useState(""); const [files, setFiles] = useState(true);
  useEffect(() => { let off: (() => void) | null = null; void listen<{ done: number; total: number }>("notes://progress", (e) => setProg(e.payload)).then((f) => { off = f; }); return () => off?.(); }, []);
  const pick = async (folder: boolean) => { const p = await act(commands.notesPickImport(folder)); if (p) setPlan(p); };
  const run = async () => {
    if (!plan) return; setProg({ done: 0, total: plan.notes });
    const r = await act(commands.notesRunImport({ token: plan.token, spaceId: space || null, duplicates: dups })); setProg(null); setPlan(null);
    if (r) { toast(t("nt.im.done", { n: r.notes, p: r.pictures, s: r.skipped, f: r.failed })); void refreshNotes(); }
  };
  const exp = async () => {
    const p = await act(commands.notesPlanExport({ what: what ? { kind: "space", id: what } : { kind: "all" }, format: fmt, attachments: files })); if (!p) return;
    if (!(await confirmDialog({ title: t("nt.ex.t"), body: `<p>${esc(t("nt.ex.b", { n: p.notes, a: p.attachments, s: kb(p.bytes) }))}</p>`, confirm: t("nt.ex.go") }))) return;
    const r = await act(commands.notesRunExport(p.token)); if (r) toast(t("nt.ex.done", { f: r.folder }));
  };
  return <div className="nt-files">
    <Sec title={t("nt.im.t")}>
      <p className="uni-note">{t("nt.im.d")}</p>
      {!plan ? <div className="dv-acts"><button type="button" className="btn" data-import-folder onClick={() => void pick(true)}>{t("nt.im.folder")}</button><button type="button" className="btn" onClick={() => void pick(false)}>{t("nt.im.file")}</button></div>
        : <div className="vs-plan" role="group" aria-label={t("nt.im.preview")} data-plan>
          <h3>{t("nt.im.preview")}</h3>
          <dl className="dv-facts">{[[t("nt.im.src"), plan.source], [t("nt.im.notes"), String(plan.notes)], [t("nt.im.pics"), String(plan.pictures)], [t("nt.im.folders"), String(plan.folders)], [t("nt.im.size"), kb(plan.bytes)], [t("nt.im.dups"), String(plan.duplicates)], [t("nt.im.skipped"), String(plan.skipped)]].map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
          {plan.sample.length > 0 && <details><summary>{t("nt.im.sample")}</summary><ul className="nt-ul">{plan.sample.map((x) => <li key={x}>{x}</li>)}</ul></details>}
          <label className="field"><span>{t("nt.im.into")}</span><select value={space} onChange={(e) => setSpace(e.target.value)}><option value="">{t("nt.im.newSpace")}</option>{s.spaces.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></label>
          <fieldset className="nt-radios"><legend>{t("nt.im.dupPolicy")}</legend>{(["skip", "keep"] as const).map((x) => <label key={x}><input type="radio" name="dups" checked={dups === x} onChange={() => setDups(x)} /> {t(`nt.im.dup.${x}`)}</label>)}</fieldset>
          <p className="uni-note">{t("nt.im.safe")}</p>
          {prog ? <p role="status">{t("nt.im.prog", { d: prog.done, n: prog.total })} <button type="button" className="btn btn--sm" onClick={() => void commands.notesCancel()}>{t("nt.cancel")}</button></p>
            : <div className="dv-acts"><button type="button" className="btn" onClick={() => setPlan(null)}>{t("nt.cancel")}</button><button type="button" className="btn btn--primary" data-run-import onClick={() => void run()}>{t("nt.im.go", { n: plan.notes })}</button></div>}
        </div>}
    </Sec>
    <Sec title={t("nt.ex.title")}>
      <label className="field"><span>{t("nt.ex.what")}</span><select value={what} onChange={(e) => setWhat(e.target.value)}><option value="">{t("nt.ex.all")}</option>{s.spaces.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></label>
      <fieldset className="nt-radios"><legend>{t("nt.ex.format")}</legend>{(["markdown", "text", "html"] as NtFormat[]).map((x) => <label key={x}><input type="radio" name="fmt" checked={fmt === x} onChange={() => setFmt(x)} /> {t(`nt.ex.f.${x}`)}</label>)}</fieldset>
      <label className="dv-chk"><input type="checkbox" className="switch" checked={files} onChange={(e) => setFiles(e.target.checked)} /><span>{t("nt.ex.files")}</span></label>
      <div className="dv-acts"><button type="button" className="btn" onClick={() => void exp()}>{t("nt.ex.go")}</button></div>
      <p className="uni-note">{t("nt.ex.note")}</p>
    </Sec>
  </div>;
}

export function SettingsView({ s }: { s: Status }) {
  const [v, setV] = useState<Settings>(s.settings);
  const save = async (n: Settings) => { setV(n); const r = await act(commands.notesSetSettings(n)); if (r) { setV(r); void refreshNotes(); } };
  const num = (k: keyof Settings, min: number, max: number, step = 1) => <label className="field"><span>{t(`nt.set.${k}`)}</span><input type="number" min={min} max={max} step={step} value={v[k] as number} onChange={(e) => setV({ ...v, [k]: Number(e.target.value) })} onBlur={() => void save(v)} /></label>;
  const sw = (k: keyof Settings) => <label className="dv-chk"><input type="checkbox" className="switch" checked={v[k] as boolean} onChange={(e) => void save({ ...v, [k]: e.target.checked })} /><span>{t(`nt.set.${k}`)}<small>{t(`nt.set.${k}.d`)}</small></span></label>;
  return <div className="nt-settings">
    <Sec title={t("nt.set.writing")}>{num("fontSize", 13, 24)}{num("lineHeight", 120, 220, 5)}{num("width", 48, 140)}{sw("lineNumbers")}</Sec>
    <Sec title={t("nt.set.saving")}>{num("autosaveMs", 300, 10000, 100)}{num("revisionMinutes", 1, 120)}{num("revisionKeep", 5, 100)}{num("trashDays", 0, 365)}<p className="uni-note">{t("nt.set.trashNote")}</p></Sec>
    <Sec title={t("nt.set.privacy")}>{sw("homeTitles")}{sw("timeline")}{sw("island")}<Note>{t("nt.privacy.long")}</Note></Sec>
  </div>;
}

export function SpaceDialog({ s, id, onClose }: { s: Status; id: string | null; onClose: () => void }) {
  const x = s.spaces.find((y) => y.id === id);
  const [name, setName] = useState(x?.name ?? ""); const [color, setColor] = useState(x?.color ?? "neutral"); const [icon, setIcon] = useState(x?.icon ?? "note");
  const save = async () => { if (await act(commands.notesSaveSpace({ id, name, color, icon })) != null) { void refreshNotes(); onClose(); } };
  const remove = async () => {
    if (!x || !(await confirmDialog({ title: t("nt.sp.rmT", { t: x.name }), body: `<p>${esc(t("nt.sp.rmB", { n: x.notes }))}</p>`, confirm: t("nt.sp.rm"), danger: true }))) return;
    if (await act(commands.notesRemoveSpace(x.id)) != null) { void refreshNotes(); onClose(); if (router.current()?.params.sel === x.id) go("#/notes/all"); }
  };
  return <Dialog title={x ? t("nt.sp.edit", { t: x.name }) : t("nt.sp.new")} onClose={onClose}>
    <label className="field"><span>{t("nt.sp.name")}</span><input value={name} maxLength={60} placeholder={t("nt.sp.ph")} onChange={(e) => setName(e.target.value)} /></label>
    <label className="field"><span>{t("nt.sp.color")}</span><select value={color} onChange={(e) => setColor(e.target.value)}>{["neutral", "green", "amber", "blue", "red"].map((c) => <option key={c} value={c}>{t(`nt.c.${c}`)}</option>)}</select></label>
    <label className="field"><span>{t("nt.sp.icon")}</span><select value={icon} onChange={(e) => setIcon(e.target.value)}>{["note", "book", "code", "globe", "target", "star", "file", "grid"].map((c) => <option key={c} value={c}>{t(`nt.ic.${c}`)}</option>)}</select></label>
    <div className="dlg__acts">{x && <button type="button" className="btn btn--ghost" onClick={() => void remove()}>{t("nt.sp.rm")}</button>}<button type="button" className="btn" onClick={onClose}>{t("nt.cancel")}</button><button type="button" className="btn btn--primary" disabled={!name.trim()} onClick={() => void save()}>{t("nt.save")}</button></div></Dialog>;
}

export function FolderDialog({ s, space, parent, id, onClose }: { s: Status; space: string; parent: string | null; id?: string; onClose: () => void }) {
  const x = s.folders.find((f) => f.id === id);
  const [name, setName] = useState(x?.name ?? ""); const [up, setUp] = useState(x?.parentId ?? parent ?? "");
  const save = async () => { if (await act(commands.notesSaveFolder({ id: id ?? null, spaceId: space, parentId: up || null, name })) != null) { void refreshNotes(); onClose(); } };
  const remove = async () => {
    if (!x || !(await confirmDialog({ title: t("nt.f.rmT", { t: x.name }), body: `<p>${esc(t("nt.f.rmB", { n: x.notes }))}</p>`, confirm: t("nt.f.rm"), danger: true }))) return;
    if (await act(commands.notesRemoveFolder(x.id)) != null) { void refreshNotes(); onClose(); }
  };
  return <Dialog title={x ? t("nt.f.edit", { t: x.name }) : t("nt.f.new")} onClose={onClose}>
    <label className="field"><span>{t("nt.f.name")}</span><input value={name} maxLength={60} onChange={(e) => setName(e.target.value)} /></label>
    <label className="field"><span>{t("nt.f.parent")}</span><select value={up} onChange={(e) => setUp(e.target.value)}><option value="">{t("nt.i.root")}</option>{s.folders.filter((f) => f.spaceId === space && f.id !== id).map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select></label>
    <div className="dlg__acts">{x && <button type="button" className="btn btn--ghost" onClick={() => void remove()}>{t("nt.f.rm")}</button>}<button type="button" className="btn" onClick={onClose}>{t("nt.cancel")}</button><button type="button" className="btn btn--primary" disabled={!name.trim()} onClick={() => void save()}>{t("nt.save")}</button></div></Dialog>;
}
