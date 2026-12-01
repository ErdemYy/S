import { store } from "../core/store";
import { kv } from "../platform/kv";
import { t, ago } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { router, type Route } from "../core/router";
import { animate, transition } from "../core/motion";
import { projects, byId, type Project } from "../data/projects";
import { coverUrl } from "../data/covers";
import { toast } from "../components/ui";

const TABS = ["overview", "tasks", "notes", "activity", "files"] as const;
type Tab = (typeof TABS)[number];
const SEV_ICON: Record<string, string> = { error: "error", warning: "warning", info: "info" };
const noteKey = (id: string) => `s-exp-note-${id}`;

function tabPanel(p: Project, tab: Tab) {
  const L = store.get().lang;
  const timeline = (items = p.activity) => `<ol class="timeline">${items.map((a) => `<li data-kind="${a.kind}"><time>${esc(ago(a.min))}</time>${esc(a[L])}</li>`).join("")}</ol>`;
  if (tab === "tasks") return `<section class="m-section"><h3>${esc(t("project.tab.tasks"))}</h3><ol class="next3">${p.tasks.map((x) => `<li class="${x.done ? "done" : ""}">${esc(x[L])}${x.done ? ` <span class="muted">· ${esc(t("project.done"))}</span>` : ""}</li>`).join("")}</ol></section>`;
  if (tab === "notes") {
    let v = ""; try { v = kv.get(noteKey(p.id)) ?? ""; } catch { /* ignore */ }
    return `<section class="m-section notes"><h3>${esc(t("project.tab.notes"))}</h3><label class="sr-only" for="pnote">${esc(t("project.tab.notes"))}</label><textarea id="pnote" placeholder="${esc(t("project.addNote"))}">${esc(v)}</textarea><p class="muted" style="font-size:12px">${esc(t("project.noteSaved"))}</p></section>`;
  }
  if (tab === "activity") return `<section class="m-section"><h3>${esc(t("project.recent"))}</h3>${timeline()}</section>`;
  if (tab === "files") return `<section class="m-section"><h3>${esc(t("project.files"))}</h3><ul class="files">${p.files.map((f) => `<li><button type="button" data-file="${esc(f.name)}"><svg class="i" aria-hidden="true"><use href="#i-file"/></svg>${esc(f.name)}<small>${esc(f.path || "/")}</small></button></li>`).join("")}</ul></section>`;
  // overview: priority order — next work, then what happened, then what's wrong
  const open = p.tasks.filter((x) => !x.done).slice(0, 3);
  return `<section class="m-section"><h3>${esc(t("project.next3"))}</h3><ol class="next3">${open.map((x) => `<li>${esc(x[L])}</li>`).join("")}</ol></section>
    <section class="m-section"><h3>${esc(t("project.recent"))}</h3>${timeline(p.activity.slice(0, 3))}</section>
    <section class="m-section"><h3>${esc(t("project.issues"))}</h3>${p.issues.length ? `<ul class="issues">${p.issues.map((x) => `<li data-sev="${x.sev}"><svg class="i" aria-hidden="true"><use href="#i-${SEV_ICON[x.sev]}"/></svg><span>${esc(x[L])}</span></li>`).join("")}</ul>` : `<p class="muted">${esc(t("project.noIssues"))}</p>`}</section>`;
}

function rail(p: Project) {
  const L = store.get().lang; const g = p.git;
  return `<aside class="rail" aria-label="${esc(p.name)}">
    <div class="rail__cta"><button type="button" class="btn btn--primary btn--lg" data-continue>${esc(t("project.continue"))}</button><p class="muted" style="margin:0;font-size:12px">${esc(t("project.continueNote"))}</p></div>
    <div><h4>${esc(t("project.git"))}</h4><dl class="kv"><dt>${esc(t("project.git.branch"))}</dt><dd>${esc(g.branch)}</dd><dt>${esc(t("project.git.changes", { n: "" })).trim()}</dt><dd>${g.changes ? esc(t("project.git.changes", { n: g.changes })) : esc(t("project.git.clean"))}</dd>
      <dt>↑ / ↓</dt><dd>${esc(t("project.git.ahead", { n: g.ahead }))} · ${esc(t("project.git.behind", { n: g.behind }))}</dd></dl></div>
    <div><h4>${esc(t("project.stack"))}</h4><div class="stack">${p.stack.map((s) => `<span class="tag">${esc(s)}</span>`).join("")}</div></div>
    <div><h4>${esc(t("project.services"))}</h4>${p.services.length ? `<ul class="svc">${p.services.map((s) => `<li><span><span class="dot ${s.running ? "on" : "off"}" aria-hidden="true"></span>${esc(s.name)}${s.port ? ` <span class="mono muted">:${s.port}</span>` : ""}</span><span class="${s.running ? "on" : "off"}">${esc(t(s.running ? "project.svc.running" : "project.svc.stopped"))}</span></li>`).join("")}</ul>` : `<p class="muted" style="margin:0">${esc(t("project.noServices"))}</p>`}</div>
    <div><h4>${esc(t("project.ai"))}</h4><ul class="svc">${p.ai.map((a) => `<li><span>${esc(a.tool)} <span class="muted">· ${a.sessions}</span></span><span class="muted">${esc(a.last[L])}</span></li>`).join("")}</ul></div>
    <p class="proto-chip" style="align-self:flex-start" data-tip="${esc(t("app.demoNote"))}" tabindex="0">${esc(t("app.demoData"))}</p>
  </aside>`;
}

export function mountProject(view: HTMLElement, route: Route) {
  let p = byId(route.params.id) ?? projects[0];
  let tab: Tab = (TABS as readonly string[]).includes(route.params.tab) ? (route.params.tab as Tab) : "overview";
  const render = () => {
    const L = store.get().lang; const i = projects.indexOf(p);
    const prev = projects[(i - 1 + projects.length) % projects.length], next = projects[(i + 1) % projects.length];
    view.innerHTML = `<article class="mission" aria-labelledby="m-title">
      <header class="m-hero"><img src="${coverUrl(p.id)}" alt="" style="view-transition-name: cover-${p.id}">
        <div class="m-hero__top"><button type="button" class="btn btn--ghost" data-back><svg class="i" aria-hidden="true"><use href="#i-arrow-left"/></svg>${esc(t("project.back"))}</button>
          <div style="display:flex;gap:4px"><button type="button" class="btn btn--ghost btn--icon" data-go="${prev.id}" aria-label="${esc(t("project.prev"))}: ${esc(prev.name)}" data-tip="${esc(prev.name)}"><svg class="i" aria-hidden="true"><use href="#i-chev-left"/></svg></button>
            <button type="button" class="btn btn--ghost btn--icon" data-go="${next.id}" aria-label="${esc(t("project.next"))}: ${esc(next.name)}" data-tip="${esc(next.name)}"><svg class="i" aria-hidden="true"><use href="#i-chev-right"/></svg></button></div></div>
        <div class="m-hero__body"><div><h1 class="m-title" id="m-title">${esc(p.name)}</h1>
          <div class="m-sub"><span class="status status--${p.status}">${esc(t(`status.${p.status}`))}</span><span>${esc(p.tagline[L])}</span><span class="muted">${esc(t("projects.lastWorked"))} ${esc(ago(p.lastWorkedMin))}</span></div></div></div>
      </header>
      <div class="m-phases"><p class="overline">${esc(t("project.phases"))}</p><ol>${p.phases.map((ph, k) => `<li class="${k < p.phase ? "done" : k === p.phase ? "now" : ""}" ${k === p.phase ? 'aria-current="step"' : ""}>${esc(ph)}<small>${k < p.phase ? esc(t("project.done")) : k === p.phase ? esc(t("project.current")) : "&nbsp;"}</small></li>`).join("")}</ol></div>
      <div class="m-body"><div>
        <div class="tabs" role="tablist" aria-label="${esc(p.name)}">${TABS.map((x) => `<button type="button" role="tab" id="tab-${x}" aria-controls="panel" aria-selected="${x === tab}" tabindex="${x === tab ? 0 : -1}" data-tab="${x}">${esc(t(`project.tab.${x}`))}</button>`).join("")}</div>
        <div id="panel" role="tabpanel" aria-labelledby="tab-${tab}" tabindex="0">${tabPanel(p, tab)}</div></div>
        ${rail(p)}</div></article>`;
  };
  render();
  // Phase 03 fix: listeners on the shared #view are removed on destroy (they leaked into later screens)
  const ac = new AbortController(); const sig = { signal: ac.signal };
  view.addEventListener("click", (e) => {
    const el = e.target as Element;
    if (el.closest("[data-back]")) { transition(() => router.go("#/projects")); return; }
    const go = el.closest("[data-go]") as HTMLElement | null; if (go) { router.go(`#/projects/${go.dataset.go}`); return; }
    const tb = el.closest("[data-tab]") as HTMLElement | null; if (tb) { setTab(tb.dataset.tab as Tab); return; }
    if (el.closest("[data-continue]")) { toast(t("project.continueNote")); return; }
    const f = el.closest("[data-file]") as HTMLElement | null; if (f) toast(t("cmd.protoToast", { label: f.dataset.file! }));
  }, sig);
  view.addEventListener("keydown", (e) => {
    const tb = (e.target as Element).closest('[role="tab"]'); if (!tb) return;
    const bs = $$<HTMLButtonElement>('[role="tab"]', view); const i = bs.indexOf(tb as HTMLButtonElement);
    const n = e.key === "ArrowRight" ? (i + 1) % bs.length : e.key === "ArrowLeft" ? (i - 1 + bs.length) % bs.length : e.key === "Home" ? 0 : e.key === "End" ? bs.length - 1 : -1;
    if (n >= 0) { e.preventDefault(); setTab(TABS[n], true); }
  }, sig);
  view.addEventListener("input", (e) => { const ta = e.target as HTMLTextAreaElement; if (ta.id === "pnote") { try { kv.set(noteKey(p.id), ta.value); } catch { /* ignore */ } } }, sig);
  function setTab(x: Tab, keyboard = false) {
    tab = x; router.go(`#/projects/${p.id}${x === "overview" ? "" : "/" + x}`, { replace: true });
    if (keyboard) ($(`#tab-${x}`, view) as HTMLElement | null)?.focus(); else ($(`#tab-${x}`, view) as HTMLElement | null)?.focus();
    animate($("#panel", view)!, [{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], "smooth");
  }
  // re-render when the route changes within this screen (tab / project switch)
  const update = (r: Route) => { const np = byId(r.params.id) ?? projects[0]; const nt = (TABS as readonly string[]).includes(r.params.tab) ? (r.params.tab as Tab) : "overview"; const changedProject = np !== p; p = np; tab = nt; render(); if (changedProject) { window.scrollTo({ top: 0 }); ($("#m-title", view) as HTMLElement | null)?.focus?.(); } };
  const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) render(); });
  return { update, destroy: () => { off(); ac.abort(); } };
}
