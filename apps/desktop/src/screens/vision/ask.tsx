// Vision Studio: one question to a model about the current picture or its text. Nothing is sent before the user saw the
// exact picture, both texts, the receiver and the size, and confirmed that plan.
import { useEffect, useRef, useState } from "react";
import { commands, type AiTaskType, type AsstProviderId, type AsstVisualSupport, type VisAnalysis, type VisAnswer_Serialize as Answer, type VisPlan_Serialize as Plan, type VisStatus_Serialize as Status } from "../../ipc/bindings";
import { hasKey, lang, t } from "../../core/i18n";
import { esc } from "../../core/dom";
import { router } from "../../core/router";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { projectsState } from "../../projects/live";
import { refreshVis } from "../../core/vision";
import { Facts, Sec } from "../developer/ui";
import { Exact, Facing, LANGS, NoImage, langName, takeWanted } from "./views";
import { Note, act, change, copy, err } from "./ui";
import { TASK_KIND, cut } from "./rules";

type AskView = "ask" | "code" | "ui" | "translate";
const KINDS: Record<AskView, VisAnalysis[]> = { ask: ["explain", "summary", "document", "chart", "question"], code: ["error", "code"], ui: ["ui"], translate: ["translate"] };

export function Ask({ s, view }: { s: Status; view: AskView }) {
  const kinds = KINDS[view]; const i = s.image; const o = s.ocr; const set = s.settings;
  const [kind, setKind] = useState<VisAnalysis>(() => { const w = TASK_KIND[takeWanted()] as VisAnalysis | undefined; return w && kinds.includes(w) ? w : kinds[0]; });
  const [q, setQ] = useState(""); const [pic, setPic] = useState(true); const [txt, setTxt] = useState(false); const [own, setOwn] = useState<string | null>(null); const [project, setProject] = useState("");
  const [sup, setSup] = useState<AsstVisualSupport | null>(null); const [plan, setPlan] = useState<Plan | null>(null); const [busy, setBusy] = useState(false); const [e, setE] = useState("");
  const ready = !!set.provider && !!set.model;
  useEffect(() => { if (!ready) return; let on = true; commands.visionGetSupport(set.provider as AsstProviderId, set.model).then((x) => { if (on) setSup(x); }, () => {}); return () => { on = false; }; }, [set.provider, set.model, ready]);
  // a new picture or edit makes a prepared request and typed-over text of the old picture meaningless
  useEffect(() => { setPlan(null); setOwn(null); }, [i?.id, i?.rev]);
  // Any change below withdraws the prepared request, here and in Rust.
  const drop = () => { if (plan) { setPlan(null); void commands.visionCancel().catch(() => {}); } };
  const text = own ?? (o?.lines.map((l) => l.text).join("\n") ?? ""); const sees = sup === "reported" || sup === "documented"; const withPic = pic && sees && !!i; const withTxt = txt || !withPic;
  if (!i && view !== "translate") return <NoImage />;
  const prepare = async () => {
    setBusy(true); setE(""); setPlan(null);
    try { setPlan(await commands.visionPlanAnalysis({ image: withPic ? i!.id : null, rev: i?.rev ?? 0, analysis: kind, question: view === "translate" ? "" : q, text: withTxt ? text || null : null, projectId: project || null, lang: lang() })); } catch (x) { setE(err(x)); }
    setBusy(false);
  };
  const send = async (p: Plan) => { try { await commands.visionExecuteAnalysis(p.request.token); } catch (x) { setE(err(x)); } setPlan(null); void refreshVis(); };
  const a = s.answer && kinds.includes(s.answer.analysis) ? s.answer : null;
  return <><Note>{t(`vis.${view}.d`)}</Note><Facing s={s} />
    {!ready ? <div className="lstate"><h2>{t("vis.ask.noModel.t")}</h2><p>{t("vis.ask.noModel.d")}</p><a className="btn btn--primary" href="#/vision/settings">{t("vis.ask.noModel.b")}</a></div> : <>
      <form className="dv-sec vs-ask" onSubmit={(x) => { x.preventDefault(); void prepare(); }}>
        {kinds.length > 1 && <fieldset className="vs-kinds"><legend>{t("vis.ask.kind")}</legend>{kinds.map((k) => <label key={k}><input type="radio" name="kind" value={k} checked={k === kind} onChange={() => { setKind(k); drop(); }} />{t(`vis.a.${k}`)}</label>)}</fieldset>}
        {view === "translate" && <div className="dv-inline"><label>{t("vis.set.to")}<select value={set.translateTo} onChange={(x) => { drop(); void change(commands.visionSetSettings({ ...set, translateTo: x.target.value })); }}>{LANGS.map((x) => <option key={x} value={x}>{langName(x)}</option>)}</select></label></div>}
        {view !== "translate" && <label className="vs-q">{t(kind === "question" ? "vis.ask.q" : "vis.ask.qOpt")}<textarea name="q" rows={2} maxLength={2000} value={q} onChange={(x) => { setQ(x.target.value); drop(); }} /></label>}
        <fieldset className="vs-kinds"><legend>{t("vis.ask.include")}</legend>
          {i && <label><input type="checkbox" name="pic" checked={withPic} disabled={!sees} onChange={(x) => { setPic(x.target.checked); drop(); }} />{t("vis.ask.pic")}</label>}
          <label><input type="checkbox" name="txt" checked={withTxt} disabled={!withPic} onChange={(x) => { setTxt(x.target.checked); drop(); }} />{t("vis.ask.txt")}</label></fieldset>
        {sup && !sees && <Note warn>{t(`vis.sup.${sup}`)}</Note>}
        {withTxt && <label className="vs-q">{t("vis.ask.text")}<textarea name="text" rows={6} maxLength={12000} value={text} onChange={(x) => { setOwn(x.target.value); drop(); }} />{i && !o && <small>{t("vis.ask.noOcr")} <a href="#/vision/text/read">{t("vis.txt.read")}</a></small>}</label>}
        {view === "code" && <><div className="dv-inline"><label>{t("vis.ask.project")}<select value={project} onChange={(x) => { setProject(x.target.value); drop(); }}><option value="">{t("vis.noProject")}</option>{projectsState().projects.filter((p) => !p.hidden).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label></div><Note>{t("vis.code.note")}</Note></>}
        {view === "ui" && <Note>{t("vis.ui.note")}</Note>}
        <div className="dv-acts"><button type="submit" data-prepare className={`btn${plan ? "" : " btn--primary"}`} disabled={busy || s.phase === "analyzing"}>{t("vis.ask.prepare")}</button><span className="vs-hint">{t("vis.ask.prepare.d")}</span></div>{e && <p className="dv-err" role="alert">{e}</p>}</form>
      {plan && <Approval key={plan.request.token} p={plan} onDrop={drop} onSend={() => send(plan)} />}
      {a && <Result a={a} s={s} side={view === "translate" ? text : ""} />}</>}</>;
}

function Approval({ p, onSend, onDrop }: { p: Plan; onSend: () => Promise<void>; onDrop: () => void }) {
  const r = p.request; const ref = useRef<HTMLElement>(null); const [busy, setBusy] = useState(false); const n = (x: number) => x.toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB");
  useEffect(() => { ref.current?.focus(); ref.current?.scrollIntoView({ block: "nearest" }); }, []);
  const has = [p.picture ? t("vis.pl.has.pic", { n: p.picture.redactions }) : "", p.hasOcr ? t("vis.pl.has.txt") : "", p.project ? t("vis.pl.has.prj", { n: p.project }) : ""].filter(Boolean).join(" · ");
  return <section ref={ref} className="vs-plan" tabIndex={-1} aria-labelledby="vs-plan-t" data-external={r.external}><h2 id="vs-plan-t">{t(r.external ? "vis.pl.out" : "vis.pl.here")}</h2><p>{t(r.external ? "vis.pl.out.d" : "vis.pl.here.d", { h: r.host })}</p>
    <Facts rows={[[t("vis.pl.to"), `${t(`vis.p.${r.provider}`)} · ${r.model}`], [t("vis.pl.host"), r.host], [t("vis.pl.has"), has],
      [t("vis.pl.cost"), r.paid ? t("vis.pl.cost.paid", { i: !p.picture ? "0" : r.imageTokens == null ? t("vis.unknown") : n(r.imageTokens), o: n(r.maxAnswerTokens) }) : t("vis.pl.cost.free")]]} />
    {p.picture ? <Exact p={p.picture} /> : <Note>{t("vis.pl.noPic")}</Note>}
    <details className="dv-more" open><summary>{t("vis.pl.prompt")}</summary><pre tabIndex={0} className="vs-pre">{p.prompt}</pre></details><details className="dv-more"><summary>{t("vis.pl.system")}</summary><pre tabIndex={0} className="vs-pre">{p.system}</pre></details>
    <Note>{t("vis.pl.bound")}</Note><div className="dv-acts"><button type="button" data-send className="btn btn--primary" disabled={busy} onClick={() => { setBusy(true); void onSend(); }}>{t(r.external ? "vis.pl.send" : "vis.pl.run")}</button><button type="button" className="btn" onClick={onDrop}>{t("vis.cancel")}</button></div></section>;
}

function Result({ a, s, side }: { a: Answer; s: Status; side: string }) {
  const stale = !!a.image && (s.image?.id !== a.image || s.image?.rev !== a.rev);
  const title = cut([t(`vis.a.${a.analysis}`), s.image?.label].filter(Boolean).join(" · "), 100);
  const note = async () => {
    if (!(await confirmDialog({ title: t("vis.res.note.t"), body: `<p>${esc(t("vis.res.note.d"))}</p>`, confirm: t("vis.res.note") }))) return;
    const n = await act(commands.knowledgeCreateNote({ title, body: `${a.text}\n\n— S Vision · ${a.model}`, projectId: a.projectId, favorite: false, tags: ["s-vision"] })); if (!n) return;
    if (a.record) await act(commands.visionLinkRecord(a.record, { kind: "note", id: String(n.note.id) }));
    toast(t("vis.res.note.ok"));
  };
  const task = async () => {
    if (!(await confirmDialog({ title: t("vis.res.task.t"), body: `<p>${esc(t("vis.res.task.d"))}</p>`, confirm: t("vis.res.task") }))) return;
    const type: AiTaskType = a.analysis === "ui" ? "design" : "general";
    const d = await act(commands.orchSetDraft({ title, objective: t("vis.res.task.obj"), instructions: cut(`${t("vis.res.task.intro")}\n\n${a.text}`, 6000), provider: "claude", agentId: null, model: null, projectId: a.projectId, dept: null, taskType: type, scope: "readOnly", deps: [], gate: "auto", maxMinutes: 0 })); if (!d) return;
    if (a.record) await act(commands.visionLinkRecord(a.record, { kind: "task", id: d.id }));
    router.go(`#/ai/tasks/${d.id}`);
  };
  const to = a.analysis === "translate" ? s.settings.translateTo : lang(); const speak = to === "tr" || to === "en";
  return <Sec title={t(`vis.a.${a.analysis}`)} aside={<span className="vs-hint">{t(`vis.p.${a.provider}`)} · {a.model} · {t(a.external ? "vis.where.out" : "vis.where.here")}</span>}>
    {!a.done && <div className="dv-acts"><p role="status" className="uni-empty">{t("vis.res.busy")}</p><button type="button" className="btn btn--sm" data-stop onClick={() => void act(commands.visionCancel())}>{t("vis.cancel")}</button></div>}
    {a.error && <p className="dv-err" role="alert">{hasKey(a.error) ? t(a.error) : t("vis.err.generic")}</p>}{stale && <Note warn>{t("vis.res.stale")}</Note>}{a.truncated && <Note warn>{t("vis.res.cut")}</Note>}
    <div className={side ? "vs-two" : undefined}>{side && <div><h3>{t("vis.res.from")}</h3><p className="vs-answer">{side}</p></div>}<div>{side && <h3>{langName(s.settings.translateTo)}</h3>}<p className="vs-answer" data-answer>{a.text}</p></div></div>
    {a.done && !a.error && <><Note>{t("vis.res.trust")}</Note><div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void copy(a.text)}>{t("vis.txt.copy")}</button>{speak && <button type="button" className="btn btn--sm" onClick={() => void act(commands.voiceSpeak(0, cut(a.text, 8000), to))}>{t("vis.res.speak")}</button>}<button type="button" className="btn btn--sm" data-note onClick={() => void note()}>{t("vis.res.note")}</button>{a.analysis !== "translate" && <button type="button" className="btn btn--sm" data-task onClick={() => void task()}>{t("vis.res.task")}</button>}</div></>}</Sec>;
}
