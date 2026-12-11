// Session Studio › capture: what could be saved now, read once; nothing is saved that is not ticked. Browser addresses
// are read only after the user asks for them. #/sessions/capture[/<project id> | /<session id> | /t:<template>]
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { commands, type SesDoc_Serialize as SesDoc, type SesFull_Serialize as SesFull, type SesKind, type SesSources_Serialize as SesSources, type SesTemplate_Serialize as SesTemplate } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { projectsState } from "../../projects/live";
import { refreshSes } from "../../core/session";
import { KINDS, Loading, Note, Pair, Sec, act, emptyDoc, go } from "./ui";

type Picks = Record<"win" | "app" | "tab" | "term" | "svc" | "ai" | "note" | "doc" | "res" | "col", Set<string>>;
const none = (): Picks => ({ win: new Set(), app: new Set(), tab: new Set(), term: new Set(), svc: new Set(), ai: new Set(), note: new Set(), doc: new Set(), res: new Set(), col: new Set() });

// module scope: a component made during render would lose keyboard focus on every tick of a box
const Ctx = createContext<{ p: Picks; toggle: (g: keyof Picks, id: string, on: boolean) => void }>({ p: none(), toggle: () => {} });
function Box({ g, id, children, disabled, small }: { g: keyof Picks; id: string; children: ReactNode; disabled?: boolean; small?: string }) {
  const { p, toggle } = useContext(Ctx);
  return <label className="se-check" data-off={disabled || undefined}><input type="checkbox" disabled={disabled} checked={p[g].has(id)} onChange={(e) => toggle(g, id, e.target.checked)} /><span>{children}{small && <small>{small}</small>}</span></label>;
}
const Group = ({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) => <fieldset className="se-edit"><legend>{title}</legend>{hint && <small className="vs-hint">{hint}</small>}<div className="se-boxes">{children}</div></fieldset>;

export function Capture({ sel }: { sel: string }) {
  const [src, setSrc] = useState<SesSources | null>(null); const [tabs, setTabs] = useState<SesSources | null>(null); const [fail, setFail] = useState<string | null>(null);
  const [base, setBase] = useState<SesFull | null>(null); const [tpl, setTpl] = useState<SesTemplate | null>(null);
  const [name, setName] = useState(""); const [kind, setKind] = useState<SesKind>("general"); const [project, setProject] = useState(""); const [ws, setWs] = useState(""); const [focus, setFocus] = useState("");
  const [next, setNext] = useState(""); const [p, setP] = useState<Picks>(none); const [keep, setKeep] = useState(false); const [snap, setSnap] = useState(true); const [busy, setBusy] = useState(false); const [reading, setReading] = useState(false);
  useEffect(() => {
    let dead = false;
    void (async () => {
      try {
        const s = await commands.sessionListSources(false); if (dead) return;
        const q = none();
        // ticked to begin with: windows S can place and S's own open terminals; never addresses, services or AI tasks
        const seen = new Set<string>();
        for (const w of s.windows) if (w.capturable && w.key && !seen.has(w.key)) { seen.add(w.key); q.win.add(w.token); }
        s.terminals.forEach((_, i) => q.term.add(String(i)));
        let proj = s.activeProject ?? "";
        if (/^se[0-9a-f]{16}$/.test(sel)) {
          const b = await commands.sessionGet(sel); if (dead) return;
          if (b.doc) { setBase(b); setName(b.doc.name); setKind(b.doc.kind); proj = b.doc.projectId ?? ""; setWs(b.doc.workspaceId ?? ""); setFocus(b.doc.focus ? String(b.doc.focus.minutes) : ""); setNext(b.doc.notes.nextSteps); }
        } else if (sel.startsWith("t:")) {
          const x = (await commands.sessionListTemplates()).find((y) => y.id === sel.slice(2)); if (dead) return;
          if (x) { setTpl(x); setName(t(`ses.t.${x.id}`)); setKind(x.kind); setFocus(x.focus ? String(x.focus) : ""); q.win.clear(); q.term.clear(); }
        } else if (sel) proj = sel;
        setProject(proj); setP(q); setSrc(s);
      } catch { if (!dead) setFail(t("ses.err.generic")); }
    })();
    return () => { dead = true; };
  }, [sel]);
  if (!src) return <Loading e={fail} />;

  const toggle = (g: keyof Picks, id: string, on: boolean) => setP((o) => { const n = new Set(o[g]); if (on) n.add(id); else n.delete(id);
    // one window per app: its place is what is saved
    if (g === "win" && on) { const k = src.windows.find((w) => w.token === id)?.key; for (const w of src.windows) if (w.key === k && w.token !== id) n.delete(w.token); }
    return { ...o, [g]: n }; });
  const readTabs = async () => { setReading(true); const s = await act(commands.sessionListSources(true)); setReading(false); if (s) { setTabs(s); setP((o) => ({ ...o, tab: new Set() })); } };
  const sorted = <T extends { projectId: string | null }>(v: T[]) => [...v].sort((a, b) => Number(b.projectId === project && !!project) - Number(a.projectId === project && !!project));

  const build = (into: SesDoc | null): SesDoc => {
    const d: SesDoc = into ? structuredClone(into) : emptyDoc(name, kind);
    d.name = name.trim(); d.kind = kind; d.projectId = project || null; d.workspaceId = ws || null; d.focus = focus ? { minutes: Math.min(240, Math.max(5, Math.round(Number(focus)))) } : null; d.notes.nextSteps = next;
    if (tpl && !into) { d.icon = tpl.icon; d.color = tpl.color; }
    if (!d.projectId) d.apps = d.apps.map((a) => ({ ...a, withProject: false }));
    for (const a of tpl?.apps ?? src.apps) if (p.app.has(a.id) && !d.apps.some((x) => x.key === a.id)) d.apps.push({ key: a.id, label: a.label, withProject: false, launch: true, slot: null });
    const b = tabs?.browser;
    if (b && p.tab.size) {
      const at = b.tabs.map((_, i) => i).filter((i) => p.tab.has(String(i))); const to = (i: number | null) => { const n = i === null ? -1 : at.indexOf(i); return n < 0 ? null : n; };
      const groups = [...new Set(at.map((i) => b.tabs[i].group).filter((g): g is number => g !== null))];
      const split = b.split ? [to(b.split[0]), to(b.split[1])] : null;
      d.browser = { space: b.space, tabs: at.map((i) => ({ ...b.tabs[i], group: b.tabs[i].group === null ? null : groups.indexOf(b.tabs[i].group!) })), groups: groups.map((g) => b.groups[g]), active: to(b.active), split: split && split[0] !== null && split[1] !== null ? [split[0], split[1]] : null };
    }
    const terms = src.terminals.filter((_, i) => p.term.has(String(i))); if (terms.length || !into) d.terminals = terms;
    const add = <T extends { id: string | number }>(v: T[], n: T[]) => [...v, ...n.filter((x) => !v.some((y) => y.id === x.id))];
    d.services = add(d.services, src.services.filter((x) => p.svc.has(x.id)).map((x) => ({ id: x.id, label: x.label })));
    d.ai = add(d.ai, src.ai.filter((x) => p.ai.has(x.id)).map((x) => ({ ...x, wantsContinue: true })));
    for (const x of src.notes) if (p.note.has(x.id) && !d.knowledge.some((y) => y.kind === "note" && y.id === Number(x.id))) d.knowledge.push({ kind: "note", id: Number(x.id), label: x.label.slice(0, 200) });
    for (const x of src.documents) if (p.doc.has(x.id) && !d.knowledge.some((y) => y.kind === "document" && y.id === Number(x.id))) d.knowledge.push({ kind: "document", id: Number(x.id), label: x.label.slice(0, 200) });
    for (const x of src.research) if (p.res.has(x.id) && !d.research.some((y) => y.id === x.id)) d.research.push({ kind: "session", id: x.id, label: x.label.slice(0, 200) });
    for (const x of src.collections) if (p.col.has(x.id) && !d.research.some((y) => y.id === x.id)) d.research.push({ kind: "collection", id: x.id, label: x.label.slice(0, 200) });
    return d;
  };
  const save = async (asNew: boolean) => {
    setBusy(true);
    const into = !asNew && base?.doc ? base : null;
    // "save as new" from an existing session starts from its content too
    const doc = build(base?.doc ?? null);
    const picks = src.windows.filter((w) => p.win.has(w.token) && w.key).map((w) => ({ window: w.token, key: w.key! }));
    const id = await act(commands.sessionSave({ id: into ? into.summary.id : null, revision: into ? into.summary.revision : null, template: false, doc, picks, keepQuery: keep, snapshot: !!into && snap }));
    setBusy(false);
    if (id) { void refreshSes(); toast(t("ses.saved")); go(`#/sessions/session/${id}`); }
  };
  const apps = tpl ? tpl.apps : src.apps;
  const total = Object.values(p).reduce((n, x) => n + x.size, 0) + (ws ? 1 : 0);
  return <Ctx.Provider value={{ p, toggle }}><form className="rs-form se-capture" onSubmit={(e) => { e.preventDefault(); void save(false); }}>
    {base && <p className="dv-warn">{t("ses.cap.into", { t: base.summary.name })}</p>}
    <div className="se-grid">
      <Pair k={t("ses.name")}><input required maxLength={80} value={name} onChange={(e) => setName(e.target.value)} /></Pair>
      <Pair k={t("ses.kind")}><select value={kind} onChange={(e) => setKind(e.target.value as SesKind)}>{KINDS.map((k) => <option key={k} value={k}>{t(`ses.k.${k}`)}</option>)}</select></Pair>
      <Pair k={t("ses.project")}><select value={project} onChange={(e) => setProject(e.target.value)}><option value="">{t("ses.none")}</option>{projectsState().projects.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}{project && !projectsState().projects.some((x) => x.id === project) && <option value={project}>{t("ses.projectGone")}</option>}</select></Pair>
      <Pair k={t("ses.workspace")}><select value={ws} onChange={(e) => setWs(e.target.value)}><option value="">{t("ses.none")}</option>{src.workspaces.map((x) => <option key={x.id} value={x.id}>{x.label}</option>)}</select></Pair>
      <Pair k={t("ses.focusMin")}><input type="number" min={5} max={240} value={focus} placeholder="—" onChange={(e) => setFocus(e.target.value)} /></Pair>
    </div>
    <Pair k={t("ses.n.nextSteps")}><textarea rows={2} maxLength={4000} value={next} onChange={(e) => setNext(e.target.value)} /></Pair>
    <Sec title={t("ses.cap.what")}>
      {!tpl && <Group title={t("ses.cap.windows")} hint={t("ses.cap.windows.d")}>{src.windows.length === 0 && <p className="uni-empty">{t("ses.cap.noWindows")}</p>}{src.windows.map((w, i) => <Box key={w.token} g="win" id={w.token} disabled={!w.capturable} small={w.capturable ? (w.monitor !== null ? t("ses.cap.monitor", { n: w.monitor + 1 }) : "") : t(w.minimized ? "ses.cap.minimized" : "ses.cap.unknown")}>{w.label || t("ses.cap.window", { n: i + 1 })}</Box>)}</Group>}
      {apps.length > 0 && <Group title={t(tpl ? "ses.cap.suggested" : "ses.cap.apps")} hint={t("ses.cap.apps.d")}>{apps.map((a) => <Box key={a.id} g="app" id={a.id} disabled={tpl ? !a.active : false} small={tpl && !a.active ? t("ses.r.notHere") : a.detail === "ai" ? t("ses.cap.aiApp") : undefined}>{a.label}</Box>)}</Group>}
      <Group title={t("ses.c.browser")} hint={t("ses.cap.tabs.d")}>
        {!tabs?.browser && <><button type="button" className="btn" disabled={reading} onClick={() => void readTabs()}>{t(reading ? "ses.cap.reading" : "ses.cap.readTabs")}</button>{tabs?.browserReason && <p className="uni-empty">{t(tabs.browserReason)}</p>}</>}
        {tabs?.browser && <>{tabs.browser.tabs.length === 0 && <p className="uni-empty">{t("ses.cap.noTabs")}</p>}{tabs.browser.tabs.map((x, i) => <Box key={i} g="tab" id={String(i)} small={x.pinned ? t("ses.cap.pinned") : undefined}><span className="mono se-url">{keep ? x.url : x.url.split(/[?#]/)[0]}</span></Box>)}
          {tabs.browserLeftOut > 0 && <p className="uni-empty">{t("ses.cap.leftOut", { n: tabs.browserLeftOut })}</p>}
          <label className="se-check"><input type="checkbox" checked={keep} onChange={(e) => setKeep(e.target.checked)} /><span>{t("ses.cap.keepQuery")}<small>{t("ses.cap.keepQuery.d")}</small></span></label></>}
      </Group>
      {src.terminals.length > 0 && <Group title={t("ses.c.terminals")} hint={t("ses.cap.terms.d")}>{src.terminals.map((x, i) => <Box key={i} g="term" id={String(i)}>{x.name}</Box>)}</Group>}
      {src.services.length > 0 && <Group title={t("ses.c.services")} hint={t("ses.cap.svc.d")}>{sorted(src.services).map((x) => <Box key={x.id} g="svc" id={x.id} small={[x.detail, x.active ? t("ses.cap.running") : ""].filter(Boolean).join(" · ")}>{x.label}</Box>)}</Group>}
      {src.ai.length > 0 && <Group title={t("ses.c.ai")} hint={t("ses.cap.ai.d")}>{src.ai.map((x) => <Box key={x.id} g="ai" id={x.id} small={x.provider}>{x.label}</Box>)}</Group>}
      {src.notes.length + src.documents.length > 0 && <Group title={t("ses.c.knowledge")}>{sorted(src.notes).map((x) => <Box key={`n${x.id}`} g="note" id={x.id} small={t("ses.cap.note")}>{x.label}</Box>)}{sorted(src.documents).map((x) => <Box key={`d${x.id}`} g="doc" id={x.id} small={t("ses.cap.doc")}>{x.label}</Box>)}</Group>}
      {src.research.length + src.collections.length > 0 && <Group title={t("ses.c.research")}>{sorted(src.collections).map((x) => <Box key={x.id} g="col" id={x.id} small={t("ses.cap.collection")}>{x.label}</Box>)}{sorted(src.research).map((x) => <Box key={x.id} g="res" id={x.id}>{x.label}</Box>)}</Group>}
    </Sec>
    {base && <label className="se-check"><input type="checkbox" checked={snap} onChange={(e) => setSnap(e.target.checked)} />{t("ses.e.snap")}</label>}
    <Note>{t("ses.cap.never")}</Note>
    <div className="dv-acts se-bar"><span className="se-meta" role="status">{t("ses.cap.total", { n: total })}</span>{base && <button type="button" className="btn" disabled={busy || !name.trim()} onClick={() => void save(true)}>{t("ses.cap.asNew")}</button>}<button type="submit" className="btn btn--primary" disabled={busy || !name.trim()}>{t(base ? "ses.update" : "ses.save")}</button></div>
  </form></Ctx.Provider>;
}
