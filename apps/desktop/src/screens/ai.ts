// AI Center — Intelligence Office. AI tools appear as digital teams on one office floor (lazy 3D).
// DEMO SCENARIO ONLY: no real AI tool, subscription, quota or private session is tracked; no API key
// is requested; no provider account is connected; no AI task is started.
import { store } from "../core/store";
import { t } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import type { Route } from "../core/router";
import { reduced } from "../core/motion";
import { toast } from "../components/ui";
import { av, tl, pageHead, stateSwitch, stateView, asLoadState, num } from "../components/intel";
import { DEPTS, sessions, TOOLS, prompts, handoffs, type Dept, type Tool, type TaskState, type Session, type LoadState } from "../data/world";
import { byId as projectById } from "../data/projects";
import type { RuntimeApi } from "../three/runtime";
import type { OfficeBuild } from "../three/office";

const VIEWS = ["office", "sessions", "providers", "prompts", "handoff", "usage"] as const;
type View = (typeof VIEWS)[number];
const STATES: TaskState[] = ["working", "reviewing", "waiting", "blocked", "completed", "idle", "unknown", "unavailable"];
const TOOL_IDS = Object.keys(TOOLS) as Tool[];
const ff = { tool: "" as Tool | "", state: "" as TaskState | "" };
let mode: "3d" | "2d" = "3d"; let anim = true; let labels = true;
const pf = { q: "", cat: "", tool: "" as Tool | "" };

const stateTag = (s: TaskState) => `<span class="tstate tstate--${s}"><i aria-hidden="true"></i>${esc(t(`ai.st.${s}`))}</span>`;
const projName = (id?: string) => (id ? projectById(id)?.name ?? id : "—");
const match = (s?: Session) => !!s && (!ff.tool || s.tool === ff.tool) && (!ff.state || s.state === ff.state);

export function mountAI(view: HTMLElement, route: Route) {
  let v: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "office";
  let sel = route.params.sel || ""; // "dept:x" | "st:x-1" | session id
  let rt: RuntimeApi | null = null; let office: OfficeBuild | null = null; let token = 0; let webgl = true; let load: LoadState = "available";
  const destroy3d = () => { token++; rt?.destroy(); rt = null; office = null; };
  const selSession = () => (sel.startsWith("st:") ? sessions.find((s) => s.station === sel.slice(3)) : sessions.find((s) => s.id === sel));

  function shell() {
    view.innerHTML = `<div class="aic">${pageHead(t("ai.title"), t("ai.sub"), stateSwitch(load), t("ai.kicker"))}
      <p class="demo-banner" role="note"><svg class="i" aria-hidden="true"><use href="#i-info"/></svg>${esc(t("ai.demoBanner"))}</p>
      <nav class="in-tabs" aria-label="${esc(t("ai.views"))}">${VIEWS.map((x) => `<a class="in-tab" href="#/ai/${x}" ${x === v ? 'aria-current="page"' : ""}>${esc(t(`ai.v.${x}`))}</a>`).join("")}</nav>
      <div id="ai-main"></div></div>`;
    renderMain();
  }
  function renderMain() {
    const m = $("#ai-main", view)!;
    if (load !== "available") { destroy3d(); m.innerHTML = stateView(load, t(`ai.v.${v}`)); return; }
    if (v === "office") return renderOffice(m);
    destroy3d();
    m.innerHTML = v === "sessions" ? sessionsView() : v === "providers" ? providersView() : v === "prompts" ? promptsView() : v === "handoff" ? handoffView() : usageView();
    if (sel) { const r = $(`[data-key="${CSS.escape(sel)}"]`, m); if (r) { r.classList.add("is-hl"); r.scrollIntoView({ block: "center" }); } }
  }

  // ── office ──
  function filters() {
    return `<div class="toolbar" role="toolbar" aria-label="${esc(t("ai.filters"))}">
      <label class="field"><span class="sr-only">${esc(t("ai.tool"))}</span><select id="ftool"><option value="">${esc(t("ai.allTools"))}</option>${TOOL_IDS.map((x) => `<option value="${x}" ${x === ff.tool ? "selected" : ""}>${esc(TOOLS[x].name)}</option>`).join("")}</select></label>
      <label class="field"><span class="sr-only">${esc(t("ai.state"))}</span><select id="fstate"><option value="">${esc(t("ai.allStates"))}</option>${STATES.map((x) => `<option value="${x}" ${x === ff.state ? "selected" : ""}>${esc(t(`ai.st.${x}`))}</option>`).join("")}</select></label>
      <span class="tblview__sum" role="status">${esc(t("ai.matching", { n: sessions.filter((s) => match(s)).length, total: sessions.length }))}</span></div>`;
  }
  function directory() {
    return `<nav class="floor-dir" aria-label="${esc(t("ai.depts"))}"><p class="overline">${esc(t("ai.floor"))}</p><ul>${DEPTS.map((d) => { const ss = sessions.filter((s) => s.dept === d); const live = ss.filter((s) => match(s));
      return `<li><button type="button" data-dept="${d}" aria-pressed="${sel === `dept:${d}`}"><span>${esc(t(`ai.d.${d}`))}</span><span class="floor-dir__n">${live.map((s) => `<i class="dot dot--${s.state}" title="${esc(t(`ai.st.${s.state}`))}"></i>`).join("")}<b>${live.length}/${ss.length}</b></span></button></li>`; }).join("")}</ul></nav>`;
  }
  function panel() {
    const s = selSession();
    if (sel.startsWith("dept:")) { const d = sel.slice(5) as Dept; const ss = sessions.filter((x) => x.dept === d);
      return `<aside class="sheet ai-panel" aria-labelledby="aip-h"><p class="overline">${esc(t("ai.dept"))}</p><h2 id="aip-h">${esc(t(`ai.d.${d}`))}</h2><p class="sheet__spec">${esc(t(`ai.dd.${d}`))}</p>
        <ul class="ai-list">${[1, 2].map((i) => { const x = ss.find((y) => y.station === `${d}-${i}`); return `<li><button type="button" data-station="${d}-${i}"><b>${esc(t("ai.station", { n: i }))}</b>${x ? `${stateTag(x.state)}<span>${esc(TOOLS[x.tool].name)} · ${esc(tl(x.task))}</span>` : `<span class="muted">${esc(t("ai.empty"))}</span>`}</button></li>`; }).join("")}</ul>
        ${mode === "3d" ? `<div class="sheet__acts"><button type="button" class="btn btn--sm" data-ai-focus>${esc(t("ws.focusObj"))}</button></div>` : ""}</aside>`; }
    if (s) return `<aside class="sheet ai-panel" aria-labelledby="aip-h"><p class="overline">${esc(t("ai.session"))} · ${esc(t("ai.demoScenario"))}</p><h2 id="aip-h">${esc(TOOLS[s.tool].name)}</h2><p class="sheet__spec">${stateTag(s.state)}</p>
      <dl class="sheet__dl"><div><dt>${esc(t("ai.task"))}</dt><dd>${esc(tl(s.task))}</dd></div><div><dt>${esc(t("ai.dept"))}</dt><dd>${esc(t(`ai.d.${s.dept}`))}</dd></div>
      <div><dt>${esc(t("kn.project"))}</dt><dd>${s.project ? `<a href="#/projects/${s.project}">${esc(projName(s.project))}</a>` : "—"}</dd></div>
      <div><dt>${esc(t("ai.duration"))}</dt><dd>${s.minutes != null ? esc(t("ai.min", { n: s.minutes })) : av({ s: "unknown", why: { tr: "Kaynak süre bildirmiyor", en: "The source reports no duration" } })}</dd></div>
      <div><dt>${esc(t("ai.files"))}</dt><dd>${s.files != null ? num(s.files) : "—"}</dd></div><div><dt>${esc(t("ai.source"))}</dt><dd>${av(TOOLS[s.tool].source)}</dd></div></dl>
      ${s.note ? `<p class="ai-note"><svg class="i" aria-hidden="true"><use href="#i-warning"/></svg>${esc(tl(s.note))} <a href="#/system/docker/agnobet-postgres">${esc(t("ai.openDocker"))}</a></p>` : ""}
      <div class="sheet__acts">${mode === "3d" ? `<button type="button" class="btn btn--sm" data-ai-focus>${esc(t("ws.focusObj"))}</button>` : ""}<a class="btn btn--sm btn--ghost" href="#/ai/sessions/${s.id}">${esc(t("ai.v.sessions"))}</a></div></aside>`;
    if (sel.startsWith("st:")) return `<aside class="sheet ai-panel"><p class="overline">${esc(t("ai.session"))}</p><h2>${esc(t("ai.empty"))}</h2><p class="sheet__spec">${esc(t("ai.emptyD"))}</p></aside>`;
    return `<aside class="sheet ai-panel"><p class="overline">${esc(t("ai.session"))}</p><h2>${esc(t("ai.pickTitle"))}</h2><p class="sheet__spec">${esc(t("ai.pickD"))}</p>
      <ul class="tlegend">${STATES.map((x) => `<li>${stateTag(x)}<small>${esc(t(`ai.anim.${["working", "reviewing"].includes(x) ? "moves" : "still"}`))}</small></li>`).join("")}</ul></aside>`;
  }
  function bar() {
    return `<div class="stage3d__bar"><span class="proto-chip">${esc(t("ai.demoScenario"))}</span><div class="glassbar">
      <div class="seg" role="radiogroup" aria-label="${esc(t("ws.viewMode"))}"><button type="button" role="radio" data-aimode="3d" aria-checked="${mode === "3d"}" ${webgl ? "" : "disabled"}>3D</button><button type="button" role="radio" data-aimode="2d" aria-checked="${mode === "2d"}">${esc(t("ws.view2d"))}</button></div>
      ${mode === "3d" ? `<span class="glassbar__sep" aria-hidden="true"></span><button type="button" class="btn btn--ghost btn--sm" data-ailabels aria-pressed="${labels}">${esc(t("sys.hw.labels"))}</button>
      <button type="button" class="btn btn--ghost btn--sm" data-aianim aria-pressed="${anim && !reduced()}" ${reduced() ? `disabled title="${esc(t("ai.animReduced"))}"` : ""}>${esc(t("ai.anim"))}</button><span class="glassbar__sep" aria-hidden="true"></span>
      <button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="out" aria-label="${esc(t("ws.zoomOut"))}"><svg class="i" aria-hidden="true"><use href="#i-minus"/></svg></button><button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="in" aria-label="${esc(t("ws.zoomIn"))}"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg></button><button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="reset" aria-label="${esc(t("ws.reset"))}"><svg class="i" aria-hidden="true"><use href="#i-reset"/></svg></button>` : ""}</div></div>`;
  }
  function office2d() {
    return `<div class="office2d">${!webgl ? `<p class="plan2d__warn">${esc(t("ws.webglMissing"))}</p>` : ""}${DEPTS.map((d) => `<section class="o2d-dept" aria-labelledby="o2d-${d}"><h3 id="o2d-${d}">${esc(t(`ai.d.${d}`))}</h3><ul>${[1, 2].map((i) => { const s = sessions.find((x) => x.station === `${d}-${i}`);
      return `<li><button type="button" data-station="${d}-${i}" class="${s && !match(s) ? "is-dim" : ""}" aria-pressed="${sel === `st:${d}-${i}`}"><b>${esc(t("ai.station", { n: i }))}</b>${s ? `${stateTag(s.state)}<span>${esc(TOOLS[s.tool].name)} · ${esc(tl(s.task))}</span>` : `<span class="muted">${esc(t("ai.empty"))}</span>`}</button></li>`; }).join("")}</ul></section>`).join("")}</div>`;
  }
  function renderOffice(m: HTMLElement) {
    destroy3d();
    m.innerHTML = `${filters()}<div class="office"><div class="stage3d__view office__stage" id="of-stage" data-theme="dark">${mode === "2d" ? office2d() : `<div class="ws-loading" role="status">${esc(t("ws.loading"))}</div>`}${bar()}${directory()}${panel()}
      ${mode === "3d" ? `<p class="ctl-hint">${esc(t("ws.controls"))} · ${esc(t("ws.keys"))}</p>` : ""}</div></div>`;
    if (mode === "3d") load3d($("#of-stage", m)!);
  }
  async function load3d(st: HTMLElement) {
    const my = ++token;
    const [{ createRuntime, webglAvailable }, { buildDemoOffice }] = await Promise.all([import("../three/runtime"), import("../three/office")]);
    if (my !== token || v !== "office" || mode !== "3d" || load !== "available") return;
    if (!webglAvailable()) { webgl = false; mode = "2d"; renderMain(); return; }
    try { office = buildDemoOffice(Object.fromEntries(DEPTS.map((d) => [d, t(`ai.d.${d}`)])) as Record<Dept, string>); rt = createRuntime(st, office.def, { reduced, label: t("ai.sceneLabel"), name: "office" }); }
    catch { webgl = false; mode = "2d"; renderMain(); return; }
    $(".ws-loading", st)?.remove();
    office.setFilter((s) => !s.session || match(s.session)); rt.setLabels(labels); rt.setAnimating(anim);
    rt.onSelect((id) => { const nsel = id ?? ""; if (nsel !== sel) { sel = nsel; refreshPanel(); } });
    if (sel.startsWith("dept:") || sel.startsWith("st:")) rt.select(sel);
  }
  function refreshPanel(focusSel?: string) {
    const old = $(".ai-panel", view); if (old) { const d = document.createElement("div"); d.innerHTML = panel(); old.replaceWith(d.firstElementChild!); }
    $$("[data-dept]", view).forEach((b) => b.setAttribute("aria-pressed", String(sel === `dept:${b.dataset.dept}`)));
    $$("[data-station]", view).forEach((b) => b.setAttribute("aria-pressed", String(sel === `st:${b.dataset.station}`)));
    if (focusSel) ($(focusSel, view) as HTMLElement | null)?.focus();
  }

  // ── other views ──
  function sessionsView() {
    const rows = sessions.filter((s) => match(s));
    return `${filters()}<div class="tblwrap"><table class="dtable"><thead><tr><th scope="col">${esc(t("ai.tool"))}</th><th scope="col">${esc(t("ai.state"))}</th><th scope="col">${esc(t("ai.task"))}</th><th scope="col">${esc(t("ai.dept"))}</th><th scope="col">${esc(t("kn.project"))}</th><th scope="col" class="num">${esc(t("ai.duration"))}</th></tr></thead><tbody>
      ${rows.length ? rows.map((s) => `<tr data-key="${s.id}"><td><b>${esc(TOOLS[s.tool].name)}</b></td><td>${stateTag(s.state)}</td><td>${esc(tl(s.task))}</td><td><a href="#/ai/office/st:${s.station}">${esc(t(`ai.d.${s.dept}`))}</a></td><td>${s.project ? `<a href="#/projects/${s.project}">${esc(projName(s.project))}</a>` : "—"}</td><td class="num">${s.minutes != null ? esc(t("ai.min", { n: s.minutes })) : "—"}</td></tr>`).join("") : `<tr><td colspan="6"><div class="empty">${esc(t("ai.none"))}</div></td></tr>`}</tbody></table></div>`;
  }
  function providersView() {
    return `<ul class="provs">${TOOL_IDS.map((x) => { const n = sessions.filter((s) => s.tool === x).length; return `<li class="prov" data-key="${x}"><div class="prov__top"><b>${esc(TOOLS[x].name)}</b>${av(TOOLS[x].source)}</div>
      <p>${esc(t("ai.provSessions", { n }))}</p><button type="button" class="btn btn--sm" disabled aria-describedby="prov-note">${esc(t("ai.connect"))}</button></li>`; }).join("")}</ul>
      <p class="muted" id="prov-note">${esc(t("ai.provNote"))}</p>`;
  }
  function promptsView() {
    const nq = pf.q.trim().toLocaleLowerCase("tr");
    const rows = prompts.filter((p) => (!pf.cat || p.cat === pf.cat) && (!pf.tool || p.tools.includes(pf.tool)) && (!nq || `${p.title.tr} ${p.title.en} ${p.body}`.toLocaleLowerCase("tr").includes(nq)));
    const cats = [...new Set(prompts.map((p) => p.cat))];
    return `<div class="toolbar" role="toolbar" aria-label="${esc(t("ai.filters"))}"><label class="field"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><input id="pq2" type="search" value="${esc(pf.q)}" placeholder="${esc(t("ai.pSearch"))}" aria-label="${esc(t("ai.pSearch"))}"></label>
      <div class="seg" role="radiogroup" aria-label="${esc(t("ai.pCat"))}"><button type="button" role="radio" data-pcat="" aria-checked="${!pf.cat}">${esc(t("projects.all"))}</button>${cats.map((c) => `<button type="button" role="radio" data-pcat="${c}" aria-checked="${pf.cat === c}">${esc(t(`ai.pc.${c}`))}</button>`).join("")}</div>
      <label class="field"><span class="sr-only">${esc(t("ai.tool"))}</span><select id="ptool"><option value="">${esc(t("ai.allTools"))}</option>${TOOL_IDS.map((x) => `<option value="${x}" ${x === pf.tool ? "selected" : ""}>${esc(TOOLS[x].name)}</option>`).join("")}</select></label>
      <span class="tblview__sum" role="status">${esc(t("ai.pCount", { n: rows.length }))}</span></div>
      ${rows.length ? `<ul class="prompts">${rows.map((p) => `<li class="prompt" data-key="${p.id}"><div class="prompt__top"><b>${esc(tl(p.title))}</b><span class="tag">${esc(t(`ai.pc.${p.cat}`))}</span></div><pre class="prompt__body" id="pb-${p.id}">${esc(p.body)}</pre>
        <div class="prompt__foot"><span class="muted">${p.tools.map((x) => esc(TOOLS[x].name)).join(" · ")}</span><button type="button" class="btn btn--sm" data-copy="${p.id}" aria-describedby="pb-${p.id}"><svg class="i" aria-hidden="true"><use href="#i-copy"/></svg>${esc(t("ai.copy"))}</button></div></li>`).join("")}</ul>` : `<div class="empty">${esc(t("ai.pNone"))} <button type="button" class="btn btn--sm" data-pclear>${esc(t("projects.clear"))}</button></div>`}`;
  }
  function handoffView() {
    return `<ol class="handoffs">${handoffs.map((h) => `<li class="handoff" data-key="${h.id}"><div class="handoff__route"><b>${esc(TOOLS[h.from].name)}</b><span aria-hidden="true">→</span><b>${esc(TOOLS[h.to].name)}</b><span class="muted">· <a href="#/projects/${h.project}">${esc(projName(h.project))}</a></span></div>
      <p>${esc(tl(h.summary))}</p><p class="overline">${esc(t("ai.hFiles"))}</p><ul class="mono hfiles">${h.files.map((f) => `<li>${esc(f)}</li>`).join("")}</ul>
      <p class="overline">${esc(t("ai.hOpen"))}</p><ul>${h.open.map((q) => `<li>${esc(tl(q))}</li>`).join("")}</ul><button type="button" class="btn btn--sm" data-hcopy="${h.id}"><svg class="i" aria-hidden="true"><use href="#i-copy"/></svg>${esc(t("ai.hCopy"))}</button></li>`).join("")}</ol><p class="muted">${esc(t("ai.hNote"))}</p>`;
  }
  function usageView() {
    const rows = TOOL_IDS.map((x) => { const ss = sessions.filter((s) => s.tool === x); return { x, n: ss.length, min: ss.reduce((a, s) => a + (s.minutes ?? 0), 0), known: TOOLS[x].source.s === "available" }; }).sort((a, b) => b.min - a.min);
    const max = Math.max(...rows.map((r) => r.min), 1);
    return `<figure class="usage"><figcaption><b>${esc(t("ai.uTitle"))}</b> <span class="muted">${esc(t("ai.uSub"))}</span></figcaption><ol class="ubars">${rows.map((r) => `<li><span class="ubars__n">${esc(TOOLS[r.x].name)}</span>
      ${r.known ? `<span class="ubars__bar" role="img" aria-label="${esc(`${TOOLS[r.x].name}: ${t("ai.min", { n: r.min })}, ${r.n}`)}"><i style="--w:${(r.min / max) * 100}%"></i></span><span class="num">${esc(t("ai.min", { n: r.min }))} · ${esc(t("ai.provSessions", { n: r.n }))}</span>` : `<span class="ubars__na">${av(TOOLS[r.x].source)}</span><span></span>`}</li>`).join("")}</ol></figure>
      <p class="ai-note"><svg class="i" aria-hidden="true"><use href="#i-info"/></svg>${esc(t("ai.uNote"))}</p>`;
  }

  async function copy(text: string) {
    try { await navigator.clipboard.writeText(text); toast(t("ai.copied")); }
    catch { const ta = document.createElement("textarea"); ta.value = text; ta.style.position = "fixed"; ta.style.opacity = "0"; document.body.append(ta); ta.select(); const okc = document.execCommand("copy"); ta.remove(); toast(okc ? t("ai.copied") : t("ai.copyFail")); }
  }
  const onClick = (e: Event) => {
    const el = e.target as HTMLElement;
    const dp = el.closest("[data-dept]") as HTMLElement | null; if (dp) { sel = `dept:${dp.dataset.dept}`; rt?.select(sel); refreshPanel(`[data-dept="${dp.dataset.dept}"]`); return; }
    const sb = el.closest("[data-station]") as HTMLElement | null; if (sb) { sel = `st:${sb.dataset.station}`; rt?.select(sel); refreshPanel(); ($(`[data-station="${sb.dataset.station}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (el.closest("[data-ai-focus]") && rt && sel) { rt.focus(sel.startsWith("dept:") || sel.startsWith("st:") ? sel : `st:${selSession()?.station}`); return; }
    const mm = el.closest("[data-aimode]") as HTMLElement | null; if (mm) { const m = mm.dataset.aimode as "3d" | "2d"; if (m !== mode) { mode = m; renderMain(); ($(`[data-aimode="${m}"]`, view) as HTMLElement | null)?.focus(); } return; }
    if (el.closest("[data-ailabels]")) { labels = !labels; rt?.setLabels(labels); $("[data-ailabels]", view)!.setAttribute("aria-pressed", String(labels)); return; }
    if (el.closest("[data-aianim]")) { anim = !anim; rt?.setAnimating(anim); $("[data-aianim]", view)!.setAttribute("aria-pressed", String(anim)); return; }
    const cam = el.closest("[data-cam]") as HTMLElement | null; if (cam && rt) { const c = cam.dataset.cam; if (c === "in") rt.zoom(0.8); else if (c === "out") rt.zoom(1.25); else rt.reset(); return; }
    const pc = el.closest("[data-pcat]") as HTMLElement | null; if (pc) { pf.cat = pc.dataset.pcat!; renderMain(); ($(`[data-pcat="${pf.cat}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (el.closest("[data-pclear]")) { pf.q = ""; pf.cat = ""; pf.tool = ""; renderMain(); ($("#pq2", view) as HTMLElement | null)?.focus(); return; }
    const cp = el.closest("[data-copy]") as HTMLElement | null; if (cp) { copy(prompts.find((p) => p.id === cp.dataset.copy)!.body); return; }
    const hc = el.closest("[data-hcopy]") as HTMLElement | null; if (hc) { const h = handoffs.find((x) => x.id === hc.dataset.hcopy)!; copy(`# Handoff ${TOOLS[h.from].name} → ${TOOLS[h.to].name} · ${projName(h.project)}\n\n${tl(h.summary)}\n\nFiles:\n${h.files.map((f) => `- ${f}`).join("\n")}\n\nOpen questions:\n${h.open.map((q) => `- ${tl(q)}`).join("\n")}\n`); return; }
    if (el.closest("[data-demo-retry]")) { load = "available"; shell(); return; }
  };
  const onChange = (e: Event) => {
    const s = e.target as HTMLSelectElement;
    if (s.id === "ftool" || s.id === "fstate") { if (s.id === "ftool") ff.tool = s.value as Tool | ""; else ff.state = s.value as TaskState | "";
      if (v === "office" && office && rt) { office.setFilter((x) => !x.session || match(x.session)); rt.invalidate(); rt.setAnimating(anim); const d = $(".floor-dir", view); if (d) { const n = document.createElement("div"); n.innerHTML = directory(); d.replaceWith(n.firstElementChild!); } const sum = $(".toolbar .tblview__sum", view); if (sum) sum.textContent = t("ai.matching", { n: sessions.filter((x) => match(x)).length, total: sessions.length }); if (mode === "2d") renderMain(); }
      else renderMain();
      ($(`#${s.id}`, view) as HTMLElement | null)?.focus(); return; }
    if (s.id === "ptool") { pf.tool = s.value as Tool | ""; renderMain(); ($("#ptool", view) as HTMLElement).focus(); return; }
    if (s.matches("[data-demo-state]")) { load = asLoadState(s.value); renderMain(); }
  };
  const onInput = (e: Event) => { const i = e.target as HTMLInputElement; if (i.id === "pq2") { pf.q = i.value; const pos = i.selectionStart; renderMain(); const n = $("#pq2", view) as HTMLInputElement; n.focus(); n.setSelectionRange(pos, pos); } };
  const onKey = (e: KeyboardEvent) => { const g = (e.target as Element).closest('[role="radiogroup"]'); if (!g || !view.contains(g) || (e.key !== "ArrowRight" && e.key !== "ArrowLeft")) return; e.preventDefault(); const bs = $$<HTMLButtonElement>("button:not([disabled])", g); const i = bs.indexOf(e.target as HTMLButtonElement); bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length].click(); };
  view.addEventListener("click", onClick); view.addEventListener("change", onChange); view.addEventListener("input", onInput); view.addEventListener("keydown", onKey);
  shell();
  const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) { destroy3d(); shell(); } else if (ch.includes("motion") && rt) rt.setAnimating(anim); });
  return {
    update(r: Route) {
      const nv = (VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "office"; sel = r.params.sel || "";
      if (nv !== v) { v = nv; $$(".in-tab", view).forEach((a) => (a.getAttribute("href") === `#/ai/${v}` ? a.setAttribute("aria-current", "page") : a.removeAttribute("aria-current"))); renderMain(); }
      else if (v === "office" && rt) { rt.select(sel || null); refreshPanel(); } else renderMain();
    },
    destroy() { destroy3d(); view.removeEventListener("click", onClick); view.removeEventListener("change", onChange); view.removeEventListener("input", onInput); view.removeEventListener("keydown", onKey); off(); },
  };
}
