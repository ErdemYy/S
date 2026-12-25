// Session Studio: overview, continue, library, details, editor, history, templates, comparison, recovery, settings.
import { useEffect, useState, type ReactNode } from "react";
import { commands, type SesColor, type SesDoc_Serialize as SesDoc, type SesPoint_Serialize as SesPoint, type SesRun_Serialize as SesRun, type SesSettings_Serialize as SesSettings, type SesStatus_Serialize as SesStatus, type SesSummary_Serialize as SesSummary } from "../../ipc/bindings";
import { hasKey, t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { projectsState } from "../../projects/live";
import { keepResume, refreshSes } from "../../core/session";
import { moduleOff } from "../../core/modules";
import "../../core/i18n-not-core";
import { Card, Empty, Facts, ICONS, KINDS, Loading, Mark, Note, Pair, Sec, act, go, ok, projectName, remove, useRead, when } from "./ui";

const usable = (s: SesSummary) => !s.archived && !s.template && !s.damaged;
export const reason = (k: string | null) => (k && hasKey(k) ? t(k) : "");
const Prepare = ({ id, primary }: { id: string; primary?: boolean }) => <a className={`btn ${primary ? "btn--primary" : ""}`} href={`#/sessions/preview/${id}`}>{t("ses.prepare")}</a>;

// ── overview ──
function Hero({ x }: { x: SesSummary }) {
  return <article className="se-hero" data-c={x.color}>
    <Mark icon={x.icon} color={x.color} big />
    <div><p className="overline">{t("sesc.home.k")}</p><h2><a href={`#/sessions/session/${x.id}`}>{x.name}</a></h2>
      <p className="se-meta">{[t(`ses.k.${x.kind}`), projectName(x.projectId), t("ses.items", { n: x.resources }), t("ses.updated", { t: when(x.updatedAt) })].filter(Boolean).join(" · ")}</p>
      {x.nextSteps && <p className="se-next se-next--big">{x.nextSteps}</p>}
      <div className="dv-acts"><Prepare id={x.id} primary /><a className="btn" href={`#/sessions/session/${x.id}`}>{t("ses.open")}</a></div></div>
  </article>;
}
const Start = () => <Empty title={t("ses.none.title")} text={t("ses.none.text")}><div className="dv-acts"><a className="btn btn--primary" href="#/sessions/capture">{t("ses.v.capture")}</a><a className="btn" href="#/sessions/templates">{t("ses.v.templates")}</a></div></Empty>;

export function Overview({ s, tick }: { s: SesStatus; tick: number }) {
  const l = useRead(() => commands.sessionList(), String(tick));
  const rest = (l.data ?? []).filter((x) => usable(x) && x.id !== s.last?.id).slice(0, 4);
  return <>
    {s.active && <p className="dv-warn"><a href="#/sessions/run">{t("sesc.home.active", { t: s.active.name })}</a></p>}
    {s.interrupted.length > 0 && <p className="dv-warn"><a href="#/sessions/recovery">{t("sesc.home.interrupted")}</a></p>}
    {s.last ? <Hero x={s.last} /> : <Start />}
    {rest.length > 0 && <Sec title={t("ses.others")} aside={<a href="#/sessions/list">{t("ses.all", { n: s.sessions })}</a>}><ul className="se-list">{rest.map((x) => <Card key={x.id} s={x}><Prepare id={x.id} /></Card>)}</ul></Sec>}
    <Note>{t("ses.note.references")}</Note>
  </>;
}

// ── continue working: next steps and blockers, newest first ──
export function Continue({ s, tick }: { s: SesStatus; tick: number }) {
  const l = useRead(async () => {
    const all = (await commands.sessionList()).filter(usable).slice(0, 6);
    return Promise.all(all.map((x) => commands.sessionGet(x.id)));
  }, String(tick));
  if (!l.data) return <Loading e={l.err} />;
  if (!l.data.length) return <Start />;
  return <ul className="se-list">{l.data.map(({ summary: x, doc }) => <Card key={x.id} s={{ ...x, nextSteps: "" }}><Prepare id={x.id} primary={x.id === s.last?.id} />{doc && <NoteLines d={doc} />}</Card>)}</ul>;
}
function NoteLines({ d }: { d: SesDoc }) {
  const n = d.notes; const rows = (["goal", "nextSteps", "blockers", "lastState", "free"] as const).filter((k) => n[k].trim());
  return rows.length ? <dl className="se-notes">{rows.map((k) => <div key={k}><dt>{t(`ses.n.${k}`)}</dt><dd>{n[k]}</dd></div>)}</dl> : null;
}

// ── library ──
export function Library({ tick }: { tick: number }) {
  const l = useRead(() => commands.sessionList(), String(tick)); const [q, setQ] = useState(""); const [f, setF] = useState("all");
  if (!l.data) return <Loading e={l.err} />;
  const fold = (x: string) => x.toLocaleLowerCase("tr").replace(/ı/g, "i");
  const hit = l.data.filter((x) => !x.template && (f === "archived" ? x.archived : !x.archived) && (f !== "favorite" || x.favorite) && (f.length < 10 || x.projectId === f)
    && (!q.trim() || fold([x.name, x.description, ...x.tags, projectName(x.projectId)].join(" ")).includes(fold(q.trim()))));
  const projects = [...new Set(l.data.map((x) => x.projectId).filter((x): x is string => !!x))];
  const flag = (x: SesSummary, favorite: boolean | null, archived: boolean | null) => void ok(commands.sessionSetFlags(x.id, { favorite, archived })).then((y) => { if (y) l.reload(); });
  return <>
    <div className="dv-acts rs-filters">
      <Pair k={t("ses.search")}><input type="search" value={q} onChange={(e) => setQ(e.target.value)} /></Pair>
      <Pair k={t("ses.filter")}><select value={f} onChange={(e) => setF(e.target.value)}><option value="all">{t("ses.f.all")}</option><option value="favorite">{t("ses.f.favorite")}</option><option value="archived">{t("ses.f.archived")}</option>{projects.map((p) => <option key={p} value={p}>{projectName(p)}</option>)}</select></Pair>
      <a className="btn btn--primary" href="#/sessions/capture">{t("ses.v.capture")}</a>
    </div>
    {hit.length === 0 ? (l.data.some((x) => !x.template) ? <p className="uni-empty">{t("ses.f.none")}</p> : <Start />) : <ul className="se-list">{hit.map((x) => <Card key={x.id} s={x}>
      {!x.damaged && !x.archived && <Prepare id={x.id} />}
      {!x.damaged && <button type="button" className="btn" aria-pressed={x.favorite} onClick={() => flag(x, !x.favorite, null)}>{t(x.favorite ? "ses.unfavorite" : "ses.favorite")}</button>}
      {!x.damaged && <button type="button" className="btn" onClick={() => flag(x, null, !x.archived)}>{t(x.archived ? "ses.unarchive" : "ses.archive")}</button>}
      <button type="button" className="btn" onClick={() => void remove(x.id, x.name).then((y) => { if (y) l.reload(); })}>{t("ses.del.do")}</button>
    </Card>)}</ul>}
  </>;
}

// ── details ──
function Items({ d }: { d: SesDoc }) {
  const ws = useRead(() => (d.workspaceId ? commands.workspacesList() : Promise.resolve([])), d.workspaceId ?? "");
  const rows: [string, ReactNode][] = [];
  const list = (k: string, v: ReactNode[]) => { if (v.length) rows.push([t(`ses.c.${k}`), <ul className="se-ul" key={k}>{v.map((x, i) => <li key={i}>{x}</li>)}</ul>]); };
  if (d.workspaceId) rows.push([t("ses.workspace"), ws.data?.find((w) => w.id === d.workspaceId)?.name ?? t("ses.r.workspaceGone")]);
  list("apps", d.apps.map((a) => a.label || a.key));
  list("browser", (d.browser?.tabs ?? []).map((x) => <span className="mono">{x.url}</span>));
  list("terminals", d.terminals.map((x) => x.name));
  list("services", d.services.map((x) => x.label));
  list("ai", d.ai.map((x) => `${x.label} (${x.provider})`));
  list("knowledge", d.knowledge.map((x) => x.label));
  list("research", d.research.map((x) => x.label));
  if (d.focus) rows.push([t("ses.c.focus"), t("ses.minutes", { n: d.focus.minutes })]);
  return rows.length ? <Facts rows={rows} /> : <p className="uni-empty">{t("ses.d.empty")}</p>;
}

export function Details({ id, tick }: { id: string; tick: number }) {
  const x = useRead(() => commands.sessionGet(id), `${id}:${tick}`); const revs = useRead(() => commands.sessionGetRevisions(id), `${id}:${tick}`);
  const [note, setNote] = useState("");
  if (!x.data) return <Loading e={x.err} />;
  const s = x.data.summary; const d = x.data.doc;
  if (!d) return <Empty title={t("ses.damaged")} text={t("ses.damaged.d")}><button type="button" className="btn" onClick={() => void remove(id, "").then((y) => { if (y) go("#/sessions/list"); })}>{t("ses.del.do")}</button></Empty>;
  const copy = async (template: boolean) => { const n = await act(commands.sessionDuplicate(id, t("ses.copyOf", { t: s.name }).slice(0, 80), template)); if (n) go(template ? "#/sessions/templates" : `#/sessions/session/${n}`); };
  return <>
    <header className="se-head"><Mark icon={s.icon} color={s.color} big /><div><h2>{s.name}</h2><p className="se-meta">{[t(`ses.k.${s.kind}`), projectName(s.projectId), t("ses.updated", { t: when(s.updatedAt) }), s.lastRestored ? t("ses.lastRestored", { t: when(s.lastRestored) }) : t("ses.neverRestored")].filter(Boolean).join(" · ")}</p>{s.description && <p>{s.description}</p>}</div></header>
    <div className="dv-acts"><Prepare id={id} primary /><a className="btn" href={`#/sessions/capture/${id}`}>{t("ses.update")}</a><button type="button" className="btn" onClick={() => void copy(false)}>{t("ses.duplicate")}</button><button type="button" className="btn" onClick={() => void copy(true)}>{t("ses.asTemplate")}</button>
      <button type="button" className="btn" onClick={() => void remove(id, s.name).then((y) => { if (y) go("#/sessions/list"); })}>{t("ses.del.do")}</button>
      {!moduleOff("notes") && Object.values(d.notes).some((v) => v.trim()) && <button type="button" className="btn" onClick={() => void act(commands.notesFromSession(id)).then((n) => { if (n) { toast(t("ntc.ses.done")); go(`#/notes/note/${n}`); } })}>{t("ntc.ses.note")}</button>}</div>
    <Sec title={t("ses.notes")}>{Object.values(d.notes).some((v) => v.trim()) ? <NoteLines d={d} /> : <p className="uni-empty">{t("ses.n.none")}</p>}</Sec>
    <Sec title={t("ses.d.items")}><Items d={d} /></Sec>
    <Sec title={t("ses.revs")}>
      <form className="dv-acts" onSubmit={(e) => { e.preventDefault(); void act(commands.sessionSnapshot(id, note)).then((n) => { if (n) { toast(t("ses.rev.saved", { n })); setNote(""); revs.reload(); } }); }}><Pair k={t("ses.rev.note")}><input maxLength={200} value={note} onChange={(e) => setNote(e.target.value)} /></Pair><button type="submit" className="btn">{t("ses.rev.save")}</button></form>
      <Note>{t("ses.rev.what")}</Note>
      {!revs.data?.length ? <p className="uni-empty">{t("ses.rev.none")}</p> : <ol className="se-revs">{revs.data.map((r) => <li key={r.number}><div><b>{t("ses.rev.n", { n: r.number })}</b> <small>{when(r.createdAt)} · {t("ses.items", { n: r.resources })}</small>{r.note && <p>{r.note}</p>}{r.changes.length > 0 && <small>{t("ses.rev.changes", { n: r.changes.length })}: {r.changes.slice(0, 3).map((c) => `${t(`ses.ch.${c.change}`)} ${t(`ses.w.${c.what}`)}${c.label ? ` ${c.label}` : ""}`).join(", ")}</small>}</div>
        <div className="dv-acts"><a className="btn" href={`#/sessions/preview/${id}/${r.number}`}>{t("ses.prepare")}</a><button type="button" className="btn" onClick={() => void ok(commands.sessionRevert(id, r.number)).then((y) => { if (y) { toast(t("ses.rev.reverted", { n: r.number })); x.reload(); revs.reload(); } })}>{t("ses.rev.revert")}</button></div></li>)}</ol>}
    </Sec>
    <p><a href={`#/sessions/history/${id}`}>{t("ses.v.history")}</a> · <a href={`#/sessions/compare/${id}`}>{t("ses.v.compare")}</a></p>
  </>;
}

// ── editor ──
const COLORS: SesColor[] = ["neutral", "green", "amber", "blue", "red"];
export function Editor({ id }: { id: string }) {
  const x = useRead(() => commands.sessionGet(id), id); const ws = useRead(() => commands.workspacesList(), "");
  const [d, setD] = useState<SesDoc | null>(null); const [snap, setSnap] = useState(true); const [busy, setBusy] = useState(false); const [tags, setTags] = useState("");
  useEffect(() => { if (x.data?.doc) { setD(x.data.doc); setTags(x.data.doc.tags.join(", ")); } }, [x.data]);
  if (!d || !x.data) return <Loading e={x.err ?? (x.data && !x.data.doc ? t("ses.damaged") : null)} />;
  const set = (p: Partial<SesDoc>) => setD({ ...d, ...p });
  const note = (k: keyof SesDoc["notes"]) => <Pair k={t(`ses.n.${k}`)}><textarea rows={k === "free" ? 4 : 2} maxLength={4000} value={d.notes[k]} onChange={(e) => set({ notes: { ...d.notes, [k]: e.target.value } })} /></Pair>;
  const drop = (k: string, items: { label: string; off: () => void }[]) => items.length > 0 && <fieldset className="se-edit"><legend>{t(`ses.c.${k}`)}</legend><ul className="se-ul">{items.map((i, n) => <li key={n}><span>{i.label}</span><button type="button" className="btn" aria-label={t("ses.e.removeX", { t: i.label })} onClick={i.off}>{t("ses.e.remove")}</button></li>)}</ul></fieldset>;
  const without = <T,>(v: T[], i: number) => v.filter((_, n) => n !== i);
  // a removed tab shifts the positions other values point at
  const dropTab = (i: number) => { const b = d.browser!; const at = (n: number | null) => (n === null || n === i ? null : n > i ? n - 1 : n); const a = b.split ? [at(b.split[0]), at(b.split[1])] : null;
    set({ browser: b.tabs.length === 1 ? null : { ...b, tabs: without(b.tabs, i), active: at(b.active), split: a && a[0] !== null && a[1] !== null ? [a[0], a[1]] : null } }); };
  const auto = (c: "terminals" | "services") => <label><input type="checkbox" checked={d.autoUpdate.includes(c)} onChange={(e) => set({ autoUpdate: e.target.checked ? [...d.autoUpdate, c] : d.autoUpdate.filter((y) => y !== c) })} /><span>{t(`ses.c.${c}`)}</span></label>;
  const save = async () => {
    setBusy(true);
    const doc: SesDoc = { ...d, tags: [...new Set(tags.split(",").map((y) => y.trim()).filter(Boolean))].slice(0, 8), apps: d.projectId ? d.apps : d.apps.map((a) => ({ ...a, withProject: false })) };
    const r = await act(commands.sessionSave({ id, revision: x.data!.summary.revision, template: x.data!.summary.template, doc, picks: [], keepQuery: true, snapshot: snap }));
    setBusy(false); if (r) { void refreshSes(); toast(t("ses.saved")); go(x.data!.summary.template ? "#/sessions/templates" : `#/sessions/session/${id}`); }
  };
  return <form className="rs-form" onSubmit={(e) => { e.preventDefault(); void save(); }}>
    <Pair k={t("ses.name")}><input required maxLength={80} value={d.name} onChange={(e) => set({ name: e.target.value })} /></Pair>
    <Pair k={t("ses.description")}><textarea rows={2} maxLength={500} value={d.description} onChange={(e) => set({ description: e.target.value })} /></Pair>
    <div className="se-grid">
      <Pair k={t("ses.kind")}><select value={d.kind} onChange={(e) => set({ kind: e.target.value as SesDoc["kind"] })}>{KINDS.map((k) => <option key={k} value={k}>{t(`ses.k.${k}`)}</option>)}</select></Pair>
      <Pair k={t("ses.icon")}><select value={d.icon} onChange={(e) => set({ icon: e.target.value as SesDoc["icon"] })}>{ICONS.map((k) => <option key={k} value={k}>{t(`ses.i.${k}`)}</option>)}</select></Pair>
      <Pair k={t("ses.color")}><select value={d.color} onChange={(e) => set({ color: e.target.value as SesColor })}>{COLORS.map((k) => <option key={k} value={k}>{t(`ses.col.${k}`)}</option>)}</select></Pair>
      <Pair k={t("ses.project")}><select value={d.projectId ?? ""} onChange={(e) => set({ projectId: e.target.value || null })}><option value="">{t("ses.none")}</option>{projectsState().projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}{d.projectId && !projectsState().projects.some((p) => p.id === d.projectId) && <option value={d.projectId}>{t("ses.projectGone")}</option>}</select></Pair>
      <Pair k={t("ses.workspace")}><select value={d.workspaceId ?? ""} onChange={(e) => set({ workspaceId: e.target.value || null })}><option value="">{t("ses.none")}</option>{(ws.data ?? []).filter((w) => !w.archived).map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}</select></Pair>
      <Pair k={t("ses.focusMin")}><input type="number" min={5} max={240} value={d.focus?.minutes ?? ""} placeholder="—" onChange={(e) => set({ focus: e.target.value ? { minutes: Math.round(Number(e.target.value)) } : null })} /></Pair>
    </div>
    <Pair k={t("ses.tags")}><input value={tags} onChange={(e) => setTags(e.target.value)} /></Pair>
    <fieldset className="se-edit"><legend>{t("ses.notes")}</legend>{note("goal")}{note("nextSteps")}{note("blockers")}{note("lastState")}{note("free")}</fieldset>
    {drop("apps", d.apps.map((a, i) => ({ label: a.label || a.key, off: () => set({ apps: without(d.apps, i) }) })))}
    {drop("browser", (d.browser?.tabs ?? []).map((y, i) => ({ label: y.url, off: () => dropTab(i) })))}
    {drop("terminals", d.terminals.map((y, i) => ({ label: y.name, off: () => set({ terminals: without(d.terminals, i) }) })))}
    {drop("services", d.services.map((y, i) => ({ label: y.label, off: () => set({ services: without(d.services, i) }) })))}
    {drop("ai", d.ai.map((y, i) => ({ label: y.label, off: () => set({ ai: without(d.ai, i) }) })))}
    {drop("knowledge", d.knowledge.map((y, i) => ({ label: y.label, off: () => set({ knowledge: without(d.knowledge, i) }) })))}
    {drop("research", d.research.map((y, i) => ({ label: y.label, off: () => set({ research: without(d.research, i) }) })))}
    <fieldset className="vs-kinds"><legend>{t("ses.auto")}</legend>{auto("terminals")}{auto("services")}<small className="vs-hint">{t("ses.auto.d")}</small></fieldset>
    <label className="se-check"><input type="checkbox" checked={snap} onChange={(e) => setSnap(e.target.checked)} />{t("ses.e.snap")}</label>
    <div className="dv-acts"><a className="btn" href={`#/sessions/session/${id}`}>{t("ses.cancel")}</a><button type="submit" className="btn btn--primary" disabled={busy || !d.name.trim()}>{t("ses.save")}</button></div>
  </form>;
}

// ── history ──
export function Steps({ r }: { r: SesRun }) {
  return <ul className="se-steps">{r.steps.map((x) => <li key={x.key}><span className="se-st" data-s={x.state}>{t(`ses.ss.${x.state}`)}</span><span>{x.label}</span><small>{[t(`ses.c.${x.category}`), reason(x.reason)].filter(Boolean).join(" · ")}</small></li>)}</ul>;
}
export function History({ id, tick }: { id: string | null; tick: number }) {
  const l = useRead(() => commands.sessionGetHistory(id), `${id}:${tick}`);
  if (!l.data) return <Loading e={l.err} />;
  if (!l.data.length) return <p className="uni-empty">{t("ses.h.none")}</p>;
  return <ol className="se-runs">{l.data.map((r) => <li key={r.id}><details><summary><span className="rs-stage" data-s={r.state}>{t(`ses.rs.${r.state}`)}</span> {r.name} <small>{when(r.startedAt)}</small></summary><Steps r={r} /></details></li>)}</ol>;
}

// ── templates ──
export function Templates({ tick }: { tick: number }) {
  const b = useRead(() => commands.sessionListTemplates(), ""); const l = useRead(() => commands.sessionList(), String(tick));
  if (!b.data) return <Loading e={b.err} />;
  const mine = (l.data ?? []).filter((x) => x.template);
  const use = async (x: SesSummary) => { const n = await act(commands.sessionDuplicate(x.id, x.name, false)); if (n) go(`#/sessions/edit/${n}`); };
  return <>
    <Sec title={t("ses.t.builtin")}><div className="se-tpls">{b.data.map((x) => { const apps = x.apps.filter((a) => a.active); const missing = x.apps.filter((a) => !a.active);
      return <a key={x.id} className="rs-card se-tpl" href={`#/sessions/capture/t:${x.id}`}><Mark icon={x.icon} color={x.color} /><h3>{t(`ses.t.${x.id}`)}</h3><p>{t(`ses.t.${x.id}.d`)}</p>{apps.length > 0 && <small>{t("ses.t.here")}: {apps.map((a) => a.label).join(", ")}</small>}{missing.length > 0 && <small className="se-miss">{t("ses.t.missing")}: {missing.map((a) => a.label).join(", ")}</small>}</a>; })}</div></Sec>
    <Sec title={t("ses.t.mine")}>{mine.length === 0 ? <p className="uni-empty">{t("ses.t.none")}</p> : <ul className="se-list">{mine.map((x) => <Card key={x.id} s={x}><button type="button" className="btn" onClick={() => void use(x)}>{t("ses.t.use")}</button><a className="btn" href={`#/sessions/edit/${x.id}`}>{t("ses.v.edit")}</a><button type="button" className="btn" onClick={() => void remove(x.id, x.name).then((y) => { if (y) l.reload(); })}>{t("ses.del.do")}</button></Card>)}</ul>}</Sec>
    <Note>{t("ses.t.note")}</Note>
  </>;
}

// ── comparison ──
export function Compare({ id }: { id: string }) {
  const l = useRead(() => commands.sessionList(), ""); const r = useRead(() => commands.sessionGetRevisions(id), id);
  const [a, setA] = useState(""); const [b, setB] = useState(id);
  const left = a || (r.data?.[0] ? `${id}#${r.data[0].number}` : (l.data ?? []).find((x) => x.id !== id && usable(x))?.id ?? "");
  const point = (v: string): SesPoint => ({ id: v.slice(0, 18), revision: v.includes("#") ? Number(v.split("#")[1]) : null });
  const c = useRead(() => (left ? commands.sessionCompare(point(left), point(b)) : Promise.resolve(null)), `${left}|${b}`);
  if (!l.data || !r.data) return <Loading e={l.err ?? r.err} />;
  const opts = <>{l.data.filter((x) => !x.damaged).map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}{r.data.map((x) => <option key={x.number} value={`${id}#${x.number}`}>{t("ses.rev.of", { n: x.number, t: when(x.createdAt) })}</option>)}</>;
  const row = (x: { what: string; change: string; label: string }, n: number) => <li key={n} data-c={x.change}><b>{t(`ses.ch.${x.change}`)}</b> <span>{t(`ses.w.${x.what}`)}</span> {x.label && <small>{x.label}</small>}</li>;
  return <>
    <div className="dv-acts rs-filters"><Pair k={t("ses.cmp.left")}><select value={left} onChange={(e) => setA(e.target.value)}>{!left && <option value="">—</option>}{opts}</select></Pair><Pair k={t("ses.cmp.right")}><select value={b} onChange={(e) => setB(e.target.value)}>{opts}</select></Pair></div>
    {!left ? <p className="uni-empty">{t("ses.cmp.nothing")}</p> : !c.data ? <Loading e={c.err} /> : <>
      <Sec title={t("ses.cmp.diffs")}>{c.data.diffs.length === 0 ? <p className="uni-empty">{t("ses.cmp.same")}</p> : <ul className="se-diff">{c.data.diffs.map(row)}</ul>}</Sec>
      {c.data.missing.length > 0 && <Sec title={t("ses.cmp.missing")}><ul className="se-diff">{c.data.missing.map((x, n) => <li key={n} data-c="removed"><span>{t(`ses.c.${x.what}`)}</span> <small>{x.label}</small></li>)}</ul></Sec>}</>}
    <Note>{t("ses.cmp.note")}</Note>
  </>;
}

// ── recovery ──
export function Recovery({ s }: { s: SesStatus }) {
  if (!s.interrupted.length) return <p className="uni-empty">{t("ses.rc.none")}</p>;
  return <><Note>{t("ses.rc.note")}</Note>{s.interrupted.map((r) => <Sec key={r.id} title={r.name} aside={<small>{when(r.startedAt)}</small>}><Steps r={r} />
    <div className="dv-acts"><button type="button" className="btn" onClick={() => void ok(commands.sessionDismissRun(r.id)).then(() => void refreshSes())}>{t("ses.rc.dismiss")}</button><button type="button" className="btn btn--primary" onClick={() => { keepResume(r.sessionId, r.id); go(`#/sessions/preview/${r.sessionId}`); }}>{t("ses.rc.rest")}</button></div></Sec>)}</>;
}

// ── settings ──
export function SettingsView({ s }: { s: SesStatus }) {
  const set = async (p: Partial<SesSettings>) => { if (await ok(commands.sessionSetSettings({ ...s.settings, ...p }))) void refreshSes(); };
  const box = (k: "home" | "remind" | "island" | "timeline" | "atlas") => <label className="se-check"><input type="checkbox" checked={s.settings[k]} onChange={(e) => void set({ [k]: e.target.checked })} /><span>{t(`ses.s.${k}`)}<small>{t(`ses.s.${k}.d`)}</small></span></label>;
  return <>
    <Sec title={t("ses.s.where")}>{box("home")}{box("remind")}{box("atlas")}{box("island")}{box("timeline")}</Sec>
    <Sec title={t("ses.s.keep")}><Pair k={t("ses.s.revs")}><input type="number" min={1} max={50} defaultValue={s.settings.keepRevisions} onBlur={(e) => { const n = Math.round(Number(e.target.value)); if (n >= 1 && n <= 50 && n !== s.settings.keepRevisions) void set({ keepRevisions: n }); else e.target.value = String(s.settings.keepRevisions); }} /></Pair></Sec>
    <Sec title={t("ses.s.privacy")}><ul className="se-ul">{["never", "urls", "local", "remote", "desktops"].map((k) => <li key={k}>{t(`ses.p.${k}`)}</li>)}</ul></Sec>
  </>;
}
