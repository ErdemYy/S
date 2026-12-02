// Storage — File Universe. A navigable map of the demo disk: squarified treemap and sunburst are
// computed from the hierarchical fixture (no hand-placed shapes); tree, file list, per-project
// analysis, 30-day history and a safe cleanup preview that only edits the demo tree.
import { store } from "../core/store";
import { t } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { router, type Route } from "../core/router";
import { toast } from "../components/ui";
import { pageHead, stateSwitch, stateView, asLoadState, confirmDialog, gb, num, tl } from "../components/intel";
import { DISK, CAT_OF, CLEAN, HISTORY, leaves, findNode, type FNode, type Cat, type CleanId, type LoadState } from "../data/world";
import { storage } from "../data/storageState";
import { projects, byId as projectById } from "../data/projects";

const VIEWS = ["map", "rings", "tree", "files", "projects", "history", "clean"] as const;
type View = (typeof VIEWS)[number];
const CATS: Cat[] = ["personal", "rebuild", "system"];
const SIZES = [0, 1024, 5 * 1024, 10 * 1024]; // MB thresholds
const f = { cat: "" as Cat | "", min: 0, q: "" };
let drive: "C" | "D" = "C";
let picked = new Set<string>();
let cleanSel = new Set<CleanId>(["node-modules", "rust-target", "unity-library"]);

// ── layout algorithms ──
type Rect = { x: number; y: number; w: number; h: number };
/** Squarified treemap (Bruls et al.). Returns one rect per item, in input order. */
function squarify(values: number[], r: Rect): Rect[] {
  const total = values.reduce((a, b) => a + b, 0); const out: Rect[] = new Array(values.length);
  if (!total || r.w <= 0 || r.h <= 0) return values.map(() => ({ ...r, w: 0, h: 0 }));
  const idx = values.map((v, i) => [v, i] as const).filter(([v]) => v > 0).sort((a, b) => b[0] - a[0]);
  values.forEach((v, i) => { if (v <= 0) out[i] = { x: r.x, y: r.y, w: 0, h: 0 }; });
  const scale = (r.w * r.h) / total; let rect = { ...r }; let row: (readonly [number, number])[] = [];
  const worst = (rw: (readonly [number, number])[], side: number) => { const s = rw.reduce((a, [v]) => a + v * scale, 0); const mx = Math.max(...rw.map(([v]) => v * scale)), mn = Math.min(...rw.map(([v]) => v * scale)); return Math.max((side * side * mx) / (s * s), (s * s) / (side * side * mn)); };
  const layout = (rw: (readonly [number, number])[]) => {
    const s = rw.reduce((a, [v]) => a + v * scale, 0); const horiz = rect.w >= rect.h; const side = horiz ? rect.h : rect.w; const thick = s / side; let off = 0;
    rw.forEach(([v, i]) => { const len = (v * scale) / thick; out[i] = horiz ? { x: rect.x, y: rect.y + off, w: thick, h: len } : { x: rect.x + off, y: rect.y, w: len, h: thick }; off += len; });
    rect = horiz ? { x: rect.x + thick, y: rect.y, w: rect.w - thick, h: rect.h } : { x: rect.x, y: rect.y + thick, w: rect.w, h: rect.h - thick };
  };
  for (const item of idx) {
    const side = Math.min(rect.w, rect.h);
    if (!row.length || worst([...row, item], side) <= worst(row, side)) row.push(item); else { layout(row); row = [item]; }
  }
  if (row.length) layout(row);
  return out;
}
const catOf = (n: FNode): Cat => (n.kind ? CAT_OF[n.kind] : (() => { const ls = leaves(n); const by = new Map<Cat, number>(); ls.forEach((l) => by.set(CAT_OF[l.kind ?? "system"], (by.get(CAT_OF[l.kind ?? "system"]) ?? 0) + l.size)); return [...by.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? "system"; })());
const matches = (n: FNode) => leaves(n).some((l) => (!f.cat || CAT_OF[l.kind ?? "system"] === f.cat) && l.size >= f.min && (!f.q || l.id.toLocaleLowerCase("tr").includes(f.q.toLocaleLowerCase("tr"))));
const pathOf = (n: FNode) => { const p: FNode[] = []; let c: FNode | undefined = n; while (c) { p.unshift(c); c = c.parent; } return p; };
const pct = (a: number, b: number) => num((a / b) * 100, 1) + " %";

export function mountStorage(view: HTMLElement, route: Route) {
  let v: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "map";
  let focusId = route.params.sel || "C:"; let load: LoadState = "available";
  const cur = () => findNode(storage.tree(), focusId) ?? storage.tree();
  const go = (nv: View, id = focusId) => router.go(`#/storage/${nv}${id && id !== "C:" ? `/${encodeURIComponent(id)}` : ""}`);

  function shell() {
    const used = storage.usedMB(), free = storage.freeMB(), cap = DISK.C.capacityMB;
    const driveBar = `<div class="drive" role="group" aria-label="${esc(t("st.drives"))}">${(["C", "D"] as const).map((d) => { const D = DISK[d]; const u = d === "C" ? used : D.capacityMB - D.freeMB, fr = d === "C" ? free : D.freeMB;
      return `<button type="button" class="drive__b" data-drive="${d}" aria-pressed="${drive === d}"><b>${D.label}</b><span>${esc(tl(D.name))}</span><span class="drive__bar" aria-hidden="true"><i style="--p:${(u / D.capacityMB) * 100}%"></i></span><span class="mono">${esc(t("st.freeOf", { free: gb(fr, 0), cap: gb(D.capacityMB, 0) }))}</span></button>`; }).join("")}</div>`;
    view.innerHTML = `<div class="stor">${pageHead(t("st.title"), t("st.sub", { used: gb(used, 0), pct: pct(used, cap) }), stateSwitch(load), t("st.kicker"))}
      ${driveBar}
      <nav class="in-tabs" aria-label="${esc(t("st.views"))}">${VIEWS.map((x) => `<a class="in-tab" href="#/storage/${x}${focusId !== "C:" && x !== "clean" && x !== "history" && x !== "projects" ? `/${encodeURIComponent(focusId)}` : ""}" ${x === v ? 'aria-current="page"' : ""}>${esc(t(`st.v.${x}`))}</a>`).join("")}</nav>
      <div id="st-main"></div></div>`;
    renderMain();
  }
  function crumbs(n: FNode) {
    return `<nav class="crumbs" aria-label="${esc(t("st.path"))}"><ol>${pathOf(n).map((p, i, a) => `<li>${i < a.length - 1 ? `<a href="#/storage/${v}${p.id === "C:" ? "" : `/${encodeURIComponent(p.id)}`}">${esc(p.name)}</a>` : `<span aria-current="location">${esc(p.name)}</span>`}</li>`).join("")}</ol>
      ${n.parent ? `<button type="button" class="btn btn--ghost btn--sm" data-up><svg class="i" aria-hidden="true"><use href="#i-arrow-left"/></svg>${esc(t("st.up"))}</button>` : ""}</nav>`;
  }
  function filters() {
    return `<div class="toolbar" role="toolbar" aria-label="${esc(t("st.filters"))}">
      <label class="field"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><input id="sq" type="search" value="${esc(f.q)}" placeholder="${esc(t("st.search"))}" aria-label="${esc(t("st.search"))}"></label>
      <div class="seg" role="radiogroup" aria-label="${esc(t("st.kind"))}"><button type="button" role="radio" data-cat="" aria-checked="${!f.cat}">${esc(t("projects.all"))}</button>${CATS.map((c) => `<button type="button" role="radio" data-cat="${c}" aria-checked="${f.cat === c}"><span class="sw sw--${c}" aria-hidden="true"></span>${esc(t(`st.cat.${c}`))}</button>`).join("")}</div>
      <label class="field"><span class="sr-only">${esc(t("st.minSize"))}</span><select id="smin">${SIZES.map((s) => `<option value="${s}" ${s === f.min ? "selected" : ""}>${s ? `≥ ${gb(s, 0)}` : esc(t("st.anySize"))}</option>`).join("")}</select></label></div>`;
  }
  const legend = () => `<ul class="legend" aria-label="${esc(t("st.legend"))}">${CATS.map((c) => `<li><span class="sw sw--${c}" aria-hidden="true"></span>${esc(t(`st.cat.${c}`))}</li>`).join("")}<li><span class="sw sw--sel" aria-hidden="true"></span>${esc(t("st.selected"))}</li></ul>`;

  function renderMain() {
    const m = $("#st-main", view)!;
    if (load !== "available") { m.innerHTML = stateView(load, t("st.title")); return; }
    if (drive === "D") { m.innerHTML = stateView("unknown", t("st.dScan")); return; }
    const n = cur();
    if (v === "map") m.innerHTML = `${crumbs(n)}${filters()}<div class="tmap-wrap">${treemap(n)}<div class="viz-tip" id="vtip" role="tooltip" hidden></div></div>${legend()}`;
    else if (v === "rings") m.innerHTML = `${crumbs(n)}${filters()}<div class="sun-wrap">${sunburst(n)}<div class="viz-tip" id="vtip" role="tooltip" hidden></div><div class="sun-side">${childList(n)}</div></div>${legend()}`;
    else if (v === "tree") m.innerHTML = `${crumbs(n)}<ul class="ftree" role="list">${treeItem(n, 0, true)}</ul>`;
    else if (v === "files") m.innerHTML = `${crumbs(n)}${filters()}${fileList(n)}`;
    else if (v === "projects") m.innerHTML = projectsView();
    else if (v === "history") m.innerHTML = historyView();
    else m.innerHTML = cleanView();
  }

  // ── treemap (2 levels: current children, nested grandchildren) ──
  function treemap(n: FNode) {
    const W = 1000, H = 460; const kids = (n.children ?? []).filter((c) => c.size > 0);
    const rects = squarify(kids.map((k) => k.size), { x: 0, y: 0, w: W, h: H });
    let g = "";
    kids.forEach((k, i) => {
      const r = rects[i]; if (r.w < 1 || r.h < 1) return;
      const dim = !matches(k); const big = r.w > 90 && r.h > 46;
      g += `<g class="tm-node ${dim ? "is-dim" : ""}" data-node="${esc(k.id)}" ${k.children ? `role="button" tabindex="0" aria-label="${esc(`${k.name}, ${gb(k.size)}, ${pct(k.size, n.size)}. ${t("st.zoomIn")}`)}"` : `role="img" aria-label="${esc(`${k.name}, ${gb(k.size)}`)}"`}>`;
      if (k.children && r.w > 40 && r.h > 40) {
        const inner = { x: r.x + 3, y: r.y + (big ? 26 : 3), w: r.w - 6, h: r.h - (big ? 29 : 6) };
        const gk = k.children.filter((c) => c.size > 0); const rr = squarify(gk.map((c) => c.size), inner);
        g += `<rect class="tm-frame" x="${r.x}" y="${r.y}" width="${r.w}" height="${r.h}"/>`;
        gk.forEach((c, j) => { const q = rr[j]; if (q.w < 1 || q.h < 1) return; g += `<rect class="tm-cell tm-${catOf(c)} ${matches(c) ? "" : "is-dim"} ${picked.has(c.id) ? "is-picked" : ""}" data-leaf="${esc(c.id)}" x="${q.x + 1}" y="${q.y + 1}" width="${Math.max(0, q.w - 2)}" height="${Math.max(0, q.h - 2)}" rx="3"/>`;
          if (q.w > 80 && q.h > 30) g += pill(q.x + 5, q.y + 5, c.name.split("\\").pop()!, gb(c.size), q.w - 10); });
      } else g += `<rect class="tm-cell tm-${catOf(k)} ${k.id.endsWith("<system>") ? "tm-unscanned" : ""} ${picked.has(k.id) ? "is-picked" : ""}" data-leaf="${esc(k.id)}" x="${r.x + 1}" y="${r.y + 1}" width="${Math.max(0, r.w - 2)}" height="${Math.max(0, r.h - 2)}" rx="4"/>`;
      if (big) g += `<text class="tm-label" x="${r.x + 9}" y="${r.y + 18}">${esc(k.name)} <tspan class="tm-num">${esc(gb(k.size))} · ${esc(pct(k.size, n.size))}</tspan></text>`;
      g += `</g>`;
    });
    return `<svg class="tmap" viewBox="0 0 ${W} ${H}" role="group" aria-label="${esc(t("st.mapLabel", { name: n.name }))}"><defs><pattern id="hatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="8" height="8" class="hatch-bg"/><line x1="0" y1="0" x2="0" y2="8" class="hatch-ln"/></pattern></defs>${g}</svg>`;
  }
  /** Label chip for tile interiors: text tokens on a dark pill, never series-coloured text. */
  function pill(x: number, y: number, name: string, size: string, maxW: number) {
    const n = name.length > Math.floor((maxW - 14) / 6.6) ? name.slice(0, Math.max(3, Math.floor((maxW - 14) / 6.6) - 1)) + "…" : name;
    const w = Math.min(maxW, Math.max(n.length, size.length) * 6.6 + 14);
    return `<g class="tm-pill" aria-hidden="true"><rect x="${x}" y="${y}" width="${w}" height="34" rx="6"/><text x="${x + 7}" y="${y + 14}">${esc(n)}</text><text class="tm-num" x="${x + 7}" y="${y + 28}">${esc(size)}</text></g>`;
  }
  // ── sunburst (3 rings from the current node) ──
  function sunburst(n: FNode) {
    const S = 520, C = S / 2, R0 = 70, RW = 58; let g = "";
    const arc = (a0: number, a1: number, r0: number, r1: number) => { const large = a1 - a0 > Math.PI ? 1 : 0; const p = (a: number, r: number) => `${C + r * Math.sin(a)} ${C - r * Math.cos(a)}`;
      return `M${p(a0, r1)} A${r1} ${r1} 0 ${large} 1 ${p(a1, r1)} L${p(a1, r0)} A${r0} ${r0} 0 ${large} 0 ${p(a0, r0)}Z`; };
    const walk = (node: FNode, a0: number, a1: number, depth: number) => {
      if (!node.children || depth > 3) return; let a = a0;
      node.children.filter((c) => c.size > 0).forEach((c) => {
        const span = ((a1 - a0) * c.size) / node.size; const pad = span > 0.02 ? 0.004 : 0;
        if (span > 0.003) g += `<path class="sb-arc tm-${catOf(c)} ${matches(c) ? "" : "is-dim"} ${picked.has(c.id) ? "is-picked" : ""}" d="${arc(a + pad, a + span - pad, R0 + (depth - 1) * RW + 2, R0 + depth * RW)}" data-${c.children ? "node" : "leaf"}="${esc(c.id)}" ${depth === 1 && c.children ? `role="button" tabindex="0" aria-label="${esc(`${c.name}, ${gb(c.size)}. ${t("st.zoomIn")}`)}"` : ""}/>`;
        walk(c, a, a + span, depth + 1); a += span;
      });
    };
    walk(n, 0, Math.PI * 2, 1);
    return `<svg class="sun" viewBox="0 0 ${S} ${S}" role="group" aria-label="${esc(t("st.ringsLabel", { name: n.name }))}">${g}
      <g class="sb-center" ${n.parent ? `data-up role="button" tabindex="0" aria-label="${esc(t("st.up"))}"` : ""}><circle cx="${C}" cy="${C}" r="${R0 - 4}"/><text x="${C}" y="${C - 4}" text-anchor="middle" class="sb-name">${esc(n.name.length > 16 ? n.name.slice(0, 15) + "…" : n.name)}</text><text x="${C}" y="${C + 16}" text-anchor="middle" class="sb-size">${esc(gb(n.size))}</text></g></svg>`;
  }
  function childList(n: FNode) {
    const kids = [...(n.children ?? [])].sort((a, b) => b.size - a.size);
    return `<ol class="clist">${kids.map((k) => `<li><button type="button" ${k.children ? `data-node="${esc(k.id)}"` : `data-leaf="${esc(k.id)}"`} class="${matches(k) ? "" : "is-dim"}"><span class="sw sw--${catOf(k)}" aria-hidden="true"></span><span class="clist__n">${esc(k.name)}</span><span class="num">${esc(gb(k.size))}</span><span class="clist__p num">${esc(pct(k.size, n.size))}</span></button></li>`).join("")}</ol>`;
  }
  // ── folder hierarchy ──
  const open = new Set<string>(["C:", "C:\\Proje"]);
  function treeItem(n: FNode, depth: number, isRoot = false): string {
    const kids = [...(n.children ?? [])].sort((a, b) => b.size - a.size); const isOpen = open.has(n.id) || isRoot;
    const row = `<div class="ftree__row" style="--d:${depth}">${n.children ? `<button type="button" class="ftree__tog" data-tog="${esc(n.id)}" aria-expanded="${isOpen}" aria-label="${esc(n.name)}"><svg class="i" aria-hidden="true"><use href="#i-chev-right"/></svg></button>` : `<span class="ftree__tog" aria-hidden="true"></span>`}
      <span class="sw sw--${catOf(n)}" aria-hidden="true"></span><span class="ftree__n">${esc(n.name)}</span><span class="ftree__bar" aria-hidden="true"><i style="--p:${n.parent ? (n.size / n.parent.size) * 100 : 100}%"></i></span><span class="num">${esc(gb(n.size))}</span>${n.children ? `<a class="btn btn--ghost btn--sm" href="#/storage/map/${encodeURIComponent(n.id)}">${esc(t("st.openMap"))}</a>` : ""}</div>`;
    return `<li>${row}${n.children && isOpen ? `<ul role="list">${kids.map((k) => treeItem(k, depth + 1)).join("")}</ul>` : ""}</li>`;
  }
  // ── detailed file list with multi-select ──
  let sortBy: "size" | "name" | "modified" = "size";
  function fileList(n: FNode) {
    const rows = leaves(n).filter((l) => (!f.cat || CAT_OF[l.kind ?? "system"] === f.cat) && l.size >= f.min && (!f.q || l.id.toLocaleLowerCase("tr").includes(f.q.toLocaleLowerCase("tr"))))
      .sort((a, b) => (sortBy === "size" ? b.size - a.size : sortBy === "modified" ? (a.modified ?? 0) - (b.modified ?? 0) : a.name.localeCompare(b.name, "tr")));
    const selSize = [...picked].map((id) => findNode(storage.tree(), id)).reduce((a, x) => a + (x?.size ?? 0), 0);
    return `<div class="seltray" role="status"><span>${esc(t("st.sel", { n: picked.size, size: gb(selSize) }))}</span><button type="button" class="btn btn--sm" data-clean-picked ${picked.size ? "" : "disabled"}>${esc(t("st.cleanPreview"))}</button><button type="button" class="btn btn--ghost btn--sm" data-unpick ${picked.size ? "" : "disabled"}>${esc(t("st.unpick"))}</button></div>
      <div class="tblwrap"><table class="dtable"><thead><tr><th scope="col"><span class="sr-only">${esc(t("st.select"))}</span></th>
      <th scope="col" aria-sort="${sortBy === "name" ? "ascending" : "none"}"><button type="button" data-fsort="name">${esc(t("sys.p.name"))}</button></th><th scope="col">${esc(t("st.kind"))}</th>
      <th scope="col" class="num" aria-sort="${sortBy === "size" ? "descending" : "none"}"><button type="button" data-fsort="size">${esc(t("st.size"))}${sortBy === "size" ? " ↓" : ""}</button></th>
      <th scope="col" class="num" aria-sort="${sortBy === "modified" ? "ascending" : "none"}"><button type="button" data-fsort="modified">${esc(t("st.modified"))}</button></th><th scope="col">${esc(t("kn.project"))}</th></tr></thead>
      <tbody>${rows.length ? rows.map((l) => `<tr class="${picked.has(l.id) ? "is-sel" : ""}"><td><input type="checkbox" data-pick="${esc(l.id)}" ${picked.has(l.id) ? "checked" : ""} aria-label="${esc(t("st.select"))}: ${esc(l.name)}" ${l.kind === "system" ? "disabled" : ""}></td>
        <td><b>${esc(l.name)}</b><small class="mono muted">${esc(l.parent?.id ?? "")}</small></td><td><span class="sw sw--${CAT_OF[l.kind ?? "system"]}" aria-hidden="true"></span> ${esc(t(`st.k.${l.kind ?? "system"}`))}</td><td class="num">${esc(gb(l.size))}</td><td class="num">${l.modified != null ? esc(t("time.day", { n: l.modified })) : "—"}</td><td>${l.project ? esc(projectById(l.project)?.name ?? "") : "—"}</td></tr>`).join("") : `<tr><td colspan="6"><div class="empty">${esc(t("st.none"))}</div></td></tr>`}</tbody></table></div>`;
  }
  // ── per-project ──
  function projectsView() {
    const all = leaves(storage.tree()); const rows = projects.map((p) => { const ls = all.filter((l) => l.project === p.id); const total = ls.reduce((a, l) => a + l.size, 0); const reb = ls.filter((l) => CAT_OF[l.kind!] === "rebuild").reduce((a, l) => a + l.size, 0); return { p, ls, total, reb }; }).sort((a, b) => b.total - a.total);
    const max = Math.max(...rows.map((r) => r.total));
    return `<p class="muted">${esc(t("st.projNote"))}</p><ol class="pstore">${rows.map(({ p, ls, total, reb }) => `<li><a class="pstore__name" href="#/storage/map/${encodeURIComponent(`C:\\Proje\\${p.name}`)}"><b>${esc(p.name)}</b><span>${esc(gb(total))} · ${esc(t("st.rebuildable", { size: gb(reb) }))}</span></a>
      <div class="pstore__strip" style="--w:${(total / max) * 100}%" role="img" aria-label="${esc(ls.map((l) => `${l.name} ${gb(l.size)}`).join(", "))}">${ls.sort((a, b) => b.size - a.size).map((l) => `<i class="tm-${CAT_OF[l.kind!]}" style="flex:${l.size}" title="${esc(`${l.name} · ${gb(l.size)}`)}"></i>`).join("")}</div>
      <ul class="pstore__parts">${ls.slice(0, 3).map((l) => `<li>${esc(l.name.split("\\").pop()!)} <span class="num">${esc(gb(l.size))}</span></li>`).join("")}</ul></li>`).join("")}</ol>${legend()}`;
  }
  // ── 30-day history (one series; crosshair tooltip) ──
  function historyView() {
    const W = 900, H = 300, P = { l: 56, r: 24, t: 20, b: 34 }; const lo = Math.floor(Math.min(...HISTORY) / 10) * 10, hi = Math.ceil(Math.max(...HISTORY) / 10) * 10;
    const x = (i: number) => P.l + (i / (HISTORY.length - 1)) * (W - P.l - P.r), y = (v: number) => P.t + (1 - (v - lo) / (hi - lo)) * (H - P.t - P.b);
    const d = HISTORY.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(" ");
    const ticks = [lo, (lo + hi) / 2, hi];
    const jump = HISTORY.findIndex((v, i) => i > 0 && v - HISTORY[i - 1] > 5);
    return `<figure class="hist"><figcaption><b>${esc(t("st.histTitle"))}</b> <span class="muted">${esc(t("st.histSub"))}</span></figcaption>
      <svg viewBox="0 0 ${W} ${H}" class="hist__svg" role="img" aria-label="${esc(t("st.histAria", { from: num(HISTORY[0], 1), to: num(HISTORY[29], 1) }))}">
        ${ticks.map((v) => `<line class="hist__grid" x1="${P.l}" x2="${W - P.r}" y1="${y(v)}" y2="${y(v)}"/><text class="hist__ax" x="${P.l - 8}" y="${y(v) + 4}" text-anchor="end">${num(v)} GB</text>`).join("")}
        ${[0, 14, 29].map((i) => `<text class="hist__ax" x="${x(i)}" y="${H - 10}" text-anchor="middle">${esc(i === 29 ? t("time.now") : t("time.day", { n: 29 - i }))}</text>`).join("")}
        <path class="hist__line" d="${d}"/>
        ${jump > 0 ? `<line class="hist__ann" x1="${x(jump)}" x2="${x(jump)}" y1="${y(HISTORY[jump])}" y2="${P.t}"/><text class="hist__annt" x="${x(jump) + 6}" y="${P.t + 10}">${esc(t("st.histJump"))}</text>` : ""}
        <circle class="hist__end" cx="${x(29)}" cy="${y(HISTORY[29])}" r="4"/><text class="hist__endt" x="${x(29) - 8}" y="${y(HISTORY[29]) - 10}" text-anchor="end">${num(HISTORY[29], 1)} GB</text>
        <g class="hist__hover" hidden><line class="hist__cross" y1="${P.t}" y2="${H - P.b}"/><circle r="4"/></g>
        <rect class="hist__hit" x="${P.l}" y="${P.t}" width="${W - P.l - P.r}" height="${H - P.t - P.b}" data-hist/></svg>
      <div class="viz-tip" id="vtip" role="tooltip" hidden></div></figure>
      <details class="tbl-alt"><summary>${esc(t("st.histTable"))}</summary><table class="dtable"><thead><tr><th scope="col">${esc(t("st.day"))}</th><th scope="col" class="num">GB</th></tr></thead><tbody>${HISTORY.map((v, i) => `<tr><td>${esc(i === 29 ? t("time.now") : t("time.day", { n: 29 - i }))}</td><td class="num">${num(v, 1)}</td></tr>`).join("")}</tbody></table></details>`;
  }
  // ── cleanup ──
  const catNodes = (id: CleanId) => leaves(storage.tree()).concat(...[]).filter((l) => CLEAN.find((c) => c.id === id)!.match(l));
  function cleanView() {
    const cats = CLEAN.map((c) => { const ns = catNodes(c.id); return { c, ns, size: ns.reduce((a, n) => a + n.size, 0) }; });
    const total = cats.filter((x) => cleanSel.has(x.c.id)).reduce((a, x) => a + x.size, 0);
    return `<div class="clean"><p class="clean__lede">${esc(t("st.cleanLede"))}</p>
      <ul class="clean__list">${cats.map(({ c, ns, size }) => `<li class="clean__item ${size ? "" : "is-empty"}"><label><input type="checkbox" data-cc="${c.id}" ${cleanSel.has(c.id) && size ? "checked" : ""} ${size ? "" : "disabled"}>
        <span class="clean__n"><b>${esc(tl(c.name))}</b><small>${esc(t("st.items", { n: ns.length }))} · ${esc(tl(c.rebuild))}</small></span></label><span class="risk risk--${c.risk}">${esc(t(`st.risk.${c.risk}`))}</span><span class="num">${size ? esc(gb(size)) : esc(t("st.cleaned"))}</span></li>`).join("")}</ul>
      <div class="clean__foot"><p>${esc(t("st.cleanTotal", { size: gb(total) }))}${storage.freedMB() ? ` · <span class="muted">${esc(t("st.freedSoFar", { size: gb(storage.freedMB()) }))}</span>` : ""}</p>
      <button type="button" class="btn btn--primary" data-clean-run ${total ? "" : "disabled"}>${esc(t("st.cleanPreview"))}</button>${storage.freedMB() ? `<button type="button" class="btn btn--ghost btn--sm" data-reset-demo>${esc(t("st.resetDemo"))}</button>` : ""}</div></div>`;
  }
  async function previewAndClean(nodes: FNode[], label: string) {
    if (!nodes.length) return;
    const size = nodes.reduce((a, n) => a + n.size, 0); const risks = new Set(nodes.map((n) => CLEAN.find((c) => c.match(n))?.risk ?? "medium"));
    const worst = risks.has("high") ? "high" : risks.has("medium") ? "medium" : "low";
    const effects = [...new Set(nodes.map((n) => CLEAN.find((c) => c.match(n))).filter(Boolean).map((c) => `<li><b>${esc(tl(c!.name))}</b> — ${esc(tl(c!.rebuild))}. ${esc(tl(c!.effect))}</li>`))];
    const ok = await confirmDialog({ title: t("st.dlgTitle", { label }), danger: worst === "high", confirm: t("st.dlgConfirm", { size: gb(size) }),
      body: `<p class="dlg__big">${esc(t("st.dlgGain", { size: gb(size) }))} · <span class="risk risk--${worst}">${esc(t(`st.risk.${worst}`))}</span></p>
        <ul class="dlg__files">${nodes.map((n) => `<li><span class="mono">${esc(n.id)}</span><span class="num">${esc(gb(n.size))}</span></li>`).join("")}</ul>
        ${effects.length ? `<p class="overline">${esc(t("st.effects"))}</p><ul class="kv-list">${effects.join("")}</ul>` : ""}<p>${esc(t("st.recycle"))}</p>`,
      detail: t("st.dlgNote") });
    if (!ok) return;
    const freed = storage.remove(nodes.map((n) => n.id)); picked = new Set([...picked].filter((id) => findNode(storage.tree(), id)));
    toast(t("st.done", { size: gb(freed) }));
  }

  // ── tooltip ──
  const tip = (e: PointerEvent) => {
    const tt = $("#vtip", view); if (!tt) return;
    const el = (e.target as Element).closest("[data-leaf],[data-node]") as HTMLElement | null;
    const hist = (e.target as Element).closest("[data-hist]") as SVGRectElement | null;
    if (hist) {
      const svg = hist.ownerSVGElement!; const pt = svg.createSVGPoint(); pt.x = e.clientX; pt.y = e.clientY; const p = pt.matrixTransform(svg.getScreenCTM()!.inverse());
      const W = 900, l = 56, r = 24; const i = Math.max(0, Math.min(29, Math.round(((p.x - l) / (W - l - r)) * 29))); const g = $(".hist__hover", view) as unknown as SVGGElement;
      const lo = Math.floor(Math.min(...HISTORY) / 10) * 10, hi = Math.ceil(Math.max(...HISTORY) / 10) * 10; const cx = l + (i / 29) * (W - l - r), cy = 20 + (1 - (HISTORY[i] - lo) / (hi - lo)) * (300 - 20 - 34);
      g.removeAttribute("hidden"); g.querySelector("line")!.setAttribute("x1", String(cx)); g.querySelector("line")!.setAttribute("x2", String(cx)); g.querySelector("circle")!.setAttribute("cx", String(cx)); g.querySelector("circle")!.setAttribute("cy", String(cy));
      tt.hidden = false; tt.innerHTML = `<b>${esc(i === 29 ? t("time.now") : t("time.day", { n: 29 - i }))}</b><span>${num(HISTORY[i], 1)} GB</span>`;
    } else if (el) {
      const n = findNode(storage.tree(), (el.dataset.leaf || el.dataset.node)!); if (!n) return;
      tt.hidden = false; tt.innerHTML = `<b>${esc(n.name)}</b><span class="mono">${esc(n.id)}</span><span>${esc(gb(n.size))} · ${esc(pct(n.size, n.parent?.size ?? n.size))} ${esc(t("st.ofParent"))} · ${esc(pct(n.size, DISK.C.capacityMB))} ${esc(t("st.ofDisk"))}</span>${n.kind ? `<span>${esc(t(`st.k.${n.kind}`))}</span>` : ""}`;
    } else { tt.hidden = true; ($(".hist__hover", view) as Element | null)?.setAttribute("hidden", ""); return; }
    const wrap = tt.parentElement!.getBoundingClientRect(); const tw = tt.offsetWidth;
    tt.style.left = `${Math.min(wrap.width - tw - 8, e.clientX - wrap.left + 14)}px`; tt.style.top = `${e.clientY - wrap.top + 14}px`;
  };

  const zoomTo = (id: string) => { const n = findNode(storage.tree(), id); if (n?.children) go(v === "files" || v === "tree" ? v : v, id); };
  const onClick = async (e: Event) => {
    const el = e.target as HTMLElement;
    const d = el.closest("[data-drive]") as HTMLElement | null; if (d) { drive = d.dataset.drive as "C" | "D"; shell(); ($(`[data-drive="${drive}"]`, view) as HTMLElement).focus(); return; }
    if (el.closest("[data-up]")) { const p = cur().parent; if (p) go(v, p.id); return; }
    const c = el.closest("[data-cat]") as HTMLElement | null; if (c) { f.cat = c.dataset.cat as Cat | ""; renderMain(); ($(`[data-cat="${f.cat}"]`, view) as HTMLElement | null)?.focus(); return; }
    const node = el.closest("[data-node]") as HTMLElement | null; if (node && (v === "map" || v === "rings")) { zoomTo(node.dataset.node!); return; }
    const leaf = el.closest("[data-leaf]") as HTMLElement | null; if (leaf && (v === "map" || v === "rings")) { const id = leaf.dataset.leaf!; const n = findNode(storage.tree(), id); if (n?.kind === "system") return; picked.has(id) ? picked.delete(id) : picked.add(id); renderMain(); toast(t("st.sel", { n: picked.size, size: gb([...picked].reduce((a, x) => a + (findNode(storage.tree(), x)?.size ?? 0), 0)) })); return; }
    const tg = el.closest("[data-tog]") as HTMLElement | null; if (tg) { const id = tg.dataset.tog!; open.has(id) ? open.delete(id) : open.add(id); renderMain(); ($(`[data-tog="${CSS.escape(id)}"]`, view) as HTMLElement | null)?.focus(); return; }
    const fs = el.closest("[data-fsort]") as HTMLElement | null; if (fs) { sortBy = fs.dataset.fsort as typeof sortBy; renderMain(); ($(`[data-fsort="${sortBy}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (el.closest("[data-unpick]")) { picked.clear(); renderMain(); return; }
    if (el.closest("[data-clean-picked]")) { await previewAndClean([...picked].map((id) => findNode(storage.tree(), id)!).filter(Boolean), t("st.selection")); return; }
    if (el.closest("[data-clean-run]")) { await previewAndClean([...cleanSel].flatMap((id) => catNodes(id)), t("st.v.clean")); return; }
    if (el.closest("[data-reset-demo]")) { storage.reset(); picked.clear(); toast(t("st.resetDone")); return; }
    if (el.closest("[data-demo-retry]")) { load = "available"; shell(); return; }
  };
  const onKey = (e: KeyboardEvent) => {
    const el = e.target as HTMLElement;
    if ((e.key === "Enter" || e.key === " ") && el.matches("[data-node][role=button],[data-up][role=button]")) { e.preventDefault(); el.dispatchEvent(new MouseEvent("click", { bubbles: true })); return; }
    if (e.key === "Backspace" && !el.matches("input,select,textarea") && cur().parent) { e.preventDefault(); go(v, cur().parent!.id); return; }
    const g = el.closest('[role="radiogroup"]'); if (g && view.contains(g) && (e.key === "ArrowRight" || e.key === "ArrowLeft")) { e.preventDefault(); const bs = $$<HTMLButtonElement>("button", g); const i = bs.indexOf(el as HTMLButtonElement); bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length].click(); }
  };
  const onChange = (e: Event) => {
    const s = e.target as HTMLInputElement;
    if (s.id === "smin") { f.min = +s.value; renderMain(); ($("#smin", view) as HTMLElement).focus(); }
    else if (s.dataset.pick) { s.checked ? picked.add(s.dataset.pick) : picked.delete(s.dataset.pick); renderMain(); ($(`[data-pick="${CSS.escape(s.dataset.pick)}"]`, view) as HTMLElement | null)?.focus(); }
    else if (s.dataset.cc) { s.checked ? cleanSel.add(s.dataset.cc as CleanId) : cleanSel.delete(s.dataset.cc as CleanId); renderMain(); ($(`[data-cc="${s.dataset.cc}"]`, view) as HTMLElement | null)?.focus(); }
    else if (s.matches("[data-demo-state]")) { load = asLoadState(s.value); renderMain(); }
  };
  const onInput = (e: Event) => { const i = e.target as HTMLInputElement; if (i.id === "sq") { f.q = i.value; const pos = i.selectionStart; renderMain(); const n = $("#sq", view) as HTMLInputElement; n.focus(); n.setSelectionRange(pos, pos); } };
  view.addEventListener("click", onClick); view.addEventListener("keydown", onKey); view.addEventListener("change", onChange); view.addEventListener("input", onInput); view.addEventListener("pointermove", tip);
  shell();
  const offS = storage.subscribe(() => shell());
  const offL = store.subscribe((_s, ch) => { if (ch.includes("lang")) shell(); });
  return {
    update(r: Route) {
      const nv = (VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "map";
      focusId = r.params.sel || "C:"; // router already decoded the segment if (!findNode(storage.tree(), focusId)) focusId = "C:";
      const changedView = nv !== v; v = nv; if (changedView) shell(); else renderMain();
      $$(".in-tab", view).forEach((a) => (a.getAttribute("href")!.startsWith(`#/storage/${v}`) ? a.setAttribute("aria-current", "page") : a.removeAttribute("aria-current")));
    },
    destroy() { view.removeEventListener("click", onClick); view.removeEventListener("keydown", onKey); view.removeEventListener("change", onChange); view.removeEventListener("input", onInput); view.removeEventListener("pointermove", tip); offS(); offL(); },
  };
}
