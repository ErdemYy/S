// Automations — live Automation Studio (Phase 09, native only). Same approved layout as the prototype (side list +
// library, canvas or keyboard list, properties panel, runs), backed by S's automation engine:
// - every definition, validation, dry-run, run, approval and history entry comes from Rust; the UI holds only an
//   undoable working copy of the graph until "Save";
// - the frontend never mints approval tokens: it shows the pending approval S issued and sends back that token;
// - targets are picked from S's registries (projects, workspaces, registered apps, storage roots), never typed paths;
// - nothing in this file starts a process, opens a path or calls the network.
import { voiceButton, bindVoice } from "../components/voice-entry";
import "../core/i18n-au";
import "../core/i18n-au-live";
import "../styles/automations.css";
import { store } from "../core/store";
import { t, lang, locale } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { num } from "../core/safe";
import { router, type Route } from "../core/router";
import { toast } from "../components/ui";
import { pageHead, tl, confirmDialog, viewTabs } from "../components/intel";
import {
  commands, type SpecInfo, type WorkflowSummary_Serialize as Summary, type Workflow_Serialize as Workflow, type TemplateInfo,
  type Graph_Deserialize as Graph, type Node_Deserialize as GNode, type Port, type Policy, type Issue_Serialize as Issue,
  type RunRecord_Serialize as Run, type DryRunReport_Serialize as DryReport, type PendingApproval_Serialize as Pending, type AuRisk,
  type AuNodeKind, type Expr_Deserialize as Expr, type Cmp, type Field, type Spec_Deserialize as Spec,
} from "../ipc/bindings";
import { onAuto, autoState, errKey, reload as reloadAuto } from "../automation/live";
import { UI, ui, FIELDS, OPS, fieldTy, makeCmp, DEFAULT_EXPR, type Source, type ParamSpec } from "../automation/specs";

const VIEWS = ["editor", "list", "runs"] as const; type View = (typeof VIEWS)[number];
const NW = 208, NH = 70;
const RISK_ICON: Record<AuRisk, string> = { read: "eye", low: "ok", confirm: "warning" };
const TERMINAL = new Set(["completed", "partiallyCompleted", "failed", "cancelled", "interrupted"]);
const MAX_NODES = 48;

interface Work { id: string | null; version: number | null; name: string; description: string; enabled: boolean; template: string | null; damaged: boolean; graph: Graph; policy: Policy }
interface Refs { projects: { v: string; l: string }[]; workspaces: { v: string; l: string }[]; apps: { v: string; l: string }[]; roots: { v: string; l: string }[]; profiles: { v: string; l: string }[] }

// module cache (survives screen changes; the engine is the source of truth)
let catalog: SpecInfo[] = [];
let templates: TemplateInfo[] = [];
let refs: Refs | null = null;

const clone = <T,>(x: T): T => JSON.parse(JSON.stringify(x));
const rnd = () => Math.random().toString(36).slice(2, 8).replace(/[^a-z0-9]/g, "0").padEnd(6, "0");
const info = (type: string) => catalog.find((c) => c.id === type);
const kindOf = (n: GNode): AuNodeKind => info(n.spec.type)?.kind ?? "action";
const riskOf = (n: GNode): AuRisk => info(n.spec.type)?.risk ?? "read";
const RISKS: AuRisk[] = ["read", "low", "confirm"];
const maxRisk = (g: Graph): AuRisk => g.nodes.reduce<AuRisk>((m, n) => (RISKS.indexOf(riskOf(n)) > RISKS.indexOf(m) ? riskOf(n) : m), "read");
const when = (ms: number | null | undefined, o: Intl.DateTimeFormatOptions = { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) => (ms ? new Date(ms).toLocaleString(locale(), o) : "—");
const EV = new Set(["user", "clock", "ui", "history", "workspaces", "projects", "apps", "knowledge", "storage", "test", "hook", "system:cache", "ai:hook", "focus:ui", "developer", "projects:git", "projects:runtime"]);
/** Evidence is a short source code from the engine; known ones are translated, anything else is shown escaped. */
const ev = (x: string | null | undefined) => (x ? (EV.has(x) ? t(`au.ev.${x.replace(":", "_")}`) : x) : "");
const key = (k: string | null | undefined, ns: string) => (k && /^[a-zA-Z.]+$/.test(k) ? (k.startsWith("au.") ? t(k) : t(`${ns}.${k}`)) : esc(k ?? ""));

async function loadStatic() {
  if (!catalog.length) catalog = await commands.automationGetCatalog();
  if (!templates.length) templates = await commands.automationListTemplates();
}
async function loadRefs(): Promise<Refs> {
  if (refs) return refs;
  const r: Refs = { projects: [], workspaces: [], apps: [], roots: [], profiles: [] };
  await Promise.all([
    commands.projectsList().then((x) => { r.projects = x.filter((p) => !p.archived).map((p) => ({ v: p.id, l: p.name })); }).catch(() => {}),
    commands.workspacesList().then((x) => { r.workspaces = x.filter((w) => !w.archived).map((w) => ({ v: w.id, l: w.name })); }).catch(() => {}),
    commands.workspacesListApps().then((x) => { r.apps = x.filter((a) => !a.ai && a.status === "available").map((a) => ({ v: a.app.kind === "known" ? `k:${a.app.id}` : a.app.id, l: a.label })); }).catch(() => {}),
    commands.developerListRuns(null).then((x) => { r.profiles = x.profiles.filter((p) => p.approved).map((p) => ({ v: p.id, l: p.name })); }).catch(() => {}),
    commands.storageGetOverview().then((x) => { r.roots = x.roots.map((s) => ({ v: String(s.id), l: s.label })); }).catch(() => {}),
  ]);
  refs = r; return r;
}
const refLabel = (src: Source, v: string) => refs?.[src].find((x) => x.v === v)?.l ?? null;

function toWork(w: Workflow): Work {
  return { id: w.id, version: w.version, name: w.name, description: w.description, enabled: w.enabled, template: w.template, damaged: w.damaged, graph: clone(w.graph) as Graph, policy: { ...w.policy } };
}
const blank = (): Work => ({ id: null, version: null, name: t("au.untitled"), description: "", enabled: false, template: null, damaged: false, graph: { nodes: [{ id: "trigger", x: 60, y: 160, spec: { type: "manual" } }], edges: [] }, policy: { cooldownS: 60, timeoutS: 900 } });

export function mountAutomationsLive(view: HTMLElement, route: Route) {
  let v: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "editor";
  let list: Summary[] = [];
  let curId: string | null = route.params.sel && /^wf[0-9a-f]{16}$/.test(route.params.sel) ? route.params.sel : null;
  let work: Work | null = null;
  let past: string[] = [], future: string[] = []; let dirty = false;
  let sel: { node?: string; edge?: string } = {};
  let k = 1, px = 40, py = 30; let showMini = true; let libQ = "";
  let issues: Issue[] = []; let vTimer = 0; let vSeq = 0;
  let dry: DryReport | null = null;
  let runs: Run[] = []; let activeRun: Run | null = null;
  let allRuns: Run[] = [];
  let loadErr: string | null = null; let busy = false; let destroyed = false;
  const offVoice = bindVoice(view); // Phase 19: the shared voice entry in the header

  // ── data ──
  async function loadList() { try { list = await commands.automationList(); } catch (e) { loadErr = errKey(e); } }
  async function openFlow(id: string | null) {
    sel = {}; past = []; future = []; dirty = false; dry = null; activeRun = null; issues = [];
    if (!id) { work = list.length ? null : null; curId = null; return; }
    try { work = toWork(await commands.automationGet(id)); curId = id; await refreshRuns(); validateNow(); }
    catch (e) { toast(t(errKey(e))); work = null; curId = null; }
  }
  async function refreshRuns() {
    if (!work?.id) { runs = []; return; }
    try { runs = await commands.automationListRuns(work.id, 10); } catch { runs = []; }
    const live = runs.find((r) => !TERMINAL.has(r.status));
    if (live) activeRun = live; else if (activeRun) activeRun = runs.find((r) => r.id === activeRun!.id) ?? activeRun;
  }
  function validateSoon() { clearTimeout(vTimer); vTimer = window.setTimeout(validateNow, 150); }
  function validateNow() {
    if (!work) return; const seq = ++vSeq; const w = work;
    commands.automationValidate(w.graph, w.policy).then((is) => { if (seq !== vSeq || destroyed) return; issues = is; refreshDecor(); }).catch((e) => { if (seq === vSeq) { issues = [{ code: "invalid", node: null, edge: null, severity: "error" }]; toast(t(errKey(e))); refreshDecor(); } });
  }
  const errors = () => issues.filter((i) => i.severity === "error");
  const node = (id?: string | null) => work?.graph.nodes.find((n) => n.id === id);
  const nodeIssues = (id: string) => issues.filter((i) => i.node === id || (i.edge && work?.graph.edges.find((e) => e.id === i.edge)?.to === id));
  const pendingFor = (): Pending[] => (autoState().overview?.pending ?? []).filter((p) => p.workflowId === work?.id);

  // ── edit history ──
  const snapshot = () => JSON.stringify(work);
  function commit(mut: () => void) { if (!work) return; past.push(snapshot()); if (past.length > 60) past.shift(); future = []; mut(); dirty = true; dry = null; validateSoon(); }
  function undo() { if (!past.length) return; future.push(snapshot()); work = JSON.parse(past.pop()!); dirty = true; sel = {}; validateSoon(); full(); }
  function redo() { if (!future.length) return; past.push(snapshot()); work = JSON.parse(future.pop()!); dirty = true; sel = {}; validateSoon(); full(); }

  // ── layout ──
  function shell() {
    view.innerHTML = `<div class="au" data-view="${esc(v)}" data-live="1">
      ${pageHead(t("au.title"), t("au.live.sub"), "", t("au.live.kicker"))}
      ${viewTabs("automations", [...VIEWS], v, t("au.views"), "au.v")}
      <div class="au__body" id="au-body"></div></div>`;
    // real engine data: the shared header's demo chip becomes the live chip (no "demo" label on real data)
    const chip = $(".in-head__tools .proto-chip", view); if (chip) { chip.className = "proto-chip proto-chip--live"; chip.textContent = t("sys.live.chip"); chip.removeAttribute("data-tip"); }
    $(".in-head__tools", view)?.insertAdjacentHTML("beforeend", `<a class="btn btn--sm btn--ghost" href="#/assistant/about/automation" data-tip="${esc(t("ask.assistantTip"))}">${esc(t("ask.assistant"))}</a>${voiceButton("btn btn--sm btn--ghost")}`);
    full();
  }
  function full() {
    const body = $("#au-body", view); if (!body) return;
    if (loadErr) { body.innerHTML = `<div class="lstate" role="alert"><svg class="i" aria-hidden="true"><use href="#i-error"/></svg><h3>${esc(t(loadErr))}</h3></div>`; return; }
    if (v === "runs") { body.innerHTML = runsView(); return; }
    body.innerHTML = `<aside class="au__side" aria-label="${esc(t("au.side"))}">${flowList()}${library()}</aside>
      <section class="au__main" aria-label="${esc(work?.name ?? t("au.flows"))}">${!work ? emptyMain() : v === "editor" ? canvas() : listView()}</section>
      <aside class="au__panel" id="au-panel" aria-live="polite">${work ? panel() : ""}</aside>`;
    if (v === "editor" && work) { drawEdges(); applyTransform(); }
  }
  const emptyMain = () => `<div class="lstate" role="status"><svg class="i" aria-hidden="true"><use href="#i-automations"/></svg><h3>${esc(t("au.live.none"))}</h3><p>${esc(t("au.live.noneBody"))}</p>
    <button type="button" class="btn btn--sm btn--primary" data-act="new"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg>${esc(t("au.new"))}</button></div>`;

  const riskTag = (r: AuRisk, compact = false) => `<span class="au-risk au-risk--${esc(r)}" ${compact ? `data-tip="${esc(t(`au.risk.${r}.d`))}"` : ""}><svg class="i" aria-hidden="true"><use href="#i-${RISK_ICON[r]}"/></svg>${esc(t(`au.risk.${r}`))}</span>`;

  function flowList() {
    const o = autoState().overview;
    const rows = list.map((d) => `<li><button type="button" class="au-flow" data-flow="${esc(d.id)}" ${d.id === curId ? 'aria-current="true"' : ""}><b>${esc(d.name)}${d.id === curId && dirty ? ` <span class="au-dirty" title="${esc(t("au.unsaved"))}">●<span class="sr-only">${esc(t("au.unsaved"))}</span></span>` : ""}</b>
        <span>${esc(t("au.nNodes", { n: d.nodes }))} · ${riskTag(d.maxRisk, true)}${d.damaged ? ` · <span class="au-bad">${esc(t("au.live.damaged"))}</span>` : !d.valid ? ` · <span class="au-bad">${esc(t("au.live.invalid"))}</span>` : ""} · ${esc(d.enabled ? t("au.live.on") : t("au.disabled"))}${d.enabled && d.nextFire ? ` · ${esc(t("au.live.next", { d: when(d.nextFire) }))}` : ""}</span></button></li>`).join("");
    const draft = work && !work.id ? `<li><button type="button" class="au-flow" aria-current="true"><b>${esc(work.name)} <span class="au-dirty">●<span class="sr-only">${esc(t("au.unsaved"))}</span></span></b><span>${esc(t("au.live.draft"))}</span></button></li>` : "";
    return `<div class="au-flows"><p class="overline">${esc(t("au.flows"))}</p><ul role="list">${rows}${draft}</ul>
      <div class="au-flows__acts"><button type="button" class="btn btn--sm" data-act="new"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg>${esc(t("au.new"))}</button>
      <label class="field au-tpl"><span class="sr-only">${esc(t("au.fromTpl"))}</span><select data-tpl aria-label="${esc(t("au.fromTpl"))}"><option value="">${esc(t("au.fromTpl"))}…</option>${templates.map((tp) => `<option value="${esc(tp.id)}">${esc(t(`au.tpl.${tp.id}`))}</option>`).join("")}</select></label></div>
      ${o ? `<label class="chk au-pause"><input type="checkbox" id="au-paused" ${o.paused ? "checked" : ""}>${esc(t("au.live.pauseAll"))}</label>
      <p class="au-hint">${esc(t("au.live.sched", { t: o.scheduler.timers, w: o.scheduler.watchers, s: o.scheduler.suppressed }))}</p>` : ""}</div>`;
  }
  function library() {
    if (!work) return "";
    const q = libQ.trim().toLocaleLowerCase(locale());
    const groups: [string, AuNodeKind[]][] = [["trigger", ["trigger"]], ["condition", ["condition", "delay", "approval", "success", "failure", "end"]], ["action", ["action"]]];
    return `<div class="au-lib"><p class="overline" id="au-lib-h">${esc(t("au.library"))}</p>
      <label class="field"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><input id="au-libq" type="search" value="${esc(libQ)}" placeholder="${esc(t("au.libSearch"))}" aria-label="${esc(t("au.libSearch"))}"></label>
      ${groups.map(([g, kinds]) => { const items = UI.filter((s) => { const c = info(s.id); return c && kinds.includes(c.kind) && (!q || tl(s.label).toLocaleLowerCase(locale()).includes(q)); });
        return items.length ? `<p class="au-lib__g">${esc(t(g === "condition" ? "au.live.flowCtl" : `au.kind.${g}`))}</p><ul role="list">${items.map((s) => { const c = info(s.id)!; return `<li><button type="button" class="au-libitem" data-add="${esc(s.id)}" draggable="true" data-tip="${esc(tl(s.desc))}"><svg class="i" aria-hidden="true"><use href="#i-${s.icon}"/></svg><span>${esc(tl(s.label))}</span>${riskTag(c.risk, true)}</button></li>`; }).join("")}</ul>` : ""; }).join("")}
      <p class="au-hint">${esc(t("au.live.libHint"))}</p></div>`;
  }

  // ── canvas ──
  const pos = (n: GNode) => ({ x: num(n.x ?? 0), y: num(n.y ?? 0) });
  function summary(n: GNode): string {
    const s = ui(n.spec.type); const sp = n.spec as Record<string, unknown>;
    return s.params.map((p) => paramText(p, sp[p.key])).filter(Boolean).join(" · ");
  }
  function paramText(p: ParamSpec, val: unknown): string {
    if (val === null || val === undefined || val === "") return p.optional ? t("au.live.any") : "";
    if (p.type === "select") { const o = p.options?.find((x) => x.v === val); return o ? tl(o.l) : String(val); }
    if (p.type === "ref") return refLabel(p.source!, String(val)) ?? t("au.live.unknownRef");
    if (p.type === "cond") return exprText(val as Expr);
    return String(val);
  }
  function exprText(e: Expr): string {
    if (e.kind === "test") { const f = FIELDS.find((x) => x.v === e.field); const op = OPS.find((x) => x.v === e.cmp.op); const c = e.cmp as Record<string, unknown>;
      const val = "value" in c ? String(c.value) : "lo" in c ? `${c.lo}–${c.hi}` : "text" in c ? `"${c.text}"` : "";
      return `${f ? tl(f.l) : e.field} ${op ? tl(op.l) : e.cmp.op} ${val}`.trim(); }
    if (e.kind === "not") return `${t("au.live.not")} (${exprText(e.item)})`;
    return e.items.map(exprText).join(e.kind === "and" ? ` ${t("au.live.and")} ` : ` ${t("au.live.or")} `);
  }
  function stepOf(id: string): string | null {
    const r = activeRun; if (!r) return null; const s = r.steps.find((x) => x.nodeId === id); if (!s) return null;
    if (!s.result) return s.approval === "required" ? "blocked" : "running";
    return s.result === "ok" || s.result === "true" || s.result === "false" ? "ok" : s.result === "cancelled" ? "stopped" : s.result === "skipped" || s.result === "unknown" ? "skipped" : "failed";
  }
  function canvas() {
    const w = work!;
    return `<div class="au-canvas" id="au-canvas" role="application" aria-label="${esc(t("au.canvasLabel", { n: w.graph.nodes.length, e: w.graph.edges.length }))}" aria-describedby="au-kbd">
      <div class="au-world" id="au-world"><svg class="au-edges" id="au-edges" aria-hidden="true"></svg>${w.graph.nodes.map(nodeHtml).join("")}</div>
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
    </div>`;
  }
  function nodeHtml(n: GNode) {
    const s = ui(n.spec.type); const kind = kindOf(n); const risk = riskOf(n); const bad = nodeIssues(n.id).filter((i) => i.severity === "error"); const st = stepOf(n.id); const sum = summary(n); const p = pos(n);
    const cls = kind === "trigger" || kind === "condition" ? kind : "action";
    const outs = info(n.spec.type)?.ports.length ?? 0;
    return `<div class="au-node au-node--${cls}${sel.node === n.id ? " is-sel" : ""}${bad.length ? " is-bad" : ""}" data-node="${esc(n.id)}" data-kind="${esc(kind)}" data-risk="${esc(risk)}" ${st ? `data-run="${esc(st)}"` : ""} style="transform:translate(${p.x}px,${p.y}px)" tabindex="0"
      aria-label="${esc(`${t(`au.live.kind.${kind}`)}: ${tl(s.label)}. ${t(`au.risk.${risk}`)}.${sum ? " " + sum + "." : ""}${bad.length ? " " + t("au.nIssues", { n: bad.length }) + "." : ""}${st ? " " + t(`au.step.${st}`) : ""}`)}">
      ${kind !== "trigger" ? `<span class="au-port au-port--in" data-in="${esc(n.id)}" aria-hidden="true"></span>` : ""}
      <div class="au-node__top"><svg class="i" aria-hidden="true"><use href="#i-${s.icon}"/></svg><span class="au-node__k">${esc(t(`au.live.kind.${kind}`))}</span>${risk !== "read" ? `<span class="au-node__risk" title="${esc(t(`au.risk.${risk}`))}"><svg class="i" aria-hidden="true"><use href="#i-${RISK_ICON[risk]}"/></svg></span>` : ""}${bad.length ? `<span class="au-node__bad" title="${esc(t("au.nIssues", { n: bad.length }))}"><svg class="i" aria-hidden="true"><use href="#i-error"/></svg></span>` : ""}${st ? `<span class="au-node__st au-node__st--${esc(st)}">${esc(t(`au.step.${st}`))}</span>` : ""}</div>
      <b class="au-node__t">${esc(tl(s.label))}</b><span class="au-node__s">${esc(sum || t(`au.risk.${risk}`))}</span>
      ${outs ? `<span class="au-port au-port--out" data-out="${esc(n.id)}" aria-hidden="true"></span>` : ""}</div>`;
  }
  const portOut = (n: GNode) => ({ x: pos(n).x + NW, y: pos(n).y + NH / 2 }), portIn = (n: GNode) => ({ x: pos(n).x, y: pos(n).y + NH / 2 });
  const curve = (a: { x: number; y: number }, b: { x: number; y: number }) => { const ax = num(a.x), ay = num(a.y), bx = num(b.x), by = num(b.y); const dx = Math.max(40, Math.abs(bx - ax) * 0.5); return `M${ax} ${ay}C${ax + dx} ${ay} ${bx - dx} ${by} ${bx} ${by}`; };
  function drawEdges(temp?: { a: { x: number; y: number }; b: { x: number; y: number } }) {
    const svg = $("#au-edges", view); if (!svg || !work) return;
    svg.innerHTML = `<defs><marker id="au-arrow" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L8 4L0 8Z" fill="context-stroke"/></marker></defs>` +
      work.graph.edges.map((e) => { const a = node(e.from), b = node(e.to); if (!a || !b) return ""; const bad = issues.some((i) => i.edge === e.id); const ran = stepOf(e.from) === "ok" && stepOf(e.to);
        const A = portOut(a), B = portIn(b); const lbl = e.port !== "next" ? `<text class="au-edge__lbl" x="${num((A.x + B.x) / 2)}" y="${num((A.y + B.y) / 2 - 6)}" text-anchor="middle">${esc(t(`au.port.${e.port}`))}</text>` : "";
        return `<g class="au-edge${sel.edge === e.id ? " is-sel" : ""}${bad ? " is-bad" : ""}${ran ? " is-run" : ""}" data-edge="${esc(e.id)}" data-port="${esc(e.port)}"><path class="au-edge__hit" d="${curve(A, B)}"/><path class="au-edge__line" d="${curve(A, B)}" marker-end="url(#au-arrow)"/>${lbl}</g>`; }).join("") +
      (temp ? `<path class="au-edge__temp" d="${curve(temp.a, temp.b)}"/>` : "");
  }
  function applyTransform() { const w = $("#au-world", view); if (w) w.style.transform = `translate(${px}px,${py}px) scale(${k})`; const z = $("#au-zoom", view); if (z) z.textContent = `${Math.round(k * 100)}%`; drawMini(); }
  function bounds() {
    const ns = work?.graph.nodes ?? []; if (!ns.length) return { x0: 0, y0: 0, x1: 800, y1: 400 };
    return { x0: Math.min(...ns.map((n) => pos(n).x)) - 40, y0: Math.min(...ns.map((n) => pos(n).y)) - 40, x1: Math.max(...ns.map((n) => pos(n).x + NW)) + 40, y1: Math.max(...ns.map((n) => pos(n).y + NH)) + 40 };
  }
  function drawMini() {
    const m = $("#au-mini", view); const c = $("#au-canvas", view); if (!m || !c || m.hidden || !work) return;
    const r = c.getBoundingClientRect(); const vb = { x0: -px / k, y0: -py / k, x1: (r.width - px) / k, y1: (r.height - py) / k }; const b = bounds();
    const X0 = Math.min(b.x0, vb.x0), Y0 = Math.min(b.y0, vb.y0), X1 = Math.max(b.x1, vb.x1), Y1 = Math.max(b.y1, vb.y1);
    const s = Math.min(172 / Math.max(1, X1 - X0), 102 / Math.max(1, Y1 - Y0)); const ox = 4 - X0 * s, oy = 4 - Y0 * s;
    m.innerHTML = work.graph.edges.map((e) => { const a = node(e.from), bb = node(e.to); return a && bb ? `<line x1="${(pos(a).x + NW) * s + ox}" y1="${(pos(a).y + NH / 2) * s + oy}" x2="${pos(bb).x * s + ox}" y2="${(pos(bb).y + NH / 2) * s + oy}"/>` : ""; }).join("") +
      work.graph.nodes.map((n) => `<rect class="k-${kindOf(n) === "trigger" || kindOf(n) === "condition" ? kindOf(n) : "action"}${sel.node === n.id ? " is-sel" : ""}" x="${pos(n).x * s + ox}" y="${pos(n).y * s + oy}" width="${NW * s}" height="${NH * s}" rx="2"/>`).join("") +
      `<rect class="vp" x="${vb.x0 * s + ox}" y="${vb.y0 * s + oy}" width="${(vb.x1 - vb.x0) * s}" height="${(vb.y1 - vb.y0) * s}"/>`;
    m.dataset.s = String(s); m.dataset.ox = String(ox); m.dataset.oy = String(oy);
  }
  function fit() {
    const c = $("#au-canvas", view); if (!c) return; const r = c.getBoundingClientRect(); const b = bounds(); if (!r.width) return;
    k = Math.max(0.4, Math.min(1.2, Math.min(r.width / (b.x1 - b.x0), (r.height - 60) / (b.y1 - b.y0))));
    px = (r.width - (b.x1 - b.x0) * k) / 2 - b.x0 * k; py = (r.height - 50 - (b.y1 - b.y0) * k) / 2 - b.y0 * k; applyTransform();
  }
  function zoomAt(f: number, cx?: number, cy?: number) {
    const c = $("#au-canvas", view); if (!c) return; const r = c.getBoundingClientRect(); const sx = cx ?? r.width / 2, sy = cy ?? r.height / 2;
    const nk = Math.min(2, Math.max(0.35, k * f)); px = sx - ((sx - px) * nk) / k; py = sy - ((sy - py) * nk) / k; k = nk; applyTransform();
  }

  // ── execution order (for the list view; the engine decides the real order) ──
  function order(): string[] {
    const g = work!.graph; const trig = g.nodes.find((n) => kindOf(n) === "trigger"); if (!trig) return [];
    const out: string[] = []; const seen = new Set<string>(); const q = [trig.id];
    while (q.length) { const x = q.shift()!; if (seen.has(x)) continue; seen.add(x); out.push(x); g.edges.filter((e) => e.from === x).forEach((e) => q.push(e.to)); }
    return out;
  }
  function listView() {
    const w = work!; const ord = order(); const rest = w.graph.nodes.filter((n) => !ord.includes(n.id));
    const row = (n: GNode, i: number | null) => { const s = ui(n.spec.type); const ins = w.graph.edges.filter((e) => e.to === n.id).map((e) => { const f = node(e.from); return f ? `${tl(ui(f.spec.type).label)}${e.port !== "next" ? ` (${t(`au.port.${e.port}`)})` : ""}` : "?"; }); const bad = nodeIssues(n.id);
      return `<tr ${sel.node === n.id ? 'class="is-sel"' : ""}><td class="num">${i == null ? "—" : i + 1}</td><td><button type="button" class="linkbtn" data-pick="${esc(n.id)}">${esc(tl(s.label))}</button><br><span class="muted">${esc(t(`au.live.kind.${kindOf(n)}`))}${summary(n) ? ` · ${esc(summary(n))}` : ""}</span></td><td>${riskTag(riskOf(n))}${info(n.spec.type)?.approval ? `<br><span class="muted">${esc(t("au.live.needsApproval"))}</span>` : ""}</td><td>${esc(ins.join(", ") || "—")}</td><td>${bad.length ? bad.map((b) => `<span class="au-bad">${esc(issueText(b.code))}</span>`).join("<br>") : `<span class="muted">${esc(t("au.ok"))}</span>`}</td></tr>`; };
    return `<div class="au-list"><p class="tblview__sum">${esc(t("au.listSum"))}</p><div class="tblwrap"><table class="dtable"><caption class="sr-only">${esc(w.name)}</caption>
      <thead><tr><th class="num">#</th><th>${esc(t("au.col.node"))}</th><th>${esc(t("au.col.risk"))}</th><th>${esc(t("au.col.from"))}</th><th>${esc(t("au.col.check"))}</th></tr></thead>
      <tbody>${ord.map((id, i) => row(node(id)!, i)).join("")}${rest.map((n) => row(n, null)).join("")}</tbody></table></div></div>`;
  }
  const issueText = (code: string) => (/^[a-zA-Z]+$/.test(code) ? t(`au.issue.${code}`) : t("au.issue.invalid"));

  // ── properties panel ──
  function panel(): string {
    const w = work!; const n = node(sel.node);
    if (n) return nodePanel(n);
    if (sel.edge) { const e = w.graph.edges.find((x) => x.id === sel.edge); if (e) { const a = node(e.from), b = node(e.to);
      return `<div class="au-p"><p class="overline">${esc(t("au.edge"))} · ${esc(t(`au.port.${e.port}`))}</p><h2>${esc(a ? tl(ui(a.spec.type).label) : "?")} → ${esc(b ? tl(ui(b.spec.type).label) : "?")}</h2><div class="au-p__acts"><button type="button" class="btn btn--sm" data-unlink="${esc(e.id)}"><svg class="i" aria-hidden="true"><use href="#i-trash"/></svg>${esc(t("au.unlink"))}</button><button type="button" class="btn btn--ghost btn--sm" data-act="desel">${esc(t("au.done"))}</button></div></div>`; } }
    const errs = errors(); const warns = issues.filter((i) => i.severity === "warning"); const r = maxRisk(w.graph);
    const running = activeRun && !TERMINAL.has(activeRun.status); const saved = !!w.id && !dirty;
    const runBlock = !saved ? t("au.live.saveFirst") : errs.length ? t("au.why", { n: errs.length }) : w.damaged ? t("au.live.damaged") : "";
    return `<div class="au-p">
      ${w.damaged ? `<p class="au-issue au-issue--error" role="alert"><svg class="i" aria-hidden="true"><use href="#i-error"/></svg>${esc(t("au.live.damagedBody"))}</p>` : ""}
      <label class="au-name"><span class="overline">${esc(t("au.name"))}</span><input id="au-name" value="${esc(w.name)}" maxlength="60"></label>
      <label class="au-desc"><span class="sr-only">${esc(t("au.desc"))}</span><textarea id="au-desc" rows="2" maxlength="200" aria-label="${esc(t("au.desc"))}">${esc(w.description)}</textarea></label>
      <div class="au-p__row"><label class="chk"><input type="checkbox" id="au-enabled" ${w.enabled ? "checked" : ""} ${errs.length && !w.enabled ? "disabled" : ""}>${esc(t("au.live.enabled"))}</label>${riskTag(r)}</div>
      <div class="au-params"><label for="au-cool">${esc(t("au.live.cooldown"))}</label><div class="field"><input id="au-cool" data-policy="cooldownS" type="number" min="0" max="86400" value="${num(w.policy.cooldownS)}"></div>
        <label for="au-tout">${esc(t("au.live.timeout"))}</label><div class="field"><input id="au-tout" data-policy="timeoutS" type="number" min="10" max="86400" value="${num(w.policy.timeoutS)}"></div></div>
      <div class="au-p__acts"><button type="button" class="btn btn--sm" data-act="save" ${dirty || !w.id ? "" : "disabled"}>${esc(t(dirty || !w.id ? "au.save" : "au.saved"))}</button>${w.id ? `<button type="button" class="btn btn--sm" data-act="copy">${esc(t("au.duplicate"))}</button><button type="button" class="btn btn--ghost btn--sm" data-act="delflow">${esc(t("au.deleteFlow"))}</button>` : `<button type="button" class="btn btn--ghost btn--sm" data-act="discard">${esc(t("au.live.discard"))}</button>`}</div>
      <h3 class="h-sec">${esc(t("au.validation"))}</h3>
      ${errs.length || warns.length ? `<ul class="au-issues" role="list">${[...errs, ...warns].map((i) => `<li class="au-issue au-issue--${esc(i.severity)}"><svg class="i" aria-hidden="true"><use href="#i-${i.severity === "error" ? "error" : "warning"}"/></svg><span>${esc(issueText(i.code))}${i.node && node(i.node) ? ` — <button type="button" class="linkbtn" data-pick="${esc(i.node)}">${esc(tl(ui(node(i.node)!.spec.type).label))}</button>` : ""}</span></li>`).join("")}</ul>` : `<p class="au-issue au-issue--ok"><svg class="i" aria-hidden="true"><use href="#i-ok"/></svg>${esc(t("au.live.valid"))}</p>`}
      <div class="au-run"><button type="button" class="btn btn--sm" data-act="dry" ${errs.length || busy ? "disabled" : ""}>${esc(t("au.dry"))}</button>
        ${running ? `<button type="button" class="btn btn--sm btn--primary" data-act="stop"><svg class="i" aria-hidden="true"><use href="#i-pause"/></svg>${esc(t("au.live.cancel"))}</button>` : `<button type="button" class="btn btn--sm btn--primary" data-act="run" ${runBlock || busy ? `disabled aria-describedby="au-why"` : ""}><svg class="i" aria-hidden="true"><use href="#i-play"/></svg>${esc(t("au.live.run"))}</button>`}</div>
      <p class="au-why" id="au-why">${esc(runBlock || t("au.live.runNote"))}</p>
      ${pendingFor().map(pendingCard).join("")}
      ${dry ? dryReport(dry) : ""}
      ${activeRun ? runReport(activeRun) : ""}
      <h3 class="h-sec">${esc(t("au.history"))}</h3>
      ${runs.length ? `<ul class="au-hist" role="list">${runs.slice(0, 5).map((x) => `<li><span class="au-rs au-rs--${esc(rsClass(x.status))}">${esc(t(`au.rs2.${x.status}`))}</span><span>${esc(t(`au.origin.${x.origin}`))} · ${esc(when(x.startedAt))}</span></li>`).join("")}</ul><a class="linkbtn" href="#/automations/runs/${esc(w.id ?? "")}">${esc(t("au.allRuns"))}</a>` : `<p class="muted">${esc(t("au.noRuns"))}</p>`}
    </div>`;
  }
  const rsClass = (s: string) => (s === "completed" ? "succeeded" : s === "failed" || s === "interrupted" ? "failed" : s === "cancelled" ? "stopped" : s === "partiallyCompleted" ? "blocked" : "running");

  function pendingCard(p: Pending) {
    const n = node(p.nodeId);
    return `<section class="au-approve" aria-label="${esc(t("au.live.approval"))}"><p class="overline"><svg class="i" aria-hidden="true"><use href="#i-permission"/></svg>${esc(t("au.live.approval"))}</p>
      <b>${esc(n ? tl(ui(n.spec.type).label) : tl(ui(p.spec).label))}</b>${p.target ? `<span>${esc(p.target)}</span>` : ""}<span class="muted">${esc(key(p.effect, "au.fx"))}${p.planSteps != null ? ` · ${esc(t("au.live.planSteps", { n: p.planSteps }))}` : ""}${p.expiresAt ? ` · ${esc(t("au.live.expires", { d: when(p.expiresAt, { hour: "2-digit", minute: "2-digit" }) }))}` : ""}</span>
      ${p.warnings.map((x) => `<span class="au-bad">${esc(key(x, "au.note"))}</span>`).join("")}
      <div class="au-p__acts"><button type="button" class="btn btn--sm btn--primary" data-approve="${esc(p.token)}">${esc(t("au.live.approve"))}</button><button type="button" class="btn btn--sm" data-deny="${esc(p.token)}">${esc(t("au.live.deny"))}</button></div></section>`;
  }
  function dryReport(d: DryReport) {
    return `<section class="au-report" aria-label="${esc(t("au.report"))}"><p class="overline">${esc(t("au.mode.dry"))} · ${esc(t("au.live.dryNote"))}</p>
      <p class="muted">${esc(t(`au.live.trig.${d.triggerNow}`))}${d.nextFire ? ` · ${esc(t("au.live.next", { d: when(d.nextFire) }))}` : ""} · ${esc(t("au.live.approvals", { n: d.approvals }))}</p>
      <ol>${d.steps.map((s) => { const n = node(s.nodeId); const st = !s.reached ? "skipped" : s.readiness === "ready" ? "ok" : s.readiness === "unknown" ? "pending" : "failed";
        return `<li class="au-step au-step--${esc(st)}"><span class="au-step__st">${esc(s.reached ? t(`au.ready.${s.readiness}`) : t("au.live.notReached"))}</span><b>${esc(n ? tl(ui(n.spec.type).label) : s.nodeId)}</b><span>${s.decision ? esc(t(`au.tri.${s.decision}`)) + " · " : ""}${s.approval ? esc(t("au.live.needsApproval")) + " · " : ""}${s.target ? esc(s.target) + " · " : ""}${s.note ? esc(key(s.note, "au.note")) : ""}</span></li>`; }).join("")}</ol></section>`;
  }
  function runReport(r: Run) {
    return `<section class="au-report" aria-label="${esc(t("au.report"))}"><p class="overline">${esc(t(`au.origin.${r.origin}`))} · <span class="au-rs au-rs--${esc(rsClass(r.status))}">${esc(t(`au.rs2.${r.status}`))}</span> · v${num(r.workflowVersion)}</p>${stepList(r)}</section>`;
  }
  function stepList(r: Run, nodes?: GNode[]) {
    const lookup = (id: string) => (nodes ?? work?.graph.nodes ?? []).find((n) => n.id === id);
    return `<ol>${r.steps.map((s) => { const n = lookup(s.nodeId); const st = s.result ? (["ok", "true", "false"].includes(s.result) ? "ok" : s.result === "cancelled" ? "stopped" : s.result === "skipped" || s.result === "unknown" ? "skipped" : "failed") : "running";
      const res = s.result ? t(`au.res.${s.result}`) : s.approval === "required" ? t("au.live.waitApproval") : t("au.step.running");
      const dur = s.startedAt && s.endedAt ? ` · ${num(Math.max(0, s.endedAt - s.startedAt))} ms` : "";
      return `<li class="au-step au-step--${esc(st)}"><span class="au-step__st">${esc(res)}</span><b>${esc(n ? tl(ui(n.spec.type).label) : tl(ui(s.spec).label))}</b><span>${s.error ? esc(t(`au.err.${/^[a-zA-Z]+$/.test(s.error) ? s.error : "internal"}`)) + " · " : ""}${s.note ? esc(key(s.note, "au.note")) : ""}${s.evidence ? ` · ${esc(ev(s.evidence))}` : ""}${esc(dur)}</span></li>`; }).join("")}</ol>`;
  }

  function nodePanel(n: GNode) {
    const s = ui(n.spec.type); const c = info(n.spec.type); const kind = kindOf(n); const risk = riskOf(n); const w = work!;
    const outs = w.graph.edges.filter((e) => e.from === n.id), ins = w.graph.edges.filter((e) => e.to === n.id);
    const ports = c?.ports ?? []; const targets = w.graph.nodes.filter((x) => x.id !== n.id && kindOf(x) !== "trigger");
    const sp = n.spec as Record<string, unknown>;
    return `<div class="au-p"><p class="overline">${esc(t(`au.live.kind.${kind}`))}</p><h2>${esc(tl(s.label))}</h2><p class="muted">${esc(tl(s.desc))}</p>${riskTag(risk)}
      <p class="au-p__rd">${esc(t(`au.risk.${risk}.d2`))}${c?.approval ? ` ${esc(t("au.live.needsApproval"))}.` : ""}${c && c.effect !== "none" ? ` ${esc(key(c.effect, "au.fx"))}.` : ""}</p>
      ${s.params.length ? `<div class="au-params">${s.params.map((p) => paramInput(p, sp[p.key])).join("")}</div>` : ""}
      ${ports.length || ins.length ? `<h3 class="h-sec">${esc(t("au.connections"))}</h3>
      <ul class="au-conns" role="list">${[...ins.map((e) => [e, "in"] as const), ...outs.map((e) => [e, "out"] as const)].map(([e, d]) => { const o = node(d === "in" ? e.from : e.to); return `<li><span>${d === "in" ? "←" : "→"} ${esc(o ? tl(ui(o.spec.type).label) : "?")}${e.port !== "next" ? ` (${esc(t(`au.port.${e.port}`))})` : ""}</span><button type="button" class="btn btn--ghost btn--sm" data-unlink="${esc(e.id)}">${esc(t("au.unlink"))}</button></li>`; }).join("") || `<li class="muted">${esc(t("au.noConns"))}</li>`}</ul>
      ${ports.length ? `<div class="au-connect2">${ports.length > 1 ? `<label class="field"><span class="sr-only">${esc(t("au.live.port"))}</span><select data-port aria-label="${esc(t("au.live.port"))}">${ports.map((p) => `<option value="${esc(p)}">${esc(t(`au.port.${p}`))}</option>`).join("")}</select></label>` : ""}
        <label class="field au-connect"><span class="sr-only">${esc(t("au.connectTo"))}</span><select data-connect aria-label="${esc(t("au.connectTo"))}"><option value="">${esc(t("au.connectTo"))}…</option>${targets.map((x) => `<option value="${esc(x.id)}">${esc(tl(ui(x.spec.type).label))}</option>`).join("")}</select></label></div>` : ""}` : ""}
      ${nodeIssues(n.id).map((i) => `<p class="au-issue au-issue--${esc(i.severity)}"><svg class="i" aria-hidden="true"><use href="#i-${i.severity === "error" ? "error" : "warning"}"/></svg>${esc(issueText(i.code))}</p>`).join("")}
      <div class="au-p__acts">${kind !== "trigger" ? `<button type="button" class="btn btn--sm" data-act="dupnode">${esc(t("au.duplicate"))}</button>` : ""}<button type="button" class="btn btn--sm" data-act="delnode"><svg class="i" aria-hidden="true"><use href="#i-trash"/></svg>${esc(t("au.delete"))}</button><button type="button" class="btn btn--ghost btn--sm" data-act="desel">${esc(t("au.done"))}</button></div></div>`;
  }
  function paramInput(p: ParamSpec, val: unknown): string {
    const id = `pp-${p.key}`; const lab = `<label for="${esc(id)}">${esc(tl(p.label))}</label>`;
    if (p.type === "cond") return condInput(val as Expr);
    if (p.type === "select" || p.type === "ref") {
      const opts = p.type === "select" ? p.options!.map((o) => ({ v: o.v, l: tl(o.l) })) : (refs?.[p.source!] ?? []);
      const cur = val == null ? "" : String(val); const known = opts.some((o) => o.v === cur);
      const first = p.optional ? `<option value="" ${cur === "" ? "selected" : ""}>${esc(t("au.live.any"))}</option>` : p.type === "ref" ? `<option value="" ${cur === "" ? "selected" : ""}>${esc(t("au.live.pick"))}…</option>` : "";
      const stale = cur && !known ? `<option value="${esc(cur)}" selected>${esc(t("au.live.unknownRef"))}</option>` : "";
      const empty = p.type === "ref" && !opts.length ? `<p class="muted au-p__rd">${esc(t(`au.live.noRefs.${p.source}`))}</p>` : "";
      return `${lab}<div class="field"><select id="${esc(id)}" data-param="${esc(p.key)}">${first}${stale}${opts.map((o) => `<option value="${esc(o.v)}" ${o.v === cur ? "selected" : ""}>${esc(o.l)}</option>`).join("")}</select></div>${empty}`;
    }
    const ty = p.type === "number" ? "number" : p.type === "time" ? "time" : p.type === "date" ? "date" : "text";
    return `${lab}<div class="field"><input id="${esc(id)}" data-param="${esc(p.key)}" type="${ty}" value="${esc(val == null ? "" : String(val))}" ${p.min != null ? `min="${p.min}"` : ""} ${p.max != null ? `max="${p.max}"` : ""} maxlength="120"></div>`;
  }
  function condInput(e: Expr): string {
    if (e.kind !== "test") return `<label>${esc(t("au.live.cond"))}</label><p class="au-p__rd">${esc(exprText(e))}</p><button type="button" class="btn btn--ghost btn--sm" data-act="condReset">${esc(t("au.live.condReset"))}</button>`;
    const ty = fieldTy(e.field); const f = FIELDS.find((x) => x.v === e.field); const c = e.cmp as Record<string, unknown>;
    const a = "value" in c ? String(c.value ?? "") : "lo" in c ? String(c.lo ?? "") : "text" in c ? String(c.text ?? "") : ""; const b = "hi" in c ? String(c.hi ?? "") : "";
    const needsVal = !["isAvailable", "isUnavailable"].includes(e.cmp.op);
    return `<label for="cf-field">${esc(t("au.live.field"))}</label><div class="field"><select id="cf-field" data-cond="field">${FIELDS.map((x) => `<option value="${esc(x.v)}" ${x.v === e.field ? "selected" : ""}>${esc(tl(x.l))}</option>`).join("")}</select></div>
      ${f?.subject ? `<label for="cf-subject">${esc(t("au.live.subject"))}</label><div class="field"><select id="cf-subject" data-cond="subject"><option value="">${esc(t("au.live.pick"))}…</option>${(refs?.projects ?? []).map((o) => `<option value="${esc(o.v)}" ${o.v === e.subject ? "selected" : ""}>${esc(o.l)}</option>`).join("")}</select></div>` : ""}
      <label for="cf-op">${esc(t("au.live.op"))}</label><div class="field"><select id="cf-op" data-cond="op">${OPS.filter((o) => o.ty.includes(ty)).map((o) => `<option value="${esc(o.v)}" ${o.v === e.cmp.op ? "selected" : ""}>${esc(tl(o.l))}</option>`).join("")}</select></div>
      ${needsVal ? (ty === "bool" ? `<label for="cf-a">${esc(t("au.live.value"))}</label><div class="field"><select id="cf-a" data-cond="a"><option value="true" ${a === "true" ? "selected" : ""}>${esc(t("au.tri.true"))}</option><option value="false" ${a === "false" ? "selected" : ""}>${esc(t("au.tri.false"))}</option></select></div>`
        : `<label for="cf-a">${esc(t("au.live.value"))}</label><div class="field"><input id="cf-a" data-cond="a" type="${ty === "number" ? "number" : "text"}" value="${esc(a)}" maxlength="60"></div>${e.cmp.op === "between" ? `<label for="cf-b">${esc(t("au.live.value2"))}</label><div class="field"><input id="cf-b" data-cond="b" type="number" value="${esc(b)}"></div>` : ""}`) : ""}`;
  }

  // ── partial refresh ──
  const refreshPanel = () => { const p = $("#au-panel", view); if (p && work) p.innerHTML = panel(); };
  const refreshSide = () => { const s = $(".au__side", view); if (s) s.innerHTML = flowList() + library(); };
  function refreshCanvas() {
    if (!work) return full();
    if (v !== "editor") { const m = $(".au__main", view); if (m) m.innerHTML = listView(); refreshPanel(); refreshSide(); return; }
    const focused = (document.activeElement as HTMLElement | null)?.dataset?.node;
    const wd = $("#au-world", view); if (!wd) return full();
    wd.innerHTML = `<svg class="au-edges" id="au-edges" aria-hidden="true"></svg>${work.graph.nodes.map(nodeHtml).join("")}`;
    drawEdges(); drawMini(); refreshPanel(); refreshSide();
    $$("[data-act=undo],[data-act=redo]", view).forEach((b) => ((b as HTMLButtonElement).disabled = b.dataset.act === "undo" ? !past.length : !future.length));
    if (focused) ($(`[data-node="${CSS.escape(String(focused))}"]`, view) as HTMLElement | null)?.focus({ preventScroll: true });
  }
  /** Validation / run results changed: redraw without losing an input's focus in the panel. */
  function refreshDecor() {
    const ae = document.activeElement as HTMLElement | null; const inPanel = ae && $("#au-panel", view)?.contains(ae) && ae.matches("input, textarea, select");
    if (v === "editor") { const wd = $("#au-world", view); if (wd && work) { const f = ae?.dataset?.node; wd.innerHTML = `<svg class="au-edges" id="au-edges" aria-hidden="true"></svg>${work.graph.nodes.map(nodeHtml).join("")}`; drawEdges(); drawMini(); if (f) ($(`[data-node="${CSS.escape(String(f))}"]`, view) as HTMLElement | null)?.focus({ preventScroll: true }); } }
    else if (v === "list") { const m = $(".au__main", view); if (m && work) m.innerHTML = listView(); }
    if (!inPanel) refreshPanel();
  }

  // ── edit operations ──
  function addNode(type: string, at?: { x: number; y: number }) {
    if (!work) return; if (work.graph.nodes.length >= MAX_NODES) { toast(t("au.issue.tooLarge")); return; }
    const s = UI.find((x) => x.id === type); if (!s) return;
    const c = $("#au-canvas", view); const r = c?.getBoundingClientRect();
    const p = at ?? (r ? { x: (r.width / 2 - px) / k - NW / 2, y: (r.height / 2 - py) / k - NH / 2 } : { x: 100, y: 100 });
    const n: GNode = { id: `n${rnd()}`, spec: s.make(), x: Math.round(p.x / 10) * 10, y: Math.round(p.y / 10) * 10 };
    while (work.graph.nodes.some((m) => Math.abs(pos(m).x - (n.x ?? 0)) < 20 && Math.abs(pos(m).y - (n.y ?? 0)) < 20)) { n.x! += 30; n.y! += 30; }
    commit(() => work!.graph.nodes.push(n)); sel = { node: n.id }; refreshCanvas(); toast(t("au.added", { n: tl(s.label) }));
    requestAnimationFrame(() => ($(`[data-node="${CSS.escape(n.id)}"]`, view) as HTMLElement | null)?.focus());
  }
  function removeNode(id: string) { const n = node(id); if (!n || !work) return; commit(() => { work!.graph.nodes = work!.graph.nodes.filter((x) => x.id !== id); work!.graph.edges = work!.graph.edges.filter((e) => e.from !== id && e.to !== id); }); sel = {}; refreshCanvas(); toast(t("au.removed", { n: tl(ui(n.spec.type).label) })); }
  function reaches(a: string, b: string): boolean { const seen = new Set<string>(); const st = [a]; while (st.length) { const x = st.pop()!; if (x === b) return true; if (seen.has(x)) continue; seen.add(x); work!.graph.edges.filter((e) => e.from === x).forEach((e) => st.push(e.to)); } return false; }
  function defaultPort(from: string): Port | null {
    const n = node(from); const ports = n ? info(n.spec.type)?.ports ?? [] : []; if (!ports.length) return null;
    const used = new Set(work!.graph.edges.filter((e) => e.from === from).map((e) => e.port));
    if (ports.includes("true")) return used.has("true") && !used.has("false") ? "false" : "true";
    return ports[0];
  }
  function connect(from: string, to: string, port?: Port | null) {
    if (!work) return false; const p = port ?? defaultPort(from); const b = node(to);
    const why = !p ? "fromTerminal" : from === to ? "selfLoop" : !b ? "badEdge" : kindOf(b) === "trigger" ? "intoTrigger" : work.graph.edges.some((e) => e.from === from && e.to === to && e.port === p) ? "dupEdge" : reaches(to, from) ? "cycle" : null;
    if (why) { toast(issueText(why)); const el = $(`[data-node="${CSS.escape(to)}"]`, view); el?.classList.add("is-deny"); setTimeout(() => el?.classList.remove("is-deny"), 700); return false; }
    commit(() => work!.graph.edges.push({ id: `e${rnd()}${rnd()}`, from, to, port: p! })); refreshCanvas(); return true;
  }
  function unlink(eid: string) { if (!work) return; commit(() => (work!.graph.edges = work!.graph.edges.filter((e) => e.id !== eid))); if (sel.edge === eid) sel = {}; refreshCanvas(); }
  function setSpec(n: GNode, patch: Record<string, unknown>) { commit(() => { n.spec = { ...(n.spec as Record<string, unknown>), ...patch } as Spec; }); }

  // ── persistence (engine) ──
  async function save(): Promise<boolean> {
    if (!work || busy) return false; busy = true;
    try {
      const res = await commands.automationSave({ id: work.id, baseVersion: work.version, name: work.name.trim() || t("au.untitled"), description: work.description, enabled: work.enabled, graph: work.graph, policy: work.policy });
      const wasNew = !work.id; work = toWork(res.workflow); curId = work.id; dirty = false; issues = res.issues;
      toast(res.issues.some((i) => i.severity === "error") ? t("au.live.savedInvalid") : t("au.live.savedToast"));
      await loadList(); if (wasNew) router.go(`#/automations/${v}/${curId}`, { replace: true });
      return true;
    } catch (e) {
      const k2 = errKey(e); toast(t(k2));
      if (k2 === "errors.automation.conflict") { const ok = await confirmDialog({ title: t("au.live.conflict"), body: `<p>${esc(t("au.live.conflictBody"))}</p>`, confirm: t("au.live.reload") }); if (ok && curId) { await openFlow(curId); full(); } }
      return false;
    } finally { busy = false; refreshPanel(); refreshSide(); }
  }
  async function leave(): Promise<boolean> {
    if (!dirty) return true;
    const ok = await confirmDialog({ title: t("au.live.unsavedTitle"), body: `<p>${esc(t("au.live.unsavedBody", { n: work?.name ?? "" }))}</p>`, confirm: t("au.live.discard"), danger: true });
    return ok;
  }
  async function selectFlow(id: string) { if (id === curId) return; if (!(await leave())) return; await openFlow(id); router.go(`#/automations/${v}/${id}`, { replace: true }); full(); requestAnimationFrame(fit); }

  async function runNow() {
    if (!work?.id || dirty || busy) return; busy = true; refreshPanel();
    try { const id = await commands.automationRun(work.id); toast(t("au.live.started", { n: work.name })); await refreshRuns(); activeRun = runs.find((r) => r.id === id) ?? activeRun; }
    catch (e) { toast(t(errKey(e))); }
    finally { busy = false; refreshDecor(); }
  }
  async function cancelRun() { if (!activeRun) return; try { await commands.automationCancel(activeRun.id); toast(t("au.stopped")); } catch (e) { toast(t(errKey(e))); } }
  async function dryRun() {
    if (!work || busy) return; busy = true;
    try { dry = await commands.automationDryRun(work.graph, work.policy); activeRun = null; } catch (e) { toast(t(errKey(e))); }
    finally { busy = false; refreshDecor(); }
  }
  async function approve(token: string) {
    const p = (autoState().overview?.pending ?? []).find((x) => x.token === token); if (!p) return;
    const n = node(p.nodeId); const label = n ? tl(ui(n.spec.type).label) : tl(ui(p.spec).label);
    const ok = await confirmDialog({ title: t("au.live.approveTitle"), confirm: t("au.live.approve"), detail: t("au.live.approveNote"),
      body: `<p>${esc(t("au.live.approveBody", { w: p.workflowName, v: p.workflowVersion }))}</p><ul class="dlg__files"><li><b>${esc(label)}</b>${p.target ? ` — ${esc(p.target)}` : ""}</li><li>${esc(key(p.effect, "au.fx"))}${p.planSteps != null ? ` · ${esc(t("au.live.planSteps", { n: p.planSteps }))}` : ""}</li>${p.warnings.map((x) => `<li>${esc(key(x, "au.note"))}</li>`).join("")}</ul>` });
    if (!ok) return;
    try { await commands.automationApprove(token); toast(t("au.live.approved")); } catch (e) { toast(t(errKey(e))); }
    void reloadAuto();
  }
  async function deny(token: string) { try { await commands.automationDeny(token); toast(t("au.live.denied")); } catch (e) { toast(t(errKey(e))); } void reloadAuto(); }

  // ── runs view ──
  function runsView() {
    const focusId = route.params.sel;
    const rows = allRuns.filter((r) => !focusId || !/^wf[0-9a-f]{16}$/.test(focusId) || r.workflowId === focusId);
    const head = `<div class="au-p__acts"><button type="button" class="btn btn--ghost btn--sm" data-act="clearHist" ${rows.length ? "" : "disabled"}>${esc(t("au.live.clearHist"))}</button>${focusId ? `<a class="linkbtn" href="#/automations/runs">${esc(t("au.live.allFlows"))}</a>` : ""}</div>`;
    if (!rows.length) return `${head}<div class="lstate" role="status"><svg class="i" aria-hidden="true"><use href="#i-info"/></svg><h3>${esc(t("au.noRuns"))}</h3><p>${esc(t("au.live.runsNote"))}</p></div>`;
    return `${head}<div class="au-runs">${rows.map((r, i) => `<details class="au-runcard" ${i === 0 ? "open" : ""}><summary><span class="au-rs au-rs--${esc(rsClass(r.status))}">${esc(t(`au.rs2.${r.status}`))}</span><b>${esc(r.workflowName)}</b><span class="muted">${esc(t(`au.origin.${r.origin}`))} · ${esc(tl(ui(r.trigger).label))} · ${esc(when(r.startedAt, { weekday: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }))} · ${esc(t("au.nSteps", { n: r.steps.length }))}${r.error ? ` · ${esc(t(`au.err.${/^[a-zA-Z]+$/.test(r.error) ? r.error : "internal"}`))}` : ""}</span></summary>
      ${r.evidence ? `<p class="muted">${esc(t("au.live.evidence", { e: ev(r.evidence) }))}</p>` : ""}${stepList(r, [])}</details>`).join("")}</div>`;
  }
  async function loadAllRuns() { try { allRuns = await commands.automationListRuns(null, 100); } catch (e) { allRuns = []; toast(t(errKey(e))); } }

  // ── events ──
  let drag: { id: string; sx: number; sy: number; ox: number; oy: number; moved: boolean; snap: string } | null = null;
  let pan: { sx: number; sy: number; ox: number; oy: number; moved: boolean } | null = null;
  let wire: { from: string } | null = null; let clickWire: string | null = null;
  const toWorld = (cx: number, cy: number) => { const r = $("#au-canvas", view)!.getBoundingClientRect(); return { x: (cx - r.left - px) / k, y: (cy - r.top - py) / k }; };

  const onDown = (e: PointerEvent) => {
    if (v !== "editor" || e.button !== 0 || !work) return;
    const tg = e.target as Element; if (!tg.closest("#au-canvas")) return;
    const out = tg.closest("[data-out]") as HTMLElement | null; if (out) { e.preventDefault(); wire = { from: out.dataset.out! }; return; }
    const inp = tg.closest("[data-in]") as HTMLElement | null; if (inp && clickWire) { connect(clickWire, inp.dataset.in!); clickWire = null; return; }
    const nd = tg.closest("[data-node]") as HTMLElement | null;
    if (nd) { const n = node(nd.dataset.node)!; drag = { id: n.id, sx: e.clientX, sy: e.clientY, ox: pos(n).x, oy: pos(n).y, moved: false, snap: snapshot() }; return; }
    if (tg.closest(".au-tools, .au-mini")) return;
    pan = { sx: e.clientX, sy: e.clientY, ox: px, oy: py, moved: false };
  };
  const onMove = (e: PointerEvent) => {
    if (drag) { const dx = (e.clientX - drag.sx) / k, dy = (e.clientY - drag.sy) / k; if (!drag.moved && Math.hypot(dx, dy) < 3) return; drag.moved = true;
      const n = node(drag.id)!; n.x = Math.round((drag.ox + dx) / 10) * 10; n.y = Math.round((drag.oy + dy) / 10) * 10;
      const el = $(`[data-node="${CSS.escape(n.id)}"]`, view); if (el) { el.style.transform = `translate(${n.x}px,${n.y}px)`; el.classList.add("is-drag"); } drawEdges(); return; }
    if (wire) { const a = node(wire.from); if (a) drawEdges({ a: portOut(a), b: toWorld(e.clientX, e.clientY) }); return; }
    if (pan) { const dx = e.clientX - pan.sx, dy = e.clientY - pan.sy; if (Math.hypot(dx, dy) > 3) pan.moved = true; if (pan.moved) { px = pan.ox + dx; py = pan.oy + dy; applyTransform(); $("#au-canvas", view)?.classList.add("is-panning"); } }
  };
  const onUp = (e: PointerEvent) => {
    if (drag) { const d = drag; drag = null; $(`[data-node="${CSS.escape(d.id)}"]`, view)?.classList.remove("is-drag");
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
    const b = tg.closest("[data-flow],[data-add],[data-act],[data-unlink],[data-pick],[data-approve],[data-deny]") as HTMLElement | null; if (!b) return;
    if (b.dataset.flow) return void selectFlow(b.dataset.flow);
    if (b.dataset.add) return addNode(b.dataset.add);
    if (b.dataset.unlink) return unlink(b.dataset.unlink);
    if (b.dataset.approve) return void approve(b.dataset.approve);
    if (b.dataset.deny) return void deny(b.dataset.deny);
    if (b.dataset.pick) { sel = { node: b.dataset.pick }; refreshCanvas(); if (v === "editor") ($(`[data-node="${CSS.escape(b.dataset.pick)}"]`, view) as HTMLElement | null)?.focus(); return; }
    const a = b.dataset.act; const n = node(sel.node);
    if (a === "undo") undo(); else if (a === "redo") redo();
    else if (a === "zin") zoomAt(1.2); else if (a === "zout") zoomAt(1 / 1.2); else if (a === "fit") fit();
    else if (a === "mini") { showMini = !showMini; const m = $("#au-mini", view); if (m) m.hidden = !showMini; b.setAttribute("aria-pressed", String(showMini)); drawMini(); }
    else if (a === "delnode" && n) removeNode(n.id);
    else if (a === "dupnode" && n && work) { if (work.graph.nodes.length >= MAX_NODES) { toast(t("au.issue.tooLarge")); return; } const c: GNode = { ...clone(n), id: `n${rnd()}`, x: pos(n).x + 30, y: pos(n).y + 90 }; commit(() => work!.graph.nodes.push(c)); sel = { node: c.id }; refreshCanvas(); }
    else if (a === "desel") { const was = sel.node; sel = {}; refreshCanvas(); if (was) ($(`[data-node="${CSS.escape(was)}"]`, view) as HTMLElement | null)?.focus(); }
    else if (a === "condReset" && n) { setSpec(n, { expr: clone(DEFAULT_EXPR) }); refreshCanvas(); }
    else if (a === "save") void save();
    else if (a === "discard") { void (async () => { dirty = false; work = null; curId = null; await loadList(); if (list[0]) await openFlow(list[0].id); full(); })(); }
    else if (a === "copy" && work?.id) { void (async () => { if (!(await leave())) return; try { const c = await commands.automationDuplicate(work!.id!); toast(t("au.copied", { n: c.name })); await loadList(); dirty = false; await selectFlow(c.id); } catch (er) { toast(t(errKey(er))); } })(); }
    else if (a === "delflow" && work?.id) { const id = work.id; void confirmDialog({ title: t("au.deleteFlow"), body: `<p>${esc(t("au.live.deleteBody", { n: work.name }))}</p>`, confirm: t("au.delete"), danger: true }).then(async (ok) => { if (!ok) return; try { await commands.automationDelete(id); dirty = false; await loadList(); await openFlow(list[0]?.id ?? null); router.go(`#/automations/${v}${curId ? `/${curId}` : ""}`, { replace: true }); full(); } catch (er) { toast(t(errKey(er))); } }); }
    else if (a === "new") { void (async () => { if (!(await leave())) return; await openFlow(null); work = blank(); dirty = true; validateNow(); full(); requestAnimationFrame(fit); })(); }
    else if (a === "dry") void dryRun(); else if (a === "run") void runNow(); else if (a === "stop") void cancelRun();
    else if (a === "clearHist") { const wf = route.params.sel && /^wf[0-9a-f]{16}$/.test(route.params.sel) ? route.params.sel : null; void confirmDialog({ title: t("au.live.clearHist"), body: `<p>${esc(t("au.live.clearHistBody"))}</p>`, confirm: t("au.live.clearHist"), danger: true }).then(async (ok) => { if (!ok) return; try { const nn = await commands.automationClearHistory(wf); toast(t("au.live.cleared", { n: nn })); await loadAllRuns(); full(); } catch (er) { toast(t(errKey(er))); } }); }
  };
  const onChange = (e: Event) => {
    const tg = e.target as HTMLInputElement | HTMLSelectElement;
    if (tg.matches("[data-tpl]") && tg.value) { const id = tg.value; void (async () => { if (!(await leave())) { tg.value = ""; return; } try { const w = await commands.automationCreateFromTemplate(id, lang()); const tp = templates.find((x) => x.id === id); toast(t("au.live.fromTplDone", { n: w.name }) + (tp?.needs.length ? ` ${tp.needs.map((x) => key(x, "au.need")).join(" ")}` : "")); await loadList(); dirty = false; curId = null; await selectFlow(w.id); } catch (er) { toast(t(errKey(er))); } })(); return; }
    if (tg.id === "au-paused") { void commands.automationSetPaused((tg as HTMLInputElement).checked).then(() => reloadAuto()).catch((er) => toast(t(errKey(er)))); return; }
    if (!work) return;
    const n = node(sel.node);
    if (tg.matches("[data-connect]") && tg.value && n) { const portSel = $<HTMLSelectElement>("[data-port]", view); connect(n.id, tg.value, (portSel?.value as Port | undefined) ?? null); return; }
    if (tg.dataset.param && n) {
      const p = ui(n.spec.type).params.find((x) => x.key === tg.dataset.param); if (!p) return; let val: unknown = tg.value;
      if (p.type === "number" || (p.type === "ref" && p.source === "roots")) { const raw = Number(tg.value); val = Number.isFinite(raw) ? Math.min(p.max ?? 4294967295, Math.max(p.min ?? 0, Math.round(raw))) : 0; }
      else if (p.optional && tg.value === "") val = null;
      else if (p.type === "text") val = tg.value.slice(0, 120);
      setSpec(n, { [p.key]: val }); const id = tg.id; refreshCanvas(); ($(`#${CSS.escape(id)}`, view) as HTMLElement | null)?.focus(); return;
    }
    if (tg.dataset.cond && n && n.spec.type === "condition" && n.spec.expr.kind === "test") {
      const ex = clone(n.spec.expr) as Extract<Expr, { kind: "test" }>; const which = tg.dataset.cond;
      if (which === "field") { ex.field = tg.value as Field; const ty = fieldTy(ex.field); if (!OPS.find((o) => o.v === ex.cmp.op)?.ty.includes(ty)) ex.cmp = makeCmp(ty === "number" ? "gt" : "eq", ty, ty === "bool" ? "true" : "", ""); ex.subject = FIELDS.find((x) => x.v === ex.field)?.subject ? ex.subject ?? null : null; }
      else if (which === "subject") ex.subject = tg.value || null;
      else { const ty = fieldTy(ex.field); const opV = which === "op" ? (tg.value as Cmp["op"]) : ex.cmp.op;
        const a = which === "a" ? tg.value : ($<HTMLInputElement>("#cf-a", view)?.value ?? ""); const b = which === "b" ? tg.value : ($<HTMLInputElement>("#cf-b", view)?.value ?? "");
        ex.cmp = makeCmp(opV, ty, a, b); }
      setSpec(n, { expr: ex }); const id = tg.id; refreshCanvas(); ($(`#${CSS.escape(id)}`, view) as HTMLElement | null)?.focus(); return;
    }
    if (tg.dataset.policy) { const key2 = tg.dataset.policy as keyof Policy; const raw = Number(tg.value); commit(() => { work!.policy[key2] = Number.isFinite(raw) ? Math.max(0, Math.min(86400, Math.round(raw))) : 0; }); refreshSide(); return; }
    if (tg.id === "au-enabled") {
      const on = (tg as HTMLInputElement).checked;
      if (work.id && !dirty) { void commands.automationSetEnabled(work.id, on).then(async () => { work!.enabled = on; await loadList(); refreshSide(); toast(t(on ? "au.live.enabledOn" : "au.live.enabledOff")); }).catch((er) => { (tg as HTMLInputElement).checked = !on; toast(t(errKey(er))); }); }
      else { commit(() => (work!.enabled = on)); refreshSide(); refreshPanel(); }
      return;
    }
    if (tg.id === "au-name" || tg.id === "au-desc") { const val = tg.value.trim(); commit(() => { if (tg.id === "au-name") work!.name = val.slice(0, 60) || t("au.untitled"); else work!.description = val.slice(0, 200); }); refreshSide(); }
  };
  const onInput = (e: Event) => { const tg = e.target as HTMLInputElement; if (tg.id === "au-libq") { libQ = tg.value; const s = $(".au__side", view)!; const p0 = tg.selectionStart; s.innerHTML = flowList() + library(); const n = $<HTMLInputElement>("#au-libq", view)!; n.focus(); n.setSelectionRange(p0, p0); } };
  const onKey = (e: KeyboardEvent) => {
    const tg = e.target as HTMLElement; const typing = tg.matches("input, textarea, select");
    if ((e.ctrlKey || e.metaKey) && view.contains(tg)) {
      if (e.key.toLowerCase() === "s") { e.preventDefault(); void save(); return; }
      if (!typing && e.key.toLowerCase() === "z" && !e.shiftKey) { e.preventDefault(); undo(); return; }
      if (!typing && (e.key.toLowerCase() === "y" || (e.key.toLowerCase() === "z" && e.shiftKey))) { e.preventDefault(); redo(); return; }
      if (!typing && e.key.toLowerCase() === "d" && sel.node) { e.preventDefault(); ($("[data-act=dupnode]", view) as HTMLElement | null)?.click(); return; }
    }
    const id = tg.dataset?.node; if (!id || typing || !work) return;
    const n = node(id); if (!n) return; const step = e.shiftKey ? 50 : 10;
    const mv: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    if (mv[e.key]) { e.preventDefault(); e.stopPropagation(); commit(() => { n.x = pos(n).x + mv[e.key][0]; n.y = pos(n).y + mv[e.key][1]; }); const el = $(`[data-node="${CSS.escape(id)}"]`, view)!; el.style.transform = `translate(${n.x}px,${n.y}px)`; drawEdges(); drawMini(); $$("[data-act=undo]", view).forEach((b) => ((b as HTMLButtonElement).disabled = false)); refreshSide(); return; }
    if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); const i = work.graph.nodes.findIndex((x) => x.id === id); removeNode(id); const nx = work.graph.nodes[Math.min(i, work.graph.nodes.length - 1)]; if (nx) ($(`[data-node="${CSS.escape(nx.id)}"]`, view) as HTMLElement | null)?.focus(); else $("#au-canvas", view)?.focus(); return; }
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); sel = { node: id }; refreshCanvas(); ($("#au-panel input, #au-panel select, #au-panel button", view) as HTMLElement | null)?.focus(); return; }
    if (e.key === "Escape") { sel = {}; refreshCanvas(); }
  };
  const onDragStart = (e: DragEvent) => { const b = (e.target as Element).closest("[data-add]") as HTMLElement | null; if (b) e.dataTransfer?.setData("text/s-node", b.dataset.add!); };
  const onDragOver = (e: DragEvent) => { if ((e.target as Element).closest("#au-canvas")) e.preventDefault(); };
  const onDrop = (e: DragEvent) => { const id = e.dataTransfer?.getData("text/s-node"); if (!id || !(e.target as Element).closest("#au-canvas")) return; e.preventDefault(); const w = toWorld(e.clientX, e.clientY); addNode(id, { x: w.x - NW / 2, y: w.y - NH / 2 }); };
  const onResize = () => drawMini();

  view.addEventListener("pointerdown", onDown); window.addEventListener("pointermove", onMove); window.addEventListener("pointerup", onUp);
  view.addEventListener("wheel", onWheel, { passive: false }); view.addEventListener("click", onClick); view.addEventListener("change", onChange); view.addEventListener("input", onInput);
  view.addEventListener("keydown", onKey); view.addEventListener("dragstart", onDragStart); view.addEventListener("dragover", onDragOver); view.addEventListener("drop", onDrop); window.addEventListener("resize", onResize);
  const offLang = store.subscribe((_s, ch) => { if (ch.includes("lang")) shell(); });

  // engine changes (coalesced by S): refresh the list, runs and pending approvals; never overwrite unsaved edits
  let lastSig = "";
  const offAuto = onAuto((s) => {
    if (destroyed || !s.overview) return;
    const sig = JSON.stringify([s.overview.workflows, s.overview.enabled, s.overview.paused, s.overview.running, s.overview.pending.map((p) => p.token), s.overview.last?.id, s.overview.last?.status, s.overview.last?.steps.length]);
    if (sig === lastSig) return; lastSig = sig;
    void (async () => {
      await loadList(); if (v === "runs") { await loadAllRuns(); full(); return; }
      await refreshRuns(); refreshSide(); refreshDecor();
    })();
  });

  shell();
  void (async () => {
    try { await loadStatic(); await loadRefs(); await loadList(); } catch (e) { loadErr = errKey(e); }
    if (destroyed) return;
    if (!curId && list[0]) curId = list[0].id;
    if (curId) await openFlow(curId);
    if (v === "runs") await loadAllRuns();
    full(); if (v === "editor") requestAnimationFrame(fit);
  })();
  (window as unknown as { __sau: unknown }).__sau = { work: () => work, issues: () => issues, dirty: () => dirty, run: () => activeRun, dry: () => dry, list: () => list, addNode, connect, save, past: () => past.length, future: () => future.length };

  return {
    update(r: Route) {
      const nv = (VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "editor";
      const nid = r.params.sel && /^wf[0-9a-f]{16}$/.test(r.params.sel) ? r.params.sel : curId;
      route = r; const changedView = nv !== v; v = nv;
      void (async () => {
        if (nid && nid !== curId && v !== "runs") { if (!(await leave())) { router.go(`#/automations/${v}/${curId ?? ""}`, { replace: true }); return; } await openFlow(nid); }
        if (v === "runs") await loadAllRuns();
        if (changedView) shell(); else full(); if (v === "editor") requestAnimationFrame(fit);
      })();
    },
    destroy() {
      destroyed = true; clearTimeout(vTimer);
      if (dirty) toast(t("au.live.leftUnsaved"));
      view.removeEventListener("pointerdown", onDown); window.removeEventListener("pointermove", onMove); window.removeEventListener("pointerup", onUp);
      view.removeEventListener("wheel", onWheel); view.removeEventListener("click", onClick); view.removeEventListener("change", onChange); view.removeEventListener("input", onInput);
      view.removeEventListener("keydown", onKey); view.removeEventListener("dragstart", onDragStart); view.removeEventListener("dragover", onDragOver); view.removeEventListener("drop", onDrop); window.removeEventListener("resize", onResize);
      offLang(); offAuto(); offVoice();
    },
  };
}
