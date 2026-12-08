// Live S Assistant (Phase 11, ADR-0012 / ADR-0021). Keeps the approved Assistant layout (.as: reply sheets in the
// conversation, approval cards, context rail) and connects it to the native engine (s-assistant):
// - Local Intelligence (deterministic, no model) works without any provider; it is labelled as such.
// - Providers (Ollama local; OpenAI / Anthropic / Gemini / OpenAI-compatible external) are opt-in. Keys are typed
//   into a password field and go straight to Windows Credential Manager; the UI only ever learns `keyStored`.
// - An external message shows a consent preview first (what is sent, what is withheld, may cost money).
// - Actions appear as approval cards with a backend-minted, single-use token; the UI cannot create one.
// - All model / document / tool text is rendered as React text (Md.tsx): no HTML, no scripts, code never runs.
// - Streaming deltas update only <StreamText> (stream.ts), not the whole conversation.
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent, type KeyboardEvent as RKE, type MouseEvent as RME, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  commands, type AssistantEvent_Serialize as Ev, type AssistantSettings_Serialize as Settings, type AsstConversation_Serialize as Conv,
  type AsstConversationSummary_Serialize as Summary, type AsstMessageView_Serialize as Msg, type AsstPlanView_Serialize as Plan,
  type AsstProviderId as Pid, type AsstProviderInfo_Serialize as PInfo, type AsstRow as Row, type AsstContextKind as Kind,
  type AsstSendOutcome as Outcome, type AsstSendPreview as Preview, type AsstSharePolicy as Share, type AsstToolInfo as ToolInfo,
} from "../../ipc/bindings";
import { t, lang } from "../../core/i18n";
import { store } from "../../core/store";
import { router, type Route } from "../../core/router";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { esc } from "../../core/dom";
import { projectsState, onProjects } from "../../projects/live";
import { Md } from "./Md";
import { pushDelta, resetStream, subscribe, current } from "./stream";
import { VoiceButton, VoiceStrip, VoiceReview } from "./Voice";
import { onVoiceStatus, takeTranscripts, speakable, type VoiceTranscript } from "../../voice/live";
import type { VoiceStatus_Serialize as VStatus } from "../../ipc/bindings";

const PROVIDERS: Pid[] = ["local", "ollama", "openai", "anthropic", "gemini", "openaiCompatible"];
const KINDS: Kind[] = ["system", "projects", "knowledge", "activity", "ai", "storage", "automation", "workspaces"];
const ABOUT: Kind[] = ["storage", "automation", "activity"];
const RISK_ICON = { read: "eye", low: "ok", confirm: "warning" } as const;
const MAX_TEXT = 4000;

const errKey = (e: unknown) => { const k = (e as { messageKey?: string } | null)?.messageKey; return typeof k === "string" && /^(asl|errors)\.[a-zA-Z_.]+$/.test(k) ? k : "asl.err.failed"; };
/** i18n key (only `asl.*`) or literal text */
const tk = (s: string, vars: Record<string, string | number> = {}) => (/^asl\.[a-zA-Z_.]+$/.test(s) ? t(s, vars) : s);
const rowK = (r: Row) => (r.literal ? r.k : tk(r.k));
const pname = (p: Pid) => t(`asl.p.${p}`);
const safeHref = (h: string | null | undefined) => (h && /^#\/[A-Za-z0-9/_-]{0,118}$/.test(h) ? h : null);
const fmtTime = (ms: number | null) => (ms ? new Date(ms).toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { hour: "2-digit", minute: "2-digit", day: "2-digit", month: "short" }) : "");

function Icon({ id }: { id: string }) { return <svg className="i" aria-hidden="true"><use href={`#i-${id}`} /></svg>; }
function RiskTag({ r }: { r: "read" | "low" | "confirm" }) { return <span className={`au-risk au-risk--${r}`}><Icon id={RISK_ICON[r]} />{t(`au.risk.${r}`)}</span>; }

function StreamText({ conv }: { conv: string }) {
  const [text, setText] = useState(() => current(conv));
  useEffect(() => subscribe(conv, setText), [conv]);
  if (!text) return <p className="asl-thinking" role="status">{t("asl.thinking")}</p>;
  return <div className="as-answer asl-streaming" aria-live="off"><Md text={text} /></div>;
}

function Rows({ rows }: { rows: Row[] }) {
  if (!rows.length) return null;
  return <div className="as-rows"><ul role="list">{rows.map((r, i) => <li key={i}><span>{rowK(r)}</span><b className="num">{tk(r.v)}</b></li>)}</ul></div>;
}

// ── approval card ──
function PlanCard({ plan, onDone }: { plan: Plan; onDone: () => void }) {
  const [busy, setBusy] = useState(false);
  const live = plan.status === "proposed" && !!plan.token;
  const approve = async () => {
    if (!plan.token || busy) return;
    if (plan.risk === "confirm" || plan.tainted) {
      const ok = await confirmDialog({ title: t("asl.plan.confirmTitle"), confirm: t("asl.plan.approve"), detail: t("asl.plan.confirmDetail"),
        body: `<p><b>${esc(tk(plan.titleKey))}</b> — ${esc(plan.title)}</p>${plan.tainted ? `<p class="asl-warn">${esc(t("asl.plan.tainted"))}</p>` : ""}` });
      if (!ok) return;
    }
    setBusy(true);
    try { const r = await commands.assistantApprove(plan.token); toast(r.status === "done" ? t("asl.plan.doneToast") : t(`asl.ps.${r.status}`)); }
    catch (e) { toast(t(errKey(e))); }
    finally { setBusy(false); onDone(); }
  };
  const reject = async () => { if (!plan.token) return; try { await commands.assistantReject(plan.token); } catch (e) { toast(t(errKey(e))); } onDone(); };
  return <section className={`as-plan as-plan--${plan.status === "proposed" ? "proposed" : plan.status === "done" ? "done" : plan.status === "running" ? "running" : "cancelled"}`} aria-label={`${t("as.plan")}: ${plan.title}`}>
    <header><p className="overline">{t("asl.plan.kicker")} · {t(`asl.ps.${plan.status}`)}</p><h3>{tk(plan.titleKey)} — {plan.title}</h3><RiskTag r={plan.risk} /></header>
    {plan.tainted && <p className="asl-warn" role="note"><Icon id="warning" />{t("asl.plan.tainted")}</p>}
    {plan.steps.map((s, i) => <div key={i} className="asl-step"><code>{s.tool}</code><Rows rows={s.rows} /></div>)}
    {!!plan.warnings.length && <ul className="asl-warnings" role="list">{plan.warnings.map((w) => <li key={w}><Icon id="info" />{tk(w)}</li>)}</ul>}
    {live && <><div className="as-plan__acts"><button type="button" className="btn" onClick={() => void reject()} disabled={busy}>{t("asl.plan.reject")}</button>
      <button type="button" className="btn btn--primary" onClick={() => void approve()} disabled={busy} aria-busy={busy}>{t("asl.plan.approve")}</button></div>
      <p className="as-note">{t("asl.plan.note")}{plan.expiresAt ? ` ${t("asl.plan.expires", { t: fmtTime(plan.expiresAt) })}` : ""}</p></>}
    {plan.status === "done" && <div className="as-result" role="status"><p className="overline">{t("as.result")}</p><Rows rows={plan.result} /></div>}
    {plan.error && <p className="asl-err" role="alert">{tk(plan.error)}</p>}
  </section>;
}

// ── one assistant reply sheet ──
function Reply({ m, onChanged }: { m: Msg; onChanged: () => void }) {
  const meta = m.meta;
  const local = meta.local;
  const who = meta.provider === "local" || !meta.provider ? t("asl.who.local") : `${pname(meta.provider)}${meta.model ? ` · ${meta.model}` : ""}`;
  return <li className="as-msg as-msg--s">
    <p className="as-who"><span className="as-mark" aria-hidden="true">S</span>{who}
      {(meta.tools ?? []).map((x, i) => <code key={i} className={`as-tool as-tool--${x.risk} asl-tool--${x.status}`} title={`${t(`asl.ts.${x.status}`)}${x.reason ? ` · ${tk(x.reason)}` : ""} · ${x.ms} ms`} tabIndex={0}>{x.tool}</code>)}</p>
    {local ? <>
      <p className="as-answer">{tk(local.key, Object.fromEntries(Object.entries(local.params).map(([k, v]) => [k, tk(v)])))}</p>
      {/^asl\.a\.need\.(project|workspace|workflow|app)$/.test(local.key) && local.rows.length ? <>
        <ol className="as-sugg asl-pick">{local.rows.map((r, i) => <li key={i}><button type="button" className="as-q" data-q={local.rows.some((x, j) => j !== i && x.k === r.k) ? String(i + 1) : r.k}>{i + 1}. {r.k}</button></li>)}</ol>
        <p className="as-note">{t("asl.needHint")}</p></> : <Rows rows={local.rows} />}
      {!!local.suggestions.length && <ul className="as-sugg" role="list">{local.suggestions.map((s) => <li key={s}><button type="button" className="as-q" data-q={t(s)}>{t(s)}</button></li>)}</ul>}
      {!!local.links.length && <nav className="as-links" aria-label={t("as.goTo")}>{local.links.map((l) => { const h = safeHref(l.href); return h ? <a key={h} className="as-link" href={h}>{tk(l.key)}<Icon id="chev-right" /></a> : null; })}</nav>}
    </> : <>
      {m.text ? <div className="as-answer"><Md text={m.text} /></div> : null}
      {(meta.tools ?? []).some((x) => x.rows.length) && <details className="asl-toolrows"><summary>{t("asl.toolData")}</summary>{(meta.tools ?? []).map((x, i) => <div key={i}><code>{x.tool}</code>{x.status === "withheld" && <small className="muted"> · {t("asl.ts.withheld")}</small>}<Rows rows={x.rows} /></div>)}</details>}
    </>}
    {meta.plan && <PlanCard plan={meta.plan} onDone={onChanged} />}
    {!!meta.sources?.length && <div className="asl-sources"><p className="overline">{t("asl.sources")}</p><ul role="list">{meta.sources.map((s) => { const h = safeHref(s.href); return <li key={`${s.kind}${s.id}`}>{h ? <a href={h}>{s.title}</a> : s.title} <small className="muted">{t(`asl.src.${s.kind}`)}</small></li>; })}</ul></div>}
    {!!meta.context?.length && <p className="asl-ctxline">{t("asl.ctxUsed")}: {meta.context.map((c) => `${tk(c.label)}${c.withheld ? ` (${t("asl.withheld")})` : c.sent ? "" : ` (${t("asl.localOnly")})`}`).join(" · ")}</p>}
    {meta.state && meta.state !== "done" && meta.state !== "running" && <p className={meta.state === "stopped" ? "as-note" : "asl-err"} role={meta.state === "stopped" ? undefined : "alert"}>{t(`asl.state.${meta.state}`)}{meta.error ? ` — ${tk(meta.error)}` : ""}</p>}
    {meta.usage && (meta.usage.inputTokens != null || meta.usage.outputTokens != null) && <p className="as-note">{t("asl.usage", { i: meta.usage.inputTokens ?? "—", o: meta.usage.outputTokens ?? "—" })}</p>}
  </li>;
}

// ── consent dialog (external provider) ──
function Consent({ preview, onSend, onCancel }: { preview: Preview; onSend: () => void; onCancel: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => { const d = ref.current; if (d && !d.open) d.showModal(); }, []);
  return <dialog ref={ref} className="dlg asl-consent" aria-labelledby="asl-consent-h" onCancel={(e) => { e.preventDefault(); onCancel(); }}>
    <h2 id="asl-consent-h">{t("asl.consent.title", { p: pname(preview.provider) })}</h2>
    <p>{t("asl.consent.lede", { m: preview.model, n: preview.chars })}</p>
    <p className="asl-warn"><Icon id="warning" />{t("asl.consent.cost")}</p>
    {!!preview.context.length && <ul className="asl-consent__ctx" role="list">{preview.context.map((c, i) => <li key={i}><span>{tk(c.label)}</span><b>{c.sent ? t("asl.consent.sent") : t("asl.consent.withheld")}</b></li>)}</ul>}
    <p className="as-note">{t("asl.consent.retention")}</p>
    <div className="dlg__acts"><button type="button" className="btn" onClick={onCancel}>{t("cmd.risk.cancel")}</button><button type="button" className="btn btn--primary" onClick={onSend} autoFocus>{t("asl.consent.send")}</button></div>
  </dialog>;
}

// ── provider settings ──
function ProviderPanel({ s, onSettings }: { s: Settings; onSettings: (s: Settings) => void }) {
  const [sel, setSel] = useState<Pid>(s.provider);
  const [key, setKey] = useState("");
  const [ep, setEp] = useState("");
  const [busy, setBusy] = useState(false);
  const info = s.providers.find((p) => p.id === sel)!;
  useEffect(() => { setKey(""); setEp(info?.endpoint ?? ""); }, [sel, info?.endpoint]);
  const run = async (f: () => Promise<Settings | PInfo | null>) => {
    setBusy(true);
    try { const r = await f(); if (r && "providers" in r) onSettings(r); else onSettings(await commands.assistantGetSettings()); }
    catch (e) { toast(t(errKey(e))); } finally { setBusy(false); }
  };
  const patch = (p: Partial<Record<string, unknown>>) => run(() => commands.assistantSetSettings({ provider: null, model: null, saveHistory: null, retentionDays: null, timeoutS: null, contextChars: null, responseTokens: null, share: null, endpoint: null, ...p }));
  const capRow = (k: keyof PInfo["caps"]) => <li key={k}><span>{t(`asl.cap.${k}`)}</span><b className={`asl-cap asl-cap--${info.caps[k]}`}>{t(`asl.cs.${info.caps[k]}`)}</b></li>;
  return <section className="asl-prov" aria-label={t("asl.prov.title")}>
    <h3 className="h-sec">{t("asl.prov.title")}</h3>
    <label className="field"><span className="sr-only">{t("asl.prov.title")}</span>
      <select value={sel} onChange={(e) => setSel(e.target.value as Pid)} aria-label={t("asl.prov.title")}>{PROVIDERS.map((p) => <option key={p} value={p}>{pname(p)}{s.provider === p ? ` · ${t("asl.prov.active")}` : ""}</option>)}</select></label>
    <p className="as-note">{t(`asl.prov.desc.${sel}`)}</p>
    {info.paid && <p className="asl-warn"><Icon id="warning" />{t("asl.prov.paid")}</p>}
    {sel === "ollama" && <p className="as-note">{t("asl.prov.ollamaHw", { ram: s.hardware?.ramGb ?? "—" })} {s.hardware?.gpu && s.hardware.vramGb != null ? t("asl.prov.ollamaGpu", { gpu: s.hardware.gpu, gb: s.hardware.vramGb }) : t("asl.prov.ollamaGpuNa")}</p>}
    {sel !== "local" && <>
      <p className="asl-state"><span className={`asl-dot asl-dot--${info.state}`} aria-hidden="true" />{t(`asl.conn.${info.state}`)}{info.reason ? ` — ${tk(info.reason)}` : ""}</p>
      {sel === "openaiCompatible" && <form className="asl-row" onSubmit={(e) => { e.preventDefault(); void patch({ endpoint: ep.trim() }); }}>
        <label className="field"><span className="sr-only">{t("asl.prov.endpoint")}</span><input type="url" inputMode="url" placeholder="https://…/v1" value={ep} onChange={(e) => setEp(e.target.value)} maxLength={200} spellCheck={false} autoComplete="off" /></label>
        <button type="submit" className="btn btn--sm" disabled={busy}>{t("asl.save")}</button></form>}
      {sel !== "ollama" && <>
        <p className="asl-keyline">{info.keyStored ? t("asl.prov.keyStored") : t("asl.prov.noKey")}</p>
        <form className="asl-row" onSubmit={(e) => { e.preventDefault(); const k = key; setKey(""); if (k.trim()) void run(() => commands.assistantSetKey(sel, k.trim())); }}>
          <label className="field"><span className="sr-only">{t("asl.prov.key")}</span><input type="password" value={key} onChange={(e) => setKey(e.target.value)} placeholder={t("asl.prov.keyPh")} autoComplete="off" spellCheck={false} maxLength={512} /></label>
          <button type="submit" className="btn btn--sm" disabled={busy || !key.trim()}>{t("asl.save")}</button></form>
        {info.keyStored && <button type="button" className="btn btn--ghost btn--sm" disabled={busy} onClick={() => void run(() => commands.assistantDeleteKey(sel))}>{t("asl.prov.deleteKey")}</button>}
        <p className="as-note">{t("asl.prov.keyNote")}</p>
      </>}
      <div className="asl-row"><button type="button" className="btn btn--sm" disabled={busy} aria-busy={busy} onClick={() => void run(() => commands.assistantCheckProvider(sel))}>{t("asl.prov.check")}</button></div>
      <label className="field"><span>{t("asl.prov.model")}</span>
        {info.models.length
          ? <select value={info.model ?? ""} onChange={(e) => void patch({ model: { provider: sel, model: e.target.value } })}><option value="">{t("asl.prov.pickModel")}</option>{info.models.map((m) => <option key={m} value={m}>{m}</option>)}</select>
          : <input type="text" defaultValue={info.model ?? ""} placeholder={t("asl.prov.modelPh")} maxLength={120} spellCheck={false} onBlur={(e) => { const v = e.target.value.trim(); if (v && v !== info.model) void patch({ model: { provider: sel, model: v } }); }} />}
      </label>
      <details className="asl-caps"><summary>{t("asl.prov.caps")}</summary><ul role="list">{(["auth", "models", "streaming", "tools", "structured", "usage", "cancel", "timeout", "errors"] as const).map(capRow)}</ul><p className="as-note">{t("asl.prov.capsNote")}</p></details>
    </>}
    {s.provider !== sel && <button type="button" className="btn btn--primary btn--sm" disabled={busy} onClick={() => void patch({ provider: sel })}>{t("asl.prov.use", { p: pname(sel) })}</button>}
  </section>;
}

function PrivacyPanel({ s, onSettings, onCleared }: { s: Settings; onSettings: (s: Settings) => void; onCleared: () => void }) {
  const set = async (p: Record<string, unknown>) => {
    try { onSettings(await commands.assistantSetSettings({ provider: null, model: null, saveHistory: null, retentionDays: null, timeoutS: null, contextChars: null, responseTokens: null, share: null, endpoint: null, ...p })); }
    catch (e) { toast(t(errKey(e))); }
  };
  const clear = async () => {
    try {
      const pv = await commands.assistantPlanClear();
      const ok = await confirmDialog({ title: t("asl.priv.clearTitle"), confirm: t("asl.priv.clear"), danger: true, detail: t("asl.priv.clearDetail"), body: `<p>${esc(t("asl.priv.clearBody", { c: pv.conversations, m: pv.messages }))}</p>` });
      if (!ok) return;
      const n = await commands.assistantExecuteClear(pv.token); toast(t("asl.priv.cleared", { n })); onCleared();
    } catch (e) { toast(t(errKey(e))); }
  };
  return <details className="asl-priv"><summary className="h-sec">{t("asl.priv.title")}</summary>
    <label className="asl-check"><input type="checkbox" checked={s.saveHistory} onChange={(e) => void set({ saveHistory: e.target.checked })} />{t("asl.priv.save")}</label>
    <label className="field"><span>{t("asl.priv.retention")}</span><select value={s.retentionDays} onChange={(e) => void set({ retentionDays: Number(e.target.value) })}>{[1, 7, 30, 90, 365].map((d) => <option key={d} value={d}>{t("asl.priv.days", { n: d })}</option>)}</select></label>
    <p className="overline">{t("asl.priv.share")}</p>
    <p className="as-note">{t("asl.priv.shareNote")}</p>
    <ul className="asl-share" role="list">{KINDS.map((k) => <li key={k}><label className="asl-check"><input type="checkbox" checked={s.share[k as keyof Share]} onChange={(e) => void set({ share: { ...s.share, [k]: e.target.checked } })} />{t(`asl.k.${k}`)}</label></li>)}</ul>
    <p className="as-note">{t("asl.priv.note")}</p>
    <button type="button" className="btn btn--ghost btn--sm" onClick={() => void clear()}>{t("asl.priv.clear")}</button>
  </details>;
}

export function Assistant({ route }: { route: Route }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [convs, setConvs] = useState<Summary[]>([]);
  const [conv, setConv] = useState<Conv | null>(null);
  const [running, setRunning] = useState<Record<string, boolean>>({});
  const [text, setText] = useState("");
  const [ephemeral, setEphemeral] = useState(false);
  const [ctxProject, setCtxProject] = useState<string>("");
  const [ctxDocs, setCtxDocs] = useState<{ id: number; title: string }[]>([]);
  const [ctxKinds, setCtxKinds] = useState<Kind[]>([]);
  const [consent, setConsent] = useState<{ token: string; preview: Preview } | null>(null);
  const [tools, setTools] = useState<ToolInfo[]>([]);
  const [err, setErr] = useState<string | null>(null);
  const [, setTick] = useState(0);
  // Phase 16: voice — status mirror, the transcript under review, the session waiting for this Assistant's reply
  const [vs, setVs] = useState<VStatus | null>(null);
  const [review, setReview] = useState<VoiceTranscript | null>(null);
  const voiceWait = useRef<{ session: number; conv: string | null } | null>(null);
  // a quick local answer can end before `assistantSend` returns: its turn is remembered here
  const endedTurns = useRef(new Set<string>());
  const vsRef = useRef<VStatus | null>(null); vsRef.current = vs;
  const convId = useRef<string | null>(null);
  const logRef = useRef<HTMLOListElement>(null);
  const taRef = useRef<HTMLTextAreaElement>(null);
  convId.current = conv?.summary.id ?? null;

  const loadList = useCallback(async () => { try { setConvs(await commands.assistantListConversations()); } catch (e) { setErr(errKey(e)); } }, []);
  const open = useCallback(async (id: string | null) => {
    if (!id) { setConv(null); return; }
    try { const c = await commands.assistantGetConversation(id); setConv(c); setCtxProject(c.summary.projectId ?? ""); } catch (e) { toast(t(errKey(e))); setConv(null); }
  }, []);
  const scrollEnd = useCallback(() => requestAnimationFrame(() => { const lg = logRef.current; if (lg) lg.scrollTo({ top: lg.scrollHeight, behavior: "auto" }); }), []);

  useEffect(() => {
    void commands.assistantGetSettings().then(setSettings, (e) => setErr(errKey(e)));
    void commands.assistantListTools().then(setTools, () => {});
    void loadList();
    const offP = onProjects(() => setTick((n) => n + 1));
    const offS = store.subscribe((_s, ch) => { if (ch.includes("lang")) setTick((n) => n + 1); });
    let un: (() => void) | null = null; let dead = false;
    void listen<Ev>("assistant://event", ({ payload: e }) => {
      if (e.type === "delta") { pushDelta(e.conversationId, e.turnId, e.text); return; }
      if (e.type === "turn") {
        setRunning((r) => ({ ...r, [e.conversationId]: e.state === "running" }));
        if (e.state === "running") resetStream(e.conversationId);
        else { endedTurns.current.add(e.turnId); resetStream(e.conversationId); void loadList(); if (convId.current === e.conversationId) void open(e.conversationId); void voiceTurnEnded(e.conversationId); }
        return;
      }
      if (e.type === "message") {
        if (convId.current === e.conversationId) setConv((c) => c && c.summary.id === e.conversationId ? { ...c, messages: [...c.messages.filter((m) => m.seq !== e.message.seq), e.message].sort((a, b) => a.seq - b.seq) } : c);
        return;
      }
      void loadList(); if (convId.current) void open(convId.current);
    }).then((f) => { if (dead) f(); else un = f; });
    return () => { dead = true; un?.(); offP(); offS(); };
  }, [loadList, open]);

  useEffect(() => { scrollEnd(); }, [conv?.messages.length, scrollEnd]);

  // deep links: #/assistant/c/<conversation> · #/assistant/ask/<text> · #/assistant/project/<id> · #/assistant/doc/<id> · #/assistant/about/<storage|automation|activity>
  useEffect(() => {
    const v = route.params.view; let sel = route.params.sel ?? "";
    try { sel = decodeURIComponent(sel); } catch { /* the router already decoded it once; a literal "%" stays as typed */ }
    // Phase 19: #/assistant/c/<id> — continue a conversation (the Island hand-off, the Approval Center)
    if (v === "c" && /^[A-Za-z0-9_-]{3,40}$/.test(sel)) { void open(sel); router.go("#/assistant", { replace: true }); requestAnimationFrame(() => taRef.current?.focus()); }
    else if (v === "project" && /^[A-Za-z0-9_-]{1,40}$/.test(sel)) { setConv(null); setCtxProject(sel); taRef.current?.focus(); router.go("#/assistant", { replace: true }); }
    else if (v === "doc" && /^\d{1,9}$/.test(sel)) {
      const id = Number(sel); setConv(null);
      void commands.knowledgeGetDocument(id).then((d) => setCtxDocs([{ id, title: d.doc.title ?? d.doc.name }]), () => toast(t("asl.err.notFound")));
      router.go("#/assistant", { replace: true });
    } else if (v === "about" && (ABOUT as string[]).includes(sel)) {
      // Phase 12: "ask about Storage / Automation / Timeline" — preselects that one local context kind and suggests a
      // question; nothing is sent until the user presses Send (external providers still ask for consent)
      setConv(null); setCtxKinds([sel as Kind]); setText(t(`asl.q.${sel}`)); router.go("#/assistant", { replace: true }); requestAnimationFrame(() => taRef.current?.focus());
    } else if (v === "draft") {
      // Phase 22: text the user selected in S Terminal and chose to share; it only fills the box, nothing is sent
      router.go("#/assistant", { replace: true });
      void commands.terminalTakeShare().then((x) => { if (x) { setConv(null); setText(x.slice(0, MAX_TEXT)); requestAnimationFrame(() => taRef.current?.focus()); } }, () => {});
    } else if (v === "ask" && sel) { setConv(null); setText(sel.slice(0, MAX_TEXT)); router.go("#/assistant", { replace: true }); requestAnimationFrame(() => taRef.current?.focus()); }
  }, [route]);

  const handle = (o: Outcome) => {
    if (o.kind === "needsConsent") { setConsent({ token: o.token, preview: o.preview }); return; }
    const over = endedTurns.current.has(o.turnId); endedTurns.current.clear();
    if (!over) setRunning((r) => ({ ...r, [o.conversationId]: true }));
    else void voiceTurnEnded(o.conversationId);
    if (convId.current !== o.conversationId) void open(o.conversationId);
    void loadList();
  };
  const send = async (q: string, voice?: number): Promise<boolean> => {
    const body = q.trim().slice(0, MAX_TEXT); if (!body) return false;
    try {
      const o = await commands.assistantSend({ conversationId: conv?.summary.id ?? null, text: body, lang: lang(), ephemeral: !conv && ephemeral,
        context: { projectId: ctxProject || null, documents: ctxDocs.map((d) => d.id), kinds: ctxKinds } });
      if (voice) voiceWait.current = { session: voice, conv: o.kind === "needsConsent" ? null : o.conversationId };
      else setText("");
      handle(o); return true;
    } catch (e) { toast(t(errKey(e))); return false; }
  };
  const confirmSend = async () => {
    const c = consent; setConsent(null); if (!c) return;
    try { const o = await commands.assistantConfirmSend(c.token); if (voiceWait.current && o.kind !== "needsConsent") voiceWait.current.conv = o.conversationId; handle(o); }
    catch (e) { toast(t(errKey(e))); voiceDone(); }
  };
  const cancelConsent = () => { setConsent(null); voiceDone(); };

  // ── Phase 16: voice. The transcript enters as ordinary text; every action keeps its approval card. ──
  const voiceDone = () => { const w = voiceWait.current; voiceWait.current = null; if (w) void commands.voiceProgress(w.session, "completed").catch(() => {}); };
  const sendVoice = async (tr: VoiceTranscript, textIn?: string) => {
    if (!(await send(textIn ?? tr.text, tr.session))) { voiceDone(); void commands.voiceCancel(); }
  };
  useEffect(() => onVoiceStatus(setVs), []);
  const onTr = useRef<(tr: VoiceTranscript) => void>(() => {});
  onTr.current = (tr) => { if (tr.review) { setReview(tr); return; } setReview(null); void sendVoice(tr); };
  useEffect(() => takeTranscripts((tr) => onTr.current(tr)), []);
  const reviewSend = async (text: string) => {
    const tr = review; setReview(null); if (!tr) return;
    try { await commands.voiceSubmitted(tr.session); } catch { toast(t("voi.e.stale")); return; }
    void sendVoice(tr, text);
  };
  const reviewDiscard = () => { setReview(null); void commands.voiceCancel(); };
  useEffect(() => { if (review && vs && vs.session !== review.session) setReview(null); }, [vs, review]);
  async function voiceTurnEnded(convIdDone: string) {
    const w = voiceWait.current; if (!w || w.conv !== convIdDone) return;
    try {
      const c = await commands.assistantGetConversation(convIdDone);
      const m = [...c.messages].reverse().find((x) => x.role === "assistant");
      if (m?.meta.plan?.status === "proposed") { await commands.voiceProgress(w.session, "awaitingApproval"); return; }
      const v = await commands.voiceGetStatus();
      const local = m?.meta.local;
      const said = local ? tk(local.key, Object.fromEntries(Object.entries(local.params).map(([k, x]) => [k, tk(x)]))) : speakable(m?.text ?? "");
      if (v.settings.tts.enabled && said && m?.meta.state !== "failed") {
        voiceWait.current = null;
        await commands.voiceSpeak(w.session, said, lang()).catch(() => commands.voiceProgress(w.session, "completed"));
      } else voiceDone();
    } catch { voiceDone(); }
  }
  const planDone = () => { if (vsRef.current?.state === "awaitingApproval") voiceDone(); if (conv) void open(conv.summary.id); };
  const stop = async () => { if (conv) try { await commands.assistantStop(conv.summary.id); } catch (e) { toast(t(errKey(e))); } };
  const retry = async () => { if (conv) try { handle(await commands.assistantRetry(conv.summary.id, lang())); } catch (e) { toast(t(errKey(e))); } };
  const del = async (s: Summary) => {
    const ok = await confirmDialog({ title: t("asl.delTitle"), confirm: t("asl.del"), danger: true, body: `<p>${esc(s.title)}</p>`, detail: t("asl.delDetail") });
    if (!ok) return;
    try { await commands.assistantDeleteConversation(s.id); if (conv?.summary.id === s.id) setConv(null); void loadList(); } catch (e) { toast(t(errKey(e))); }
  };

  const onSubmit = (e: FormEvent) => { e.preventDefault(); void send(text); };
  const onKey = (e: RKE<HTMLTextAreaElement>) => { if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void send(text); } };
  const onLogClick = (e: RME) => { const b = (e.target as Element).closest("[data-q]") as HTMLElement | null; if (b?.dataset.q) { setText(b.dataset.q); taRef.current?.focus(); } };

  const isRunning = !!(conv && (running[conv.summary.id] ?? conv.summary.running));
  const last = conv?.messages[conv.messages.length - 1];
  const canRetry = !!conv && !isRunning && last?.role === "assistant" && !last.meta.local && (last.meta.state === "failed" || last.meta.state === "timeout" || last.meta.state === "stopped");
  const active = settings?.providers.find((p) => p.id === settings.provider);
  const projects = projectsState().projects;
  const modeLabel = useMemo(() => {
    if (!settings || settings.provider === "local") return t("asl.mode.local");
    return t(active?.external ? "asl.mode.external" : "asl.mode.ollama", { p: pname(settings.provider), m: active?.model ?? "—" });
  }, [settings, active]);

  let body: ReactNode;
  if (!conv) body = <li className="as-empty"><h2>{t("as.emptyTitle")}</h2><p>{t(settings?.provider === "local" || !settings ? "asl.emptyLocal" : "asl.emptyModel")}</p>
    <ul className="as-sugg" role="list">{["asl.sg.ram", "asl.sg.system", "asl.sg.storage", "asl.sg.projects", "asl.sg.git", "asl.sg.knowledge", "asl.sg.ai", "asl.sg.focusToday", "asl.sg.summary", "asl.sg.workspace"].map((k) => <li key={k}><button type="button" className="as-q" data-q={t(k)}>{t(k)}</button></li>)}</ul></li>;
  else body = <>{conv.messages.map((m) => m.role === "user"
    ? <li key={m.seq} className="as-msg as-msg--user"><p>{m.text}</p>{m.at ? <span className="as-msg__ctx">{fmtTime(m.at)}</span> : null}</li>
    : m.role === "assistant" ? <Reply key={m.seq} m={m} onChanged={planDone} />
      : <li key={m.seq} className="as-msg as-msg--s asl-notice"><p className="as-note">{tk(m.text)}</p></li>)}
    {isRunning && <li className="as-msg as-msg--s" aria-busy="true"><p className="as-who"><span className="as-mark" aria-hidden="true">S</span>{modeLabel}</p><StreamText conv={conv.summary.id} /></li>}</>;

  return <div className="as asl">
    <header className="in-head"><p className="overline">{t("asl.kicker")}</p><h1>{t("as.title")}</h1><p className="in-head__sub">{t("asl.sub")}</p>
      <div className="in-head__tools"><span className={`as-nollm asl-mode asl-mode--${settings?.provider ?? "local"}`} tabIndex={0} title={t(`asl.prov.desc.${settings?.provider ?? "local"}`)}><Icon id={active?.external ? "warning" : "info"} />{modeLabel}</span></div></header>
    {err && <p className="asl-err" role="alert">{t(err)}</p>}
    <div className="as-body"><section className="as-main" aria-label={t("as.conversation")}>
      <ol className="as-log" ref={logRef} aria-live="polite" aria-relevant="additions" onClick={onLogClick}>{body}</ol>
      <form className="as-compose" onSubmit={onSubmit} autoComplete="off"><label className="sr-only" htmlFor="asl-q">{t("as.ask")}</label>
        <textarea id="asl-q" ref={taRef} rows={1} maxLength={MAX_TEXT} placeholder={t("as.placeholder")} value={text} onChange={(e) => setText(e.target.value)} onKeyDown={onKey} />
        <VoiceButton status={vs} disabled={isRunning || !!review} />
        {isRunning ? <button type="button" className="btn" onClick={() => void stop()}><Icon id="pause" />{t("asl.stop")}</button>
          : <button type="submit" className="btn btn--primary" disabled={!text.trim()}>{t("as.send")}</button>}
      </form>
      <VoiceStrip status={vs} />
      {review && <VoiceReview tr={review} onSend={(x) => void reviewSend(x)} onDiscard={reviewDiscard} />}
      <div className="as-hint asl-hint">
        {!conv && <label className="asl-check"><input type="checkbox" checked={ephemeral} onChange={(e) => setEphemeral(e.target.checked)} />{t("asl.ephemeral")}</label>}
        {canRetry && <button type="button" className="btn btn--ghost btn--sm" onClick={() => void retry()}>{t("asl.retry")}</button>}
        <span>{t("asl.hint")}</span></div>
    </section>
    <aside className="as-rail" aria-label={t("as.context")}>
      <div className="asl-convhead"><p className="overline">{t("asl.convs")}</p><button type="button" className="btn btn--ghost btn--sm" onClick={() => { setConv(null); setText(""); taRef.current?.focus(); }}><Icon id="plus" />{t("asl.new")}</button></div>
      <ul className="asl-convs" role="list">{convs.length ? convs.map((c) => <li key={c.id} className={c.id === conv?.summary.id ? "is-on" : ""}>
        <button type="button" className="asl-conv" aria-current={c.id === conv?.summary.id ? "true" : undefined} onClick={() => void open(c.id)}><b>{c.title || t("asl.untitled")}</b><small className="muted">{pname(c.provider)}{c.ephemeral ? ` · ${t("asl.notSaved")}` : ""}{c.running ? ` · ${t("asl.running")}` : ""}</small></button>
        <button type="button" className="btn btn--ghost btn--sm asl-del" aria-label={`${t("asl.del")}: ${c.title}`} onClick={() => void del(c)}><Icon id="close" /></button></li>)
        : <li className="as-note">{t("asl.noConvs")}</li>}</ul>
      <p className="overline">{t("as.context")}</p>
      <label className="field as-ctx"><Icon id="repo" /><span className="sr-only">{t("as.ctxProject")}</span>
        <select value={ctxProject} onChange={(e) => setCtxProject(e.target.value)} aria-label={t("as.ctxProject")} disabled={!!conv}><option value="">{t("as.ctxNone")}</option>{projects.filter((p) => !p.hidden).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
      {!!ctxDocs.length && <ul className="asl-chips" role="list">{ctxDocs.map((d) => <li key={d.id}><Icon id="knowledge" />{d.title}<button type="button" className="linkbtn" aria-label={t("asl.removeCtx")} onClick={() => setCtxDocs((x) => x.filter((y) => y.id !== d.id))}>×</button></li>)}</ul>}
      <fieldset className="asl-kinds"><legend className="sr-only">{t("asl.kinds")}</legend>{KINDS.filter((k) => k !== "knowledge").map((k) => <label key={k} className="asl-check"><input type="checkbox" checked={ctxKinds.includes(k)} onChange={(e) => setCtxKinds((x) => (e.target.checked ? [...x, k] : x.filter((y) => y !== k)))} />{t(`asl.k.${k}`)}</label>)}</fieldset>
      <p className="as-note">{t(active?.external ? "asl.ctxNoteExternal" : "asl.ctxNoteLocal")}</p>
      {settings && <ProviderPanel s={settings} onSettings={setSettings} />}
      {settings && <PrivacyPanel s={settings} onSettings={setSettings} onCleared={() => { setConv(null); void loadList(); }} />}
      <details className="asl-toolsreg"><summary className="h-sec">{t("as.tools")}</summary><ul className="as-tools" role="list">{tools.map((x) => <li key={x.name} title={x.sideEffects}><code>{x.name}</code><RiskTag r={x.risk} /></li>)}</ul><p className="as-note">{t("as.noShell")}</p></details>
    </aside></div>
    {consent && <Consent preview={consent.preview} onSend={() => void confirmSend()} onCancel={cancelConsent} />}
  </div>;
}
