// Vision Studio: where a picture comes from, the workspace, recognised text, history, settings and privacy.
import { useEffect, useMemo, useRef, useState, type KeyboardEvent as RK } from "react";
import { commands, type AssistantSettings_Serialize as AsstSettings, type AsstProviderId, type AsstVisualModel_Serialize as Model, type AsstVisualSupport, type VisEdit, type VisPicture, type VisRecord_Serialize as Rec, type VisSettings_Serialize as Settings, type VisStatus_Serialize as Status } from "../../ipc/bindings";
import { lang, t } from "../../core/i18n";
import { esc } from "../../core/dom";
import { router } from "../../core/router";
import { moduleOff } from "../../core/modules";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { refreshVis } from "../../core/vision";
import { projectsState } from "../../projects/live";
import { bytes } from "../../system/format";
import { Empty, Facts, Sec } from "../developer/ui";
import { Note, Stage, act, change, copy, err, useOnce, usePicture, type Tool } from "./ui";
import { TASKS, blocks, boxOf, matches, pad, type Box, type Pt, type View } from "./rules";

const loc = () => (lang() === "tr" ? "tr-TR" : "en-GB");
const when = (ms: number | null) => (ms ? new Date(ms).toLocaleString(loc(), { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" }) : "—");

/** A picture was asked for in words; kept for this run of S until it is used. */
let wanted = "";
export const setWanted = (w: string) => { if (Object.hasOwn(TASKS, w)) wanted = w; };
export const takeWanted = () => { const w = wanted; wanted = ""; return w; };
const after = (): View => (wanted ? TASKS[wanted] : "image");

export const NoImage = () => <Empty title={t("vis.none.t")} text={t("vis.none.d")}><a className="btn btn--primary" href="#/vision/capture">{t("vis.none.b")}</a></Empty>;

export function Facing({ s }: { s: Status }) {
  const i = s.image; if (!i) return null;
  return <>{i.synthetic && <Note warn>{t("vis.synthetic")}</Note>}{i.protected && <Note warn>{t("vis.protected")}</Note>}{!i.protected && i.blank && <Note warn>{t("vis.blank")}</Note>}</>;
}

// ── capture ──
export function Capture({ s }: { s: Status }) {
  const src = useOnce(() => commands.visionListSources()); const [win, setWin] = useState(""); const [busy, setBusy] = useState(false);
  const go = async (p: Promise<unknown>) => { setBusy(true); const r = await act(p); setBusy(false); if (r) { await refreshVis(); router.go(`#/vision/${after()}`); } };
  const d = src.data; const off = busy || s.phase === "capturing";
  return <>
    <Note>{t("vis.cap.d")}</Note>{wanted && <p className="vs-want" role="status">{t("vis.cap.want", { v: t(`vis.v.${after()}`) })}</p>}
    <ul className="dv-cards vs-src">
      <li><h3>{t("vis.cap.region")}</h3><p>{t("vis.cap.region.d")}</p><div className="dv-acts"><button type="button" className="btn btn--primary" data-src="region" disabled={off} onClick={() => void act(commands.visionSelectRegion(after() === "text" ? "text" : "review"))}>{t("vis.cap.region.b")}</button></div></li>
      <li><h3>{t("vis.cap.display")}</h3><p>{t("vis.cap.display.d")}</p>{src.err && <p className="dv-err">{src.err}</p>}
        <div className="dv-acts">{d?.displays.map((m) => <button key={m.key} type="button" className="btn" data-src="display" disabled={off} onClick={() => void go(commands.visionCapture({ kind: "display", key: m.key }))}>{t("vis.cap.mon", { n: m.index + 1, w: m.w, h: m.h, s: Math.round((m.dpi / 96) * 100) })}{m.primary ? ` · ${t("vis.cap.primary")}` : ""}</button>)}</div></li>
      <li><h3>{t("vis.cap.window")}</h3><p>{t("vis.cap.window.d")}</p>
        <div className="dv-acts"><select aria-label={t("vis.cap.window")} value={win} onChange={(e) => setWin(e.target.value)}><option value="">{t("vis.cap.pick")}</option>{d?.windows.map((w) => <option key={w.key} value={w.key} disabled={w.minimized}>{w.app}{w.minimized ? ` (${t("vis.cap.min")})` : ""}</option>)}</select>
          <button type="button" className="btn" data-src="window" disabled={off || !win} onClick={() => void go(commands.visionCapture({ kind: "window", key: win }))}>{t("vis.cap.take")}</button><button type="button" className="btn btn--sm" onClick={src.reload}>{t("vis.refresh")}</button></div></li>
      <li><h3>{t("vis.cap.file")}</h3><p>{t("vis.cap.file.d", { mb: s.maxFileMb, mp: s.maxMegapixels })}</p>{!s.canOpen && <p className="dv-err">{t("errors.vision.noHelper")}</p>}<div className="dv-acts"><button type="button" className="btn" data-src="file" disabled={off || !s.canOpen} onClick={() => void go(commands.visionOpenFile())}>{t("vis.cap.file.b")}</button></div></li>
    </ul>
    <Note>{t("vis.cap.never")}</Note></>;
}

// ── image workspace ──
const TOOLS: Tool[] = ["hand", "crop", "redact", "box", "arrow", "highlight", "text"];
export function Workspace({ s }: { s: Status }) {
  const i = s.image!; const url = usePicture(i.id); const [tool, setTool] = useState<Tool>("hand"); const [exact, setExact] = useState<VisPicture | null>(null); const [txt, setTxt] = useState<{ at: Pt; v: string } | null>(null);
  const edit = (e: VisEdit[]) => change(commands.visionEdit(i.id, i.rev, e));
  const undo = () => { if (i.canUndo) void change(commands.visionUndo(i.id, i.rev)); }; const redo = () => { if (i.canRedo) void change(commands.visionRedo(i.id, i.rev)); };
  useEffect(() => { setExact(null); }, [i.id, i.rev]);
  const key = (e: RK) => {
    if (!(e.ctrlKey || e.metaKey) || /^(INPUT|TEXTAREA)$/.test((e.target as Element).tagName)) return;
    const k = e.key.toLowerCase(); if (k === "z" && !e.shiftKey) { e.preventDefault(); undo(); } else if (k === "y" || (k === "z" && e.shiftKey)) { e.preventDefault(); redo(); }
  };
  const save = async () => { if (await act(commands.visionExport(i.id, i.rev))) toast(t("vis.img.saved")); };
  const drop = async () => { if (await change(commands.visionDiscard())) router.go("#/vision/capture"); };
  const next: [View, string][] = [["text", "vis.next.text"], ["ask", "vis.next.ask"], ["code", "vis.next.code"], ["ui", "vis.next.ui"], ["translate", "vis.next.translate"]];
  return <div className="vs-work" onKeyDown={key}>
    <Facing s={s} />
    <div className="vs-bar" role="toolbar" aria-label={t("vis.tools")}>{TOOLS.map((x) => <button key={x} type="button" className="btn btn--sm" data-tool={x} aria-pressed={x === tool} onClick={() => setTool(x)}>{t(`vis.tool.${x}`)}</button>)}
      <span className="vs-gap" /><button type="button" className="btn btn--sm" data-undo disabled={!i.canUndo} onClick={undo}>{t("vis.undo")}</button><button type="button" className="btn btn--sm" disabled={!i.canRedo} onClick={redo}>{t("vis.redo")}</button></div>
    <p className="vs-hint">{t(`vis.toolHint.${tool}`)}</p>
    {txt && <form className="dv-inline" onSubmit={(e) => { e.preventDefault(); const v = txt.v.trim(); if (v) void edit([{ kind: "text", at: txt.at, text: v }]); setTxt(null); }}><label>{t("vis.textLabel")}<input autoFocus maxLength={120} value={txt.v} onChange={(e) => setTxt({ ...txt, v: e.target.value })} /></label><button type="submit" className="btn">{t("vis.textAdd")}</button><button type="button" className="btn" onClick={() => setTxt(null)}>{t("vis.cancel")}</button></form>}
    <Stage image={i} url={url} tool={tool} onEdit={(e) => void edit([e])} onText={(at) => setTxt({ at, v: "" })} />
    <ByNumbers w={i.w} h={i.h} onAdd={(e) => void edit([e])} />
    <div className="dv-acts"><button type="button" className="btn" data-exact onClick={() => void act(commands.visionGetPayload(i.id, i.rev)).then((p) => p && setExact(p))}>{t("vis.img.exact")}</button><button type="button" className="btn" onClick={() => void save()}>{t("vis.img.save")}</button><button type="button" className="btn" data-drop onClick={() => void drop()}>{t("vis.img.drop")}</button></div>
    {exact && <Exact p={exact} />}
    <Sec title={t("vis.next.t")}><div className="dv-acts">{next.map(([v, k]) => <a key={v} className={`btn${v === (wanted ? TASKS[wanted] : "text") ? " btn--primary" : ""}`} href={`#/vision/${v}`}>{t(k)}</a>)}</div><Note>{t("vis.next.d")}</Note></Sec></div>;
}
/** Crop and mask without a mouse. */
function ByNumbers({ w, h, onAdd }: { w: number; h: number; onAdd: (e: VisEdit) => void }) {
  const [v, set] = useState({ x: 0, y: 0, w: Math.min(200, w), h: Math.min(60, h) }); const [kind, setKind] = useState<"crop" | "redact" | "box" | "highlight">("redact");
  const r = boxOf({ x: v.x, y: v.y }, { x: v.x + v.w, y: v.y + v.h }, w, h);
  return <details className="dv-more"><summary>{t("vis.num.t")}</summary><form className="dv-inline vs-num" onSubmit={(e) => { e.preventDefault(); if (r) onAdd({ kind, rect: r }); }}>
    <label>{t("vis.tools")}<select value={kind} onChange={(e) => setKind(e.target.value as typeof kind)}>{(["redact", "crop", "box", "highlight"] as const).map((k) => <option key={k} value={k}>{t(`vis.tool.${k}`)}</option>)}</select></label>
    {(["x", "y", "w", "h"] as const).map((k) => <label key={k}>{t(`vis.num.${k}`)}<input type="number" min={0} max={k === "x" || k === "w" ? w : h} value={v[k]} onChange={(e) => set({ ...v, [k]: Math.max(0, Math.round(Number(e.target.value) || 0)) })} /></label>)}
    <button type="submit" className="btn" disabled={!r}>{t("vis.num.add")}</button></form></details>;
}
export function Exact({ p }: { p: VisPicture }) {
  return <figure className="vs-exact" data-sha={p.sha256}><img src={p.url} alt={t("vis.exact.alt")} /><figcaption>{t("vis.exact", { w: p.w, h: p.h, s: bytes(p.bytes, lang()), f: p.mime.replace("image/", "").toUpperCase(), n: p.redactions })}<br />{t("vis.exact.meta")}</figcaption></figure>;
}

// ── recognised text ──
export function Text({ s, auto }: { s: Status; auto: boolean }) {
  const i = s.image!; const url = usePicture(i.id); const caps = useOnce(() => commands.visionListSources()).data?.ocr; const [q, setQ] = useState(""); const [sel, setSel] = useState<number | null>(null); const [busy, setBusy] = useState(false); const ran = useRef(false);
  const read = async () => { setBusy(true); await change(commands.visionReadText(i.id, i.rev)); setBusy(false); };
  useEffect(() => { if (auto && !ran.current) { ran.current = true; router.go("#/vision/text", { replace: true }); if (!s.ocr) void read(); } }, [auto]);
  const o = s.ocr; const lines = (o?.lines ?? []).map((l, n) => ({ ...l, n })); const hit = useMemo(() => new Set((o?.lines ?? []).flatMap((l, n) => (matches(l.text, q) ? [n] : []))), [o, q]);
  const lit = q ? [...hit].map((n) => lines[n].rect) : sel !== null && lines[sel] ? [lines[sel].rect] : [];
  const hide = (rs: Box[]) => change(commands.visionEdit(i.id, i.rev, rs.map((r) => ({ kind: "redact", rect: pad(r, i.w, i.h) }))));
  const groups = blocks(lines);
  return <><Note>{t("vis.txt.d")}</Note><Facing s={s} />
    <div className="dv-inline">
      <label>{t("vis.txt.lang")}<select value={s.settings.ocrLang} onChange={(e) => void change(commands.visionSetSettings({ ...s.settings, ocrLang: e.target.value }))}><option value="">{t("vis.txt.auto")}</option>{caps?.langs.map((l) => <option key={l.tag} value={l.tag}>{l.name}</option>)}</select></label>
      {busy ? <button type="button" className="btn" onClick={() => void act(commands.visionCancel())}>{t("vis.cancel")}</button> : <button type="button" className="btn btn--primary" data-read disabled={caps ? !caps.available || !caps.langs.length : false} onClick={() => void read()}>{t(o ? "vis.txt.again" : "vis.txt.read")}</button>}
      {o && <label>{t("vis.txt.search")}<input type="search" value={q} maxLength={100} onChange={(e) => setQ(e.target.value)} /></label>}</div>
    {caps && !["tr", "en"].every((x) => caps.langs.some((l) => l.tag.toLowerCase().startsWith(x))) && <Note>{t("vis.txt.missing", { l: caps.langs.map((l) => l.name).join(", ") || "—" })}</Note>}
    {busy && <p role="status" className="uni-empty">{t("vis.txt.busy")}</p>}
    <div className="vs-two"><Stage image={i} url={url} lit={lit} />
      <div className="vs-lines" aria-live="polite">{!o ? <p className="uni-empty">{t("vis.txt.none")}</p> : !lines.length ? <p className="uni-empty">{t("vis.txt.empty")}</p> : <>
        <div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void copy(groups.map((b) => b.map((l) => l.text).join("\n")).join("\n\n"))}>{t("vis.txt.copy")}</button>{!moduleOff("research") && <a className="btn btn--sm" href={`#/research/new/standard/${encodeURIComponent(groups.map((b) => b.map((l) => l.text).join(" ")).join(" ").slice(0, 500))}`} title={t("vis.txt.research.d")}>{t("vis.txt.research")}</a>}<span className="vs-hint">{t("vis.txt.meta", { n: lines.length, l: o.lang, ms: o.ms })}{q ? ` · ${t("vis.txt.hits", { n: hit.size })}` : ""}</span></div>
        {groups.map((b, bi) => <ul key={bi} className="vs-block">{b.map((l) => <li key={l.n} data-hit={hit.has(l.n) || undefined} onMouseEnter={() => setSel(l.n)} onMouseLeave={() => setSel(null)}><span className="vs-line">{l.text}</span><button type="button" className="dv-link" aria-label={t("vis.txt.hideL", { t: l.text })} onFocus={() => setSel(l.n)} onBlur={() => setSel(null)} onClick={() => void hide([l.rect])}>{t("vis.txt.hide")}</button></li>)}</ul>)}</>}</div></div>
    {o && o.hints.length > 0 && <Sec title={t("vis.hint.t")}><Note warn>{t("vis.hint.d")}</Note><ul className="dv-rows">{o.hints.map((h, n) => <li key={n}><span>{t(`vis.hint.${h.kind}`)}</span><span className="mono">{h.rect.x}, {h.rect.y}</span><button type="button" className="btn btn--sm" onClick={() => void hide([h.rect])}>{t("vis.txt.hide")}</button></li>)}</ul><div className="dv-acts"><button type="button" className="btn" data-hideall onClick={() => void hide(o.hints.map((h) => h.rect))}>{t("vis.hint.all")}</button></div></Sec>}
    {o && !o.hints.length && lines.length > 0 && <Note>{t("vis.hint.zero")}</Note>}</>;
}

// ── history ──
export function History({ s }: { s: Status }) {
  const l = useOnce(() => commands.visionListRecords()); const [data, set] = useState<{ records: Rec[]; imageBytes: number | null } | null>(null); const [pic, setPic] = useState<{ id: string; url: string } | null>(null); const d = data ?? l.data;
  const clear = async () => {
    const k = await act(commands.visionPlanClear()); if (!k) return;
    if (!(await confirmDialog({ title: t("vis.his.clear.t"), body: `<p>${esc(t("vis.his.clear.d"))}</p>`, confirm: t("vis.his.clear.b"), danger: true }))) return;
    if ((await act(commands.visionExecuteClear(k))) !== null) { setPic(null); set({ records: [], imageBytes: 0 }); }
  };
  if (l.err) return <p className="dv-err" role="alert">{l.err}</p>;
  return <><Note>{t(s.settings.history ? "vis.his.on" : "vis.his.off", { n: s.settings.historyDays })} <a href="#/vision/settings">{t("vis.v.settings")}</a></Note>
    {d && (d.records.length ? <><div className="dv-acts"><span className="vs-hint">{t("vis.his.sum", { n: d.records.length, s: bytes(d.imageBytes ?? 0, lang()) })}</span><button type="button" className="btn btn--sm" data-clear onClick={() => void clear()}>{t("vis.his.clear.b")}</button></div>
      <ul className="dv-cards">{d.records.map((r) => <li key={r.id}><header><h3>{t(r.analysis ? `vis.a.${r.analysis}` : "vis.a.text")}</h3><span className="vs-hint">{when(r.at)}</span></header><p className="vs-hint">{r.title}{r.model ? ` · ${r.provider} / ${r.model}` : ""} · {t(r.external ? "vis.where.out" : "vis.where.here")}</p>
        {(r.result || r.ocr) && <details className="dv-more"><summary>{t("vis.his.show")}</summary><p className="vs-answer">{r.result ?? r.ocr}</p></details>}
        {pic?.id === r.id && <img className="vs-thumb" src={pic.url} alt={t("vis.his.img")} />}
        <div className="dv-acts">{r.image && pic?.id !== r.id && <button type="button" className="btn btn--sm" onClick={() => void act(commands.visionGetRecordImage(r.id)).then((url) => url && setPic({ id: r.id, url }))}>{t("vis.his.img")}</button>}
          <select aria-label={t("vis.project")} value={r.projectId ?? ""} onChange={(e) => void act(commands.visionLinkRecord(r.id, { kind: "project", id: e.target.value || null })).then(() => commands.visionListRecords().then(set, () => {}))}><option value="">{t("vis.noProject")}</option>{projectsState().projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select>
          <button type="button" className="btn btn--sm" onClick={() => void act(commands.visionDeleteRecord(r.id)).then((x) => x && set(x))}>{t("vis.his.del")}</button></div></li>)}</ul></> : <p className="uni-empty">{t("vis.his.none")}</p>)}</>;
}

// ── settings ──
export const LANGS = ["tr", "en", "de", "fr", "es", "it", "pt", "ru", "ar", "ja"];
export const langName = (x: string) => new Intl.DisplayNames([lang()], { type: "language" }).of(x) ?? x;
export function Prefs({ s }: { s: Status }) {
  const p = s.settings; const asst = useOnce(() => commands.assistantGetSettings()); const set = (x: Partial<Settings>) => change(commands.visionSetSettings({ ...p, ...x }));
  const chk = (k: "hideS" | "history" | "historyImages", dis = false) => <label className="dv-chk"><input type="checkbox" className="switch" data-set={k} checked={p[k]} disabled={dis} onChange={(e) => void set({ [k]: e.target.checked, ...(k === "history" && !e.target.checked ? { historyImages: false } : {}) })} /><span>{t(`vis.set.${k}`)}<small>{t(`vis.set.${k}.d`)}</small></span></label>;
  return <><Sec title={t("vis.set.model")}><Note>{t("vis.set.model.d")}</Note>{asst.err && <p className="dv-err">{asst.err}</p>}{asst.data && <ModelPick key={`${p.provider}/${p.model}`} p={p} a={asst.data} set={set} />}</Sec>
    <Sec title={t("vis.set.cap")}>{chk("hideS")}<Note>{t("vis.set.keys")} <a href="#/settings/island">{t("vis.set.keys.b")}</a></Note></Sec>
    <Sec title={t("vis.v.translate")}><div className="dv-inline"><label>{t("vis.set.to")}<select value={p.translateTo} onChange={(e) => void set({ translateTo: e.target.value })}>{LANGS.map((x) => <option key={x} value={x}>{langName(x)}</option>)}</select></label></div></Sec>
    <Sec title={t("vis.v.history")}>{chk("history")}{chk("historyImages", !p.history)}<div className="dv-inline"><label>{t("vis.set.days")}<select value={p.historyDays} disabled={!p.history} onChange={(e) => void set({ historyDays: Number(e.target.value) })}>{[...new Set([7, 30, 90, 365, p.historyDays])].sort((a, b) => a - b).map((n) => <option key={n} value={n}>{n}</option>)}</select></label></div><Note warn>{t("vis.set.plain")}</Note></Sec>
    <Sec title={t("vis.set.off")}><div className="dv-acts"><button type="button" className="btn" data-off onClick={() => void set({ enabled: false })}>{t("vis.set.off.b")}</button></div></Sec></>;
}
function ModelPick({ p, a, set }: { p: Settings; a: AsstSettings; set: (x: Partial<Settings>) => Promise<boolean> }) {
  const [prov, setProv] = useState(p.provider ?? ""); const [model, setModel] = useState(p.model); const [sup, setSup] = useState<AsstVisualSupport | null>(null); const [info, setInfo] = useState<Model | null>(null); const [e, setE] = useState(""); const [busy, setBusy] = useState(false);
  const row = a.providers.find((x) => x.id === prov); const id = prov as AsstProviderId; const name = model.trim();
  useEffect(() => {
    setInfo(null); setE(""); setSup(null); if (!prov || !name) return; let on = true;
    const h = window.setTimeout(() => void commands.visionGetSupport(id, name).then((x) => { if (on) setSup(x); }, () => {}), 200);
    return () => { on = false; clearTimeout(h); };
  }, [prov, name]);
  const check = async () => { setBusy(true); setE(""); try { const m = await commands.visionCheckModel(id, name); setInfo(m); setSup(m.support); } catch (x) { setE(err(x)); } setBusy(false); };
  return <form className="dv-sec" onSubmit={(x) => { x.preventDefault(); void set({ provider: prov || null, model: prov ? name : "" }).then((ok) => ok && toast(t("vis.set.saved"))); }}>
    <div className="dv-inline"><label>{t("vis.set.provider")}<select name="provider" value={prov} onChange={(x) => { setProv(x.target.value); setModel(a.providers.find((y) => y.id === x.target.value)?.model ?? ""); }}><option value="">{t("vis.set.noProvider")}</option>{a.providers.filter((x) => x.id !== "local").map((x) => <option key={x.id} value={x.id}>{t(`vis.p.${x.id}`)} · {t(x.external ? "vis.where.out" : "vis.where.here")}</option>)}</select></label>
      {prov && <label>{t("vis.set.modelName")}<input name="model" list="vs-models" maxLength={120} spellCheck={false} value={model} onChange={(x) => setModel(x.target.value)} /><datalist id="vs-models">{row?.models.map((m) => <option key={m} value={m} />)}</datalist></label>}
      {prov && <button type="button" className="btn" disabled={busy || !name} onClick={() => void check()}>{t("vis.set.check")}</button>}<button type="submit" className="btn btn--primary">{t("vis.set.save")}</button></div>
    {row?.external && !row.keyStored && <Note warn>{t("vis.set.noKey")} <a href="#/settings/assistant">{t("vis.set.asst")}</a></Note>}
    {sup && <p role="status" className="vs-sup" data-s={sup}>{t(`vis.sup.${sup}`)}</p>}{e && <p className="dv-err" role="alert">{e}</p>}
    {info && <Facts rows={[[t("vis.set.family"), info.family ?? t("vis.unknown")], [t("vis.set.params"), info.parameters ?? t("vis.unknown")], [t("vis.set.quant"), info.quantization ?? t("vis.unknown")], [t("vis.set.licence"), info.license ?? t("vis.unknown")]]} />}
    {prov === "ollama" && <Note>{t("vis.set.local")}</Note>}<Note>{t("vis.set.subs")}</Note></form>;
}

// ── privacy ──
export function Privacy({ s }: { s: Status }) {
  const p = s.settings;
  return <><Facts rows={[[t("vis.pr.image"), t(s.image ? "vis.pr.image.yes" : "vis.pr.image.no")], [t("vis.pr.model"), p.provider ? `${t(`vis.p.${p.provider}`)} / ${p.model}` : t("vis.pr.model.no")], [t("vis.pr.history"), t(p.history ? (p.historyImages ? "vis.pr.history.img" : "vis.pr.history.yes") : "vis.pr.history.no")], [t("vis.pr.remote"), t("vis.pr.remote.no")]]} />
    <Sec title={t("vis.pr.t")}><ul className="vs-list">{["once", "out", "mask", "guess", "inside", "win", "disk", "never"].map((k) => <li key={k}>{t(`vis.pr.${k}`)}</li>)}</ul></Sec>
    <div className="dv-acts"><button type="button" className="btn" disabled={!s.image} onClick={() => void change(commands.visionDiscard())}>{t("vis.img.drop")}</button><a className="btn" href="#/vision/history">{t("vis.v.history")}</a></div></>;
}
