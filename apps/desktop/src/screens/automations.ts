// Automations — Automation Studio. A node canvas (HTML nodes over an SVG edge layer, one transform),
import { kv } from "../platform/kv";
// not a dashboard. Every edit is undoable; validation explains why a flow cannot run; dry-run and
// simulated runs only walk the graph and change demo state. Nothing on this computer is executed.
import "../core/i18n-au";
import "../styles/automations.css";
import { store } from "../core/store";
import { t, lang } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { num, sanitizeAutomationDefs } from "../core/safe";
import { router, type Route } from "../core/router";
import { reduced } from "../core/motion";
import { live } from "../core/live";
import * as focus from "../core/focus";
import { toast } from "../components/ui";
import { pageHead, tl, confirmDialog, viewTabs } from "../components/intel";
import {
  CATALOG, TEMPLATES, spec, validate, blocking, canConnect, order, outcome, fromTemplate, newNodeId, maxRisk, RISK_ORDER,
  type AutomationDefinition, type AutomationNode, type AutomationRun, type Issue, type NodeKind, type Risk, type RunStep,
} from "../data/automations";

const VIEWS = ["editor", "list", "runs"] as const; type View = (typeof VIEWS)[number];
const NW = 208, NH = 70; // node size (world units)
const RISK_ICON: Record<Risk, string> = { read: "eye", low: "ok", confirm: "warning", privileged: "permission" };
const SAVE_KEY = "s-automations-v1";

// ── module state (survives screen changes; saved definitions survive reloads) ──
let defs: AutomationDefinition[] = [];
let runs: AutomationRun[] = [];
function loadDefs() {
  if (defs.length) return;
  try {
    const raw = JSON.parse(kv.get(SAVE_KEY) || "null");
    // stored data is untrusted: strict ids, known specs, clipped strings (core/safe.ts)
    defs = sanitizeAutomationDefs(raw, CATALOG.map((c) => c.id), TEMPLATES.map((tp) => tp.id));
  } catch { defs = []; }
  if (!defs.length) defs = TEMPLATES.map((tp) => fromTemplate(tp.id, lang()));
  if (!runs.length) { // two seeded demo runs so the history is not empty
    const d = defs.find((x) => x.template === "dev-startup") ?? defs[0];
    const mk = (ago: number, status: AutomationRun["status"]): AutomationRun => { const ord = order(d); const st: RunStep[] = ord.map((id) => { const o = outcome(d.nodes.find((n) => n.id === id)!, false); return { node: id, status: o.status, msg: o.msg, ms: 420 }; }); return { id: `r${ago}`, automationId: d.id, name: d.name, mode: "sim", start: Date.now() - ago, end: Date.now() - ago + st.length * 420, status, steps: st }; };
    runs = [mk(26 * 3600e3, "succeeded"), mk(50 * 3600e3, "succeeded")];
  }
}
const persist = () => { try { kv.set(SAVE_KEY, JSON.stringify(defs)); } catch { /* ignore */ } };
const clone = <T,>(x: T): T => JSON.parse(JSON.stringify(x));

export function mountAutomations(view: HTMLElement, route: Route) {
  loadDefs();
  let v: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "editor";
  let curId = defs.some((d) => d.id === route.params.sel) ? route.params.sel : defs[0].id;
  let work = clone(defs.find((d) => d.id === curId)!); // working copy; "Save" commits
  let past: string[] = [], future: string[] = []; let dirty = false;
  let sel: { node?: string; edge?: string } = {};
  let k = 1, px = 40, py = 30; // canvas transform
  let runTimer = 0; let activeRun: AutomationRun | null = null;
  let libQ = ""; let showMini = true;

  const snapshot = () => JSON.stringify(work);
  function commit(mut: () => void) { past.push(snapshot()); if (past.length > 60) past.shift(); future = []; mut(); dirty = true; work.updated = Date.now(); }
  function undo() { if (!past.length) return; future.push(snapshot()); work = JSON.parse(past.pop()!); dirty = true; sel = {}; full(); }
  function redo() { if (!future.length) return; past.push(snapshot()); work = JSON.parse(future.pop()!); dirty = true; sel = {}; full(); }
  const issues = () => validate(work);
  const node = (id?: string) => work.nodes.find((n) => n.id === id);
  const nodeIssues = (id: string, is: Issue[]) => is.filter((i) => i.node === id || (i.edge && work.edges.find((e) => e.id === i.edge)?.to === id));
  const runOf = (id: string) => activeRun?.steps.find((s) => s.node === id);

  // ── shell ──
  function shell() {
    view.innerHTML = `<div class="au" data-view="${esc(v)}">
      ${pageHead(t("au.title"), t("au.sub"), "", t("au.kicker"))}
      ${viewTabs("automations", [...VIEWS], v, t("au.views"), "au.v")}
      <div class="au__body" id="au-body"></div></div>`;
    full();
  }
  function full() {
    const body = $("#au-body", view)!;
    if (v === "runs") { body.innerHTML = runsView(); return; }
    body.innerHTML = `<aside class="au__side" aria-label="${esc(t("au.side"))}">${flowList()}${library()}</aside>
      <section class="au__main" aria-label="${esc(work.name)}">${v === "editor" ? canvas() : listView()}</section>
      <aside class="au__panel" id="au-panel" aria-live="polite">${panel()}</aside>`;
    if (v === "editor") { drawEdges(); applyTransform(); drawMini(); }
  }

  function flowList() {
    return `<div class="au-flows"><p class="overline">${esc(t("au.flows"))}</p><ul role="list">${defs.map((d) => {
      const r = maxRisk(d); const iss = blocking(validate(d)).length;
      return `<li><button type="button" class="au-flow" data-flow="${esc(d.id)}" ${d.id === curId ? 'aria-current="true"' : ""}><b>${esc(d.name)}${d.id === curId && dirty ? ` <span class="au-dirty" title="${esc(t("au.unsaved"))}">●<span class="sr-only">${esc(t("au.unsaved"))}</span></span>` : ""}</b>
        <span>${esc(t("au.nNodes", { n: d.nodes.length }))} · ${riskTag(r, true)}${iss ? ` · <span class="au-bad">${esc(t("au.nIssues", { n: iss }))}</span>` : ""}${d.enabled ? "" : ` · ${esc(t("au.disabled"))}`}</span></button></li>`;
    }).join("")}</ul>
      <div class="au-flows__acts"><button type="button" class="btn btn--sm" data-act="new"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg>${esc(t("au.new"))}</button>
      <label class="field au-tpl"><span class="sr-only">${esc(t("au.fromTpl"))}</span><select data-tpl aria-label="${esc(t("au.fromTpl"))}"><option value="">${esc(t("au.fromTpl"))}…</option>${TEMPLATES.map((tp) => `<option value="${esc(tp.id)}">${esc(tl(tp.name))}</option>`).join("")}</select></label></div></div>`;
  }
  function library() {
    const q = libQ.trim().toLocaleLowerCase(lang() === "tr" ? "tr-TR" : "en-GB");
    const groups: NodeKind[] = ["trigger", "condition", "action"];
    return `<div class="au-lib"><p class="overline" id="au-lib-h">${esc(t("au.library"))}</p>
      <label class="field"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><input id="au-libq" type="search" value="${esc(libQ)}" placeholder="${esc(t("au.libSearch"))}" aria-label="${esc(t("au.libSearch"))}"></label>
      ${groups.map((g) => { const items = CATALOG.filter((c) => c.kind === g && (!q || tl(c.label).toLocaleLowerCase().includes(q))); return items.length ? `<p class="au-lib__g">${esc(t(`au.kind.${g}`))}</p><ul role="list">${items.map((c) => `<li><button type="button" class="au-libitem" data-add="${esc(c.id)}" draggable="true" data-tip="${esc(tl(c.desc))}"><svg class="i" aria-hidden="true"><use href="#i-${c.icon}"/></svg><span>${esc(tl(c.label))}</span>${riskTag(c.risk, true)}</button></li>`).join("")}</ul>` : ""; }).join("")}
      <p class="au-hint">${esc(t("au.libHint"))}</p></div>`;
  }
  const riskTag = (r: Risk, compact = false) => `<span class="au-risk au-risk--${esc(r)}" ${compact ? `data-tip="${esc(t(`au.risk.${r}.d`))}"` : ""}><svg class="i" aria-hidden="true"><use href="#i-${RISK_ICON[r]}"/></svg>${esc(t(`au.risk.${r}`))}</span>`;

  // ── canvas ──
  function canvas() {
    const is = issues();
    return `<div class="au-canvas" id="au-canvas" role="application" aria-label="${esc(t("au.canvasLabel", { n: work.nodes.length, e: work.edges.length }))}" aria-describedby="au-kbd">
      <div class="au-world" id="au-world"><svg class="au-edges" id="au-edges" aria-hidden="true"></svg>${work.nodes.map((n) => nodeHtml(n, is)).join("")}</div>
      <p class="sr-only" id="au-kbd">${esc(t("au.kbd"))}</p>
      <div class="au-tools" role="toolbar" aria-label="${esc(t("au.tools"))}">
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-act="undo" aria-label="${esc(t("au.undo"))}" data-tip="${esc(t("au.undo"))}" data-kbd="Ctrl Z" ${past.length ? "" : "disabled"}><svg class="i" aria-hidden="true"><use href="#i-undo"/></svg></button>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-act="redo" aria-label="${esc(t("au.redo"))}" data-tip="${esc(t("au.redo"))}" data-kbd="Ctrl Y" ${future.length ? "" : "disabled"}><svg class="i" aria-hidden="true"><use href="#i-redo"/></svg></button>
        <span class="au-tools__sep" aria-hidden="true"></span>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-act="zout" aria-label="${esc(t("au.zoomOut"))}"><svg class="i" aria-hidden="true"><use href="#i-minus"/></svg></button>
        <span class="au-zoom num" id="au-zoom">${Math.round(k * 100)}%</span>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-act="zin" aria-label="${esc(t("au.zoomIn"))}"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg></button>
        <button type="button" class="btn btn--ghost btn--sm" data-act="fit">${esc(t("au.fit"))}</button>
        <button type="button" class="btn btn--ghost btn--sm" data-act="mini" aria-pressed="${showMini}">${esc(t("au.minimap"))}</button></div>
      <svg class="au-mini" id="au-mini" viewBox="0 0 180 110" ${showMini ? "" : "hidden"} role="img" aria-label="${esc(t("au.minimap"))}"></svg>
      ${work.nodes.length ? "" : `<div class="au-empty"><svg class="i" aria-hidden="true"><use href="#i-automations"/></svg><p>${esc(t("au.emptyCanvas"))}</p></div>`}
    </div>`;
  }
  function nodeHtml(n: AutomationNode, is: Issue[]) {
    const s = spec(n.spec); const bad = nodeIssues(n.id, is).filter((i) => i.severity === "error"); const st = runOf(n.id);
    const summary = s.params.map((p) => { const v = n.params[p.key]; const o = p.options?.find((x) => x.v === v); return o ? tl(o.l) : String(v ?? ""); }).filter(Boolean).join(" · ");
    return `<div class="au-node au-node--${esc(s.kind)}${sel.node === n.id ? " is-sel" : ""}${bad.length ? " is-bad" : ""}" data-node="${esc(n.id)}" data-risk="${esc(s.risk)}" ${st ? `data-run="${esc(st.status)}"` : ""} style="transform:translate(${num(n.x)}px,${num(n.y)}px)" tabindex="0"
      aria-label="${esc(`${t(`au.kind.${s.kind}`)}: ${tl(s.label)}. ${t(`au.risk.${s.risk}`)}.${summary ? " " + summary + "." : ""}${bad.length ? " " + t("au.nIssues", { n: bad.length }) + "." : ""}${st ? " " + t(`au.step.${st.status}`) : ""}`)}">
      ${s.kind !== "trigger" ? `<span class="au-port au-port--in" data-in="${esc(n.id)}" aria-hidden="true"></span>` : ""}
      <div class="au-node__top"><svg class="i" aria-hidden="true"><use href="#i-${s.icon}"/></svg><span class="au-node__k">${esc(t(`au.kind.${s.kind}`))}</span>${s.risk !== "read" ? `<span class="au-node__risk" title="${esc(t(`au.risk.${s.risk}`))}"><svg class="i" aria-hidden="true"><use href="#i-${RISK_ICON[s.risk]}"/></svg></span>` : ""}${bad.length ? `<span class="au-node__bad" title="${esc(t("au.nIssues", { n: bad.length }))}"><svg class="i" aria-hidden="true"><use href="#i-error"/></svg></span>` : ""}${st ? `<span class="au-node__st au-node__st--${esc(st.status)}">${esc(t(`au.step.${st.status}`))}</span>` : ""}</div>
      <b class="au-node__t">${esc(tl(s.label))}</b><span class="au-node__s">${esc(summary || t(`au.risk.${s.risk}`))}</span>
      <span class="au-port au-port--out" data-out="${esc(n.id)}" aria-hidden="true"></span></div>`;
  }
  const portOut = (n: AutomationNode) => ({ x: n.x + NW, y: n.y + NH / 2 }), portIn = (n: AutomationNode) => ({ x: n.x, y: n.y + NH / 2 });
  const curve = (a: { x: number; y: number }, b: { x: number; y: number }) => { const ax = num(a.x), ay = num(a.y), bx = num(b.x), by = num(b.y); const dx = Math.max(40, Math.abs(bx - ax) * 0.5); return `M${ax} ${ay}C${ax + dx} ${ay} ${bx - dx} ${by} ${bx} ${by}`; };
  function drawEdges(temp?: { a: { x: number; y: number }; b: { x: number; y: number } }) {
    const svg = $("#au-edges", view); if (!svg) return; const is = issues();
    svg.innerHTML = `<defs><marker id="au-arrow" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L8 4L0 8Z" fill="context-stroke"/></marker></defs>` +
      work.edges.map((e) => { const a = node(e.from), b = node(e.to); if (!a || !b) return ""; const bad = is.some((i) => i.edge === e.id || (i.code === "cycle" && i.node === e.from && is.some((j) => j.code === "cycle" && j.node === e.to))); const st = runOf(e.from);
        return `<g class="au-edge${sel.edge === e.id ? " is-sel" : ""}${bad ? " is-bad" : ""}${st && (st.status === "ok") && runOf(e.to) ? " is-run" : ""}" data-edge="${esc(e.id)}"><path class="au-edge__hit" d="${curve(portOut(a), portIn(b))}"/><path class="au-edge__line" d="${curve(portOut(a), portIn(b))}" marker-end="url(#au-arrow)"/></g>`; }).join("") +
      (temp ? `<path class="au-edge__temp" d="${curve(temp.a, temp.b)}"/>` : "");
  }
  function applyTransform() {
    const w = $("#au-world", view); if (w) w.style.transform = `translate(${px}px,${py}px) scale(${k})`;
    const z = $("#au-zoom", view); if (z) z.textContent = `${Math.round(k * 100)}%`; drawMini();
  }
  function bounds() {
    if (!work.nodes.length) return { x0: 0, y0: 0, x1: 800, y1: 400 };
    return { x0: Math.min(...work.nodes.map((n) => n.x)) - 40, y0: Math.min(...work.nodes.map((n) => n.y)) - 40, x1: Math.max(...work.nodes.map((n) => n.x + NW)) + 40, y1: Math.max(...work.nodes.map((n) => n.y + NH)) + 40 };
  }
  function drawMini() {
    const m = $("#au-mini", view); const c = $("#au-canvas", view); if (!m || !c || m.hidden) return;
    const r = c.getBoundingClientRect(); const vb = { x0: -px / k, y0: -py / k, x1: (r.width - px) / k, y1: (r.height - py) / k }; const b = bounds();
    const X0 = Math.min(b.x0, vb.x0), Y0 = Math.min(b.y0, vb.y0), X1 = Math.max(b.x1, vb.x1), Y1 = Math.max(b.y1, vb.y1);
    const s = Math.min(172 / (X1 - X0), 102 / (Y1 - Y0)); const ox = 4 - X0 * s, oy = 4 - Y0 * s;
    m.innerHTML = work.edges.map((e) => { const a = node(e.from), bb = node(e.to); return a && bb ? `<line x1="${(a.x + NW) * s + ox}" y1="${(a.y + NH / 2) * s + oy}" x2="${bb.x * s + ox}" y2="${(bb.y + NH / 2) * s + oy}"/>` : ""; }).join("") +
      work.nodes.map((n) => `<rect class="k-${spec(n.spec).kind}${sel.node === n.id ? " is-sel" : ""}" x="${n.x * s + ox}" y="${n.y * s + oy}" width="${NW * s}" height="${NH * s}" rx="2"/>`).join("") +
      `<rect class="vp" x="${vb.x0 * s + ox}" y="${vb.y0 * s + oy}" width="${(vb.x1 - vb.x0) * s}" height="${(vb.y1 - vb.y0) * s}"/>`;
    m.dataset.s = String(s); m.dataset.ox = String(ox); m.dataset.oy = String(oy);
  }
  function fit() {
    const c = $("#au-canvas", view); if (!c) return; const r = c.getBoundingClientRect(); const b = bounds();
    k = Math.max(0.4, Math.min(1.2, Math.min(r.width / (b.x1 - b.x0), (r.height - 60) / (b.y1 - b.y0))));
    px = (r.width - (b.x1 - b.x0) * k) / 2 - b.x0 * k; py = (r.height - 50 - (b.y1 - b.y0) * k) / 2 - b.y0 * k; applyTransform();
  }
  function zoomAt(f: number, cx?: number, cy?: number) {
    const c = $("#au-canvas", view)!; const r = c.getBoundingClientRect(); const sx = cx ?? r.width / 2, sy = cy ?? r.height / 2;
    const nk = Math.min(2, Math.max(0.35, k * f)); px = sx - ((sx - px) * nk) / k; py = sy - ((sy - py) * nk) / k; k = nk; applyTransform();
  }

  // ── list view (keyboard / screen-reader alternative of the canvas) ──
  function listView() {
    const ord = order(work); const rest = work.nodes.filter((n) => !ord.includes(n.id)); const is = issues();
    const row = (n: AutomationNode, i: number | null) => { const s = spec(n.spec); const ins = work.edges.filter((e) => e.to === n.id).map((e) => tl(spec(node(e.from)!.spec).label)); const bad = nodeIssues(n.id, is);
      return `<tr ${sel.node === n.id ? 'class="is-sel"' : ""}><td class="num">${i == null ? "—" : i + 1}</td><td><button type="button" class="linkbtn" data-pick="${esc(n.id)}">${esc(tl(s.label))}</button><br><span class="muted">${esc(t(`au.kind.${s.kind}`))}</span></td><td>${riskTag(s.risk)}</td><td>${esc(ins.join(", ") || "—")}</td><td>${bad.length ? bad.map((b) => `<span class="au-bad">${esc(t(`au.issue.${b.code}`))}</span>`).join("<br>") : `<span class="muted">${esc(t("au.ok"))}</span>`}</td></tr>`; };
    return `<div class="au-list"><p class="tblview__sum">${esc(t("au.listSum"))}</p><div class="tblwrap"><table class="dtable"><caption class="sr-only">${esc(work.name)}</caption>
      <thead><tr><th class="num">#</th><th>${esc(t("au.col.node"))}</th><th>${esc(t("au.col.risk"))}</th><th>${esc(t("au.col.from"))}</th><th>${esc(t("au.col.check"))}</th></tr></thead>
      <tbody>${ord.map((id, i) => row(node(id)!, i)).join("")}${rest.map((n) => row(n, null)).join("")}</tbody></table></div></div>`;
  }

  // ── right panel: node properties OR flow properties + validation + runs ──
  function panel() {
    const is = issues(); const n = node(sel.node);
    if (n) {
      const s = spec(n.spec); const outs = work.edges.filter((e) => e.from === n.id), ins = work.edges.filter((e) => e.to === n.id);
      const targets = work.nodes.filter((x) => x.id !== n.id && !canConnect(work, n.id, x.id));
      return `<div class="au-p"><p class="overline">${esc(t(`au.kind.${s.kind}`))}</p><h2>${esc(tl(s.label))}</h2><p class="muted">${esc(tl(s.desc))}</p>${riskTag(s.risk)}<p class="au-p__rd">${esc(t(`au.risk.${s.risk}.d`))}</p>
        ${s.params.length ? `<div class="au-params">${s.params.map((p) => { const id = `pp-${p.key}`; const v = n.params[p.key] ?? "";
          const input = p.type === "select" ? `<select id="${esc(id)}" data-param="${p.key}">${p.options!.map((o) => `<option value="${esc(o.v)}" ${o.v === v ? "selected" : ""}>${esc(tl(o.l))}</option>`).join("")}</select>`
            : `<input id="${esc(id)}" data-param="${p.key}" type="${p.type === "number" ? "number" : p.type === "time" ? "time" : "text"}" value="${esc(v)}" ${p.min != null ? `min="${p.min}"` : ""} ${p.max != null ? `max="${p.max}"` : ""} maxlength="80">`;
          return `<label for="${esc(id)}">${esc(tl(p.label))}</label><div class="field">${input}</div>`; }).join("")}</div>` : ""}
        <h3 class="h-sec">${esc(t("au.connections"))}</h3>
        <ul class="au-conns" role="list">${[...ins.map((e) => [e, "in"] as const), ...outs.map((e) => [e, "out"] as const)].map(([e, d]) => `<li><span>${d === "in" ? "←" : "→"} ${esc(tl(spec(node(d === "in" ? e.from : e.to)!.spec).label))}</span><button type="button" class="btn btn--ghost btn--sm" data-unlink="${esc(e.id)}">${esc(t("au.unlink"))}</button></li>`).join("") || `<li class="muted">${esc(t("au.noConns"))}</li>`}</ul>
        <label class="field au-connect"><span class="sr-only">${esc(t("au.connectTo"))}</span><select data-connect aria-label="${esc(t("au.connectTo"))}"><option value="">${esc(t("au.connectTo"))}…</option>${targets.map((x) => `<option value="${esc(x.id)}">${esc(tl(spec(x.spec).label))}</option>`).join("")}</select></label>
        ${nodeIssues(n.id, is).map((i) => `<p class="au-issue au-issue--${esc(i.severity)}"><svg class="i" aria-hidden="true"><use href="#i-${i.severity === "error" ? "error" : "warning"}"/></svg>${esc(t(`au.issue.${i.code}`))}</p>`).join("")}
        <div class="au-p__acts"><button type="button" class="btn btn--sm" data-act="dupnode">${esc(t("au.duplicate"))}</button><button type="button" class="btn btn--sm" data-act="delnode"><svg class="i" aria-hidden="true"><use href="#i-trash"/></svg>${esc(t("au.delete"))}</button><button type="button" class="btn btn--ghost btn--sm" data-act="desel">${esc(t("au.done"))}</button></div></div>`;
    }
    if (sel.edge) {
      const e = work.edges.find((x) => x.id === sel.edge); if (e) return `<div class="au-p"><p class="overline">${esc(t("au.edge"))}</p><h2>${esc(tl(spec(node(e.from)!.spec).label))} → ${esc(tl(spec(node(e.to)!.spec).label))}</h2><div class="au-p__acts"><button type="button" class="btn btn--sm" data-unlink="${esc(e.id)}"><svg class="i" aria-hidden="true"><use href="#i-trash"/></svg>${esc(t("au.unlink"))}</button><button type="button" class="btn btn--ghost btn--sm" data-act="desel">${esc(t("au.done"))}</button></div></div>`;
    }
    const errs = blocking(is); const warns = is.filter((i) => i.severity === "warning"); const r = maxRisk(work);
    const lastRuns = runs.filter((x) => x.automationId === work.id).slice(-3).reverse();
    return `<div class="au-p">
      <label class="au-name"><span class="overline">${esc(t("au.name"))}</span><input id="au-name" value="${esc(work.name)}" maxlength="60"></label>
      <label class="au-desc"><span class="sr-only">${esc(t("au.desc"))}</span><textarea id="au-desc" rows="2" maxlength="200" aria-label="${esc(t("au.desc"))}">${esc(work.desc)}</textarea></label>
      <div class="au-p__row"><label class="chk"><input type="checkbox" id="au-enabled" ${work.enabled ? "checked" : ""}>${esc(t("au.enabled"))}</label>${riskTag(r)}</div>
      <div class="au-p__acts"><button type="button" class="btn btn--sm" data-act="save" ${dirty ? "" : "disabled"}>${esc(t(dirty ? "au.save" : "au.saved"))}</button><button type="button" class="btn btn--sm" data-act="copy">${esc(t("au.copy"))}</button><button type="button" class="btn btn--ghost btn--sm" data-act="delflow">${esc(t("au.deleteFlow"))}</button></div>
      <h3 class="h-sec">${esc(t("au.validation"))}</h3>
      ${errs.length || warns.length ? `<ul class="au-issues" role="list">${[...errs, ...warns].map((i) => `<li class="au-issue au-issue--${esc(i.severity)}"><svg class="i" aria-hidden="true"><use href="#i-${i.severity === "error" ? "error" : "warning"}"/></svg><span>${esc(t(`au.issue.${i.code}`))}${i.node ? ` — <button type="button" class="linkbtn" data-pick="${esc(i.node)}">${esc(tl(spec(node(i.node)!.spec).label))}</button>` : ""}</span></li>`).join("")}</ul>` : `<p class="au-issue au-issue--ok"><svg class="i" aria-hidden="true"><use href="#i-ok"/></svg>${esc(t("au.valid"))}</p>`}
      <div class="au-run"><button type="button" class="btn btn--sm" data-act="dry" ${errs.length || activeRun?.status === "running" ? "disabled" : ""}>${esc(t("au.dry"))}</button>
        ${activeRun?.status === "running" ? `<button type="button" class="btn btn--sm btn--primary" data-act="stop"><svg class="i" aria-hidden="true"><use href="#i-pause"/></svg>${esc(t("au.stop"))}</button>` : `<button type="button" class="btn btn--sm btn--primary" data-act="run" ${errs.length ? `disabled aria-describedby="au-why"` : ""}><svg class="i" aria-hidden="true"><use href="#i-play"/></svg>${esc(t("au.run"))}</button>`}</div>
      ${errs.length ? `<p class="au-why" id="au-why">${esc(t("au.why", { n: errs.length }))}</p>` : `<p class="au-why">${esc(t("au.simNote"))}</p>`}
      ${activeRun ? runReport(activeRun) : ""}
      <h3 class="h-sec">${esc(t("au.history"))}</h3>
      ${lastRuns.length ? `<ul class="au-hist" role="list">${lastRuns.map((x) => `<li><span class="au-rs au-rs--${esc(x.status)}">${esc(t(`au.rs.${x.status}`))}</span><span>${esc(t(`au.mode.${x.mode}`))} · ${esc(new Date(x.start).toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }))}</span></li>`).join("")}</ul><a class="linkbtn" href="#/automations/runs/${esc(work.id)}">${esc(t("au.allRuns"))}</a>` : `<p class="muted">${esc(t("au.noRuns"))}</p>`}
    </div>`;
  }
  function runReport(r: AutomationRun) {
    const done = r.steps.filter((s) => s.status !== "pending" && s.status !== "running").length;
    return `<section class="au-report" aria-label="${esc(t("au.report"))}"><p class="overline">${esc(t(`au.mode.${r.mode}`))} · <span class="au-rs au-rs--${esc(r.status)}">${esc(t(`au.rs.${r.status}`))}</span> · ${done}/${r.steps.length}</p>
      <ol>${r.steps.map((s) => { const n = node(s.node); return `<li class="au-step au-step--${esc(s.status)}"><span class="au-step__st">${esc(t(`au.step.${s.status}`))}</span><b>${esc(n ? tl(spec(n.spec).label) : s.node)}</b><span>${esc(tl(s.msg))}</span></li>`; }).join("")}</ol></section>`;
  }
  function runsView() {
    const list = [...runs].reverse(); const focusId = route.params.sel;
    if (!list.length) return `<div class="lstate" role="status"><svg class="i" aria-hidden="true"><use href="#i-info"/></svg><h3>${esc(t("au.noRuns"))}</h3><p>${esc(t("au.simNote"))}</p></div>`;
    return `<div class="au-runs">${list.map((r) => `<details class="au-runcard" ${r.automationId === focusId || r === list[0] ? "open" : ""}><summary><span class="au-rs au-rs--${esc(r.status)}">${esc(t(`au.rs.${r.status}`))}</span><b>${esc(r.name)}</b><span class="muted">${esc(t(`au.mode.${r.mode}`))} · ${esc(new Date(r.start).toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { weekday: "short", hour: "2-digit", minute: "2-digit" }))} · ${esc(t("au.nSteps", { n: r.steps.length }))}</span></summary>
      <ol>${r.steps.map((s) => { const d = defs.find((x) => x.id === r.automationId); const n = d?.nodes.find((x) => x.id === s.node); return `<li class="au-step au-step--${esc(s.status)}"><span class="au-step__st">${esc(t(`au.step.${s.status}`))}</span><b>${esc(n ? tl(spec(n.spec).label) : s.node)}</b><span>${esc(tl(s.msg))}</span></li>`; }).join("")}</ol></details>`).join("")}</div>`;
  }

  // ── partial refreshers (no full re-render while dragging) ──
  const refreshPanel = () => { const p = $("#au-panel", view); if (p) p.innerHTML = panel(); };
  const refreshSide = () => { const s = $(".au__side", view); if (s) s.innerHTML = flowList() + library(); };
  function refreshCanvas() {
    if (v !== "editor") { const m = $(".au__main", view); if (m) m.innerHTML = listView(); refreshPanel(); refreshSide(); return; }
    const focusedNode = (document.activeElement as HTMLElement | null)?.dataset?.node;
    const w = $("#au-world", view); if (!w) return full();
    const is = issues(); w.innerHTML = `<svg class="au-edges" id="au-edges" aria-hidden="true"></svg>${work.nodes.map((n) => nodeHtml(n, is)).join("")}`;
    drawEdges(); drawMini(); refreshPanel(); refreshSide();
    $$("[data-act=undo],[data-act=redo]", view).forEach((b) => ((b as HTMLButtonElement).disabled = b.dataset.act === "undo" ? !past.length : !future.length));
    const em = $(".au-empty", view); if (em) em.hidden = work.nodes.length > 0;
    if (focusedNode) ($(`[data-node="${CSS.escape(String(focusedNode))}"]`, view) as HTMLElement | null)?.focus({ preventScroll: true });
  }

  // ── edit operations ──
  function addNode(specId: string, at?: { x: number; y: number }) {
    const s = spec(specId); const c = $("#au-canvas", view); const r = c?.getBoundingClientRect();
    const pos = at ?? (r ? { x: (r.width / 2 - px) / k - NW / 2, y: (r.height / 2 - py) / k - NH / 2 } : { x: 100, y: 100 });
    const n: AutomationNode = { id: newNodeId(), spec: specId, x: Math.round(pos.x / 10) * 10, y: Math.round(pos.y / 10) * 10, params: Object.fromEntries(s.params.map((p) => [p.key, p.def])) };
    // avoid stacking exactly on an existing node
    while (work.nodes.some((m) => Math.abs(m.x - n.x) < 20 && Math.abs(m.y - n.y) < 20)) { n.x += 30; n.y += 30; }
    commit(() => work.nodes.push(n)); sel = { node: n.id }; refreshCanvas();
    toast(t("au.added", { n: tl(s.label) }));
    requestAnimationFrame(() => ($(`[data-node="${CSS.escape(String(n.id))}"]`, view) as HTMLElement | null)?.focus());
  }
  function removeNode(id: string) { const n = node(id); if (!n) return; commit(() => { work.nodes = work.nodes.filter((x) => x.id !== id); work.edges = work.edges.filter((e) => e.from !== id && e.to !== id); }); sel = {}; refreshCanvas(); toast(t("au.removed", { n: tl(spec(n.spec).label) })); }
  function connect(from: string, to: string) {
    const why = canConnect(work, from, to);
    if (why) { toast(t(`au.issue.${why}`)); const el = $(`[data-node="${CSS.escape(String(to))}"]`, view); el?.classList.add("is-deny"); setTimeout(() => el?.classList.remove("is-deny"), 700); return false; }
    commit(() => work.edges.push({ id: `e${from}-${to}-${Date.now() % 1e6}`, from, to })); refreshCanvas(); return true;
  }
  function unlink(eid: string) { commit(() => (work.edges = work.edges.filter((e) => e.id !== eid))); if (sel.edge === eid) sel = {}; refreshCanvas(); }
  function selectFlow(id: string) {
    if (dirty && curId !== id) { const d = defs.find((x) => x.id === curId); if (d) Object.assign(d, clone(work)); persist(); toast(t("au.autosaved")); }
    curId = id; work = clone(defs.find((d) => d.id === id)!); past = []; future = []; dirty = false; sel = {}; activeRun = null;
    router.go(`#/automations/${v}/${id}`, { replace: true });
  }
  function save() { const i = defs.findIndex((d) => d.id === curId); work.updated = Date.now(); defs[i] = clone(work); persist(); dirty = false; refreshPanel(); refreshSide(); toast(t("au.savedToast")); }

  // ── run / dry-run (simulation only) ──
  async function execute(mode: "dry" | "sim") {
    const errs = blocking(issues()); if (errs.length) { toast(t("au.why", { n: errs.length })); return; }
    const ord = order(work);
    const risky = ord.map((id) => node(id)!).filter((n) => spec(n.spec).risk === "confirm");
    if (mode === "sim" && risky.length) {
      const ok = await confirmDialog({ title: t("au.confirmTitle"), confirm: t("au.confirmRun"), detail: t("au.confirmNote"),
        body: `<p>${esc(t("au.confirmBody", { n: risky.length }))}</p><ul class="dlg__files">${risky.map((n) => `<li><b>${esc(tl(spec(n.spec).label))}</b> — ${esc(tl(outcome(n, true).msg))}</li>`).join("")}</ul>` });
      if (!ok) { toast(t("au.cancelled")); return; }
    }
    const steps: RunStep[] = ord.map((id) => ({ node: id, status: "pending", msg: { tr: "—", en: "—" }, ms: 0 }));
    const r: AutomationRun = { id: `r${Date.now()}`, automationId: work.id, name: work.name, mode, start: Date.now(), status: "running", steps };
    activeRun = r; runs.push(r);
    const dead = new Set<string>(); // nodes whose branch stopped (skipped / failed)
    const finish = (status: AutomationRun["status"]) => {
      r.status = status; r.end = Date.now(); clearTimeout(runTimer); runTimer = 0;
      if (mode === "sim") { live.setRun({ id: r.id, name: r.name, step: r.steps.length, total: r.steps.length, status }); live.log({ kind: "automation", start: r.start, end: r.end, title: { tr: `Otomasyon: ${r.name}`, en: `Automation: ${r.name}` }, detail: { tr: `${t("au.rs." + status)} · ${r.steps.length} adım (simülasyon)`, en: `${status} · ${r.steps.length} steps (simulated)` }, ref: `#/automations/runs/${r.automationId}` }); setTimeout(() => { if (live.run()?.id === r.id) live.setRun(null); }, 6000); }
      refreshCanvas(); toast(t(`au.done.${status}`, { n: r.name }));
    };
    const stepAt = (i: number) => {
      if (r.status !== "running") return;
      if (i >= steps.length) return finish(steps.some((s) => s.status === "failed") ? "failed" : "succeeded");
      const st = steps[i]; const n = node(st.node)!;
      const ins = work.edges.filter((e) => e.to === n.id);
      if (ins.length && ins.every((e) => dead.has(e.from))) { st.status = "skipped"; st.msg = { tr: "Önceki dal durdu", en: "Upstream branch stopped" }; dead.add(n.id); }
      else { const o = outcome(n, mode === "dry"); st.status = o.status; st.msg = o.msg; if (o.status === "skipped" || o.status === "failed") dead.add(n.id); if (o.status === "blocked") { refreshCanvas(); return finish("blocked"); }
        if (mode === "sim" && o.status === "ok") sideEffect(n); }
      st.ms = mode === "dry" ? 0 : 420;
      if (mode === "sim") live.setRun({ id: r.id, name: r.name, step: i + 1, total: steps.length, status: "running" });
      if (mode === "dry") { stepAt(i + 1); return; }
      if (steps[i + 1]) steps[i + 1].status = "running";
      refreshCanvas(); runTimer = window.setTimeout(() => stepAt(i + 1), reduced() ? 250 : 420);
    };
    if (mode === "dry") { stepAt(0); return; }
    steps[0].status = "running"; refreshCanvas(); runTimer = window.setTimeout(() => stepAt(0), 300);
  }
  function stop() { if (!activeRun || activeRun.status !== "running") return; activeRun.steps.forEach((s) => { if (s.status === "pending" || s.status === "running") { s.status = "stopped"; s.msg = { tr: "Kullanıcı durdurdu", en: "Stopped by you" }; } });
    activeRun.status = "stopped"; activeRun.end = Date.now(); clearTimeout(runTimer); runTimer = 0; live.setRun({ id: activeRun.id, name: activeRun.name, step: 0, total: activeRun.steps.length, status: "stopped" }); setTimeout(() => live.setRun(null), 4000); refreshCanvas(); toast(t("au.stopped")); }
  /** Demo-state side effects of a simulated run (never the OS). */
  function sideEffect(n: AutomationNode) {
    const s = n.spec, p = n.params;
    if (s === "a.workspace" && ["development", "gamedev", "study"].includes(String(p.ws))) store.set({ homeState: p.ws as "development" | "gamedev" | "study" });
    else if (s === "a.focus") { const st = focus.focusState().status; if (st !== "running" && st !== "paused") { if (st !== "idle") focus.reset(); focus.start({ preset: p.preset as focus.Preset, goal: work.name }); } } // never interrupts a running/paused block
    else if (s === "a.notify") { const nf = store.get().prefs.notify; const quiet = nf.quietInFocus && focus.focusState().status === "running"; if (nf.automations && !quiet) toast(`S · ${p.text}`); }
  }

  // ── events ──
  let drag: { id: string; sx: number; sy: number; ox: number; oy: number; moved: boolean; snap: string } | null = null;
  let pan: { sx: number; sy: number; ox: number; oy: number; moved: boolean } | null = null;
  let wire: { from: string } | null = null; let clickWire: string | null = null;
  const toWorld = (cx: number, cy: number) => { const r = $("#au-canvas", view)!.getBoundingClientRect(); return { x: (cx - r.left - px) / k, y: (cy - r.top - py) / k }; };

  const onDown = (e: PointerEvent) => {
    if (v !== "editor" || e.button !== 0) return;
    const tg = e.target as Element; const c = tg.closest("#au-canvas"); if (!c) return;
    const out = tg.closest("[data-out]") as HTMLElement | null;
    if (out) { e.preventDefault(); wire = { from: out.dataset.out! }; return; }
    const inp = tg.closest("[data-in]") as HTMLElement | null;
    if (inp && clickWire) { connect(clickWire, inp.dataset.in!); clickWire = null; return; }
    const nd = tg.closest("[data-node]") as HTMLElement | null;
    if (nd) { const n = node(nd.dataset.node)!; drag = { id: n.id, sx: e.clientX, sy: e.clientY, ox: n.x, oy: n.y, moved: false, snap: snapshot() }; return; }
    if (tg.closest(".au-tools, .au-mini")) return;
    pan = { sx: e.clientX, sy: e.clientY, ox: px, oy: py, moved: false };
  };
  const onMove = (e: PointerEvent) => {
    if (drag) { const dx = (e.clientX - drag.sx) / k, dy = (e.clientY - drag.sy) / k; if (!drag.moved && Math.hypot(dx, dy) < 3) return; drag.moved = true;
      const n = node(drag.id)!; n.x = Math.round((drag.ox + dx) / 10) * 10; n.y = Math.round((drag.oy + dy) / 10) * 10;
      const el = $(`[data-node="${CSS.escape(String(n.id))}"]`, view); if (el) { el.style.transform = `translate(${n.x}px,${n.y}px)`; el.classList.add("is-drag"); } drawEdges(); return; }
    if (wire) { const a = node(wire.from)!; drawEdges({ a: portOut(a), b: toWorld(e.clientX, e.clientY) }); return; }
    if (pan) { const dx = e.clientX - pan.sx, dy = e.clientY - pan.sy; if (Math.hypot(dx, dy) > 3) pan.moved = true; if (pan.moved) { px = pan.ox + dx; py = pan.oy + dy; applyTransform(); $("#au-canvas", view)?.classList.add("is-panning"); } }
  };
  const onUp = (e: PointerEvent) => {
    if (drag) { const d = drag; drag = null; $(`[data-node="${CSS.escape(String(d.id))}"]`, view)?.classList.remove("is-drag");
      if (d.moved) { past.push(d.snap); future = []; dirty = true; drawMini(); refreshSide(); refreshPanel(); $$("[data-act=undo]", view).forEach((b) => ((b as HTMLButtonElement).disabled = false)); }
      else { sel = { node: d.id }; refreshCanvas(); } return; }
    if (wire) { const from = wire.from; wire = null; const over = document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-in],[data-node]") as HTMLElement | null; const to = over?.dataset.in ?? over?.dataset.node;
      if (to && to !== from) connect(from, to); else { drawEdges(); if (!to) { clickWire = from; toast(t("au.pickTarget")); } } return; }
    if (pan) { const moved = pan.moved; pan = null; $("#au-canvas", view)?.classList.remove("is-panning"); drawMini();
      if (!moved) { const eg = (e.target as Element).closest?.("[data-edge]") as Element | null; sel = eg ? { edge: eg.getAttribute("data-edge")! } : {}; clickWire = null; refreshCanvas(); } }
  };
  const onWheel = (e: WheelEvent) => { const c = (e.target as Element).closest("#au-canvas"); if (!c || (e.target as Element).closest(".au-mini")) return; e.preventDefault(); const r = c.getBoundingClientRect(); zoomAt(e.deltaY < 0 ? 1.12 : 1 / 1.12, e.clientX - r.left, e.clientY - r.top); };

  const onClick = (e: MouseEvent) => {
    const tg = e.target as Element;
    const mini = tg.closest("#au-mini") as SVGSVGElement | null;
    if (mini) { const r = mini.getBoundingClientRect(); const s = +mini.dataset.s!; const wx = ((e.clientX - r.left) * (180 / r.width) - +mini.dataset.ox!) / s, wy = ((e.clientY - r.top) * (110 / r.height) - +mini.dataset.oy!) / s; const cr = $("#au-canvas", view)!.getBoundingClientRect(); px = cr.width / 2 - wx * k; py = cr.height / 2 - wy * k; applyTransform(); return; }
    const b = tg.closest("[data-flow],[data-add],[data-act],[data-unlink],[data-pick]") as HTMLElement | null; if (!b) return;
    if (b.dataset.flow) return selectFlow(b.dataset.flow);
    if (b.dataset.add) return addNode(b.dataset.add);
    if (b.dataset.unlink) return unlink(b.dataset.unlink);
    if (b.dataset.pick) { sel = { node: b.dataset.pick }; if (v === "editor") { refreshCanvas(); ($(`[data-node="${CSS.escape(String(b.dataset.pick))}"]`, view) as HTMLElement | null)?.focus(); } else refreshCanvas(); return; }
    const a = b.dataset.act;
    if (a === "undo") undo(); else if (a === "redo") redo();
    else if (a === "zin") zoomAt(1.2); else if (a === "zout") zoomAt(1 / 1.2); else if (a === "fit") fit();
    else if (a === "mini") { showMini = !showMini; const m = $("#au-mini", view); if (m) m.hidden = !showMini; b.setAttribute("aria-pressed", String(showMini)); drawMini(); }
    else if (a === "delnode" && sel.node) removeNode(sel.node);
    else if (a === "dupnode" && sel.node) { const n = node(sel.node)!; const c: AutomationNode = { ...clone(n), id: newNodeId(), x: n.x + 30, y: n.y + 90 }; commit(() => work.nodes.push(c)); sel = { node: c.id }; refreshCanvas(); }
    else if (a === "desel") { const was = sel.node; sel = {}; refreshCanvas(); if (was) ($(`[data-node="${CSS.escape(String(was))}"]`, view) as HTMLElement | null)?.focus(); }
    else if (a === "save") save();
    else if (a === "copy") { const c = clone(work); c.id = `${work.template ?? "flow"}-${Date.now() % 1e6}`; c.name = t("au.copyName", { n: work.name }); c.updated = Date.now(); defs.push(c); persist(); toast(t("au.copied", { n: c.name })); selectFlow(c.id); }
    else if (a === "delflow") { if (defs.length <= 1) { toast(t("au.lastFlow")); return; } void confirmDialog({ title: t("au.deleteFlow"), body: `<p>${esc(t("au.deleteFlowBody", { n: work.name }))}</p>`, confirm: t("au.delete"), danger: true }).then((ok) => { if (!ok) return; defs = defs.filter((d) => d.id !== curId); persist(); dirty = false; selectFlow(defs[0].id); }); }
    else if (a === "new") { const d: AutomationDefinition = { id: `flow-${Date.now() % 1e6}`, name: t("au.untitled"), desc: "", nodes: [], edges: [], enabled: false, updated: Date.now() }; defs.push(d); persist(); selectFlow(d.id); }
    else if (a === "dry") void execute("dry"); else if (a === "run") void execute("sim"); else if (a === "stop") stop();
  };
  const onChange = (e: Event) => {
    const tg = e.target as HTMLInputElement | HTMLSelectElement;
    const tpl = tg.matches("[data-tpl]") ? TEMPLATES.find((x) => x.id === tg.value) : undefined;
    if (tpl) { const d = fromTemplate(tpl.id, lang()); d.id = `${tpl.id}-${Date.now() % 1e6}`; d.updated = Date.now(); defs.push(d); persist(); toast(t("au.fromTplDone", { n: d.name })); selectFlow(d.id); return; }
    const target = tg.matches("[data-connect]") ? work.nodes.find((n) => n.id === tg.value) : undefined;
    if (target && sel.node) { connect(sel.node, target.id); return; }
    if (tg.dataset.param && sel.node) { const n = node(sel.node)!; const p = spec(n.spec).params.find((x) => x.key === tg.dataset.param)!; let val: string | number = tg.value;
      if (p.type === "number") { val = Math.min(p.max ?? 1e9, Math.max(p.min ?? -1e9, Number(tg.value) || 0)); }
      commit(() => (n.params[p.key] = typeof val === "string" ? val.slice(0, 80) : val)); const id = tg.id; refreshCanvas(); ($(`#${CSS.escape(String(id))}`, view) as HTMLElement | null)?.focus(); return; }
    if (tg.id === "au-enabled") { commit(() => (work.enabled = (tg as HTMLInputElement).checked)); refreshPanel(); refreshSide(); }
    if (tg.id === "au-name" || tg.id === "au-desc") { const val = tg.value.trim(); commit(() => { if (tg.id === "au-name") work.name = val || t("au.untitled"); else work.desc = val; }); refreshSide(); }
  };
  const onInput = (e: Event) => { const tg = e.target as HTMLInputElement; if (tg.id === "au-libq") { libQ = tg.value; const s = $(".au__side", view)!; const pos = tg.selectionStart; s.innerHTML = flowList() + library(); const n = $<HTMLInputElement>("#au-libq", view)!; n.focus(); n.setSelectionRange(pos, pos); } };
  const onKey = (e: KeyboardEvent) => {
    const tg = e.target as HTMLElement; const typing = tg.matches("input, textarea, select");
    if ((e.ctrlKey || e.metaKey) && !typing && view.contains(tg)) {
      if (e.key.toLowerCase() === "z" && !e.shiftKey) { e.preventDefault(); undo(); return; }
      if (e.key.toLowerCase() === "y" || (e.key.toLowerCase() === "z" && e.shiftKey)) { e.preventDefault(); redo(); return; }
    }
    const id = tg.dataset?.node; if (!id || typing) return;
    const n = node(id)!; const step = e.shiftKey ? 50 : 10;
    const mv: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    if (mv[e.key]) { e.preventDefault(); e.stopPropagation(); commit(() => { n.x += mv[e.key][0]; n.y += mv[e.key][1]; }); const el = $(`[data-node="${CSS.escape(String(id))}"]`, view)!; el.style.transform = `translate(${n.x}px,${n.y}px)`; drawEdges(); drawMini(); $$("[data-act=undo]", view).forEach((b) => ((b as HTMLButtonElement).disabled = false)); return; }
    if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); const list = work.nodes; const i = list.findIndex((x) => x.id === id); removeNode(id); const nx = work.nodes[Math.min(i, work.nodes.length - 1)]; if (nx) ($(`[data-node="${CSS.escape(String(nx.id))}"]`, view) as HTMLElement | null)?.focus(); else $("#au-canvas", view)?.focus(); return; }
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); sel = { node: id }; refreshCanvas(); ($("#au-panel input, #au-panel select, #au-panel button", view) as HTMLElement | null)?.focus(); return; }
    if (e.key === "Escape") { sel = {}; refreshCanvas(); }
  };
  // drag a library item onto the canvas
  const onDragStart = (e: DragEvent) => { const b = (e.target as Element).closest("[data-add]") as HTMLElement | null; if (b) e.dataTransfer?.setData("text/s-node", b.dataset.add!); };
  const onDragOver = (e: DragEvent) => { if ((e.target as Element).closest("#au-canvas")) e.preventDefault(); };
  const onDrop = (e: DragEvent) => { const id = e.dataTransfer?.getData("text/s-node"); if (!id || !(e.target as Element).closest("#au-canvas")) return; e.preventDefault(); const w = toWorld(e.clientX, e.clientY); addNode(id, { x: w.x - NW / 2, y: w.y - NH / 2 }); };
  const onResize = () => drawMini();

  view.addEventListener("pointerdown", onDown); window.addEventListener("pointermove", onMove); window.addEventListener("pointerup", onUp);
  view.addEventListener("wheel", onWheel, { passive: false }); view.addEventListener("click", onClick); view.addEventListener("change", onChange); view.addEventListener("input", onInput);
  view.addEventListener("keydown", onKey); view.addEventListener("dragstart", onDragStart); view.addEventListener("dragover", onDragOver); view.addEventListener("drop", onDrop); window.addEventListener("resize", onResize);
  const offLang = store.subscribe((_s, ch) => { if (ch.includes("lang")) shell(); });
  shell(); if (v === "editor") requestAnimationFrame(fit);
  (window as unknown as { __sau: unknown }).__sau = { work: () => work, issues: () => validate(work), runs: () => runs, past: () => past.length, future: () => future.length, connect, addNode };

  return {
    update(r: Route) {
      const nv = (VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "editor";
      const nid = defs.some((d) => d.id === r.params.sel) ? r.params.sel : curId;
      if (nid !== curId) { curId = nid; work = clone(defs.find((d) => d.id === nid)!); past = []; future = []; dirty = false; sel = {}; activeRun = null; }
      route = r; const changedView = nv !== v; v = nv; if (changedView) shell(); else full(); if (v === "editor") requestAnimationFrame(fit);
    },
    destroy() {
      if (dirty) { const d = defs.find((x) => x.id === curId); if (d) Object.assign(d, clone(work)); persist(); }
      clearTimeout(runTimer); if (activeRun?.status === "running") { activeRun.status = "stopped"; live.setRun(null); }
      view.removeEventListener("pointerdown", onDown); window.removeEventListener("pointermove", onMove); window.removeEventListener("pointerup", onUp);
      view.removeEventListener("wheel", onWheel); view.removeEventListener("click", onClick); view.removeEventListener("change", onChange); view.removeEventListener("input", onInput);
      view.removeEventListener("keydown", onKey); view.removeEventListener("dragstart", onDragStart); view.removeEventListener("dragover", onDragOver); view.removeEventListener("drop", onDrop); window.removeEventListener("resize", onResize);
      offLang();
    },
  };
}
export const RISKS = RISK_ORDER;
