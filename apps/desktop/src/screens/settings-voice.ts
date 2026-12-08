// Settings › Voice (Phase 16, native). Everything here talks to S's voice service:
// - Voice is off by default; while off nothing (microphone, helper, model) is loaded.
// - Models are never bundled: each catalogue item is installed only after the user approves its plan (source, size,
//   licence) — two-step plan → token → execute, SHA-256 verified; removal is two-step as well.
// - The microphone opens here only for the explicit 5-second microphone test (levels only, nothing recognised).
// - Only Windows' installed voices are offered, each under the language Windows reports for it.
import "../core/i18n-voice";
import { commands, type VoiceSettings_Serialize as VS, type VoiceView_Serialize as View, type VoiceModel_Serialize as Model, type VoiceTtsVoice as TtsVoice, type VoiceDevices } from "../ipc/bindings";
import { t, lang } from "../core/i18n";
import { esc } from "../core/dom";
import { confirmDialog } from "../components/intel";
import { toast } from "../components/ui";
import { onVoiceStatus, onVoiceLevel, onVoiceInstall } from "../voice/live";

const verr = (e: unknown) => { const k = (e as { messageKey?: string } | null)?.messageKey; return t(typeof k === "string" && /^voi\.[a-zA-Z_.]+$/.test(k) ? k : "voi.e.save"); };
const tv = (k: string | null | undefined) => (k && /^voi\.[a-zA-Z_.]+$/.test(k) ? t(k) : "");
function fmtB(n: number | null | undefined) {
  const v = n ?? 0; const l = lang() === "tr" ? "tr-TR" : "en-GB";
  return v >= 1e9 ? `${(v / 1e9).toLocaleString(l, { maximumFractionDigits: 2 })} GB` : `${(v / 1e6).toLocaleString(l, { maximumFractionDigits: 1 })} MB`;
}

export async function fillVoice(el: HTMLElement) {
  let view: View; let models: Model[] = []; let voices: TtsVoice[] = []; let dev: VoiceDevices = { mics: [], permission: "unknown" };
  try { [view, models] = await Promise.all([commands.voiceGetStatus(), commands.voiceListModels()]); }
  catch (e) { el.removeAttribute("aria-busy"); el.textContent = verr(e); return; }
  void commands.voiceListVoices().then((v) => { voices = v; draw(); }, () => {});
  void commands.voiceListDevices().then((d) => { dev = d; draw(); }, () => {});

  const row = (title: string, desc: string, ctl: string) => `<div class="set-group__row"><div class="se-txt"><b>${esc(title)}</b>${desc ? `<span>${esc(desc)}</span>` : ""}</div><div class="se-ctl">${ctl}</div></div>`;
  const group = (title: string, body: string) => `<section class="set-group"><h3>${esc(title)}</h3>${body}</section>`;
  const sw = (k: string, on: boolean, label: string, dis = false) => `<input class="switch" type="checkbox" data-v="${k}" ${on ? "checked" : ""} ${dis ? "disabled" : ""} aria-label="${esc(label)}">`;
  const num = (k: string, v: number, min: number, max: number, step: number, label: string) => `<input type="number" class="voi-num" data-v="${k}" value="${v}" min="${min}" max="${max}" step="${step}" aria-label="${esc(label)}">`;
  const select = (k: string, label: string, opts: [string, string][], cur: string, dis = false) => `<select data-v="${k}" aria-label="${esc(label)}" ${dis ? "disabled" : ""}>${opts.map(([v, l]) => `<option value="${esc(v)}" ${v === cur ? "selected" : ""}>${esc(l)}</option>`).join("")}</select>`;
  const speaks = (v: TtsVoice, l: string) => v.language.toLowerCase().split("-")[0] === l;

  function modelRow(m: Model) {
    const it = m.item; const s = view.settings; const inst = m.installed != null; const p = m.installing;
    const pct = p && p.total ? Math.floor(((p.done ?? 0) / p.total) * 100) : 0;
    const stage = p ? (p.stage === "verify" ? t("voi.s.verifying") : p.stage === "unpack" ? t("voi.s.unpacking") : t("voi.s.installing", { p: `${pct}%` })) : "";
    const using = it.kind === "stt" && s.sttModel === it.id;
    const acts = p ? `<span role="status">${esc(stage)}</span> <button type="button" class="btn btn--ghost btn--sm" data-act="cancelInstall">${esc(t("voi.s.cancelInstall"))}</button>`
      : inst ? `${it.kind === "stt" ? (using ? `<span class="tag">${esc(t("voi.s.model.inUse"))}</span>` : `<button type="button" class="btn btn--sm" data-use="${esc(it.id)}">${esc(t("voi.s.model.use"))}</button>`) : ""} <button type="button" class="btn btn--ghost btn--sm" data-remove="${esc(it.id)}">${esc(t("voi.s.remove"))}</button>`
        : `<button type="button" class="btn btn--sm${it.recommended ? " btn--primary" : ""}" data-install="${esc(it.id)}">${esc(t("voi.s.install"))}</button>`;
    return `<li class="voi-model" data-id="${esc(it.id)}"><div class="se-txt"><b>${esc(t(it.title))}</b>
      <span>${esc(inst ? t("voi.s.installed", { b: fmtB(m.installed) }) : t("voi.s.notInstalled", { b: fmtB(m.size) }))} · ${esc(t("voi.s.ram", { n: it.approxRamMb }))}</span>
      <span class="muted">${esc(t("voi.s.license"))}: <span lang="en">${esc(it.license)}</span>${it.licenseNote ? ` — ${esc(tv(it.licenseNote))}` : ""}</span>
      <span class="muted">${esc(t("voi.s.source"))}: <span lang="en">${esc(it.source)}</span></span>
      ${p ? `<progress max="100" value="${pct}" aria-label="${esc(stage)}"></progress>` : ""}</div><div class="se-ctl">${acts}</div></li>`;
  }

  function draw() {
    const s = view.settings; const st = view.status; const on = s.enabled;
    const kwsInstalled = models.some((m) => m.item.kind === "kws" && m.installed != null);
    const vopts = (l: string): [string, string][] => [["", t("voi.s.voiceAuto")], ...voices.filter((v) => speaks(v, l)).map((v) => [v.id, `${v.name} (${v.language})`] as [string, string])];
    const w = st.worker;
    el.removeAttribute("aria-busy");
    el.innerHTML = `<p class="se-note">${esc(t("voi.s.lede"))}</p>` +
      group(t("voi.s.title"),
        row(t("voi.s.enable"), t("voi.s.enable.d"), sw("enabled", on, t("voi.s.enable"))) +
        `<p class="se-note" role="status">${esc(t(`voi.st.${st.state}`))}${st.testMode ? ` · ${esc(t("voi.ui.synthetic"))}` : ""}${st.error ? ` — ${esc(tv(st.error))}` : ""}</p>` +
        row(t("voi.s.mic"), "", select("micDevice", t("voi.s.mic"), [["", t("voi.s.mic.default")], ...dev.mics.map((m) => [m.id, m.name] as [string, string])], s.micDevice ?? "", !on)) +
        row(t("voi.s.perm"), "", `<span class="tag">${esc(t(`voi.s.perm.${dev.permission}`))}</span>`) +
        row(t("voi.s.micTest"), t("voi.s.micTest.d"), `<button type="button" class="btn btn--sm" data-act="micTest" ${on ? "" : "disabled"}>${esc(t("voi.s.micTest"))}</button> <span class="voi-meter" aria-hidden="true"><i></i></span>`) +
        row(t("voi.s.ptt"), "", select("ptt", t("voi.s.ptt"), [["hold", t("voi.s.ptt.hold")], ["toggle", t("voi.s.ptt.toggle")]], s.ptt, !on)) +
        row(t("voi.s.shortcut"), t("voi.s.shortcut.d"), `<code>${esc(view.shortcut || t("voi.s.shortcut.none"))}</code> <a class="as-link" href="#/settings/island">${esc(t("se.s.island"))}</a>`) +
        row(t("voi.s.lang"), "", select("language", t("voi.s.lang"), [["auto", t("voi.s.lang.auto")], ["tr", t("voi.s.lang.tr")], ["en", t("voi.s.lang.en")]], s.language, !on)) +
        row(t("voi.s.review"), t("voi.s.review.d"), sw("reviewAlways", s.reviewAlways, t("voi.s.review"), !on)) +
        row(t("voi.s.live"), t("voi.s.live.d"), sw("liveText", s.liveText, t("voi.s.live"), !on)) +
        `<p class="se-note">${esc(t("voi.ui.noApproval"))}</p>`) +
      group(t("voi.s.models"), `<p class="se-note">${esc(t("voi.s.models.d"))}</p><ul class="voi-models" role="list">${models.map(modelRow).join("")}</ul>`) +
      group(t("voi.s.cloud"),
        row(t("voi.s.cloud.enable"), t(st.cloudReady || s.cloudStt ? "voi.s.cloud.d" : "voi.s.cloud.needKey"), `<input class="switch" type="checkbox" data-cloud ${s.cloudStt ? "checked" : ""} ${on && (st.cloudReady || s.cloudStt) ? "" : "disabled"} aria-label="${esc(t("voi.s.cloud.enable"))}">${st.cloudReady ? "" : ` <a class="as-link" href="#/assistant">${esc(t("voi.s.cloud.key"))}</a>`}`)) +
      group(t("voi.s.limits"),
        row(t("voi.s.maxSeconds"), "", num("maxSeconds", s.maxSeconds, 5, 120, 5, t("voi.s.maxSeconds"))) +
        row(t("voi.s.silenceMs"), "", num("silenceMs", s.silenceMs, 400, 5000, 100, t("voi.s.silenceMs"))) +
        row(t("voi.s.noSpeechMs"), "", num("noSpeechMs", s.noSpeechMs, 2000, 30000, 500, t("voi.s.noSpeechMs")))) +
      group(t("voi.s.tts"),
        row(t("voi.s.tts.enable"), t("voi.s.tts.d"), sw("tts.enabled", s.tts.enabled, t("voi.s.tts.enable"), !on)) +
        row(t("voi.s.voiceTr"), vopts("tr").length > 1 ? "" : t("voi.s.noVoices"), `${select("tts.voiceTr", t("voi.s.voiceTr"), vopts("tr"), s.tts.voiceTr ?? "", !on)} <button type="button" class="btn btn--ghost btn--sm" data-test="tr" ${on ? "" : "disabled"}>${esc(t("voi.s.test"))}</button>`) +
        row(t("voi.s.voiceEn"), vopts("en").length > 1 ? "" : t("voi.s.noVoices"), `${select("tts.voiceEn", t("voi.s.voiceEn"), vopts("en"), s.tts.voiceEn ?? "", !on)} <button type="button" class="btn btn--ghost btn--sm" data-test="en" ${on ? "" : "disabled"}>${esc(t("voi.s.test"))}</button>`) +
        row(t("voi.s.rate"), "", `<input type="range" data-v="tts.rate" min="-10" max="10" step="1" value="${s.tts.rate}" aria-label="${esc(t("voi.s.rate"))}" ${on ? "" : "disabled"}>`) +
        row(t("voi.s.volume"), "", `<input type="range" data-v="tts.volume" min="0" max="100" step="5" value="${s.tts.volume}" aria-label="${esc(t("voi.s.volume"))}" ${on ? "" : "disabled"}>`)) +
      group(t("voi.s.wake"),
        row(t("voi.s.wake.enable"), t(kwsInstalled ? "voi.s.wake.d" : "voi.s.wake.needModel"), sw("wake.enabled", s.wake.enabled, t("voi.s.wake.enable"), !on || (!kwsInstalled && !st.testMode && !s.wake.enabled))) +
        row(t("voi.s.wake.phrase"), "", select("wake.phrase", t("voi.s.wake.phrase"), [["heyS", "Hey S"], ["heyEs", "Hey Es"]], s.wake.phrase, !on)) +
        row(t("voi.s.wake.sens"), "", `<input type="range" data-v="wake.sensitivity" min="1" max="5" step="1" value="${s.wake.sensitivity}" aria-label="${esc(t("voi.s.wake.sens"))}" ${on ? "" : "disabled"}>`)) +
      group(t("voi.s.conv"),
        row(t("voi.s.conv.enable"), t("voi.s.conv.d"), sw("conversation.enabled", s.conversation.enabled, t("voi.s.conv.enable"), !on)) +
        row(t("voi.s.conv.turns"), "", num("conversation.maxTurns", s.conversation.maxTurns, 1, 20, 1, t("voi.s.conv.turns")))) +
      group(t("voi.s.privacy"),
        row(t("voi.s.timeline"), t("voi.s.timeline.d"), sw("timeline", s.timeline, t("voi.s.timeline"), !on)) +
        row(t("voi.s.ducking"), t("voi.s.ducking.d"), sw("ducking", s.ducking, t("voi.s.ducking"), !on)) +
        row(t("voi.s.unload"), "", num("idleUnloadS", s.idleUnloadS, 15, 3600, 15, t("voi.s.unload"))) +
        row(t("voi.s.threads"), "", num("threads", s.threads, 1, 8, 1, t("voi.s.threads"))) +
        `<p class="se-note" role="status">${esc(t("voi.s.worker", { s: w.running ? t("voi.s.worker.on", { p: w.pid ?? "—", ms: w.loadMs ?? "—" }) : t("voi.s.worker.off") }))}</p>`);
  }

  async function save(patch: (s: VS) => void) {
    const next: VS = JSON.parse(JSON.stringify(view.settings)); patch(next);
    try { view = await commands.voiceSetSettings(next); toast(t("voi.s.saved")); } catch (e) { toast(verr(e)); }
    draw();
  }
  const reloadModels = async () => { try { models = await commands.voiceListModels(); } catch { /* keep */ } draw(); };

  draw();
  // listeners end with the section (checked on the next event: no observer on the whole document)
  const alive = () => { if (el.isConnected) return true; offS(); offL(); offI(); return false; };
  const offS = onVoiceStatus((st) => { if (!alive()) return; view = { ...view, status: st }; if (!el.contains(document.activeElement) || (document.activeElement as HTMLElement).tagName === "BUTTON") draw(); });
  const offL = onVoiceLevel((l) => { if (!alive()) return; const i = el.querySelector<HTMLElement>(".voi-meter i"); if (i) i.style.width = `${Math.max(0, Math.min(100, (l.db + 60) * (100 / 60)))}%`; });
  const offI = onVoiceInstall((e) => {
    if (!alive()) return;
    const m = models.find((x) => x.item.id === e.id); if (!m) return;
    if (e.done) { toast(e.done === "ok" ? t("voi.s.installDone", { m: t(m.item.title) }) : tv(e.done)); void reloadModels(); return; }
    m.installing = e.progress; draw();
  });

  el.addEventListener("change", async (e) => {
    const c = e.target as HTMLInputElement;
    if (c.dataset.cloud !== undefined) {
      if (!c.checked) return void save((s) => { s.cloudStt = false; });
      c.checked = false; // on only after the approval
      try {
        const plan = await commands.voicePlanCloud();
        const ok = await confirmDialog({ title: t("voi.s.cloud.title"), confirm: t("voi.s.cloud.ok"), body: `<p>${esc(t("voi.s.cloud.body", { h: plan.host, m: plan.model }))}</p><p class="asl-warn">${esc(t("voi.s.cloud.cost"))}</p>` });
        if (ok) { view = await commands.voiceExecuteCloud(plan.token); toast(t("voi.s.saved")); }
      } catch (x) { toast(verr(x)); }
      return draw();
    }
    const tg = e.target as HTMLInputElement | HTMLSelectElement; const k = tg.dataset.v; if (!k) return;
    const val = tg instanceof HTMLInputElement && tg.type === "checkbox" ? tg.checked : tg instanceof HTMLInputElement && (tg.type === "number" || tg.type === "range") ? Math.round(+tg.value || 0) : tg.value;
    void save((s) => {
      const [a, b] = k.split(".");
      const target = (b ? (s as unknown as Record<string, Record<string, unknown>>)[a] : (s as unknown as Record<string, unknown>)) as Record<string, unknown>;
      const key = b ?? a;
      target[key] = (key === "micDevice" || key === "voiceTr" || key === "voiceEn") && val === "" ? null : val;
    });
  });
  el.addEventListener("click", async (e) => {
    const b = (e.target as Element).closest<HTMLElement>("[data-act],[data-install],[data-remove],[data-use],[data-test]"); if (!b) return;
    if (b.dataset.act === "micTest") { try { await commands.voiceStart("micTest"); } catch (x) { toast(verr(x)); } return; }
    if (b.dataset.act === "cancelInstall") { await commands.voiceCancelInstall(); return; }
    if (b.dataset.test) { try { await commands.voiceTestVoice(b.dataset.test); } catch (x) { toast(verr(x)); } return; }
    if (b.dataset.use) { const id = b.dataset.use; void save((s) => { s.sttModel = id; }); return; }
    if (b.dataset.install) {
      try {
        const plan = await commands.voicePlanInstall(b.dataset.install);
        const name = t(plan.item.title);
        const ok = await confirmDialog({ title: t("voi.s.installTitle", { m: name }), confirm: t("voi.s.installOk"),
          body: `<p>${esc(t("voi.s.installBody", { b: fmtB(plan.size), h: plan.hosts.join(", ") }))}</p><p>${esc(t("voi.s.license"))}: <span lang="en">${esc(plan.item.license)}</span>${plan.item.licenseNote ? ` — ${esc(tv(plan.item.licenseNote))}` : ""}</p>${plan.needsRuntime ? `<p class="asl-warn">${esc(t("voi.s.installNeedsRuntime"))}</p>` : ""}` });
        if (!ok) return;
        await commands.voiceExecuteInstall(plan.token); void reloadModels();
      } catch (x) { toast(verr(x)); }
      return;
    }
    if (b.dataset.remove) {
      try {
        const plan = await commands.voicePlanRemove(b.dataset.remove);
        const ok = await confirmDialog({ title: t("voi.s.removeTitle", { m: t(plan.item.title) }), confirm: t("voi.s.remove"), danger: true,
          body: `<p>${esc(t("voi.s.removeBody", { b: fmtB(plan.bytes) }))}</p>${plan.inUse ? `<p class="asl-warn">${esc(t("voi.s.removeInUse"))}</p>` : ""}` });
        if (!ok) return;
        await commands.voiceExecuteRemove(plan.token); toast(t("voi.s.removed"));
      } catch (x) { toast(verr(x)); }
      void reloadModels();
    }
  });
}
