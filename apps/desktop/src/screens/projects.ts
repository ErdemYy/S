import { store } from "../core/store";
import { t, ago } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { router } from "../core/router";
import { transition } from "../core/motion";
import { projects, allTech, type Project, type Status } from "../data/projects";
import { coverUrl } from "../data/covers";
import { openMenu, toast } from "../components/ui";

interface Filter { q: string; tech: Set<string>; status: Status | ""; sort: "recent" | "name" }
const filter: Filter = { q: "", tech: new Set(), status: "", sort: "recent" }; // kept across visits (session only)
const norm = (s: string) => s.toLocaleLowerCase("tr-TR");

function visible(): Project[] {
  const q = norm(filter.q.trim()); const lang = store.get().lang;
  let list = projects.filter((p) => (!q || norm(`${p.name} ${p.tagline[lang]} ${p.stack.join(" ")}`).includes(q)) && (!filter.tech.size || p.stack.some((s) => filter.tech.has(s))) && (!filter.status || p.status === filter.status));
  list = [...list].sort((a, b) => (filter.sort === "name" ? a.name.localeCompare(b.name, "tr") : a.lastWorkedMin - b.lastWorkedMin));
  return list;
}
const isFav = (id: string) => store.get().favorites.includes(id);
const filtering = () => !!(filter.q || filter.tech.size || filter.status);

function poster(p: Project, active: boolean) {
  const fav = isFav(p.id);
  return `<article class="poster ${active ? "is-active" : ""}" data-id="${p.id}" tabindex="-1" role="link" aria-label="${esc(p.name)} — ${esc(t(`status.${p.status}`))}, ${esc(t("projects.lastWorked"))} ${esc(ago(p.lastWorkedMin))}">
    <div class="poster__art"><img src="${coverUrl(p.id)}" alt="" loading="lazy" decoding="async">
      <button type="button" class="poster__fav" data-fav="${p.id}" aria-pressed="${fav}" aria-label="${esc(t(fav ? "projects.fav.remove" : "projects.fav.add"))}: ${esc(p.name)}" tabindex="-1"><svg class="i" aria-hidden="true"><use href="#i-star"/></svg></button></div>
    <div class="poster__name"><b>${esc(p.name)}</b><span>${esc(ago(p.lastWorkedMin))}</span></div>
    <div class="poster__meta"><span class="status status--${p.status}">${esc(t(`status.${p.status}`))}</span>${p.stack.slice(0, 3).map((s) => `<span class="tag">${esc(s)}</span>`).join("")}</div></article>`;
}

function listView(list: Project[]) {
  return `<table class="plist"><thead><tr><th scope="col">${esc(t("projects.col.name"))}</th><th scope="col">${esc(t("projects.col.status"))}</th><th scope="col">${esc(t("projects.col.stack"))}</th><th scope="col">${esc(t("projects.col.last"))}</th><th scope="col"><span class="sr-only">${esc(t("projects.fav.add"))}</span></th></tr></thead><tbody>
    ${list.map((p) => `<tr class="row poster" data-id="${p.id}" tabindex="-1" role="link" aria-label="${esc(p.name)}"><td><span class="pname"><img src="${coverUrl(p.id)}" alt="" loading="lazy">${esc(p.name)}</span></td>
      <td><span class="status status--${p.status}">${esc(t(`status.${p.status}`))}</span></td><td><span class="tags">${p.stack.map((s) => `<span class="tag">${esc(s)}</span>`).join("")}</span></td>
      <td class="num muted">${esc(ago(p.lastWorkedMin))}</td><td><button type="button" class="btn btn--ghost btn--icon btn--sm" data-fav="${p.id}" aria-pressed="${isFav(p.id)}" aria-label="${esc(t(isFav(p.id) ? "projects.fav.remove" : "projects.fav.add"))}: ${esc(p.name)}" tabindex="-1"><svg class="i" aria-hidden="true" style="${isFav(p.id) ? "fill:currentColor" : ""}"><use href="#i-star"/></svg></button></td></tr>`).join("")}</tbody></table>`;
}

export function mountProjects(view: HTMLElement) {
  const render = (keepFocusId?: string) => {
    const s = store.get(); const list = visible(); const active = projects.find((p) => p.status === "active" && p.lastWorkedMin === Math.min(...projects.filter((x) => x.status === "active").map((x) => x.lastWorkedMin)))!;
    const favs = list.filter((p) => isFav(p.id)); const games = list.filter((p) => p.kind === "game");
    const shelves = s.projectsView === "list" ? `<section class="shelf" aria-labelledby="sh-all"><div class="shelf__head"><h3 id="sh-all">${esc(t("projects.allProjects"))}</h3></div>${list.length ? listView(list) : ""}</section>`
      : filtering() ? `<section class="shelf" aria-labelledby="sh-all"><div class="shelf__head"><h3 id="sh-all">${esc(t("projects.allProjects"))}</h3></div><div class="posters" data-grid>${list.map((p) => poster(p, p.id === active.id)).join("")}</div></section>`
      : `${favs.length ? `<section class="shelf" aria-labelledby="sh-fav"><div class="shelf__head"><h3 id="sh-fav">${esc(t("projects.favorites"))}</h3></div><div class="posters" data-grid>${favs.map((p) => poster(p, p.id === active.id)).join("")}</div></section>` : ""}
         <section class="shelf" aria-labelledby="sh-games"><div class="shelf__head"><h3 id="sh-games">${esc(t("projects.collection.games"))}</h3></div><div class="posters" data-grid>${games.map((p) => poster(p, false)).join("")}</div></section>
         <section class="shelf" aria-labelledby="sh-all"><div class="shelf__head"><h3 id="sh-all">${esc(t("projects.allProjects"))}</h3></div><div class="posters" data-grid>${list.map((p) => poster(p, p.id === active.id)).join("")}</div></section>`;
    view.innerHTML = `<div class="pg">
      <header class="pg-head"><h1 class="pg-title">${esc(t("projects.title"))}<small>${esc(t("projects.count", { n: projects.length }))}</small></h1>
        <div class="pg-tools"><label class="field"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><span class="sr-only">${esc(t("projects.searchLabel"))}</span><input type="search" id="pq" value="${esc(filter.q)}" placeholder="${esc(t("projects.search"))}"></label>
          <div class="seg" role="radiogroup" aria-label="View"><button type="button" role="radio" data-view="gallery" aria-checked="${s.projectsView === "gallery"}" aria-label="${esc(t("projects.view.gallery"))}" data-tip="${esc(t("projects.view.gallery"))}"><svg class="i" aria-hidden="true" style="--i:16px"><use href="#i-grid"/></svg></button><button type="button" role="radio" data-view="list" aria-checked="${s.projectsView === "list"}" aria-label="${esc(t("projects.view.list"))}" data-tip="${esc(t("projects.view.list"))}"><svg class="i" aria-hidden="true" style="--i:16px"><use href="#i-list"/></svg></button></div></div></header>
      <div class="pg-filters" role="group" aria-label="${esc(t("projects.tech"))}">
        ${allTech().map((x) => `<button type="button" class="chip" data-tech="${esc(x)}" aria-pressed="${filter.tech.has(x)}">${esc(x)}</button>`).join("")}
        <span class="sep" aria-hidden="true"></span>
        <label class="field"><span class="sr-only">${esc(t("projects.status"))}</span><select id="pstatus"><option value="">${esc(t("projects.status"))}: ${esc(t("projects.all"))}</option>${(["active", "paused", "planning", "prototype", "shipped"] as Status[]).map((x) => `<option value="${x}" ${filter.status === x ? "selected" : ""}>${esc(t(`status.${x}`))}</option>`).join("")}</select></label>
        <label class="field"><span class="sr-only">${esc(t("projects.sort"))}</span><select id="psort"><option value="recent" ${filter.sort === "recent" ? "selected" : ""}>${esc(t("projects.sort"))}: ${esc(t("projects.sort.recent"))}</option><option value="name" ${filter.sort === "name" ? "selected" : ""}>${esc(t("projects.sort"))}: ${esc(t("projects.sort.name"))}</option></select></label>
        ${filtering() ? `<button type="button" class="btn btn--ghost btn--sm" data-clear>${esc(t("projects.clear"))}</button>` : ""}
        <span class="proto-chip" data-tip="${esc(t("app.demoNote"))}" tabindex="0">${esc(t("app.demoData"))}</span>
      </div>
      ${!filtering() && s.projectsView === "gallery" ? `<a class="feature" href="#/projects/${active.id}" aria-label="${esc(t("projects.featured"))}: ${esc(active.name)}"><img src="${coverUrl(active.id)}" alt="" decoding="async"><div class="feature__body"><p class="overline" style="color:rgba(245,245,247,.7)">${esc(t("projects.featured"))}</p><h2>${esc(active.name)}</h2><p>${esc(active.tagline[s.lang])}</p><div class="feature__meta"><span>${esc(t("project.phase"))} ${esc(active.phases[active.phase])} / ${active.phases.length}</span><span>${esc(ago(active.lastWorkedMin))}</span>${active.stack.map((x) => `<span class="tag">${esc(x)}</span>`).join("")}</div></div></a>` : ""}
      ${list.length ? shelves : `<div class="empty"><p>${esc(t("projects.empty"))}</p><button type="button" class="btn" data-clear>${esc(t("projects.clear"))}</button></div>`}
      <p class="kbd-hint">${esc(t("projects.keyboardHint"))}</p></div>`;
    // roving focus: first item in each grid is tabbable
    $$("[data-grid], .plist tbody", view).forEach((g) => { const first = $(".poster", g) as HTMLElement | null; if (first) first.tabIndex = 0; });
    if (keepFocusId) ($(`[data-grid] .poster[data-id="${keepFocusId}"], .plist .poster[data-id="${keepFocusId}"]`, view) as HTMLElement | null)?.focus();
  };
  render();

  // view-transition-name is assigned only to the activated card (names must be unique per document)
  const open = (id: string, from?: HTMLElement | null) => {
    const img = (from ?? $(`.poster[data-id="${id}"]`, view))?.querySelector("img") as HTMLElement | null;
    if (img) img.style.viewTransitionName = `cover-${id}`;
    return transition(() => router.go(`#/projects/${id}`));
  };
  const toggleFav = (id: string) => {
    const f = store.get().favorites; store.set({ favorites: f.includes(id) ? f.filter((x) => x !== id) : [...f, id] });
    toast(t(f.includes(id) ? "projects.fav.remove" : "projects.fav.add") + ": " + projects.find((p) => p.id === id)!.name);
  };
  const menu = (card: HTMLElement, at?: { x: number; y: number }) => {
    const id = card.dataset.id!; const p = projects.find((x) => x.id === id)!; const r = card.getBoundingClientRect();
    openMenu([
      { label: t("projects.open"), icon: "projects", hint: "Enter", run: () => open(id, card) },
      { label: t(isFav(id) ? "projects.fav.remove" : "projects.fav.add"), icon: "star", hint: "F", run: () => toggleFav(id) },
      { label: t("projects.ctx.ide"), icon: "command", hint: t("projects.ctx.protoOnly"), separatorBefore: true, run: () => toast(t("cmd.protoToast", { label: `${t("projects.ctx.ide")} · ${p.name}` })) },
      { label: t("projects.ctx.terminal"), icon: "command", hint: t("projects.ctx.protoOnly"), run: () => toast(t("cmd.protoToast", { label: `${t("projects.ctx.terminal")} · ${p.name}` })) },
      { label: t("projects.ctx.reveal"), icon: "projects", hint: t("projects.ctx.protoOnly"), run: () => toast(t("cmd.protoToast", { label: `${t("projects.ctx.reveal")} · ${p.name}` })) },
    ], at ?? { x: r.left + 16, y: r.top + 40 }, card);
  };

  // Phase 03 fix: every listener on the shared #view is removed on destroy (they leaked before and handled
  // input/clicks of later screens — e.g. the System search, which also uses id="pq")
  const ac = new AbortController(); const sig = { signal: ac.signal };
  view.addEventListener("click", (e) => {
    const el = e.target as Element;
    const fav = el.closest("[data-fav]") as HTMLElement | null; if (fav) { e.preventDefault(); e.stopPropagation(); toggleFav(fav.dataset.fav!); return; }
    const tech = el.closest("[data-tech]") as HTMLElement | null; if (tech) { const x = tech.dataset.tech!; filter.tech.has(x) ? filter.tech.delete(x) : filter.tech.add(x); render(); ($(`[data-tech="${CSS.escape(x)}"]`, view) as HTMLElement | null)?.focus(); return; }
    const v = el.closest("[data-view]") as HTMLElement | null; if (v) { store.set({ projectsView: v.dataset.view as "gallery" | "list" }); return; }
    if (el.closest("[data-clear]")) { filter.q = ""; filter.tech.clear(); filter.status = ""; render(); ($("#pq", view) as HTMLElement | null)?.focus(); return; }
    const card = el.closest(".poster") as HTMLElement | null; if (card) open(card.dataset.id!, card);
  }, sig);
  view.addEventListener("contextmenu", (e) => { const card = (e.target as Element).closest(".poster") as HTMLElement | null; if (card) { e.preventDefault(); menu(card, { x: e.clientX, y: e.clientY }); } }, sig);
  view.addEventListener("input", (e) => { const i = e.target as HTMLInputElement; if (i.id === "pq") { filter.q = i.value; const pos = i.selectionStart; render(); const n = $("#pq", view) as HTMLInputElement; n.focus(); n.setSelectionRange(pos, pos); } }, sig);
  view.addEventListener("change", (e) => { const s = e.target as HTMLSelectElement; if (s.id === "pstatus") { filter.status = s.value as Status | ""; render(); ($("#pstatus", view) as HTMLElement).focus(); } if (s.id === "psort") { filter.sort = s.value as Filter["sort"]; render(); ($("#psort", view) as HTMLElement).focus(); } }, sig);
  view.addEventListener("keydown", (e) => {
    const card = (e.target as Element).closest(".poster") as HTMLElement | null; if (!card) return;
    if (e.key === "Enter") { e.preventDefault(); open(card.dataset.id!, card); return; }
    if (e.key.toLowerCase() === "f" && !e.ctrlKey && !e.altKey) { e.preventDefault(); toggleFav(card.dataset.id!); requestAnimationFrame(() => ($(`.poster[data-id="${card.dataset.id}"]`, view) as HTMLElement | null)?.focus()); return; }
    if ((e.key === "F10" && e.shiftKey) || e.key === "ContextMenu") { e.preventDefault(); menu(card); return; }
    const grid = card.closest("[data-grid], tbody") as HTMLElement; const items = $$<HTMLElement>(".poster", grid); const i = items.indexOf(card);
    const cols = grid.matches("tbody") ? 1 : Math.max(1, Math.round(grid.clientWidth / (card.getBoundingClientRect().width + 16)));
    const n = e.key === "ArrowRight" ? i + 1 : e.key === "ArrowLeft" ? i - 1 : e.key === "ArrowDown" ? i + cols : e.key === "ArrowUp" ? i - cols : e.key === "Home" ? 0 : e.key === "End" ? items.length - 1 : -2;
    if (n === -2) return;
    e.preventDefault();
    if (n >= 0 && n < items.length) { items.forEach((x) => (x.tabIndex = -1)); items[n].tabIndex = 0; items[n].focus(); }
  }, sig);
  const off = store.subscribe((_s, ch) => { if (ch.includes("favorites") || ch.includes("projectsView") || ch.includes("lang")) render((document.activeElement as HTMLElement)?.closest?.(".poster")?.getAttribute("data-id") ?? undefined); });
  return () => { off(); ac.abort(); };
}
