// Phase 16 — voice controls of the Assistant composer. The microphone opens only on the button (or the shortcut /
// wake word the user configured); the waveform is drawn from the real level events of the open stream (DOM update,
// no React render per frame). A transcript that needs checking is shown in an editable panel and is sent only with
// the user's Send. Approval cards are never decided by voice (the note says so while one is open).
import { useEffect, useRef, useState } from "react";
import { commands, type VoiceStatus_Serialize as Status } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { onVoiceLevel, onVoicePartial, busy, type VoiceTranscript } from "../../voice/live";

const BARS = 24;
const voiceErr = (e: unknown) => { const k = (e as { messageKey?: string } | null)?.messageKey; return typeof k === "string" && /^voi\.[a-zA-Z_.]+$/.test(k) ? k : "voi.e.worker"; };
const tv = (k: string | null | undefined) => (k && /^voi\.[a-zA-Z_.]+$/.test(k) ? t(k) : "");

function Icon({ id }: { id: string }) { return <svg className="i" aria-hidden="true"><use href={`#i-${id}`} /></svg>; }

/** Live waveform of the open microphone (24 envelope points per block, from the very samples being recognised). */
function Wave({ session }: { session: number }) {
  const ref = useRef<SVGSVGElement>(null);
  useEffect(() => onVoiceLevel((l) => {
    const svg = ref.current; if (!svg || l.session !== session) return;
    const bars = svg.querySelectorAll("rect");
    l.wave.slice(0, BARS).forEach((v, i) => { const h = Math.max(1.5, Math.min(1, v * 4) * 22); const b = bars[i]; if (b) { b.setAttribute("height", h.toFixed(1)); b.setAttribute("y", (12 - h / 2).toFixed(1)); } });
    svg.dataset.speech = l.speech ? "1" : "0";
  }), [session]);
  return <svg ref={ref} className="voi-wave" viewBox={`0 0 ${BARS * 4} 24`} role="img" aria-label={t("voi.ui.wave")}>
    {Array.from({ length: BARS }, (_, i) => <rect key={i} x={i * 4 + 0.75} y={11.25} width={2.5} height={1.5} rx={1} />)}
  </svg>;
}

/** What the recogniser makes of the speech so far. Provisional: the final transcript replaces it and only that one acts. */
function Partial({ session }: { session: number }) {
  const [p, setP] = useState("");
  useEffect(() => { setP(""); return onVoicePartial((x) => { if (x.session === session) setP(x.text); }); }, [session]);
  return p ? <p className="voi-partial" aria-live="off"><small className="muted">{t("voi.ui.partial")}</small> {p}</p> : null;
}

export function VoiceButton({ status, disabled }: { status: Status | null; disabled?: boolean }) {
  if (!status || status.state === "disabled") return null;
  const listening = status.state === "listening" && status.origin !== "test";
  const isBusy = busy(status);
  const click = async () => {
    try {
      if (listening) await commands.voiceStop(status.session);
      else if (!isBusy) await commands.voiceStart("button");
    } catch (e) { toast(t(voiceErr(e))); }
  };
  return <button type="button" className={`btn btn--icon voi-mic${listening ? " is-live" : ""}`} aria-pressed={listening} disabled={disabled || (isBusy && !listening) || !status.sttReady}
    title={status.sttReady ? (listening ? t("voi.ui.stop") : t("voi.ui.mic")) : t("voi.ui.setup")} aria-label={listening ? t("voi.ui.stop") : t("voi.ui.mic")} onClick={() => void click()}>
    <Icon id="mic" /></button>;
}

/** State line under the composer while a voice session runs (or a reply is being read). */
export function VoiceStrip({ status }: { status: Status | null }) {
  const [, setN] = useState(0);
  useEffect(() => { const k = (e: KeyboardEvent) => { if (e.key === "Escape" && busy(status)) { e.preventDefault(); void commands.voiceCancel(); } }; window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k); }, [status]);
  useEffect(() => setN((n) => n + 1), [status?.state]);
  if (!status || status.state === "disabled") return null;
  const isBusy = busy(status) || status.speaking;
  const msg = status.error ?? status.notice;
  if (!isBusy) {
    return <div className="voi-strip voi-strip--idle" role="status">
      {status.wakeListening && <span className="voi-tag"><span className="live-dot" aria-hidden="true" />{t("voi.ui.wakeOn")}</span>}
      {msg && <span className={status.error ? "asl-err" : "as-note"}>{tv(msg)}</span>}
      {status.canReplay && <button type="button" className="btn btn--ghost btn--sm" onClick={() => void commands.voiceReplay().catch((e) => toast(t(voiceErr(e))))}>{t("voi.ui.replay")}</button>}
      {!status.sttReady && <a className="as-link" href="#/settings/voice">{t("voi.ui.setupLink")}</a>}
    </div>;
  }
  return <div className="voi-strip" role="status" aria-live="polite">
    {status.micOpen && !status.wakeListening && <span className="live-dot" aria-hidden="true" />}
    <b>{t(`voi.st.${status.state}`)}</b>
    {status.origin && <small className="muted">· {t(`voi.o.${status.origin}`)}</small>}
    {status.cloud && status.origin !== "wakeWord" && status.origin !== "test" && ["listening", "processingSpeech"].includes(status.state) && <span className="voi-tag">{t("voi.ui.cloud")}</span>}
    {status.synthetic && <span className="voi-tag voi-tag--synthetic">{t("voi.ui.synthetic")}</span>}
    {status.state === "listening" && <Wave session={status.session} />}
    {status.state === "listening" && status.origin !== "test" && <Partial session={status.session} />}
    {status.state === "awaitingApproval" && <span className="as-note voi-noappr"><Icon id="info" />{t("voi.ui.noApproval")}</span>}
    <span className="voi-strip__sp" />
    {status.speaking && <button type="button" className="btn btn--sm" onClick={() => void commands.voiceStopSpeaking()}>{t("voi.ui.stopSpeaking")}</button>}
    {busy(status) && <button type="button" className="btn btn--ghost btn--sm" onClick={() => void commands.voiceCancel()}>{t("voi.ui.cancel")}</button>}
  </div>;
}

/** Editable transcript; nothing is sent without the user's Send. */
export function VoiceReview({ tr, onSend, onDiscard }: { tr: VoiceTranscript; onSend: (text: string) => void; onDiscard: () => void }) {
  const [text, setText] = useState(tr.text);
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => { setText(tr.text); requestAnimationFrame(() => ref.current?.focus()); }, [tr]);
  return <section className="voi-review" aria-labelledby="voi-review-h">
    <p className="overline" id="voi-review-h">{t("voi.ui.review")}{tr.cloud ? ` · ${t("voi.ui.cloudDone")}` : ""}{tr.synthetic ? ` · ${t("voi.ui.synthetic")}` : ""}</p>
    <label className="sr-only" htmlFor="voi-review-t">{t("voi.ui.review")}</label>
    <textarea id="voi-review-t" ref={ref} rows={2} maxLength={2000} value={text} onChange={(e) => setText(e.target.value)}
      onKeyDown={(e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onDiscard(); } }} />
    {!!tr.reasons.length && <ul className="voi-reasons" role="list">{tr.reasons.map((r) => <li key={r}><Icon id="info" />{tv(r)}</li>)}</ul>}
    <p className="as-note">{t("voi.ui.reviewNote")} <small className="muted">{t("voi.ui.heard", { s: (tr.audioS ?? 0).toFixed(1), ms: tr.ms })}</small></p>
    <div className="as-plan__acts"><button type="button" className="btn" onClick={onDiscard}>{t("voi.ui.discard")}</button>
      <button type="button" className="btn btn--primary" disabled={!text.trim()} onClick={() => onSend(text.trim())}>{t("voi.ui.send")}</button></div>
  </section>;
}
