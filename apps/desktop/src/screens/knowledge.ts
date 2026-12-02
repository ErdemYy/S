// Knowledge — Knowledge Universe. A relational graph of the DEMO corpus: node type = shape (not
// colour), relation type = line pattern, selection explains every relation. Search is rule-based over
// the demo documents only (no semantic search, no LLM, no real files).
import { store } from "../core/store";
import { t } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import type { Route } from "../core/router";
import { pageHead, stateSwitch, stateView, asLoadState, tl } from "../components/intel";
import { panzoom, type PanZoom } from "../components/panzoom";
import { kNodes, kEdges, type KNode, type KType, type Rel, type LoadState } from "../data/world";
import { projects } from "../data/projects";

const TYPES: KType[] = ["project", "document", "note", "code", "report", "concept", "reference"];
const RELS: Rel[] = ["contains", "references", "implements", "about", "derived", "related"];
const W = 1600, H = 760; // wide viewBox ≈ stage aspect; the right ~340 units sit under the detail panel
const norm = (s: string) => s.toLocaleLowerCase("tr-TR").normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ı/g, "i");

// ── deterministic force layout (computed once per session) ──
let layout: Map<string, { x: number; y: number }> | null = null;
function computeLayout() {
  if (layout) return layout;
  let seed = 11; const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  const P = kNodes.map((n) => { const a = (TYPES.indexOf(n.type) / TYPES.length) * Math.PI * 2; return { id: n.id, x: W / 2 + Math.cos(a) * 260 + rnd() * 80, y: H / 2 + Math.sin(a) * 200 + rnd() * 80, vx: 0, vy: 0, hub: n.type === "project" || n.type === "concept" }; });
  const idx = new Map(P.map((p, i) => [p.id, i]));
  const E = kEdges.map((e) => [idx.get(e.a)!, idx.get(e.b)!] as const);
  for (let it = 0; it < 420; it++) {
    const cool = 1 - it / 420;
    for (let i = 0; i < P.length; i++) for (let j = i + 1; j < P.length; j++) {
      const dx = P[j].x - P[i].x, dy = P[j].y - P[i].y; const d2 = Math.max(80, dx * dx + dy * dy); const f = 5200 / d2; const d = Math.sqrt(d2);
      P[i].vx -= (dx / d) * f; P[i].vy -= (dy / d) * f; P[j].vx += (dx / d) * f; P[j].vy += (dy / d) * f;
    }
    for (const [a, b] of E) { const dx = P[b].x - P[a].x, dy = P[b].y - P[a].y; const d = Math.max(1, Math.hypot(dx, dy)); const f = (d - 92) * 0.035; P[a].vx += (dx / d) * f; P[a].vy += (dy / d) * f; P[b].vx -= (dx / d) * f; P[b].vy -= (dy / d) * f; }
    for (const p of P) { p.vx += (W / 2 - p.x) * 0.004; p.vy += (H / 2 - p.y) * 0.006; p.x += p.vx * 0.5 * cool; p.y += p.vy * 0.5 * cool; p.vx *= 0.6; p.vy *= 0.6; p.x = Math.max(60, Math.min(W - 60, p.x)); p.y = Math.max(50, Math.min(H - 40, p.y)); }
  }
  const xs = P.map((p) => p.x), ys = P.map((p) => p.y); const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
  const fx = (v: number) => 70 + ((v - x0) / (x1 - x0)) * (W - 70 - 380), fy = (v: number) => 56 + ((v - y0) / (y1 - y0)) * (H - 56 - 70); // panel occupies the right ~300 units
  layout = new Map(P.map((p) => [p.id, { x: fx(p.x), y: fy(p.y) }])); return layout;
}

// node shapes: distinct silhouettes per type (identity never relies on colour alone)
function shape(type: KType, r: number) {
  switch (type) {
    case "project": return `<rect x="${-r}" y="${-r}" width="${2 * r}" height="${2 * r}" rx="${r * 0.35}"/>`;
    case "document": return `<path d="M${-r * 0.75} ${-r}h${r * 1.05}l${r * 0.45} ${r * 0.45}v${r * 1.55}h${-r * 1.5}Z"/>`;
    case "note": return `<circle r="${r * 0.9}"/>`;
    case "code": return `<path d="M0 ${-r}L${r} 0L0 ${r}L${-r} 0Z"/>`;
    case "report": return `<path d="M${-r} ${-r * 0.5}L0 ${-r}L${r} ${-r * 0.5}V${r * 0.5}L0 ${r}L${-r} ${r * 0.5}Z"/>`;
    case "concept": return `<circle r="${r}" class="ring"/><circle r="${r * 0.38}"/>`;
    case "reference": return `<path d="M0 ${-r}L${r * 0.95} ${r * 0.75}H${-r * 0.95}Z"/>`;
  }
}
const R: Record<KType, number> = { project: 13, concept: 12, document: 9, report: 9, note: 8, code: 8, reference: 8 };

// ── rule-based query understanding (demo corpus only) ──
const TYPE_WORDS: [RegExp, KType][] = [[/\bnot(lar|lari|larini|u|unu)?\b|\bnotes?\b/, "note"], [/\brapor(lar|lari|larini|u)?\b|\breports?\b/, "report"], [/\bbelge(ler|leri|lerini)?\b|\bdokuman|\bdocuments?\b|\bdocs\b/, "document"], [/\bproje(ler|leri|lerini|si)?\b|\bprojects?\b/, "project"], [/\bkod\b|\bcode\b|\bsource\b/, "code"], [/\bkavram|\bconcepts?\b/, "concept"], [/\breferans|\bkaynak(lar)?\b|\breferences?\b/, "reference"]];
const STOP = new Set(["bul", "goster", "listele", "ile", "ilgili", "find", "show", "list", "the", "about", "related", "to", "me", "all", "tum", "olan", "icin", "for", "of", "and", "ve", "de", "da"]);
const SYN: Record<string, string> = { "makine ogrenmesi": "ml", "machine learning": "ml", "yapay zeka": "ml", unity: "unity", docker: "docker", afet360: "afet360" };
export function understand(q: string) {
  let s = ` ${norm(q)} `; const types = new Set<KType>(); const terms: string[] = [];
  for (const [k, v] of Object.entries(SYN)) if (s.includes(norm(k))) { terms.push(v); s = s.replace(norm(k), " "); }
  for (const [re, ty] of TYPE_WORDS) if (re.test(s)) { types.add(ty); s = s.replace(re, " "); }
  s.split(/[^a-z0-9]+/).filter((w) => w.length > 1 && !STOP.has(w)).forEach((w) => terms.push(w));
  const hits = kNodes.filter((n) => (!types.size || types.has(n.type)) && terms.every((term) => { const hay = norm(`${n.title} ${n.tags.join(" ")} ${n.project ?? ""} ${projects.find((p) => p.id === n.project)?.name ?? ""}`); return hay.includes(term); }));
  // a project-name term with a type ("AFET360 raporları") also matches items of that project
  return { types: [...types], terms, hits };
}

let mode: "graph" | "list" = "graph";
const fk = { types: new Set<KType>(TYPES), rels: new Set<Rel>(RELS), project: "", q: "" };

export function mountKnowledge(view: HTMLElement, route: Route) {
  let sel = route.params.sel || ""; let load: LoadState = "available"; let pz: PanZoom | null = null;
  if (route.params.view === "list") mode = "list"; else if (route.params.view === "graph") mode = "graph";
  if (route.params.view === "search") { fk.q = route.params.sel; sel = ""; mode = "graph"; }
  const pos = computeLayout();
  const visible = (n: KNode) => fk.types.has(n.type) && (!fk.project || n.project === fk.project || kEdges.some((e) => (e.a === n.id || e.b === n.id) && [e.a, e.b].some((x) => kNodes.find((k) => k.id === x)?.project === fk.project)));
  const query = () => (fk.q.trim() ? understand(fk.q) : null);

  function shell() {
    view.innerHTML = `<div class="know">${pageHead(t("kn.title"), t("kn.sub"), stateSwitch(load), t("kn.kicker"))}
      <div class="kn-search"><label class="field field--xl"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><input id="kq" type="search" value="${esc(fk.q)}" placeholder="${esc(t("kn.searchPh"))}" aria-label="${esc(t("kn.search"))}" aria-describedby="kn-understood"></label>
        <div class="kn-examples" aria-label="${esc(t("kn.examples"))}">${["kn.ex1", "kn.ex2", "kn.ex3", "kn.ex4"].map((k) => `<button type="button" class="chip" data-ex="${esc(t(k))}">${esc(t(k))}</button>`).join("")}</div>
        <p class="kn-understood" id="kn-understood" role="status"></p></div>
      <div class="kn-tools toolbar" role="toolbar" aria-label="${esc(t("kn.filters"))}">
        <div class="kn-types" role="group" aria-label="${esc(t("kn.types"))}">${TYPES.map((ty) => `<button type="button" class="chip kn-tchip" data-ktype="${ty}" aria-pressed="${fk.types.has(ty)}"><svg viewBox="-14 -14 28 28" class="kn-glyph" aria-hidden="true">${shape(ty, 9)}</svg>${esc(t(`kn.t.${ty}`))}</button>`).join("")}</div>
        <label class="field"><span class="sr-only">${esc(t("kn.project"))}</span><select id="kproj"><option value="">${esc(t("kn.allProjects"))}</option>${projects.map((p) => `<option value="${p.id}" ${p.id === fk.project ? "selected" : ""}>${esc(p.name)}</option>`).join("")}</select></label>
        <div class="seg" role="radiogroup" aria-label="${esc(t("ws.viewMode"))}"><button type="button" role="radio" data-kmode="graph" aria-checked="${mode === "graph"}">${esc(t("kn.graph"))}</button><button type="button" role="radio" data-kmode="list" aria-checked="${mode === "list"}">${esc(t("kn.list"))}</button></div></div>
      <div class="kn-rels" role="group" aria-label="${esc(t("kn.rels"))}">${RELS.map((r) => `<button type="button" class="chip kn-rchip" data-krel="${r}" aria-pressed="${fk.rels.has(r)}"><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" class="kl kl--${r}"/></svg>${esc(t(`kn.r.${r}`))}</button>`).join("")}</div>
      <div id="kn-main"></div></div>`;
    renderMain();
  }
  function renderMain() {
    const m = $("#kn-main", view)!; pz?.destroy(); pz = null;
    const q = query(); const und = $("#kn-understood", view)!;
    und.innerHTML = q ? `${esc(t("kn.understood"))}: ${q.types.length ? `<b>${esc(q.types.map((x) => t(`kn.t.${x}`)).join(", "))}</b>` : esc(t("kn.anyType"))}${q.terms.length ? ` · ${esc(t("kn.terms"))}: <b>${esc(q.terms.join(", "))}</b>` : ""} · ${esc(t("kn.hits", { n: q.hits.length }))} <span class="muted">— ${esc(t("kn.ruleNote"))}</span>` : `<span class="muted">${esc(t("kn.ruleNote"))}</span>`;
    if (load !== "available") { m.innerHTML = stateView(load, t("kn.title")); return; }
    m.innerHTML = mode === "graph" ? graph() : list();
    if (mode === "graph") {
      const svg = $("#kn-svg", m) as unknown as SVGSVGElement; pz = panzoom(svg, svg.querySelector("#kn-world") as SVGGElement, { min: 0.5, max: 3 });
      // bring search hits into view (centre of the hit cluster, left of the panel)
      if (q && q.hits.length && !sel) { const hs = q.hits.map((h) => pos.get(h.id)!); const cx = hs.reduce((a, p) => a + p.x, 0) / hs.length, cy = hs.reduce((a, p) => a + p.y, 0) / hs.length; pz.center(cx + 170, cy); }
    }
  }

  function graph() {
    const q = query(); const hit = q ? new Set(q.hits.map((h) => h.id)) : null;
    const vis = new Set(kNodes.filter(visible).map((n) => n.id));
    const edges = kEdges.filter((e) => fk.rels.has(e.rel) && vis.has(e.a) && vis.has(e.b));
    const nb = new Set<string>(); if (sel) edges.forEach((e) => { if (e.a === sel) nb.add(e.b); if (e.b === sel) nb.add(e.a); });
    const focusSet = sel ? new Set([sel, ...nb]) : hit;
    const lit = (id: string) => !focusSet || focusSet.has(id);
    // labels: priority = selected > neighbours > hits > hubs; greedy collision avoidance
    const cand = kNodes.filter((n) => vis.has(n.id)).map((n) => ({ n, pr: n.id === sel ? 0 : nb.has(n.id) ? 1 : hit?.has(n.id) ? 2 : n.type === "project" || n.type === "concept" ? 3 : 9 })).filter((c) => c.pr < 9 && lit(c.n.id)).sort((a, b) => a.pr - b.pr);
    const placed: { x: number; y: number; w: number; h: number }[] = []; const labels: string[] = [];
    for (const { n } of cand) {
      const p = pos.get(n.id)!; const w = n.title.length * 6.4 + 10, h = 16; const bx = { x: p.x - w / 2, y: p.y + R[n.type] + 4, w, h };
      if (placed.some((b) => !(bx.x + bx.w < b.x || b.x + b.w < bx.x || bx.y + bx.h < b.y || b.y + b.h < bx.y))) continue;
      placed.push(bx); labels.push(`<text class="kn-label ${n.id === sel ? "is-sel" : ""}" x="${p.x}" y="${bx.y + 12}" text-anchor="middle">${esc(n.title)}</text>`);
    }
    const eSvg = edges.map((e) => { const a = pos.get(e.a)!, b = pos.get(e.b)!; const on = sel && (e.a === sel || e.b === sel);
      const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      return `<line class="kl kl--${e.rel} ${focusSet && !(lit(e.a) && lit(e.b)) ? "is-dim" : ""} ${on ? "is-on" : ""}" x1="${a.x}" y1="${a.y}" x2="${b.x}" y2="${b.y}"/>${on ? `<text class="kn-rel" x="${mid.x}" y="${mid.y - 4}" text-anchor="middle">${esc(t(`kn.r.${e.rel}`))}</text>` : ""}`; }).join("");
    const nSvg = kNodes.filter((n) => vis.has(n.id)).map((n) => { const p = pos.get(n.id)!;
      return `<g class="kn-node kn-${n.type} ${lit(n.id) ? "" : "is-dim"} ${n.id === sel ? "is-sel" : ""} ${hit?.has(n.id) ? "is-hit" : ""}" transform="translate(${p.x} ${p.y})" data-kid="${n.id}" data-nopan><title>${esc(`${n.title} · ${t(`kn.t.${n.type}`)}`)}</title>${shape(n.type, R[n.type])}</g>`; }).join("");
    return `<div class="kn-stage"><svg id="kn-svg" class="kn-svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMinYMid meet" role="application" tabindex="0" aria-label="${esc(t("kn.graphLabel", { n: vis.size, e: edges.length }))}" aria-describedby="kn-help">
      <g id="kn-world"><g class="kn-edges">${eSvg}</g><g class="kn-nodes">${nSvg}</g><g class="kn-labels">${labels.join("")}</g></g></svg>
      <div class="kn-ctl glassbar"><button type="button" class="btn btn--ghost btn--sm btn--icon" data-kz="out" aria-label="${esc(t("ws.zoomOut"))}"><svg class="i" aria-hidden="true"><use href="#i-minus"/></svg></button><button type="button" class="btn btn--ghost btn--sm btn--icon" data-kz="in" aria-label="${esc(t("ws.zoomIn"))}"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg></button><button type="button" class="btn btn--ghost btn--sm btn--icon" data-kz="reset" aria-label="${esc(t("kn.resetView"))}"><svg class="i" aria-hidden="true"><use href="#i-reset"/></svg></button></div>
      <p class="kn-help" id="kn-help">${esc(t("kn.help"))}</p>${detail()}</div>`;
  }
  function relSentence(a: KNode, b: KNode, rel: Rel) { return t(`kn.why.${rel}`, { a: a.title, b: b.title }); }
  function detail() {
    const n = kNodes.find((x) => x.id === sel);
    if (!n) return `<aside class="sheet kn-panel"><p class="overline">${esc(t("kn.detail"))}</p><h2>${esc(t("kn.pick"))}</h2><p class="sheet__spec">${esc(t("kn.pickD"))}</p>
      <ul class="kn-legend">${TYPES.map((ty) => `<li><svg viewBox="-14 -14 28 28" class="kn-glyph" aria-hidden="true">${shape(ty, 9)}</svg>${esc(t(`kn.t.${ty}`))}</li>`).join("")}</ul></aside>`;
    const rel = kEdges.filter((e) => (e.a === n.id || e.b === n.id) && fk.rels.has(e.rel));
    const proj = projects.find((p) => p.id === n.project);
    return `<aside class="sheet kn-panel" aria-labelledby="knp-h"><p class="overline">${esc(t(`kn.t.${n.type}`))} · ${esc(t("app.demoData"))}</p><h2 id="knp-h">${esc(n.title)}</h2><p class="sheet__spec">${esc(tl(n.summary))}</p>
      ${proj ? `<p><a href="#/projects/${proj.id}">${esc(proj.name)}</a></p>` : ""}<p class="overline">${esc(t("kn.relations", { n: rel.length }))}</p>
      <ul class="kn-rlist">${rel.map((e) => { const other = kNodes.find((k) => k.id === (e.a === n.id ? e.b : e.a))!; const a = kNodes.find((k) => k.id === e.a)!, b = kNodes.find((k) => k.id === e.b)!;
        return `<li><button type="button" data-kid="${other.id}"><span class="kn-rtype"><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" class="kl kl--${e.rel}"/></svg>${esc(t(`kn.r.${e.rel}`))}</span><b>${esc(other.title)}</b><small>${esc(relSentence(a, b, e.rel))}</small></button></li>`; }).join("")}</ul>
      <div class="sheet__acts"><button type="button" class="btn btn--sm btn--ghost" data-kclear>${esc(t("kn.clearSel"))}</button></div></aside>`;
  }
  function list() {
    const q = query(); const rows = (q ? q.hits : kNodes).filter(visible);
    return `<div class="tblwrap"><table class="dtable"><caption class="sr-only">${esc(t("kn.list"))}</caption><thead><tr><th scope="col">${esc(t("kn.title1"))}</th><th scope="col">${esc(t("kn.type"))}</th><th scope="col">${esc(t("kn.project"))}</th><th scope="col" class="num">${esc(t("kn.links"))}</th></tr></thead><tbody>
      ${rows.length ? rows.map((n) => `<tr class="${n.id === sel ? "is-sel" : ""}"><td><button type="button" class="linkbtn" data-kid="${n.id}" data-tolist>${esc(n.title)}</button><small class="muted">${esc(tl(n.summary))}</small></td><td><svg viewBox="-14 -14 28 28" class="kn-glyph" aria-hidden="true">${shape(n.type, 9)}</svg> ${esc(t(`kn.t.${n.type}`))}</td><td>${esc(projects.find((p) => p.id === n.project)?.name ?? "—")}</td><td class="num">${kEdges.filter((e) => e.a === n.id || e.b === n.id).length}</td></tr>`).join("") : `<tr><td colspan="4"><div class="empty">${esc(t("kn.none"))}</div></td></tr>`}</tbody></table></div>`;
  }

  function select(id: string, keepFocus = true) {
    sel = sel === id && keepFocus ? "" : id; renderMain();
    if (mode === "graph") ($("#kn-svg", view) as HTMLElement | null)?.focus({ preventScroll: true });
  }
  const onClick = (e: Event) => {
    const el = e.target as HTMLElement;
    const k = el.closest("[data-kid]") as HTMLElement | null; if (k) { if (k.hasAttribute("data-tolist")) { sel = k.dataset.kid!; mode = "graph"; shell(); } else select(k.dataset.kid!, !el.closest(".kn-rlist")); return; }
    const ty = el.closest("[data-ktype]") as HTMLElement | null; if (ty) { const x = ty.dataset.ktype as KType; fk.types.has(x) ? fk.types.delete(x) : fk.types.add(x); if (!fk.types.size) fk.types.add(x); ty.setAttribute("aria-pressed", String(fk.types.has(x))); renderMain(); return; }
    const rl = el.closest("[data-krel]") as HTMLElement | null; if (rl) { const x = rl.dataset.krel as Rel; fk.rels.has(x) ? fk.rels.delete(x) : fk.rels.add(x); rl.setAttribute("aria-pressed", String(fk.rels.has(x))); renderMain(); return; }
    const md = el.closest("[data-kmode]") as HTMLElement | null; if (md) { mode = md.dataset.kmode as typeof mode; $$("[data-kmode]", view).forEach((b) => b.setAttribute("aria-checked", String(b.dataset.kmode === mode))); renderMain(); return; }
    const ex = el.closest("[data-ex]") as HTMLElement | null; if (ex) { fk.q = ex.dataset.ex!; ($("#kq", view) as HTMLInputElement).value = fk.q; sel = ""; renderMain(); return; }
    const z = el.closest("[data-kz]") as HTMLElement | null; if (z && pz) { const c = z.dataset.kz; c === "in" ? pz.zoom(1.25) : c === "out" ? pz.zoom(0.8) : pz.reset(); return; }
    if (el.closest("[data-kclear]")) { sel = ""; renderMain(); return; }
    if (el.closest("#kn-svg") && !k) { if (sel) { sel = ""; renderMain(); } return; }
    if (el.closest("[data-demo-retry]")) { load = "available"; shell(); }
  };
  const onKey = (e: KeyboardEvent) => {
    const el = e.target as HTMLElement;
    if (el.id === "kn-svg") {
      const vis = kNodes.filter(visible).sort((a, b) => pos.get(a.id)!.x - pos.get(b.id)!.x);
      const i = vis.findIndex((n) => n.id === sel);
      if (e.key === "ArrowRight" || e.key === "ArrowDown") { e.preventDefault(); select(vis[(i + 1) % vis.length].id, false); }
      else if (e.key === "ArrowLeft" || e.key === "ArrowUp") { e.preventDefault(); select(vis[(i - 1 + vis.length) % vis.length].id, false); }
      else if (e.key === "Escape" && sel) { e.preventDefault(); sel = ""; renderMain(); ($("#kn-svg", view) as HTMLElement).focus(); }
      else if ((e.key === "+" || e.key === "=") && pz) pz.zoom(1.25); else if (e.key === "-" && pz) pz.zoom(0.8); else if (e.key === "0" && pz) pz.reset();
      return;
    }
    const g = el.closest('[role="radiogroup"]'); if (g && view.contains(g) && (e.key === "ArrowRight" || e.key === "ArrowLeft")) { e.preventDefault(); const bs = $$<HTMLButtonElement>("button", g); const i = bs.indexOf(el as HTMLButtonElement); bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length].click(); bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length].focus(); }
  };
  const onInput = (e: Event) => { const i = e.target as HTMLInputElement; if (i.id === "kq") { fk.q = i.value; sel = ""; renderMain(); } };
  const onChange = (e: Event) => { const s = e.target as HTMLSelectElement; if (s.id === "kproj") { fk.project = s.value; renderMain(); } else if (s.matches("[data-demo-state]")) { load = asLoadState(s.value); renderMain(); } };
  view.addEventListener("click", onClick); view.addEventListener("keydown", onKey); view.addEventListener("input", onInput); view.addEventListener("change", onChange);
  shell();
  const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) shell(); });
  return {
    update(r: Route) { if (r.params.view === "search") { fk.q = r.params.sel; sel = ""; mode = "graph"; } else { if (r.params.view === "list" || r.params.view === "graph") mode = r.params.view; sel = r.params.sel || sel; } shell(); },
    destroy() { pz?.destroy(); view.removeEventListener("click", onClick); view.removeEventListener("keydown", onKey); view.removeEventListener("input", onInput); view.removeEventListener("change", onChange); off(); },
  };
}
