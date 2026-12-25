// Phase 27 — one note: title, toolbar, the editor (formatted / source / reading), autosave with conflict handling and
// the side panels (links, history, writing assistant, attachments, details). Only one editor exists at a time; it is
// destroyed with its listeners when the note closes. A save that failed is never shown as saved.
import { useEffect, useMemo, useRef, useState } from "react";
import { commands, type NtAiTask, type NtDetail_Serialize as Detail, type NtSaved, type NtAiPlan_Serialize as AiPlan, type NtRevision, type NtDiff, type NtLink_Serialize as Link } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { esc } from "../../core/dom";
import { counts, notesState, vars } from "../../core/notes";
import { moduleOff } from "../../core/modules";
import { takeTranscripts, voiceStatus } from "../../voice/live";
import { projectsState } from "../../projects/live";
import { Reader } from "./reader";
import { Dialog, Icon, Loading, Note, act, err, go, kb, projectName, when } from "./ui";
import type { Ed, Slash } from "./cm";

type Mode = "rich" | "source" | "read";
type SaveState = "saved" | "dirty" | "saving" | "failed" | "conflict";
type Panel = "links" | "history" | "ai" | "files" | "info" | "";

let modeMemory: Mode = "rich";

export function Editor({ id, focus, setFocus }: { id: number; focus: boolean; setFocus: (on: boolean) => void }) {
  const [d, setD] = useState<Detail | null>(null);
  const [e, setE] = useState<string | null>(null);
  const reload = () => commands.notesGet(id).then((x) => { setD(x); setE(null); }, (x) => setE(err(x)));
  useEffect(() => { void reload(); }, [id]); // eslint-disable-line react-hooks/exhaustive-deps
  if (e) return <div className="lstate" role="alert"><h2>{t("nt.err.open")}</h2><p>{e}</p></div>;
  if (!d) return <Loading />;
  return <Doc key={`${id}`} d={d} reload={reload} focus={focus} setFocus={setFocus} />;
}

function Doc({ d, reload, focus, setFocus }: { d: Detail; reload: () => Promise<unknown>; focus: boolean; setFocus: (on: boolean) => void }) {
  const id = d.note.id; const trashed = d.note.trashedAt != null;
  const set = notesState()?.settings;
  const [mode, setMode] = useState<Mode>(trashed ? "read" : modeMemory);
  const [title, setTitle] = useState(d.note.title);
  const [body, setBody] = useState(d.body);
  const [state, setState] = useState<SaveState>("saved");
  const [panel, setPanel] = useState<Panel>("");
  const [conflictRev, setConflictRev] = useState(0);
  const host = useRef<HTMLDivElement>(null);
  const ed = useRef<Ed | null>(null);
  // what is on screen vs. what the database holds
  const cur = useRef({ title: d.note.title, body: d.body });
  const base = useRef(d.note.revision);
  const savedText = useRef({ title: d.note.title, body: d.body });
  const busy = useRef(false); const again = useRef(false); const timer = useRef(0); const first = useRef(0); const retry = useRef(0);
  const stateRef = useRef<SaveState>("saved"); stateRef.current = state;

  async function save(keep = false): Promise<boolean> {
    clearTimeout(timer.current); timer.current = 0; first.current = 0;
    if (trashed || stateRef.current === "conflict") return false;
    const { title: tt, body: bb } = cur.current;
    if (!keep && tt === savedText.current.title && bb === savedText.current.body) { setState("saved"); return true; }
    if (!tt.trim()) { setState("failed"); return false; }
    if (busy.current) { again.current = true; return false; }
    busy.current = true; setState("saving");
    let r: NtSaved | null = null; let failed = false;
    try { r = await commands.notesSave({ id, base: base.current, title: tt, body: bb, keep }); } catch (x) { failed = true; toast(err(x)); }
    busy.current = false;
    if (failed || !r) { setState("failed"); retry.current = Math.min(30_000, (retry.current || 2000) * 2); timer.current = window.setTimeout(() => void save(), retry.current); return false; }
    retry.current = 0;
    if (r.conflict) { setConflictRev(r.revision); setState("conflict"); return false; }
    base.current = r.revision; savedText.current = { title: tt, body: bb };
    const dirty = cur.current.title !== tt || cur.current.body !== bb;
    setState(dirty ? "dirty" : "saved");
    if (again.current || dirty) { again.current = false; schedule(); }
    return true;
  }
  const saveRef = useRef(save); saveRef.current = save;
  function schedule() {
    if (stateRef.current === "conflict") return;
    setState((s) => (s === "saving" ? s : "dirty"));
    const wait = set?.autosaveMs ?? 900; clearTimeout(timer.current);
    if (!first.current) first.current = Date.now();
    // a long burst of typing is still saved at least every 8 s
    const left = Math.max(0, 8000 - (Date.now() - first.current));
    timer.current = window.setTimeout(() => void saveRef.current(), Math.min(wait, left));
  }
  const changed = (text: string) => { cur.current.body = text; setBody(text); schedule(); };

  // the editor (lazy chunk) lives as long as this note is open
  useEffect(() => {
    if (mode === "read" || !host.current) return;
    let dead = false;
    void import("./cm").then((m) => {
      if (dead || !host.current) return;
      ed.current = m.createEditor(host.current, cur.current.body, mode === "rich", {
        onChange: changed, onSave: () => void saveRef.current(true),
        titles: (q) => commands.notesTitles(q).then((l) => l.filter((x) => x.id !== id).map((x) => ({ label: x.title }))),
        slash: () => slashCommands(m), label: t("nt.ed.body"), placeholder: t("nt.ed.ph"),
      });
      ed.current.view.focus();
    });
    return () => { dead = true; ed.current?.destroy(); ed.current = null; };
  }, [mode === "read"]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (mode !== "read") ed.current?.setMode(mode === "rich"); modeMemory = mode === "read" ? modeMemory : mode; }, [mode]);
  // leaving the note, hiding the window or closing S: what is pending is saved now
  useEffect(() => {
    const flush = () => { if (document.visibilityState === "hidden") void saveRef.current(); };
    document.addEventListener("visibilitychange", flush); window.addEventListener("pagehide", () => void saveRef.current());
    return () => { document.removeEventListener("visibilitychange", flush); clearTimeout(timer.current); void saveRef.current(); };
  }, []);

  function slashCommands(m: typeof import("./cm")): Slash[] {
    const s = (id: string, run: Slash["run"]): Slash => ({ id: t(`nt.sl.${id}`), label: t(`nt.sl.${id}.l`), detail: t(`nt.sl.${id}.d`), run });
    return [
      s("h1", (v) => m.linePrefix(v, "# ")), s("h2", (v) => m.linePrefix(v, "## ")), s("h3", (v) => m.linePrefix(v, "### ")),
      s("list", (v) => m.linePrefix(v, "- ")), s("num", (v) => m.linePrefix(v, (i) => `${i + 1}. `)), s("check", (v) => m.linePrefix(v, "- [ ] ")),
      s("quote", (v) => m.linePrefix(v, "> ")), s("code", (v) => m.insertBlock(v, "```\n\n```\n", 4)), s("table", (v) => m.insertBlock(v, t("nt.ed.table"))),
      s("rule", (v) => m.insertBlock(v, "---\n")), s("link", (v) => m.linkText(v)), s("wiki", (v) => m.insertBlock(v, "[[]]", 2)),
      s("date", (v) => m.insertBlock(v, vars().date)), s("image", () => void attach(true)),
    ];
  }
  const run = (f: (m: typeof import("./cm"), v: import("@codemirror/view").EditorView) => void) => { const v = ed.current?.view; if (!v) return; void import("./cm").then((m) => f(m, v)); };

  // ── actions ──
  async function attach(copy: boolean) {
    const a = await act(commands.notesAttachFile(id, copy)); if (!a) return;
    if (a.previewable) run((m, v) => m.insertBlock(v, `![${a.name.replace(/[[\]]/g, "")}](s-file:${a.id})\n`));
    toast(t("nt.att.added")); void reload();
  }
  async function template() { setPicker(true); }
  const [picker, setPicker] = useState(false);
  async function trash() { await save(); if (await act(commands.notesTrash(id)) !== null) { toast(t("nt.trashed")); go("#/notes/all"); } }
  const onTask = (at: number, on: boolean) => {
    const b = cur.current.body; if (at < 0 || b[at] !== "[") return;
    const next = b.slice(0, at + 1) + (on ? " " : "x") + b.slice(at + 2);
    cur.current.body = next; setBody(next); ed.current?.setText(next); schedule();
  };
  const onWiki = (title: string) => {
    const l = d.links.find((x) => x.label === title);
    if (l?.targetId) go(`#/notes/note/${l.targetId}`);
    else if (l?.state === "ambiguous") setPanel("links");
    else void (async () => { if (await confirmDialog({ title: t("nt.wiki.newT", { t: title }), body: `<p>${esc(t("nt.wiki.newB"))}</p>`, confirm: t("nt.wiki.new") })) { const n = await act(commands.notesCreate({ title, body: "", spaceId: d.note.spaceId, folderId: d.note.folderId, projectId: d.note.projectId, tags: [], sources: [] })); if (n) { await reload(); go(`#/notes/note/${n}`); } } })();
  };
  async function reloadTheirs() { const x = await act(commands.notesGet(id)); if (!x) return; base.current = x.note.revision; cur.current = { title: x.note.title, body: x.body }; savedText.current = { ...cur.current }; setTitle(x.note.title); setBody(x.body); ed.current?.setText(x.body); setState("saved"); }
  async function keepMine() { base.current = conflictRev; setState("dirty"); stateRef.current = "dirty"; await save(true); }
  async function copyMine() { const n = await act(commands.notesCreate({ title: `${cur.current.title} (${t("nt.cf.copy")})`.slice(0, 200), body: cur.current.body, spaceId: d.note.spaceId, folderId: d.note.folderId, projectId: d.note.projectId, tags: d.note.tags, sources: [] })); if (n) { await reloadTheirs(); go(`#/notes/note/${n}`); } }

  const c = useMemo(() => counts(body), [body]);
  const width = `${set?.width ?? 76}ch`;
  return <div className="nt-doc" data-focus={focus || undefined} style={{ ["--nt-w" as string]: width, ["--nt-fs" as string]: `${set?.fontSize ?? 16}px`, ["--nt-lh" as string]: String((set?.lineHeight ?? 165) / 100) }}>
    <div className="nt-main">
      {trashed && <Note warn>{t("nt.inTrash")} <button type="button" className="btn btn--sm" onClick={() => void act(commands.notesRestore(id)).then(() => reload())}>{t("nt.restore")}</button></Note>}
      {state === "conflict" && <div className="dv-warn nt-conflict" role="alert"><p>{t("nt.cf.text")}</p><div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void reloadTheirs()}>{t("nt.cf.theirs")}</button><button type="button" className="btn btn--sm" onClick={() => void copyMine()}>{t("nt.cf.copyMine")}</button><button type="button" className="btn btn--sm" onClick={() => void keepMine()}>{t("nt.cf.mine")}</button></div></div>}
      <div className="nt-bar" role="toolbar" aria-label={t("nt.ed.toolbar")}>
        <div className="seg" role="radiogroup" aria-label={t("nt.ed.mode")}>{(["rich", "source", "read"] as Mode[]).map((m) => <button key={m} type="button" role="radio" aria-checked={mode === m} disabled={trashed && m !== "read"} onClick={() => setMode(m)}>{t(`nt.mode.${m}`)}</button>)}</div>
        {mode !== "read" && <span className="nt-tools">
          <select aria-label={t("nt.ed.heading")} value="" onChange={(ev) => { const n = Number(ev.target.value); run((m, v) => m.linePrefix(v, n ? `${"#".repeat(n)} ` : "")); }}><option value="" disabled>{t("nt.ed.heading")}</option><option value="1">H1</option><option value="2">H2</option><option value="3">H3</option></select>
          {([["b", "**", "nt.ed.bold"], ["i", "*", "nt.ed.italic"], ["s", "~~", "nt.ed.strike"], ["c", "`", "nt.ed.inline"]] as const).map(([k, mk, label]) => <button key={k} type="button" className="btn btn--sm btn--ghost nt-tb" data-tb={k} aria-label={t(label)} title={t(label)} onClick={() => run((m, v) => m.wrap(v, mk))}><span aria-hidden="true">{k === "b" ? "B" : k === "i" ? "I" : k === "s" ? "S" : "</>"}</span></button>)}
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => run((m, v) => m.linePrefix(v, "- "))}>{t("nt.ed.list")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => run((m, v) => m.linePrefix(v, (i) => `${i + 1}. `))}>{t("nt.ed.num")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => run((m, v) => m.linePrefix(v, "- [ ] "))}>{t("nt.ed.check")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => run((m, v) => m.insertBlock(v, t("nt.ed.table")))}>{t("nt.ed.tbl")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => run((m, v) => m.linkText(v))}>{t("nt.ed.link")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => run((m, v) => m.insertBlock(v, "```\n\n```\n", 4))}>{t("nt.ed.codeBlock")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => void attach(true)}>{t("nt.ed.attach")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => run((m, v) => m.insertBlock(v, vars().date))}>{t("nt.ed.date")}</button>
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => void template()}>{t("nt.ed.template")}</button>
          <button type="button" className="btn btn--sm btn--ghost btn--icon" aria-label={t("nt.ed.undo")} title={t("nt.ed.undo")} onClick={() => run((_, v) => void import("@codemirror/commands").then((x) => x.undo(v)))}><Icon id="undo" /></button>
          <button type="button" className="btn btn--sm btn--ghost btn--icon" aria-label={t("nt.ed.redo")} title={t("nt.ed.redo")} onClick={() => run((_, v) => void import("@codemirror/commands").then((x) => x.redo(v)))}><Icon id="redo" /></button>
        </span>}
        <span className="nt-state" data-s={state} role="status" aria-live="polite">{t(`nt.st.${state}`)}</span>
      </div>
      <label className="nt-title"><span className="sr-only">{t("nt.ed.title")}</span><input value={title} maxLength={200} readOnly={trashed} onChange={(ev) => { setTitle(ev.target.value); cur.current.title = ev.target.value; schedule(); }} onKeyDown={(ev) => { if (ev.key === "Enter") { ev.preventDefault(); ed.current?.view.focus(); } }} /></label>
      {mode === "read" ? <Reader body={body} onWiki={onWiki} onTask={trashed ? undefined : onTask} /> : <div ref={host} className="nt-cm" data-mode={mode} />}
      <p className="nt-count" aria-live="off">{t("nt.count", { w: c.words.toLocaleString(), c: c.chars.toLocaleString(), m: c.minutes })}</p>
    </div>
    {!focus && <aside className="nt-side" aria-label={t("nt.side")}>
      <div className="nt-side__tabs" role="tablist" aria-label={t("nt.side")}>{(["links", "history", "ai", "files", "info"] as Panel[]).map((p) => <button key={p} type="button" role="tab" aria-selected={panel === p} onClick={() => setPanel(panel === p ? "" : p)}>{t(`nt.p.${p}`)}{p === "links" && d.backlinks.length ? ` (${d.backlinks.length})` : ""}</button>)}
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => setFocus(true)}>{t("nt.focus")}</button></div>
      {panel === "links" && <Links d={d} reload={reload} />}
      {panel === "history" && <History id={id} base={base} onRestored={async () => { await reloadTheirs(); }} />}
      {panel === "ai" && <Ai id={id} base={base} ed={ed} cur={cur} disabled={trashed} save={() => save()} onApplied={schedule} setBody={(b) => { cur.current.body = b; setBody(b); ed.current?.setText(b); schedule(); }} />}
      {panel === "files" && <Files d={d} reload={reload} attach={attach} insert={(md) => run((m, v) => m.insertBlock(v, md))} />}
      {panel === "info" && <Info d={d} reload={reload} trash={trash} />}
      {panel === "" && <p className="uni-note">{t("nt.p.hint")}</p>}
    </aside>}
    {focus && <button type="button" className="btn btn--sm nt-unfocus" onClick={() => setFocus(false)}>{t("nt.unfocus")}</button>}
    {picker && <TemplatePicker onClose={() => setPicker(false)} onPick={(text) => { setPicker(false); run((m, v) => m.insertBlock(v, text)); }} title={title} project={projectName(d.note.projectId)} />}
  </div>;
}

export function TemplatePicker({ onClose, onPick, title, project }: { onClose: () => void; onPick: (text: string) => void; title: string; project: string }) {
  const [l, setL] = useState<Awaited<ReturnType<typeof commands.notesListTemplates>> | null>(null);
  useEffect(() => { void commands.notesListTemplates().then(setL, () => setL([])); }, []);
  return <Dialog title={t("nt.tpl.pick")} onClose={onClose}>
    {!l ? <Loading /> : <ul className="nt-pick">{l.map((x) => <li key={x.id ?? x.base}><button type="button" className="linkbtn" onClick={() => void act(commands.notesFillTemplate(x.body, vars(title, project))).then((s) => { if (s != null) onPick(s); })}>{x.name}</button></li>)}</ul>}
    <div className="dlg__acts"><button type="button" className="btn" onClick={onClose}>{t("nt.cancel")}</button></div></Dialog>;
}

function Links({ d, reload }: { d: Detail; reload: () => Promise<unknown> }) {
  const bind = async (l: Link, target: number) => { if (await act(commands.notesBindLink(d.note.id, l.key, target)) !== null) void reload(); };
  return <div className="nt-panel">
    <h3>{t("nt.l.out")}</h3>
    {!d.links.length ? <p className="uni-empty">{t("nt.l.none")}</p> : <ul className="nt-ul">{d.links.map((l) => <li key={l.key} data-state={l.state}>
      {l.targetId ? <a href={`#/notes/note/${l.targetId}`}>{l.targetTitle}</a> : <span>{l.label}</span>}
      <small>{t(`nt.ls.${l.state}`)}{l.targetTitle && l.targetTitle !== l.label ? ` · [[${l.label}]]` : ""}</small>
      {l.state === "ambiguous" && <span className="nt-cands" role="group" aria-label={t("nt.l.pick")}>{l.candidates.map((c) => <button key={c.id} type="button" className="btn btn--sm" onClick={() => void bind(l, c.id)}>{c.title} · {when(c.updatedAt)}</button>)}</span>}
    </li>)}</ul>}
    <h3>{t("nt.l.back", { n: d.backlinks.length })}</h3>
    {!d.backlinks.length ? <p className="uni-empty">{t("nt.l.noBack")}</p> : <ul className="nt-ul">{d.backlinks.map((b) => <li key={b.id}><a href={`#/notes/note/${b.id}`}>{b.title}</a></li>)}</ul>}
    {d.knowledge.length > 0 && <><h3>{t("nt.l.kn")}</h3><ul className="nt-ul">{d.knowledge.map((k, i) => <li key={i}>{k.targetId ? <a href={k.kind === "note" ? `#/notes/note/${k.targetId}` : `#/knowledge/documents/${k.targetId}`}>{k.title}</a> : <span>{k.title}</span>}{k.broken && <small>{t("nt.ls.broken")}</small>}</li>)}</ul></>}
    <h3>{t("nt.l.related")}</h3>
    {!d.related.length ? <p className="uni-empty">{t("nt.l.noRelated")}</p> : <ul className="nt-ul">{d.related.map((b) => <li key={b.id}><a href={`#/notes/note/${b.id}`}>{b.title}</a></li>)}</ul>}
    <Note>{t("nt.l.note")}</Note>
    <p><a href={`#/notes/graph/${d.note.id}`}>{t("nt.l.graph")}</a></p>
  </div>;
}

function History({ id, base, onRestored }: { id: number; base: React.MutableRefObject<number>; onRestored: () => Promise<void> }) {
  const [list, setList] = useState<NtRevision[] | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [diff, setDiff] = useState<NtDiff | null>(null);
  const load = () => commands.notesGetRevisions(id).then(setList, () => setList([]));
  useEffect(() => { void load(); }, [id]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (sel == null) { setDiff(null); return; } void commands.notesCompare(id, sel, 0).then(setDiff, () => setDiff(null)); }, [sel, id]);
  const restore = async (r: number) => {
    if (!(await confirmDialog({ title: t("nt.h.restoreT"), body: `<p>${esc(t("nt.h.restoreB"))}</p>`, confirm: t("nt.h.restore") }))) return;
    const s = await act(commands.notesRevert(id, r, base.current)); if (!s) return;
    if (s.conflict) { toast(t("nt.cf.short")); return; }
    toast(t("nt.h.restored")); setSel(null); await onRestored(); void load();
  };
  const label = async () => { const l = window.prompt?.(t("nt.h.labelAsk")) ?? null; if (l == null) return; if (await act(commands.notesLabelRevision(id, 0, l)) !== null) void load(); };
  return <div className="nt-panel">
    <div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void label()}>{t("nt.h.label")}</button></div>
    {!list ? <Loading /> : !list.length ? <p className="uni-empty">{t("nt.h.none")}</p> : <ul className="nt-ul">{list.map((r) => <li key={r.id} aria-current={sel === r.id || undefined}>
      <button type="button" className="linkbtn" onClick={() => setSel(sel === r.id ? null : r.id)}>{when(r.createdAt)}</button>
      <small>{[t(`nt.h.r.${r.reason}`), r.label, t("nt.h.chars", { n: r.chars.toLocaleString() })].filter(Boolean).join(" · ")}</small>
    </li>)}</ul>}
    {diff && sel != null && <div className="nt-diff"><p className="uni-meta">{t("nt.h.diff", { a: diff.added, r: diff.removed })}{diff.coarse ? ` · ${t("nt.h.coarse")}` : ""}</p>
      <pre tabIndex={0} aria-label={t("nt.h.diffLabel")}>{diff.lines.map((l, i) => <span key={i} data-op={l.op}>{l.op === "skip" ? t("nt.h.skip", { n: l.text }) : `${l.op === "add" ? "+ " : l.op === "remove" ? "- " : "  "}${l.text}`}{"\n"}</span>)}</pre>
      <div className="dv-acts"><button type="button" className="btn btn--sm btn--primary" onClick={() => void restore(sel)}>{t("nt.h.restore")}</button></div>
      <Note>{t("nt.h.legend")}</Note></div>}
    <Note>{t("nt.h.note")}</Note>
  </div>;
}

const TASKS: NtAiTask[] = ["summarize", "improve", "grammar", "translateEn", "translateTr", "outline", "expand", "shorten", "explainCode", "questions", "keyPoints", "checklist"];
function Ai({ id, base, ed, cur, disabled, save, setBody }: { id: number; base: React.MutableRefObject<number>; ed: React.MutableRefObject<Ed | null>; cur: React.MutableRefObject<{ title: string; body: string }>; disabled: boolean; save: () => Promise<boolean>; onApplied: () => void; setBody: (b: string) => void }) {
  const [task, setTask] = useState<NtAiTask>("summarize");
  const [plan, setPlan] = useState<AiPlan | null>(null);
  const [sel, setSel] = useState<{ from: number; to: number; text: string } | null>(null);
  const [answer, setAnswer] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => () => { if (plan) void commands.notesAiDrop(plan.request.token).catch(() => {}); }, [plan]);
  const off = moduleOff("assistant");
  const pick = (whole: boolean) => {
    const v = ed.current?.view;
    if (whole || !v) return { from: 0, to: cur.current.body.length, text: cur.current.body };
    const r = v.state.selection.main; return r.empty ? null : { from: r.from, to: r.to, text: v.state.sliceDoc(r.from, r.to) };
  };
  const prepare = async (whole: boolean) => {
    const s = pick(whole); if (!s || !s.text.trim()) { toast(t("nt.ai.noSel")); return; }
    if (!(await save())) { toast(t("nt.ai.saveFirst")); return; }
    setBusy(true); const p = await act(commands.notesAiPlan(id, base.current, s.text, task)); setBusy(false);
    if (p) { setSel(s); setPlan(p); setAnswer(null); }
  };
  const send = async () => {
    if (!plan || !sel) return; const tk = plan.request.token; setPlan(null); setBusy(true);
    const a = await act(commands.notesAiRun(tk, sel.text)); setBusy(false);
    if (a != null) setAnswer(a);
  };
  // the suggestion goes into the note only by the user's choice, and only where the chosen text still is
  const apply = (how: "replace" | "below") => {
    if (answer == null || !sel) return;
    const b = cur.current.body;
    if (b.slice(sel.from, sel.to) !== sel.text) { toast(t("nt.ai.moved")); return; }
    const next = how === "replace" ? b.slice(0, sel.from) + answer + b.slice(sel.to) : `${b.slice(0, sel.to)}\n\n${answer}\n${b.slice(sel.to)}`;
    setBody(next); setAnswer(null); setSel(null); toast(t("nt.ai.applied"));
  };
  if (off) return <div className="nt-panel"><p className="uni-empty">{t("nt.ai.off")}</p></div>;
  return <div className="nt-panel">
    <label className="field"><span>{t("nt.ai.task")}</span><select value={task} onChange={(e) => setTask(e.target.value as NtAiTask)}>{TASKS.map((x) => <option key={x} value={x}>{t(`nt.ai.t.${x}`)}</option>)}</select></label>
    <div className="dv-acts"><button type="button" className="btn btn--sm" disabled={busy || disabled} onClick={() => void prepare(false)}>{t("nt.ai.sel")}</button><button type="button" className="btn btn--sm btn--ghost" disabled={busy || disabled} onClick={() => void prepare(true)}>{t("nt.ai.whole")}</button></div>
    <Note>{t("nt.ai.note")}</Note>
    {plan && <div className="vs-plan rs-consent" data-external={plan.request.external} role="group" aria-label={t("nt.ai.consent")} tabIndex={-1} ref={(el) => el?.focus()}>
      <h3>{t(plan.request.external ? "nt.ai.out" : "nt.ai.here")}</h3>
      <dl className="dv-facts">{[[t("nt.ai.provider"), plan.request.provider], [t("nt.ai.model"), plan.request.model], [t("nt.ai.host"), plan.request.host], [t("nt.ai.cost"), plan.request.paid ? t("nt.ai.paid", { n: plan.request.maxAnswerTokens }) : t("nt.ai.free")], [t("nt.ai.chars"), (plan.system.length + plan.prompt.length).toLocaleString()]].map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
      <details><summary>{t("nt.ai.exact")}</summary><pre className="vs-pre" tabIndex={0}>{plan.system}{"\n\n"}{plan.prompt}</pre></details>
      <p className="uni-note">{t("nt.ai.bound")}</p>
      <div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => { void commands.notesAiDrop(plan.request.token); setPlan(null); }}>{t("nt.cancel")}</button><button type="button" className="btn btn--sm btn--primary" onClick={() => void send()}>{t(plan.request.external ? "nt.ai.sendOut" : "nt.ai.send")}</button></div></div>}
    {busy && !plan && <p className="uni-empty" role="status">{t("nt.ai.busy")}</p>}
    {answer != null && <div className="nt-sugg"><h3>{t("nt.ai.sugg")}</h3>
      <label className="field"><span className="sr-only">{t("nt.ai.sugg")}</span><textarea rows={10} value={answer} onChange={(e) => setAnswer(e.target.value)} /></label>
      <div className="dv-acts"><button type="button" className="btn btn--sm btn--primary" onClick={() => apply("replace")}>{t("nt.ai.replace")}</button><button type="button" className="btn btn--sm" onClick={() => apply("below")}>{t("nt.ai.below")}</button>
        <button type="button" className="btn btn--sm btn--ghost" onClick={() => void navigator.clipboard.writeText(answer).then(() => toast(t("nt.copied")))}>{t("nt.ai.copy")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => { setAnswer(null); setSel(null); }}>{t("nt.ai.reject")}</button></div></div>}
    <Voice ed={ed} />
  </div>;
}

/** Voice note: the existing push-to-talk session; the text is a draft until the user inserts it. No audio is kept. */
function Voice({ ed }: { ed: React.MutableRefObject<Ed | null> }) {
  const [draft, setDraft] = useState<string | null>(null);
  const [listening, setListening] = useState(false);
  useEffect(() => () => { setListening(false); }, []);
  if (moduleOff("voice")) return null;
  const start = async () => {
    const off = takeTranscripts((tr) => { off(); setListening(false); setDraft(tr.text); void commands.voiceCancel().catch(() => {}); });
    setListening(true);
    try { await commands.voiceStart("button"); } catch (e) { off(); setListening(false); toast(err(e) || t("nt.v.off")); }
  };
  const s = voiceStatus();
  return <div className="nt-voice"><h3>{t("nt.v.title")}</h3>
    {draft == null ? <><button type="button" className="btn btn--sm" disabled={listening} onClick={() => void start()}><Icon id="mic" /> {listening ? t("nt.v.listening") : t("nt.v.start")}</button>
      {listening && <button type="button" className="btn btn--sm btn--ghost" onClick={() => { setListening(false); void commands.voiceCancel().catch(() => {}); }}>{t("nt.cancel")}</button>}
      <p className="uni-meta">{s ? t(`nt.v.s.${s.state === "disabled" ? "off" : "on"}`) : t("nt.v.s.unknown")}</p></>
      : <><label className="field"><span>{t("nt.v.draft")}</span><textarea rows={4} value={draft} onChange={(e) => setDraft(e.target.value)} /></label>
        <div className="dv-acts"><button type="button" className="btn btn--sm btn--primary" onClick={() => { const v = ed.current?.view; if (v) void import("./cm").then((m) => m.insertBlock(v, draft)); setDraft(null); }}>{t("nt.v.insert")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => setDraft(null)}>{t("nt.v.drop")}</button></div></>}
    <p className="uni-note">{t("nt.v.note")}</p></div>;
}

function Files({ d, reload, attach, insert }: { d: Detail; reload: () => Promise<unknown>; attach: (copy: boolean) => Promise<void>; insert: (md: string) => void }) {
  const vision = async () => {
    const s = await commands.visionGetStatus().catch(() => null);
    const img = s?.image; if (!img) { toast(t("nt.att.noVision")); return; }
    if (!(await confirmDialog({ title: t("nt.att.visionT"), body: `<p>${esc(t("nt.att.visionB"))}</p>`, confirm: t("nt.att.add") }))) return;
    const a = await act(commands.notesAttachVision(d.note.id, img.id, img.rev)); if (!a) return;
    insert(`![S Vision](s-file:${a.id})\n`); void reload();
  };
  const remove = async (id: string, name: string) => {
    if (!(await confirmDialog({ title: t("nt.att.rmT", { t: name }), body: `<p>${esc(t("nt.att.rmB"))}</p>`, confirm: t("nt.att.rm"), danger: true }))) return;
    if (await act(commands.notesDetach(id)) !== null) void reload();
  };
  const st = notesState();
  return <div className="nt-panel">
    <div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void attach(true)}>{t("nt.att.copy")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void attach(false)}>{t("nt.att.ref")}</button>{!moduleOff("vision") && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void vision()}>{t("nt.att.vision")}</button>}</div>
    {!d.attachments.length ? <p className="uni-empty">{t("nt.att.none")}</p> : <ul className="nt-ul">{d.attachments.map((a) => <li key={a.id}>
      <span>{a.name}</span><small>{[a.copy ? t("nt.att.inS") : t("nt.att.outside"), kb(a.size), !a.available ? t("nt.att.gone") : "", a.changed ? t("nt.att.changed") : ""].filter(Boolean).join(" · ")}</small>
      {!a.copy && a.path && <small className="nt-path">{a.path}</small>}
      <span className="dv-acts">{a.previewable && <button type="button" className="btn btn--sm btn--ghost" onClick={() => insert(`![${a.name.replace(/[[\]]/g, "")}](s-file:${a.id})\n`)}>{t("nt.att.insert")}</button>}<button type="button" className="btn btn--sm btn--ghost" onClick={() => void remove(a.id, a.name)}>{t("nt.att.rm")}</button></span></li>)}</ul>}
    {st && <p className="uni-meta">{t("nt.att.total", { u: kb(st.fileBytes), l: kb(st.fileLimit) })}</p>}
    <Note>{t("nt.att.note")}</Note></div>;
}

function Info({ d, reload, trash }: { d: Detail; reload: () => Promise<unknown>; trash: () => Promise<void> }) {
  const n = d.note; const st = notesState();
  const [tags, setTags] = useState(n.tags.join(", "));
  const ch = async (c: Parameters<typeof commands.notesChange>[1]) => { if (await act(commands.notesChange(n.id, c)) !== null) void reload(); };
  const folders = (st?.folders ?? []).filter((f) => f.spaceId === n.spaceId);
  const memory = async () => {
    if (moduleOff("intelligence")) { toast(t("nt.mem.off")); return; }
    const text = (window.getSelection()?.toString() ?? "").trim() || d.body.slice(0, 600).trim();
    if (!text) return;
    if (!(await confirmDialog({ title: t("nt.mem.t"), body: `<p>${esc(t("nt.mem.b"))}</p><blockquote>${esc(text.slice(0, 600))}</blockquote>`, confirm: t("nt.mem.do") }))) return;
    const r = await act(commands.intelCreateMemory({ category: "note", content: text.slice(0, 600), projectId: n.projectId, sourceRef: null, pinned: false, assistantUse: false, retention: "keep" }, false));
    if (r) toast(t("nt.mem.ok"));
  };
  const exp = async (format: "markdown" | "text" | "html") => {
    const p = await act(commands.notesPlanExport({ what: { kind: "notes", ids: [n.id] }, format, attachments: true })); if (!p) return;
    const r = await act(commands.notesRunExport(p.token)); if (r) toast(t("nt.ex.done", { f: r.folder }));
  };
  return <div className="nt-panel">
    <div className="dv-acts"><button type="button" className="btn btn--sm" aria-pressed={n.favorite} onClick={() => void ch({ kind: "favorite", on: !n.favorite })}>{t(n.favorite ? "nt.unfav" : "nt.fav")}</button>
      <button type="button" className="btn btn--sm" aria-pressed={n.pinned} onClick={() => void ch({ kind: "pinned", on: !n.pinned })}>{t(n.pinned ? "nt.unpin" : "nt.pin")}</button>
      <button type="button" className="btn btn--sm" onClick={() => void ch({ kind: "archived", on: !n.archived })}>{t(n.archived ? "nt.unarchive" : "nt.archive")}</button></div>
    <label className="field"><span>{t("nt.i.space")}</span><select value={n.spaceId ?? ""} onChange={(e) => void ch({ kind: "place", space: e.target.value || null, folder: null })}><option value="">{t("nt.i.noSpace")}</option>{st?.spaces.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}</select></label>
    {n.spaceId && <label className="field"><span>{t("nt.i.folder")}</span><select value={n.folderId ?? ""} onChange={(e) => void ch({ kind: "place", space: n.spaceId, folder: e.target.value || null })}><option value="">{t("nt.i.root")}</option>{folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select></label>}
    <label className="field"><span>{t("nt.i.project")}</span><select value={n.projectId ?? ""} onChange={(e) => void ch({ kind: "project", id: e.target.value || null })}><option value="">{t("nt.i.noProject")}</option>{projectsState().projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
    <label className="field"><span>{t("nt.i.tags")}</span><input value={tags} maxLength={500} placeholder={t("nt.i.tagsPh")} onChange={(e) => setTags(e.target.value)} onBlur={() => { const v = tags.split(",").map((x) => x.trim()).filter(Boolean); if (v.join(",") !== n.tags.join(",")) void ch({ kind: "tags", tags: v }); }} /></label>
    {d.sources.length > 0 && <><h3>{t("nt.i.sources")}</h3><ul className="nt-ul">{d.sources.map((s, i) => <li key={i}><span>{s.kind === "web" ? s.title || s.url : s.kind === "research" ? s.title : s.kind === "session" ? s.name : s.kind === "vision" ? s.title : t("nt.src.voice")}</span>
      <small>{s.kind === "web" ? [s.url, s.doi ? `DOI ${s.doi}` : "", s.accessedAt ? t("nt.src.read", { t: when(s.accessedAt) }) : t("nt.src.notRead")].filter(Boolean).join(" · ") : s.kind === "session" ? t("nt.src.session", { n: s.revision }) : t(`nt.src.${s.kind}`)}</small>
      {s.kind === "research" && <a href={`#/research/session/${s.id}`}>{t("nt.src.open")}</a>}{s.kind === "session" && <a href={`#/sessions/session/${s.id}`}>{t("nt.src.open")}</a>}
      <button type="button" className="btn btn--sm btn--ghost" onClick={() => void ch({ kind: "removeSource", index: i })}>{t("nt.src.rm")}</button></li>)}</ul><Note>{t("nt.src.note")}</Note></>}
    <p className="uni-meta">{t("nt.i.dates", { c: when(n.createdAt), u: when(n.updatedAt), r: n.revision })}</p>
    <h3>{t("nt.i.export")}</h3>
    <div className="dv-acts"><button type="button" className="btn btn--sm btn--ghost" onClick={() => void exp("markdown")}>Markdown</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void exp("text")}>{t("nt.ex.text")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void exp("html")}>HTML</button></div>
    <h3>{t("nt.i.more")}</h3>
    <div className="dv-acts"><button type="button" className="btn btn--sm btn--ghost" onClick={() => void memory()}>{t("nt.mem.btn")}</button><a className="btn btn--sm btn--ghost" href={`#/knowledge/notes/${n.id}`}>{t("nt.i.knowledge")}</a>
      {n.trashedAt == null && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void trash()}>{t("nt.toTrash")}</button>}</div>
    <Note>{t("nt.i.privacy")}</Note>
  </div>;
}
