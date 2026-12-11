// Research Studio views: home, planner, plan review, a running / finished research, sources, report, the research
// list, collections, providers and privacy. Every network action is behind a plan the user approves.
import { useEffect, useMemo, useState } from "react";
import {
  commands,
  type ResCollection_Serialize as Collection, type ResMode, type ResPlanInput_Deserialize as PlanInput, type ResProviderId,
  type ResSession_Serialize as Session, type ResSource_Serialize as Source, type ResStatus_Serialize as Status, type ResMark,
  type ResExportFormat, type ResSettings as Settings, type ResSourceKind,
} from "../../ipc/bindings";
import { lang, t } from "../../core/i18n";
import { router } from "../../core/router";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { esc } from "../../core/dom";
import { keepToken, refreshRes, setRes, takeToken, hasToken } from "../../core/research";
import { projectsState } from "../../projects/live";
import { AiAsk, Cites, Empty, Facts, MODES, Note, Sec, Stage, act, download, loc, mb, useRead, when } from "./ui";

const lines = (s: string) => s.split("\n").map((x) => x.trim()).filter(Boolean);
const projectName = (id: string | null) => (id ? projectsState().projects.find((p) => p.id === id)?.name ?? id : "—");

// ── home ──
export function Home({ s }: { s: Status }) {
  const recent = useRead(() => commands.researchList({ collectionId: null, projectId: null, mode: null, offset: 0, limit: 5 }), String(s.sessions));
  const usable = s.providers.filter((p) => p.enabled && (p.state === "available" || p.state === "rateLimited" || p.state === "unavailable")).length;
  return <>
    {s.active && <Sec title={t("rs.home.active")}><p><a href={`#/research/session/${s.active.id}`}>{s.active.title}</a> · <Stage s={s.active.stage} /></p></Sec>}
    <div className="rs-cards">
      <a className="rs-card" href="#/research/new"><h3>{t("rs.home.new")}</h3><p>{t("rs.home.new.d")}</p></a>
      <a className="rs-card" href="#/research/sessions"><h3>{t("rs.v.sessions")}</h3><p>{t("rs.home.sessions", { n: s.sessions })}</p></a>
      <a className="rs-card" href="#/research/collections"><h3>{t("rs.v.collections")}</h3><p>{t("rs.home.collections", { n: s.collections })}</p></a>
      <a className="rs-card" href="#/research/providers"><h3>{t("rs.v.providers")}</h3><p>{t("rs.home.providers", { n: usable, all: s.providers.length })}</p></a>
    </div>
    <Sec title={t("rs.home.recent")}>{!recent.data ? <p className="uni-empty">{recent.err ?? t("rs.loading")}</p> : recent.data.items.length === 0 ? <p className="uni-empty">{t("rs.home.none")}</p> :
      <ul className="rs-list">{recent.data.items.map((x) => <li key={x.id}><a href={`#/research/session/${x.id}`}>{x.title}</a> <Stage s={x.stage} /> <small>{t(`rs.m.${x.mode}`)} · {t("rs.read", { r: x.read, n: x.sources })} · {when(x.updatedAt)}</small></li>)}</ul>}</Sec>
    <Note>{t("rs.home.privacy")}</Note>
  </>;
}

// ── planner ──
type Draft = { question: string; purpose: string; mode: ResMode; subtopics: string; queries: string; providers: ResProviderId[]; urls: string; projectId: string; collectionId: string; maxSources: string; maxMinutes: string };
const EMPTY: Draft = { question: "", purpose: "", mode: "standard", subtopics: "", queries: "", providers: [], urls: "", projectId: "", collectionId: "", maxSources: "", maxMinutes: "" };
/** From the Assistant / Vision / S Command: `#/research/new/<mode>/<question>` (the user edits before anything is planned). */
function prefillOf(sel: string): Partial<Draft> {
  if (!sel) return {};
  const [m, ...q] = sel.split("/");
  return { mode: (MODES as string[]).includes(m) ? (m as ResMode) : "standard", question: q.join("/").slice(0, 500) };
}
function fromSession(x: Session): Draft {
  const p = x.plan;
  return { question: p.question, purpose: p.purpose, mode: p.mode, subtopics: p.subtopics.join("\n"), queries: p.queries.join("\n"), providers: p.providers, urls: p.urls.join("\n"), projectId: p.projectId ?? "", collectionId: p.collectionId ?? "", maxSources: p.mode === "deep" ? String(p.budget.sources) : "", maxMinutes: p.mode === "deep" ? String(Math.round(p.budget.seconds / 60)) : "" };
}
export function toInput(d: Draft): PlanInput {
  const n = (v: string) => (v.trim() ? Math.max(0, Math.floor(Number(v))) : null);
  return { question: d.question, purpose: d.purpose, mode: d.mode, subtopics: lines(d.subtopics), queries: lines(d.queries), providers: d.providers, urls: lines(d.urls), projectId: d.projectId || null, collectionId: d.collectionId || null, lang: lang(), maxSources: d.mode === "deep" ? n(d.maxSources) : null, maxMinutes: d.mode === "deep" ? n(d.maxMinutes) : null, page: null };
}

export function Planner({ s, editId, sel = "" }: { s: Status; editId?: string; sel?: string }) {
  const editing = useRead(() => (editId ? commands.researchGet(editId) : Promise.resolve(null)), editId ?? "");
  const [d, setD] = useState<Draft>(() => ({ ...EMPTY, ...prefillOf(sel) }));
  const [busy, setBusy] = useState(false);
  const cols = useRead(() => commands.researchListCollections(), "");
  useEffect(() => { if (editing.data) setD(fromSession(editing.data)); }, [editing.data]);
  const set = (k: keyof Draft, v: Draft[keyof Draft]) => setD((o) => ({ ...o, [k]: v }));
  const toggle = (p: ResProviderId) => set("providers", d.providers.includes(p) ? d.providers.filter((x) => x !== p) : [...d.providers, p]);
  const go = async (draft: boolean) => {
    setBusy(true); const r = await act(commands.researchPrepare(toInput(d), editId ?? null, draft)); setBusy(false);
    if (!r) return; keepToken(r.session.id, r.token); void refreshRes(); router.go(`#/research/plan/${r.session.id}`);
  };
  const usable = (p: Status["providers"][number]) => p.enabled && p.state !== "notConfigured" && p.state !== "authRequired" && p.state !== "unsupported";
  return <form className="rs-form" onSubmit={(e) => { e.preventDefault(); void go(false); }}>
    <label className="vs-q">{t("rs.f.question")}<textarea required maxLength={500} rows={2} value={d.question} onChange={(e) => set("question", e.target.value)} /></label>
    <label className="vs-q">{t("rs.f.purpose")}<input maxLength={500} value={d.purpose} onChange={(e) => set("purpose", e.target.value)} /></label>
    <fieldset className="vs-kinds rs-modes"><legend>{t("rs.f.mode")}</legend>{MODES.filter((m) => m !== "page").map((m) => <label key={m}><input type="radio" name="mode" checked={d.mode === m} onChange={() => set("mode", m)} /><span><b>{t(`rs.m.${m}`)}</b><small>{t(`rs.m.${m}.d`)}</small></span></label>)}</fieldset>
    {d.mode === "deep" && <div className="dv-acts"><label className="vs-q vs-num">{t("rs.f.maxSources")}<input type="number" min={1} max={25} value={d.maxSources} onChange={(e) => set("maxSources", e.target.value)} /></label><label className="vs-q vs-num">{t("rs.f.maxMinutes")}<input type="number" min={1} max={10} value={d.maxMinutes} onChange={(e) => set("maxMinutes", e.target.value)} /></label><small className="vs-hint">{t("rs.f.narrow")}</small></div>}
    <label className="vs-q">{t("rs.f.subtopics")}<textarea rows={3} value={d.subtopics} onChange={(e) => set("subtopics", e.target.value)} /><small>{t("rs.f.oneLine", { n: 6 })}</small></label>
    <label className="vs-q">{t("rs.f.queries")}<textarea rows={3} value={d.queries} onChange={(e) => set("queries", e.target.value)} /><small>{t("rs.f.queries.d")}</small></label>
    <fieldset className="vs-kinds"><legend>{t("rs.f.providers")}</legend>{s.providers.map((p) => <label key={p.id}><input type="checkbox" disabled={!usable(p)} checked={d.providers.includes(p.id)} onChange={() => toggle(p.id)} /><span>{t(`rs.p.${p.id}`)} <small>{t(`rs.ps.${p.state}`)} · {t(`rs.price.${p.pricing}`)}</small></span></label>)}<small className="vs-hint">{t("rs.f.providers.d")}</small></fieldset>
    <label className="vs-q">{t("rs.f.urls")}<textarea rows={2} value={d.urls} onChange={(e) => set("urls", e.target.value)} placeholder="https://" /><small>{t("rs.f.urls.d")}</small></label>
    <div className="dv-acts">
      <label className="vs-q">{t("rs.f.project")}<select value={d.projectId} onChange={(e) => set("projectId", e.target.value)}><option value="">{t("rs.none")}</option>{projectsState().projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
      <label className="vs-q">{t("rs.f.collection")}<select value={d.collectionId} onChange={(e) => set("collectionId", e.target.value)}><option value="">{t("rs.none")}</option>{(cols.data ?? []).map((c) => <option key={c.id} value={c.id}>{c.title}</option>)}</select></label>
    </div>
    <Note>{t("rs.f.nothingSent")}</Note>
    <div className="dv-acts"><button type="button" className="btn" disabled={busy || d.question.trim().length < 2} onClick={() => void go(true)}>{t("rs.f.saveDraft")}</button><button type="submit" className="btn btn--primary" disabled={busy || d.question.trim().length < 2}>{t("rs.f.plan")}</button></div>
  </form>;
}

// ── plan review ──
export function PlanView({ id }: { id: string }) {
  const r = useRead(() => commands.researchGet(id), id);
  const [busy, setBusy] = useState(false);
  if (!r.data) return <p className="uni-empty" role="status">{r.err ?? t("rs.loading")}</p>;
  const x = r.data; const p = x.plan; const b = p.budget; const ready = hasToken(id) && x.stage === "awaitingApproval";
  const approve = async () => {
    const tk = takeToken(id); if (!tk) { toast(t("res.err.confirm")); return; }
    setBusy(true); const ok = await act(commands.researchRun(id, tk)); setBusy(false);
    if (ok !== null) { void refreshRes(); router.go(`#/research/session/${id}`); }
  };
  const replan = async () => { setBusy(true); const n = await act(commands.researchPrepare(toInput(fromSession(x)), id, false)); setBusy(false); if (n) { keepToken(id, n.token); r.reload(); } };
  const paid = p.sharing.some((sh) => sh.pricing !== "free");
  return <>
    <Sec title={t("rs.plan.q")} aside={<Stage s={x.stage} />}><p className="rs-question">{p.question}</p>{p.purpose && <p className="uni-note">{p.purpose}</p>}
      <Facts rows={[[t("rs.f.mode"), t(`rs.m.${p.mode}`)], [t("rs.f.subtopics"), p.subtopics.join(" · ") || "—"], [t("rs.f.project"), projectName(p.projectId)], [t("rs.plan.lang"), p.lang.toUpperCase()]]} /></Sec>
    <Sec title={t("rs.plan.budget")}><Facts rows={[[t("rs.b.queries"), b.queries], [t("rs.b.sources"), b.sources], [t("rs.b.fetches"), b.fetches], [t("rs.b.concurrency"), b.concurrency], [t("rs.b.response"), mb(b.maxResponse)], [t("rs.b.total"), mb(b.maxTotal)], [t("rs.b.time"), t("rs.minutes", { n: Math.round(b.seconds / 60 * 10) / 10 })], [t("rs.b.requests"), b.requests], [t("rs.b.ai"), b.aiRequests]]} /><Note>{t("rs.plan.budget.d")}</Note></Sec>
    <Sec title={t("rs.plan.sharing")}>{p.sharing.length === 0 ? <p className="uni-empty">{t("rs.plan.noProvider")}</p> : <ul className="rs-share">{p.sharing.map((sh) => <li key={sh.provider}><h3>{t(`rs.p.${sh.provider}`)} <small className="mono">{sh.host}</small></h3>
      <p>{t("rs.plan.sends", { n: sh.maxRequests })} · {t(`rs.price.${sh.pricing}`)}{sh.withKey ? ` · ${t("rs.plan.withKey")}` : ""}</p>
      <ol className="rs-queries">{sh.queries.map((q) => <li key={q} className="mono">{q}</li>)}</ol></li>)}</ul>}
      {p.directHosts.length > 0 && <p>{t("rs.plan.direct")}: <span className="mono">{p.directHosts.join(", ")}</span></p>}
      {p.page && <p>{t("rs.plan.page", { n: p.page.chars, host: p.page.url })}</p>}
      {paid && <Note warn>{t("rs.plan.paid")}</Note>}
      <Note>{t("rs.plan.never")}</Note></Sec>
    <div className="dv-acts">
      <a className="btn" href={`#/research/edit/${id}`}>{t("rs.plan.edit")}</a>
      {ready ? <button type="button" className="btn btn--primary" disabled={busy} onClick={() => void approve()}>{t("rs.plan.approve")}</button>
        : <button type="button" className="btn btn--primary" disabled={busy || x.stage === "searching" || x.stage === "fetching"} onClick={() => void replan()}>{t("rs.plan.review")}</button>}
      {x.stage === "draft" && <AiAsk id={id} task={{ kind: "planDraft" }} label={t("rs.ai.suggest")} onDone={r.reload} />}
    </div>
  </>;
}

// ── one research ──
export function SessionView({ id, tick }: { id: string; tick: number }) {
  const r = useRead(() => commands.researchGet(id), `${id}:${tick}`);
  const cols = useRead(() => commands.researchListCollections(), "");
  const [url, setUrl] = useState(""); const [notes, setNotes] = useState<string | null>(null);
  if (!r.data) return <p className="uni-empty" role="status">{r.err ?? t("rs.loading")}</p>;
  const x = r.data; const g = x.progress; const running = ["searching", "fetching", "extracting", "comparing", "synthesizing"].includes(x.stage);
  const addUrl = async () => { const p = await act(commands.researchAddUrl(id, url)); if (p) { keepToken(id, p.token); setUrl(""); router.go(`#/research/plan/${id}`); } };
  return <>
    <Sec title={x.plan.question} aside={<Stage s={x.stage} />}>
      <Facts rows={[[t("rs.s.queries"), `${g.queriesDone} / ${g.queriesTotal}`], [t("rs.s.fetches"), `${g.fetchesDone} / ${g.fetchesTotal}`], [t("rs.s.now"), g.currentHost ?? "—"], [t("rs.s.requests"), `${x.usage.requests} / ${x.plan.budget.requests}`], [t("rs.s.data"), mb(x.usage.bytes)], [t("rs.s.ai"), `${x.usage.aiRequests} / ${x.plan.budget.aiRequests}`], [t("rs.s.sources"), t("rs.read", { r: x.sources.filter((s) => s.access === "opened" || s.access === "provided").length, n: x.sources.length })], [t("rs.s.updated"), when(x.updatedAt)]]} />
      <p className="uni-note">{t("rs.s.progress")}</p>
      {x.stopReason && <Note warn>{t(x.stopReason)}</Note>}
      <div className="dv-acts">{running && <button type="button" className="btn" onClick={() => void act(commands.researchCancel())}>{t("rs.s.stop")}</button>}
        <a className="btn" href={`#/research/sources/${id}`}>{t("rs.v.sources")}</a><a className="btn" href={`#/research/report/${id}`}>{t("rs.v.report")}</a><a className="btn" href={`#/research/plan/${id}`}>{t("rs.v.plan")}</a></div>
    </Sec>
    {!running && <Sec title={t("rs.s.more")}><div className="dv-acts"><label className="vs-q">{t("rs.s.addUrl")}<input type="url" value={url} maxLength={2000} placeholder="https://" onChange={(e) => setUrl(e.target.value)} /></label><button type="button" className="btn" disabled={!url.trim()} onClick={() => void addUrl()}>{t("rs.s.addUrl.b")}</button></div><Note>{t("rs.s.addUrl.d")}</Note>
      <label className="vs-q">{t("rs.f.collection")}<select value={x.plan.collectionId ?? ""} onChange={(e) => void act(commands.researchSetCollection(id, e.target.value || null)).then(() => r.reload())}><option value="">{t("rs.none")}</option>{(cols.data ?? []).map((c) => <option key={c.id} value={c.id}>{c.title}</option>)}</select></label>
      <label className="vs-q">{t("rs.s.notes")}<textarea rows={4} maxLength={20000} value={notes ?? x.notes} onChange={(e) => setNotes(e.target.value)} /></label>
      <div className="dv-acts"><button type="button" className="btn" disabled={notes === null} onClick={() => void act(commands.researchSetNotes(id, notes ?? "")).then((v) => { if (v) { setNotes(null); toast(t("rs.saved")); r.reload(); } })}>{t("rs.save")}</button></div></Sec>}
    <Sec title={t("rs.s.log")}><ol className="rs-log">{x.log.slice().reverse().map((l, i) => <li key={i}><time>{when(l.at)}</time> {t(l.key)}{l.detail ? <span className="mono"> · {l.detail}</span> : null}</li>)}</ol>{x.log.length === 0 && <p className="uni-empty">{t("rs.s.noLog")}</p>}</Sec>
  </>;
}

// ── sources ──
const KINDS: (ResSourceKind | "all")[] = ["all", "web", "paper", "preprint", "repository", "documentation", "pdf", "page"];
export function Sources({ id, tick, preset }: { id: string; tick: number; preset?: ResSourceKind }) {
  const academic = preset === "paper";
  const r = useRead(() => commands.researchGet(id), `${id}:${tick}`);
  const [kind, setKind] = useState<ResSourceKind | "all">(preset ?? "all"); const [read, setRead] = useState(false); const [oa, setOa] = useState(false); const [q, setQ] = useState(""); const [from, setFrom] = useState(""); const [shown, setShown] = useState(20); const [text, setText] = useState<{ id: string; v: string } | null>(null);
  const list = useMemo(() => (r.data?.sources ?? []).filter((x) => (kind === "all" || x.kind === kind || (kind === "paper" && x.kind === "preprint" && academic))
    && (!read || x.access === "opened" || x.access === "provided") && (!oa || x.openAccess === true) && (!from || (x.year ?? 0) >= Number(from))
    && (!q.trim() || `${x.title} ${x.url} ${x.authors.join(" ")} ${x.doi ?? ""}`.toLowerCase().includes(q.trim().toLowerCase()))), [r.data, kind, read, oa, q, from, academic]);
  if (!r.data) return <p className="uni-empty" role="status">{r.err ?? t("rs.loading")}</p>;
  const mark = (src: Source, m: ResMark | null) => void act(commands.researchMarkSource(id, src.id, m)).then((v) => { if (v) r.reload(); });
  const show = async (src: Source) => { const v = await act(commands.researchGetSourceText(id, src.id)); setText({ id: src.id, v: v ?? t("rs.src.noText") }); };
  return <>
    <div className="vs-bar rs-filters" role="group" aria-label={t("rs.src.filters")}>
      <label className="vs-q">{t("rs.src.kind")}<select value={kind} onChange={(e) => setKind(e.target.value as ResSourceKind | "all")}>{KINDS.map((k) => <option key={k} value={k}>{t(`rs.k.${k}`)}</option>)}</select></label>
      <label className="vs-q">{t("rs.src.search")}<input value={q} onChange={(e) => setQ(e.target.value)} /></label>
      <label><input type="checkbox" checked={read} onChange={(e) => setRead(e.target.checked)} /> {t("rs.src.onlyRead")}</label>
      <label><input type="checkbox" checked={oa} onChange={(e) => setOa(e.target.checked)} /> {t("rs.src.oa")}</label>
      <label className="vs-q vs-num">{t("rs.src.from")}<input type="number" min={1900} max={2100} value={from} onChange={(e) => setFrom(e.target.value)} /></label>
    </div>
    <p className="uni-note" role="status">{t("rs.src.count", { n: list.length, all: r.data.sources.length })}</p>
    <ul className="rs-sources">{list.slice(0, shown).map((x) => <li key={x.id} id={`src-${x.id}`} data-access={x.access} data-mark={x.mark ?? undefined}>
      <header><span className="mono rs-sid">{x.id}</span><h3>{x.title || x.url}</h3><span className="rs-acc" data-s={x.access}>{t(`rs.a.${x.access}`)}</span></header>
      <p className="mono rs-url">{x.url}</p>
      <Facts rows={[[t("rs.src.kindL"), t(`rs.k.${x.kind}`)], [t("rs.src.provider"), x.provider ? t(`rs.p.${x.provider}`) : t("rs.src.user")], [t("rs.src.published"), x.published ?? (x.year ? String(x.year) : t("rs.unknown"))], [t("rs.src.updated"), x.updated ?? "—"], [t("rs.src.authors"), x.authors.slice(0, 4).join(", ") || "—"], [t("rs.src.venue"), x.venue ?? x.publisher ?? "—"], [t("rs.src.doi"), x.doi ?? "—"], [t("rs.src.retrieved"), when(x.retrievedAt)]]} />
      {x.repo && <p className="uni-note">{t("rs.src.repo", { stars: x.repo.stars ?? "?", lic: x.repo.license ?? t("rs.unknown"), rel: x.repo.latestRelease ?? "—", pushed: x.repo.pushedAt ?? "—" })}{x.repo.archived ? ` · ${t("rs.src.archived")}` : ""}</p>}
      {x.accessReason && <p className="dv-warn">{t(x.accessReason)}</p>}
      {x.snippet && <p className="rs-snip"><b>{t("rs.src.snippet")}:</b> {x.snippet}</p>}
      {x.abstractText && <details><summary>{t("rs.src.abstract")}</summary><p className="rs-snip">{x.abstractText}</p></details>}
      <ul className="rs-crit" aria-label={t("rs.src.criteria")}>{x.criteria.map((c, i) => <li key={i}>{c.kind === "relevance" ? t("rs.c.relevance", { m: c.matched, n: c.total }) : c.kind === "sameWorkElsewhere" ? t("rs.c.same", { n: c.count }) : c.kind === "citedBy" ? t("rs.c.cited", { n: c.count }) : t(`rs.c.${c.kind}`)}</li>)}</ul>
      <div className="dv-acts">
        {(x.access === "opened" || x.access === "provided") && <button type="button" className="btn btn--sm" onClick={() => void show(x)}>{t("rs.src.text")}</button>}
        <button type="button" className="btn btn--sm" onClick={() => void act(commands.browserLaunch({ kind: "url", url: x.url }))}>{t("rs.src.open")}</button>
        <button type="button" className="btn btn--sm" onClick={() => void navigator.clipboard.writeText(x.url).then(() => toast(t("rs.copied")))}>{t("rs.src.copy")}</button>
        {(["important", "official", "excluded"] as ResMark[]).map((m) => <button key={m} type="button" className="btn btn--sm" aria-pressed={x.mark === m} onClick={() => mark(x, x.mark === m ? null : m)}>{t(`rs.mk.${m}`)}</button>)}
      </div>
      {text?.id === x.id && <div className="rs-text"><pre tabIndex={0}>{text.v}</pre><button type="button" className="btn btn--sm" onClick={() => setText(null)}>{t("rs.close")}</button></div>}
    </li>)}</ul>
    {list.length > shown && <button type="button" className="btn" onClick={() => setShown(shown + 20)}>{t("rs.more", { n: list.length - shown })}</button>}
    <Note>{t("rs.src.note")}</Note>
  </>;
}

// ── report ──
const FORMATS: [ResExportFormat, string, string][] = [["markdown", "md", "text/markdown"], ["text", "txt", "text/plain"], ["html", "html", "text/html"], ["json", "json", "application/json"]];
export function ReportView({ id, tick, s }: { id: string; tick: number; s: Status }) {
  const r = useRead(() => commands.researchGet(id), `${id}:${tick}`);
  const [edit, setEdit] = useState<{ title: string; summary: string; conclusion: string; claims: string[] } | null>(null);
  const [q, setQ] = useState(""); const [a, setA] = useState(""); const [b, setB] = useState("");
  if (!r.data) return <p className="uni-empty" role="status">{r.err ?? t("rs.loading")}</p>;
  const x = r.data; const rep = x.report; const running = ["searching", "fetching", "extracting", "comparing", "synthesizing"].includes(x.stage);
  const exp = async (f: ResExportFormat, ext: string, mime: string) => { const v = await act(commands.researchExport(id, f)); if (v !== null) download(`s-research-${new Date().toISOString().slice(0, 10)}.${ext}`, v, mime); };
  const save = async () => { if (!edit) return; const v = await act(commands.researchEditReport(id, edit)); if (v) { setEdit(null); toast(t("rs.saved")); r.reload(); } };
  const toKnowledge = async () => { const n = await act(commands.researchSaveToKnowledge(id)); if (n !== null) { toast(t("rs.r.savedNote")); r.reload(); } };
  const read = x.sources.filter((y) => y.access === "opened" || y.access === "provided");
  if (!rep) return <Empty title={t("rs.r.none")} text={running ? t("rs.r.running") : t("rs.r.none.d")}>{!running && x.sources.length > 0 && <button type="button" className="btn btn--primary" onClick={() => void act(commands.researchBuildReport(id)).then(() => r.reload())}>{t("rs.r.build")}</button>}</Empty>;
  const src = (sid: string) => x.sources.find((y) => y.id === sid);
  return <>
    <Sec title={edit ? t("rs.r.editing") : rep.title} aside={<span className="rs-badges">{rep.partial && <span className="rs-stage" data-s="partial">{t("rs.st.partial")}</span>}<span className="rs-synth" data-s={rep.synthesis.kind}>{rep.synthesis.kind === "model" ? t("rs.r.model", { p: rep.synthesis.provider, m: rep.synthesis.model }) : t("rs.r.det")}</span>{rep.edited && <span className="rs-synth">{t("rs.r.edited")}</span>}</span>}>
      {edit ? <div className="rs-form">
        <label className="vs-q">{t("rs.r.title")}<input maxLength={300} value={edit.title} onChange={(e) => setEdit({ ...edit, title: e.target.value })} /></label>
        <label className="vs-q">{t("rs.r.summary")}<textarea rows={4} maxLength={4000} value={edit.summary} onChange={(e) => setEdit({ ...edit, summary: e.target.value })} /></label>
        {edit.claims.map((c, i) => <label key={i} className="vs-q">{t("rs.r.claim", { n: i + 1 })}<textarea rows={2} maxLength={1200} value={c} onChange={(e) => { const v = edit.claims.slice(); v[i] = e.target.value; setEdit({ ...edit, claims: v }); }} /></label>)}
        <label className="vs-q">{t("rs.r.conclusion")}<textarea rows={3} maxLength={4000} value={edit.conclusion} onChange={(e) => setEdit({ ...edit, conclusion: e.target.value })} /></label>
        <Note>{t("rs.r.editNote")}</Note>
        <div className="dv-acts"><button type="button" className="btn" onClick={() => setEdit(null)}>{t("rs.cancel")}</button><button type="button" className="btn btn--primary" onClick={() => void save()}>{t("rs.save")}</button></div>
      </div> : <>
        <p className="uni-note">{t("rs.r.question")}: {rep.question} · {t("rs.r.scope")}: {rep.scope}</p>
        <h3>{t("rs.r.summary")}</h3><p className="rs-prose">{rep.summary}</p>
        <h3>{t("rs.r.findings")}</h3>{rep.claims.length === 0 ? <p className="uni-empty">{t("rs.r.noClaims")}</p> : <ul className="rs-claims">{rep.claims.map((c, i) => <li key={i} data-kind={c.kind}>{c.kind === "conflict" && <b>{t("rs.r.conflict")} </b>}{c.text} <Cites cites={c.cites} unknown={c.unknownCites} /></li>)}</ul>}
        {rep.limitations.length > 0 && <><h3>{t("rs.r.limits")}</h3><ul className="vs-list">{rep.limitations.map((l, i) => <li key={i}>{l}</li>)}</ul></>}
        {rep.openQuestions.length > 0 && <><h3>{t("rs.r.open")}</h3><ul className="vs-list">{rep.openQuestions.map((l, i) => <li key={i}>{l}</li>)}</ul></>}
        {rep.conclusion && <><h3>{t("rs.r.conclusion")}</h3><p className="rs-prose">{rep.conclusion}</p></>}
        <h3>{t("rs.r.refs")}</h3><ol className="rs-refs">{rep.references.map((sid) => { const y = src(sid); return y ? <li key={sid} id={`src-${sid}`}><span className="mono">[{sid}]</span> {y.title} <small className="mono">{y.url}</small> <span className="rs-acc" data-s={y.access}>{t(`rs.a.${y.access}`)}</span></li> : null; })}</ol>
        <p className="vs-hint">{t("rs.r.marks")}</p>
      </>}
    </Sec>
    {!edit && <Sec title={t("rs.r.actions")}>
      <div className="dv-acts">
        <button type="button" className="btn" disabled={running} onClick={() => setEdit({ title: rep.title, summary: rep.summary, conclusion: rep.conclusion, claims: rep.claims.map((c) => c.text) })}>{t("rs.r.edit")}</button>
        {FORMATS.map(([f, ext, mime]) => <button key={f} type="button" className="btn" onClick={() => void exp(f, ext, mime)}>{t(`rs.x.${f}`)}</button>)}
        <button type="button" className="btn" disabled={running} onClick={() => void toKnowledge()}>{x.noteId ? t("rs.r.savedAgain") : t("rs.r.toKnowledge")}</button>
        <button type="button" className="btn" disabled={running || rep.synthesis.kind === "deterministic"} onClick={() => void act(commands.researchBuildReport(id)).then(() => r.reload())}>{t("rs.r.rebuild")}</button>
      </div>
      <h3>{t("rs.r.ai")}</h3>
      {!s.providers.length ? null : <Note>{t("rs.r.ai.d")}</Note>}
      <div className="dv-acts"><AiAsk id={id} task={{ kind: "synthesize" }} label={t("rs.r.synth")} disabled={running} /></div>
      <div className="dv-acts"><label className="vs-q">{t("rs.r.ask")}<input maxLength={500} value={q} onChange={(e) => setQ(e.target.value)} /></label>{q.trim() && <AiAsk key={q} id={id} task={{ kind: "ask", question: q }} label={t("rs.r.askB")} disabled={running} />}</div>
      <div className="dv-acts"><label className="vs-q">{t("rs.r.cmpA")}<select value={a} onChange={(e) => setA(e.target.value)}><option value="" />{x.sources.map((y) => <option key={y.id} value={y.id}>{y.id} · {y.title.slice(0, 50)}</option>)}</select></label>
        <label className="vs-q">{t("rs.r.cmpB")}<select value={b} onChange={(e) => setB(e.target.value)}><option value="" />{x.sources.map((y) => <option key={y.id} value={y.id}>{y.id} · {y.title.slice(0, 50)}</option>)}</select></label>
        {a && b && a !== b && <AiAsk key={a + b} id={id} task={{ kind: "compare", a, b }} label={t("rs.r.cmpB2")} disabled={running} />}</div>
      {x.answers.length > 0 && <><h3>{t("rs.r.answers")}</h3><ul className="rs-claims">{x.answers.slice().reverse().map((an, i) => <li key={i}><b>{an.question}</b> <small>{an.provider} / {an.model} · {when(an.at)}</small><ul>{an.claims.map((c, j) => <li key={j} data-kind={c.kind}>{c.text} <Cites cites={c.cites} unknown={c.unknownCites} /></li>)}</ul>{an.text && <p className="rs-prose">{an.text}</p>}</li>)}</ul></>}
    </Sec>}
    <Sec title={t("rs.r.evidence")}>{x.evidence.length === 0 ? <p className="uni-empty">{t("rs.r.noEvidence")}</p> : <ul className="rs-claims">{x.evidence.map((e) => <li key={e.id}><span className="mono">{e.id} · {e.sourceId}</span>{e.heading ? <small> · {e.heading}</small> : null}<blockquote>{e.quote}</blockquote></li>)}</ul>}<Note>{t("rs.r.evidence.d", { n: read.length })}</Note></Sec>
  </>;
}

// ── research list ──
export function SessionsView({ collection }: { collection?: string }) {
  const [page, setPage] = useState(0); const [mode, setMode] = useState<ResMode | "">(""); const [sel, setSel] = useState<string[]>([]);
  const r = useRead(() => commands.researchList({ collectionId: collection || null, projectId: null, mode: mode || null, offset: page * 20, limit: 20 }), `${collection}:${page}:${mode}`);
  const del = async () => {
    const tk = await act(commands.researchPlanDelete(sel)); if (!tk) return;
    const ok = await confirmDialog({ title: t("rs.del.t"), body: esc(t("rs.del.d", { n: sel.length })), confirm: t("rs.del.b"), danger: true });
    if (!ok) return; const n = await act(commands.researchExecuteDelete(tk)); if (n !== null) { toast(t("rs.del.done", { n })); setSel([]); r.reload(); void refreshRes(); }
  };
  return <>
    <div className="vs-bar"><label className="vs-q">{t("rs.f.mode")}<select value={mode} onChange={(e) => { setMode(e.target.value as ResMode | ""); setPage(0); }}><option value="">{t("rs.all")}</option>{MODES.map((m) => <option key={m} value={m}>{t(`rs.m.${m}`)}</option>)}</select></label>
      <span className="vs-gap" /><button type="button" className="btn" disabled={!sel.length} onClick={() => void del()}>{t("rs.del.b2", { n: sel.length })}</button></div>
    {!r.data ? <p className="uni-empty">{r.err ?? t("rs.loading")}</p> : r.data.items.length === 0 ? <Empty title={t("rs.home.none")} text={t("rs.sessions.none")}><a className="btn btn--primary" href="#/research/new">{t("rs.home.new")}</a></Empty> : <>
      <ul className="rs-list">{r.data.items.map((x) => <li key={x.id}><input type="checkbox" aria-label={t("rs.select", { t: x.title })} checked={sel.includes(x.id)} onChange={(e) => setSel(e.target.checked ? [...sel, x.id] : sel.filter((y) => y !== x.id))} /> <a href={`#/research/session/${x.id}`}>{x.title}</a> <Stage s={x.stage} /> <small>{t(`rs.m.${x.mode}`)} · {t("rs.read", { r: x.read, n: x.sources })} · {projectName(x.projectId)} · {when(x.updatedAt)}</small></li>)}</ul>
      <div className="dv-acts"><button type="button" className="btn btn--sm" disabled={page === 0} onClick={() => setPage(page - 1)}>{t("rs.prev")}</button><span className="vs-hint">{t("rs.page", { p: page + 1, n: Math.max(1, Math.ceil(r.data.total / 20)) })}</span><button type="button" className="btn btn--sm" disabled={(page + 1) * 20 >= r.data.total} onClick={() => setPage(page + 1)}>{t("rs.next")}</button></div></>}
  </>;
}

// ── collections ──
export function Collections() {
  const r = useRead(() => commands.researchListCollections(), "");
  const [form, setForm] = useState<{ id: string | null; title: string; description: string; projectId: string; tags: string; notes: string } | null>(null);
  const save = async () => {
    if (!form) return;
    const v = await act(commands.researchSaveCollection(form.id, { title: form.title, description: form.description, projectId: form.projectId || null, tags: form.tags.split(",").map((x) => x.trim()).filter(Boolean), notes: form.notes }));
    if (v) { setForm(null); r.reload(); void refreshRes(); }
  };
  const del = async (c: Collection) => {
    const withRes = await confirmDialog({ title: t("rs.col.del.t", { t: c.title }), body: esc(t("rs.col.del.d")), confirm: t("rs.col.del.keep") });
    if (!withRes) return;
    const tk = await act(commands.researchPlanDeleteCollection(c.id, false)); if (!tk) return;
    const n = await act(commands.researchExecuteDeleteCollection(tk)); if (n !== null) { toast(t("rs.col.deleted")); r.reload(); void refreshRes(); }
  };
  return <>
    <div className="dv-acts"><button type="button" className="btn btn--primary" onClick={() => setForm({ id: null, title: "", description: "", projectId: "", tags: "", notes: "" })}>{t("rs.col.new")}</button></div>
    {form && <div className="rs-form vs-plan">
      <label className="vs-q">{t("rs.col.title")}<input required maxLength={120} value={form.title} onChange={(e) => setForm({ ...form, title: e.target.value })} /></label>
      <label className="vs-q">{t("rs.col.desc")}<textarea rows={2} maxLength={1000} value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} /></label>
      <label className="vs-q">{t("rs.f.project")}<select value={form.projectId} onChange={(e) => setForm({ ...form, projectId: e.target.value })}><option value="">{t("rs.none")}</option>{projectsState().projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
      <label className="vs-q">{t("rs.col.tags")}<input value={form.tags} onChange={(e) => setForm({ ...form, tags: e.target.value })} /></label>
      <label className="vs-q">{t("rs.s.notes")}<textarea rows={3} maxLength={20000} value={form.notes} onChange={(e) => setForm({ ...form, notes: e.target.value })} /></label>
      <div className="dv-acts"><button type="button" className="btn" onClick={() => setForm(null)}>{t("rs.cancel")}</button><button type="button" className="btn btn--primary" disabled={!form.title.trim()} onClick={() => void save()}>{t("rs.save")}</button></div></div>}
    {!r.data ? <p className="uni-empty">{r.err ?? t("rs.loading")}</p> : r.data.length === 0 ? <Empty title={t("rs.col.none")} text={t("rs.col.none.d")} /> :
      <ul className="dv-cards">{r.data.map((c) => <li key={c.id}><h3>{c.title}</h3><p>{c.description || "—"}</p><p className="vs-hint">{projectName(c.projectId)} · {c.tags.join(", ") || "—"} · {when(c.updatedAt)}</p>
        <div className="dv-acts"><a className="btn btn--sm" href={`#/research/sessions/${c.id}`}>{t("rs.col.open")}</a><button type="button" className="btn btn--sm" onClick={() => setForm({ id: c.id, title: c.title, description: c.description, projectId: c.projectId ?? "", tags: c.tags.join(", "), notes: c.notes })}>{t("rs.edit")}</button><button type="button" className="btn btn--sm" onClick={() => void del(c)}>{t("rs.delete")}</button></div></li>)}</ul>}
    <Note>{t("rs.col.note")}</Note>
  </>;
}

// ── providers ──
export function Providers({ s }: { s: Status }) {
  const [keys, setKeys] = useState<Record<string, string>>({});
  const setOn = (p: ResProviderId, on: boolean) => { const set: Settings = { ...s.settings, disabled: on ? s.settings.disabled.filter((x) => x !== p) : [...s.settings.disabled, p] }; void act(commands.researchSetSettings(set)).then((v) => { if (v) setRes(v); }); };
  const saveKey = (p: ResProviderId) => { const k = keys[p] ?? ""; void act(commands.researchSetKey(p, k)).then((v) => { if (v) { setRes(v); setKeys({ ...keys, [p]: "" }); toast(t("rs.pr.keySaved")); } }); };
  return <>
    <Note>{t("rs.pr.lede")}</Note>
    <ul className="dv-cards rs-providers">{s.providers.map((p) => <li key={p.id} data-state={p.state}>
      <h3>{t(`rs.p.${p.id}`)} <small className="mono">{p.host}</small></h3>
      <p>{t(`rs.pk.${p.kind}`)} · <b>{t(`rs.ps.${p.state}`)}</b>{p.lastError ? ` · ${t(p.lastError)}` : ""}</p>
      <p>{t(`rs.pp.${p.id}`)}</p>
      <p className="vs-hint">{t(`rs.price.${p.pricing}`)} · {t("rs.pr.spacing", { s: (p.spacingMs / 1000).toLocaleString(loc()) })}{p.transient ? ` · ${t("rs.pr.transient")}` : ""}</p>
      <label><input type="checkbox" checked={p.enabled} onChange={(e) => setOn(p.id, e.target.checked)} /> {t("rs.pr.enabled")}</label>
      {p.takesKey && <div className="dv-acts"><label className="vs-q">{p.needsKey ? t("rs.pr.key") : t("rs.pr.keyOpt")}<input type="password" autoComplete="off" value={keys[p.id] ?? ""} onChange={(e) => setKeys({ ...keys, [p.id]: e.target.value })} placeholder={p.hasKey ? t("rs.pr.keyStored") : ""} /></label>
        <button type="button" className="btn btn--sm" disabled={!(keys[p.id] ?? "").trim()} onClick={() => saveKey(p.id)}>{t("rs.save")}</button>
        {p.hasKey && <button type="button" className="btn btn--sm" onClick={() => void act(commands.researchClearKey(p.id)).then((v) => { if (v) setRes(v); })}>{t("rs.pr.keyClear")}</button>}</div>}
    </li>)}</ul>
    <Sec title={t("rs.pr.unsupported")}><ul className="vs-list">{s.unsupported.map((u) => <li key={u.name}><b lang="en">{u.name}</b>: {t(u.reasonKey)}</li>)}</ul></Sec>
    <Note>{t("rs.pr.keys")}</Note>
  </>;
}

// ── privacy and usage ──
export function Privacy({ s }: { s: Status }) {
  const set = (patch: Partial<Settings>) => void act(commands.researchSetSettings({ ...s.settings, ...patch })).then((v) => { if (v) setRes(v); });
  const clear = async () => {
    const tk = await act(commands.researchPlanClearTexts()); if (!tk) return;
    if (!await confirmDialog({ title: t("rs.pv.clear.t"), body: esc(t("rs.pv.clear.d")), confirm: t("rs.pv.clear.b"), danger: true })) return;
    const n = await act(commands.researchExecuteClearTexts(tk)); if (n !== null) { toast(t("rs.pv.cleared")); void refreshRes(); }
  };
  return <>
    <Sec title={t("rs.pv.settings")}>
      <label><input type="checkbox" checked={s.settings.history} onChange={(e) => set({ history: e.target.checked })} /> {t("rs.pv.history")}</label>
      <label className="vs-q">{t("rs.pv.retention")}<select value={s.settings.retentionDays} onChange={(e) => set({ retentionDays: Number(e.target.value) })}>{[0, 30, 90, 180, 365].map((d) => <option key={d} value={d}>{d ? t("rs.days", { n: d }) : t("rs.pv.forever")}</option>)}</select></label>
      <label><input type="checkbox" checked={s.settings.keepText} onChange={(e) => set({ keepText: e.target.checked })} /> {t("rs.pv.keepText")}</label>
      <label><input type="checkbox" checked={s.settings.notify} onChange={(e) => set({ notify: e.target.checked })} /> {t("rs.pv.notify")}</label>
      <label><input type="checkbox" checked={s.settings.home} onChange={(e) => set({ home: e.target.checked })} /> {t("rs.pv.home")}</label>
    </Sec>
    <Sec title={t("rs.pv.stored")}><ul className="vs-list">{["what", "text", "plain", "never", "brave", "graph", "private"].map((k) => <li key={k}>{t(`rs.pv.s.${k}`)}</li>)}</ul>
      <Facts rows={[[t("rs.pv.sessions"), s.sessions], [t("rs.pv.textBytes"), mb(s.textBytes)]]} />
      <div className="dv-acts"><button type="button" className="btn" onClick={() => void clear()}>{t("rs.pv.clear.b")}</button><a className="btn" href="#/research/sessions">{t("rs.pv.delete")}</a></div></Sec>
    <Sec title={t("rs.pv.usage")}>{s.usage.length === 0 ? <p className="uni-empty">{t("rs.pv.noUsage")}</p> : <Facts rows={s.usage.map(([p, n]) => [t(`rs.p.${p}`), t("rs.pv.requests", { n })])} />}<Note>{t("rs.pv.usage.d")}</Note></Sec>
  </>;
}
