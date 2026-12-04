// Assistant — S Intelligence. Not a chatbot: every reply is a structured sheet (what was read, with which
// tool, at what risk; the answer; data; an action plan that only runs after approval; where to go next).
// Rule-based and deterministic — no language model is connected, and the screen says so.
import "../core/i18n-as";
import "../styles/assistant.css";
import { store } from "../core/store";
import { t, lang } from "../core/i18n";
import { esc, $ } from "../core/dom";
import { router, type Route } from "../core/router";
import { reduced } from "../core/motion";
import "../core/i18n-fs";
import * as focus from "../core/focus";
import { live } from "../core/live";
import { isNative } from "../platform/native";
import { onStorage } from "../storage/live";
import { commands as knIpc, type RetrievedPassage_Serialize } from "../ipc/bindings";
import "../core/i18n-knowledge-core";
import { toast } from "../components/ui";
import { pageHead, tl, confirmDialog } from "../components/intel";
import { recognise, answer, SUGGESTED, TOOLS, type AssistantMessage, type AssistantActionPlan, type Block } from "../data/assistant";
import { projects, byId } from "../data/projects";
import type { L } from "../data/world";

const RISK_ICON = { read: "eye", low: "ok", confirm: "warning", privileged: "permission" } as const;
// conversation survives screen changes (session only; never persisted)
let messages: AssistantMessage[] = []; let ctxProject = ""; let mseq = 0;

export function mountAssistant(view: HTMLElement, route: Route) {
  let timer = 0; let running: AssistantActionPlan | null = null;
  const tx = (x: L | string) => (typeof x === "string" ? x : tl(x));

  function shell() {
    view.innerHTML = `<div class="as">
      ${pageHead(t("as.title"), t("as.sub"), `<span class="as-nollm" data-tip="${esc(t("as.noLlmTip"))}" tabindex="0"><svg class="i" aria-hidden="true"><use href="#i-info"/></svg>${esc(t("as.noLlm"))}</span>`, t("as.kicker"))}
      <div class="as-body"><section class="as-main" aria-label="${esc(t("as.conversation"))}">
        <ol class="as-log" id="as-log" aria-live="polite" aria-relevant="additions">${log()}</ol>
        <form class="as-compose" id="as-form" autocomplete="off"><label class="sr-only" for="as-q">${esc(t("as.ask"))}</label>
          <textarea id="as-q" rows="1" maxlength="280" placeholder="${esc(t("as.placeholder"))}"></textarea>
          <button type="submit" class="btn" aria-label="${esc(t("as.send"))}"><svg class="i" aria-hidden="true"><use href="#i-arrow-left" transform="rotate(180 10 10)"/></svg>${esc(t("as.send"))}</button></form>
        <p class="as-hint">${esc(t("as.hint"))}</p></section>
      <aside class="as-rail" aria-label="${esc(t("as.context"))}">${rail()}</aside></div></div>`;
    scrollEnd(false);
  }
  function rail() {
    return `<p class="overline">${esc(t("as.context"))}</p>
      <label class="field as-ctx"><svg class="i" aria-hidden="true"><use href="#i-repo"/></svg><span class="sr-only">${esc(t("as.ctxProject"))}</span><select id="as-ctx" aria-label="${esc(t("as.ctxProject"))}"><option value="">${esc(t("as.ctxNone"))}</option>${projects.map((p) => `<option value="${p.id}" ${p.id === ctxProject ? "selected" : ""}>${esc(p.name)}</option>`).join("")}</select></label>
      <dl class="as-dl"><dt>${esc(t("as.ctxWorkspace"))}</dt><dd>${esc(t(`home.state.${store.get().homeState}`))}</dd><dt>${esc(t("as.ctxFocus"))}</dt><dd>${esc(t(`fo.st.${focus.focusState().status}`, { phase: t(`fo.ph.${focus.focusState().phase}`) }))}</dd>${isNative ? `<dt>${esc(t("as.ctxToday"))}</dt><dd>${esc(t("as.ctxTodayV", { n: focus.sessions().length, m: Math.round(focus.sessions().reduce((x, y) => x + y.activeSec, 0) / 60) }))}</dd>` : ""}<dt>${esc(t("as.ctxData"))}</dt><dd>${esc(t("as.ctxDataV"))}</dd></dl>
      <h3 class="h-sec">${esc(t("as.tools"))}</h3><ul class="as-tools" role="list">${Object.entries(TOOLS).map(([id, x]) => `<li><code>${esc(id)}</code>${riskTag(x.risk)}</li>`).join("")}</ul>
      <p class="as-note">${esc(t("as.noShell"))}</p>
      ${messages.length ? `<button type="button" class="btn btn--ghost btn--sm" data-clear>${esc(t("as.clear"))}</button>` : ""}`;
  }
  const riskTag = (r: keyof typeof RISK_ICON) => `<span class="au-risk au-risk--${r}"><svg class="i" aria-hidden="true"><use href="#i-${RISK_ICON[r]}"/></svg>${esc(t(`au.risk.${r}`))}</span>`;
  // Phase 08 retrieval adapter: local keyword passages per user message (native only). No model, nothing is sent;
  // a future assistant (Phase 11) must still ask before any passage leaves the computer.
  const kn = new Map<string, RetrievedPassage_Serialize[]>();
  const knBlock = (id: string) => { const ps = kn.get(id); if (!ps?.length) return "";
    return `<li class="as-msg as-msg--s as-kn" id="kn-${id}"><p class="as-who"><span class="as-mark" aria-hidden="true">S</span>${esc(t("kl.as.title"))}</p>
      <ul class="as-links" role="list">${ps.map((x) => `<li><a class="as-link" href="#/knowledge/${x.kind === "note" ? "notes" : "documents"}/${x.id}"><b>${esc(x.title)}</b> <small class="muted">${esc(x.passage.slice(0, 160))}</small></a></li>`).join("")}</ul>
      <p class="as-note">${esc(t("kl.as.note"))}</p></li>`; };
  function log() {
    if (!messages.length) return `<li class="as-empty"><h2>${esc(t("as.emptyTitle"))}</h2><p>${esc(t("as.emptyLede"))}</p>${suggestions()}</li>`;
    return messages.map((m) => msg(m) + (m.role === "user" ? knBlock(m.id) : "")).join("");
  }
  const suggestions = () => `<ul class="as-sugg" role="list">${SUGGESTED.map((s) => `<li><button type="button" class="as-q" data-q="${esc(tl(s.q))}">${esc(tl(s.q))}</button></li>`).join("")}</ul>`;
  function msg(m: AssistantMessage) {
    if (m.role === "user") return `<li class="as-msg as-msg--user" id="m-${m.id}"><p>${esc(m.text)}</p>${m.context ? `<span class="as-msg__ctx">${esc(t("as.withCtx", { p: byId(m.context)?.name ?? "" }))}</span>` : ""}</li>`;
    if (m.intent === "unknown") return `<li class="as-msg as-msg--s as-msg--unknown" id="m-${m.id}"><p class="as-who"><span class="as-mark" aria-hidden="true">S</span>${esc(t("as.unknownHead"))}</p><p>${esc(t("as.unknown"))}</p>${suggestions()}</li>`;
    return `<li class="as-msg as-msg--s" id="m-${m.id}"><p class="as-who"><span class="as-mark" aria-hidden="true">S</span>${esc(t("as.readWith"))}${(m.tools ?? []).map((x) => `<code class="as-tool as-tool--${TOOLS[x].risk}" data-tip="${esc(tl(TOOLS[x].label))} · ${esc(t(`au.risk.${TOOLS[x].risk}`))}" tabindex="0">${esc(x)}</code>`).join("")}</p>
      <p class="as-answer">${esc(tx(m.answer!))}</p>
      ${(m.blocks ?? []).map(block).join("")}
      ${m.plan ? plan(m.plan) : ""}
      ${m.links?.length ? `<nav class="as-links" aria-label="${esc(t("as.goTo"))}">${m.links.map((x) => `<a class="as-link" href="${esc(x.href)}">${esc(tl(x.label))}<svg class="i" aria-hidden="true"><use href="#i-chev-right"/></svg></a>`).join("")}</nav>` : ""}</li>`;
  }
  function block(b: Block) {
    if (b.kind === "doc") return `<figure class="as-doc"><figcaption>${esc(b.title ? tl(b.title) : "")}<button type="button" class="btn btn--ghost btn--sm" data-copydoc><svg class="i" aria-hidden="true"><use href="#i-copy"/></svg>${esc(t("as.copy"))}</button></figcaption><pre>${esc(b.doc)}</pre></figure>`;
    return `<div class="as-rows">${b.title ? `<p class="overline">${esc(tl(b.title))}</p>` : ""}<ul role="list">${(b.rows ?? []).map((r) => `<li><span>${esc(tx(r.k))}</span><b class="num">${esc(tx(r.v))}</b>${r.p != null ? `<i style="--p:${Math.round(r.p * 100)}%" aria-hidden="true"></i>` : ""}</li>`).join("")}</ul></div>`;
  }
  function plan(p: AssistantActionPlan) {
    const st = (i: number) => (p.status === "done" ? "ok" : p.status === "cancelled" ? "stopped" : p.status === "running" ? (i < p.progress ? "ok" : i === p.progress ? "running" : "pending") : "pending");
    return `<section class="as-plan as-plan--${p.status}" aria-label="${esc(t("as.plan"))}: ${esc(tl(p.title))}"><header><p class="overline">${esc(t("as.plan"))} · ${esc(t(`as.ps.${p.status}`))}</p><h3>${esc(tl(p.title))}</h3>${riskTag(p.risk)}</header>
      <ol class="as-steps">${p.steps.map((s, i) => `<li class="au-step au-step--${st(i)}"><span class="au-step__st">${esc(t(`au.step.${st(i)}`))}</span><b>${i + 1}. ${esc(tl(s.label))}</b><span><code>${esc(s.tool)}</code> · ${esc(t(`au.risk.${TOOLS[s.tool].risk}`))} · ${esc(tl(s.preview))}</span></li>`).join("")}</ol>
      <div class="as-changes"><p class="overline">${esc(t("as.changes"))}</p><ul role="list">${p.changes.map((c) => `<li>${esc(tl(c))}</li>`).join("")}</ul></div>
      ${p.status === "proposed" ? `<div class="as-plan__acts"><button type="button" class="btn" data-cancel="${p.id}">${esc(t("cmd.risk.cancel"))}</button><button type="button" class="btn btn--primary" data-approve="${p.id}">${esc(t(p.risk === "confirm" ? "as.review" : "as.approve"))}</button></div><p class="as-note">${esc(t("as.planNote"))}</p>` : ""}
      ${p.status === "done" && p.result ? `<div class="as-result" role="status"><p class="overline">${esc(t("as.result"))}</p><ul role="list">${p.result.map((r) => `<li><svg class="i" aria-hidden="true"><use href="#i-ok"/></svg>${esc(tl(r))}</li>`).join("")}</ul></div>` : ""}
      ${p.status === "cancelled" ? `<p class="as-note">${esc(t("as.cancelledNote"))}</p>` : ""}</section>`;
  }

  // ── conversation ──
  function ask(text: string) {
    const q = text.trim().slice(0, 280); if (!q) return;
    const uid = `m${++mseq}`;
    messages.push({ id: uid, role: "user", at: Date.now(), text: q, context: ctxProject || undefined });
    if (isNative) void knIpc.knowledgeRetrieve(q.slice(0, 200), ctxProject || null, 3).then((ps) => { if (ps.length) { kn.set(uid, ps); refresh(); } }, () => {});
    const r = recognise(q);
    if (!r) messages.push({ id: `m${++mseq}`, role: "s", at: Date.now(), intent: "unknown" });
    else messages.push({ id: `m${++mseq}`, role: "s", at: Date.now(), ...answer(r.intent, q, ctxProject || undefined, r.project) });
    refresh(); scrollEnd(true);
  }
  function refresh() { const lg = $("#as-log", view); if (lg) lg.innerHTML = log(); const rl = $(".as-rail", view); if (rl) rl.innerHTML = rail(); }
  // scroll inside the conversation only (never the page), so the composer and header stay put
  function scrollEnd(smooth: boolean) { requestAnimationFrame(() => { const lg = $("#as-log", view); const last = $("#as-log > li:last-child", view) as HTMLElement | null; if (!lg || !last) return; const prevUser = last.previousElementSibling as HTMLElement | null; const top = (prevUser ?? last).offsetTop - 8; lg.scrollTo({ top, behavior: smooth && !reduced() ? "smooth" : "auto" }); }); }
  const planById = (id: string) => messages.find((m) => m.plan?.id === id)?.plan;

  async function approve(p: AssistantActionPlan) {
    if (p.risk === "confirm") {
      const ok = await confirmDialog({ title: t("as.confirmTitle"), confirm: t("as.approve"), detail: t("au.confirmNote"),
        body: `<p>${esc(tl(p.title))}</p><ul class="dlg__files">${p.steps.filter((s) => TOOLS[s.tool].risk === "confirm").map((s) => `<li><b>${esc(tl(s.label))}</b> — ${esc(tl(s.preview))}</li>`).join("")}</ul>` });
      if (!ok) { toast(t("au.cancelled")); return; }
    }
    p.status = "running"; p.progress = 0; running = p; refresh();
    const step = () => {
      if (p.status !== "running") return;
      p.progress++;
      if (p.progress >= p.steps.length) { finish(p); return; }
      refresh(); timer = window.setTimeout(step, reduced() ? 200 : 380);
    };
    timer = window.setTimeout(step, reduced() ? 200 : 380);
  }
  /** Apply the plan's DEMO effects only (never the OS). */
  function finish(p: AssistantActionPlan) {
    clearTimeout(timer); timer = 0; running = null; p.status = "done";
    const res: L[] = [];
    if (p.effect?.homeState) { store.set({ homeState: p.effect.homeState }); res.push({ tr: `Demo çalışma alanı → ${t(`home.state.${p.effect.homeState}`)}`, en: `Demo workspace → ${p.effect.homeState}` }); }
    if (p.effect?.focusPreset && isNative) res.push({ tr: "Asistan Focus verisini yalnız okur; bloğu Focus ekranından başlat.", en: "The Assistant only reads Focus data; start the block on the Focus screen." });
    else if (p.effect?.focusPreset) { if (focus.focusState().status !== "idle") focus.reset(); focus.start({ preset: p.effect.focusPreset, project: p.project, goal: p.project ? byId(p.project)?.name ?? "" : "" }); res.push({ tr: `Focus ${p.effect.focusPreset} başladı (ortak zamanlayıcı)`, en: `Focus ${p.effect.focusPreset} started (shared timer)` }); }
    if (p.effect?.doc) res.push({ tr: "Taslak hazır — dosya yazılmadı (prototip). Kopyalayıp kullanabilirsin.", en: "Draft ready — no file was written (prototype). Copy it to use it." });
    if (p.intent === "unusedServices") res.push({ tr: "Durdurma simüle edildi; demo servis listesi değiştirilmedi (System ekranıyla tutarlılık için).", en: "Stopping was simulated; the demo service list was not changed (to stay consistent with System)." });
    p.steps.filter((s) => TOOLS[s.tool].risk !== "read" && s.tool !== "focus.start" && s.tool !== "workspace.activate").forEach((s) => res.push({ tr: `${s.label.tr} — simüle edildi`, en: `${s.label.en} — simulated` }));
    p.result = res;
    live.log({ kind: p.effect?.homeState ? "workspace" : "assistant", start: Date.now() - p.steps.length * 380, end: Date.now(), project: p.project, title: { tr: `Asistan planı: ${p.title.tr}`, en: `Assistant plan: ${p.title.en}` }, detail: { tr: `${p.steps.length} adım · onaylandı · simülasyon`, en: `${p.steps.length} steps · approved · simulated` }, ref: "#/assistant" });
    refresh(); toast(t("as.doneToast"));
  }

  // ── events ──
  const onSubmit = (e: Event) => { e.preventDefault(); const q = $<HTMLTextAreaElement>("#as-q", view)!; ask(q.value); q.value = ""; q.focus(); };
  const onClick = (e: Event) => {
    const b = (e.target as Element).closest("[data-q],[data-approve],[data-cancel],[data-clear],[data-copydoc]") as HTMLElement | null; if (!b) return;
    if (b.dataset.q) { ask(b.dataset.q); ($("#as-q", view) as HTMLElement | null)?.focus(); return; }
    if (b.dataset.approve) { const p = planById(b.dataset.approve); if (p && p.status === "proposed" && !running) void approve(p); return; }
    if (b.dataset.cancel) { const p = planById(b.dataset.cancel); if (p) { p.status = "cancelled"; refresh(); toast(t("au.cancelled")); } return; }
    if (b.hasAttribute("data-clear")) { messages = []; refresh(); ($("#as-q", view) as HTMLElement | null)?.focus(); return; }
    if (b.hasAttribute("data-copydoc")) { const pre = b.closest("figure")?.querySelector("pre")?.textContent ?? ""; void copy(pre); }
  };
  const onKey = (e: KeyboardEvent) => { const tg = e.target as HTMLElement; if (tg.id === "as-q" && e.key === "Enter" && !e.shiftKey) { e.preventDefault(); ($("#as-form", view) as HTMLFormElement).requestSubmit(); } };
  const onChange = (e: Event) => { const tg = e.target as HTMLSelectElement; if (tg.id === "as-ctx") { ctxProject = tg.value; } };
  async function copy(text: string) { try { await navigator.clipboard.writeText(text); } catch { const ta = document.createElement("textarea"); ta.value = text; document.body.append(ta); ta.select(); document.execCommand("copy"); ta.remove(); } toast(t("as.copied")); }

  shell();
  view.addEventListener("submit", onSubmit); view.addEventListener("click", onClick); view.addEventListener("keydown", onKey); view.addEventListener("change", onChange);
  const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) shell(); else if (ch.includes("homeState")) { const rl = $(".as-rail", view); if (rl) rl.innerHTML = rail(); } });
  const pre = route.params.view === "ask" && route.params.sel ? decodeURIComponent(route.params.sel) : ""; if (pre) { ask(pre); router.go("#/assistant", { replace: true }); }
  (window as unknown as { __sas: unknown }).__sas = { messages: () => messages, ask };
  void lang;
  const offSt = isNative ? onStorage(() => {}) : () => {};
  return {
    update(r: Route) { if (r.params.view === "ask" && r.params.sel) { ask(decodeURIComponent(r.params.sel)); router.go("#/assistant", { replace: true }); } },
    destroy() { offSt(); if (running) finish(running); clearTimeout(timer); view.removeEventListener("submit", onSubmit); view.removeEventListener("click", onClick); view.removeEventListener("keydown", onKey); view.removeEventListener("change", onChange); off(); },
  };
}
