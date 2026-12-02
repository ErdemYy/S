// System — Hardware Laboratory. A technical review studio: the sample build sits on a turntable
// (lazy three.js), a datasheet panel reads the selected part, and an instrument rail switches to
// Processes, Services, Network, Ports, Docker and WSL. Everything is prototype data from world.ts.
import { store } from "../core/store";
import { t } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import type { Route } from "../core/router";
import { reduced } from "../core/motion";
import { toast } from "../components/ui";
import { av, tl, pageHead, stateSwitch, stateView, asLoadState, confirmDialog, gb, num } from "../components/intel";
import { parts, processes as P0, KERNEL_MB, RAM_USED_MB, services, ports, network, containers, dockerImages, DOCKER_VOLUMES_MB, wsl, type PartId, type Proc, type LoadState } from "../data/world";
import { byId as projectById } from "../data/projects";
import type { RuntimeApi } from "../three/runtime";

const VIEWS = ["hardware", "processes", "services", "network", "ports", "docker", "wsl"] as const;
type View = (typeof VIEWS)[number];
const ICON: Record<View, string> = { hardware: "system", processes: "timeline", services: "automations", network: "sparkline", ports: "app", docker: "cube", wsl: "command" };
const PART_ORDER: PartId[] = ["cpu", "gpu", "ram", "ssd", "cooler", "psu", "board", "io"];

// demo session state (resets on reload)
let procs: Proc[] = [...P0];
let hwMode: "3d" | "2d" = "3d"; let exploded = false; let showLabels = true;
const pq = { q: "", app: "", kind: "all" as "all" | "user" | "system" | "project", sort: "cpu" as keyof Proc, dir: -1, group: false };

export function mountSystem(view: HTMLElement, route: Route) {
  let v: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "hardware";
  let sel = route.params.sel || ""; let part: PartId | null = null;
  let rt: RuntimeApi | null = null; let token = 0; let webgl = true;
  let load: LoadState = "available";

  const destroy3d = () => { token++; rt?.destroy(); rt = null; };

  function shell() {
    view.innerHTML = `<div class="sys" data-view="${v}">
      ${pageHead(t("sys.title"), t("sys.sub"), stateSwitch(load), t("sys.kicker"))}
      <div class="sys__body"><nav class="sys__rail" aria-label="${esc(t("sys.views"))}">${VIEWS.map((x) => `<a class="sys__railitem" href="#/system/${x}" ${x === v ? 'aria-current="page"' : ""}><svg class="i" aria-hidden="true"><use href="#i-${ICON[x]}"/></svg><span>${esc(t(`sys.v.${x}`))}</span></a>`).join("")}</nav>
      <section class="sys__main" id="sys-main" aria-label="${esc(t(`sys.v.${v}`))}"></section></div></div>`;
    renderMain();
  }

  function renderMain() {
    const m = $("#sys-main", view)!;
    if (load !== "available") { destroy3d(); m.innerHTML = stateView(load, t(`sys.v.${v}`)); return; }
    if (v === "hardware") return renderHardware(m);
    destroy3d();
    m.innerHTML = v === "processes" ? processesView() : v === "services" ? servicesView() : v === "network" ? networkView() : v === "ports" ? portsView() : v === "docker" ? dockerView() : wslView();
    if (sel) { const r = $(`[data-key="${CSS.escape(sel)}"]`, m); if (r) { r.classList.add("is-hl"); r.scrollIntoView({ block: "center" }); } }
  }

  // ── hardware ──
  function datasheet() {
    const p = part ? parts.find((x) => x.id === part)! : null;
    if (!p) return `<aside class="sheet" aria-labelledby="sheet-h"><p class="overline">${esc(t("sys.sheet"))}</p><h2 id="sheet-h">${esc(t("sys.hw.config"))}</h2><p class="sheet__spec">${esc(t("sys.hw.sample"))}</p>
      <dl class="sheet__dl">${PART_ORDER.slice(0, 4).map((id) => { const x = parts.find((y) => y.id === id)!; const m = x.metrics[0]; return `<div><dt>${esc(tl(x.name))}</dt><dd>${av(m.value)}</dd></div>`; }).join("")}</dl>
      <p class="sheet__hint">${esc(t("sys.hw.hint"))}</p></aside>`;
    return `<aside class="sheet" aria-labelledby="sheet-h"><p class="overline">${esc(t("sys.sheet"))} · ${esc(t("app.demoData"))}</p><h2 id="sheet-h">${esc(tl(p.name))}</h2><p class="sheet__spec mono">${esc(tl(p.spec))}</p>
      <dl class="sheet__dl">${p.metrics.map((m) => `<div><dt>${esc(tl(m.label))}</dt><dd>${av(m.value, { bar: m.value.s === "available" ? m.bar : undefined })}</dd></div>`).join("")}</dl>
      ${p.apps ? `<p class="overline" style="margin-top:14px">${esc(t("sys.hw.apps"))}</p><ul class="sheet__apps">${p.apps.map((a) => `<li class="tag">${esc(a)}</li>`).join("")}</ul>` : ""}
      <div class="sheet__acts">${hwMode === "3d" ? `<button type="button" class="btn btn--sm" data-hw-focus>${esc(t("ws.focusObj"))}</button>` : ""}${part === "cpu" || part === "ram" ? `<a class="btn btn--sm btn--ghost" href="#/system/processes">${esc(t("sys.v.processes"))}</a>` : ""}</div></aside>`;
  }
  function partStrip() {
    return `<ul class="partstrip" aria-label="${esc(t("sys.hw.parts"))}">${PART_ORDER.map((id) => { const p = parts.find((x) => x.id === id)!; return `<li><button type="button" data-part="${id}" aria-pressed="${id === part}">${esc(tl(p.name))}</button></li>`; }).join("")}</ul>`;
  }
  function hwBar() {
    return `<div class="stage3d__bar"><span class="proto-chip">${esc(t("sys.hw.sampleChip"))}</span>
      <div class="glassbar"><div class="seg" role="radiogroup" aria-label="${esc(t("ws.viewMode"))}"><button type="button" role="radio" data-hwmode="3d" aria-checked="${hwMode === "3d"}" ${webgl ? "" : "disabled"}>3D</button><button type="button" role="radio" data-hwmode="2d" aria-checked="${hwMode === "2d"}">${esc(t("ws.view2d"))}</button></div>
      ${hwMode === "3d" ? `<span class="glassbar__sep" aria-hidden="true"></span>
        <button type="button" class="btn btn--ghost btn--sm" data-explode aria-pressed="${exploded}">${esc(t(exploded ? "sys.hw.assemble" : "sys.hw.explode"))}</button>
        <button type="button" class="btn btn--ghost btn--sm" data-labels aria-pressed="${showLabels}">${esc(t("sys.hw.labels"))}</button>
        <span class="glassbar__sep" aria-hidden="true"></span>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="out" aria-label="${esc(t("ws.zoomOut"))}" data-tip="${esc(t("ws.zoomOut"))}"><svg class="i" aria-hidden="true"><use href="#i-minus"/></svg></button>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="in" aria-label="${esc(t("ws.zoomIn"))}" data-tip="${esc(t("ws.zoomIn"))}"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg></button>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="reset" aria-label="${esc(t("ws.reset"))}" data-tip="${esc(t("ws.reset"))}"><svg class="i" aria-hidden="true"><use href="#i-reset"/></svg></button>` : ""}</div></div>`;
  }
  function hw2d() {
    return `<div class="hw2d"><p class="plan2d__warn" ${webgl ? "hidden" : ""}>${esc(t("ws.webglMissing"))}</p><ol class="hw2d__list">${PART_ORDER.map((id) => { const p = parts.find((x) => x.id === id)!; return `<li><button type="button" data-part="${id}" aria-pressed="${id === part}"><b>${esc(tl(p.name))}</b><span class="mono">${esc(tl(p.spec))}</span><span class="hw2d__m">${av(p.metrics[0].value)}</span></button></li>`; }).join("")}</ol></div>`;
  }
  function renderHardware(m: HTMLElement) {
    destroy3d(); // the stage element is rebuilt, so the runtime is rebuilt with it (host stays valid)
    m.innerHTML = `<div class="hwlab"><div class="stage3d__view hwlab__stage" id="hw-stage" data-theme="dark">
      ${hwMode === "2d" ? hw2d() : `<div class="ws-loading" role="status">${esc(t("ws.loading"))}</div>`}
      ${hwBar()}${datasheet()}${hwMode === "3d" ? `<p class="ctl-hint">${esc(t("ws.controls"))} · ${esc(t("ws.keys"))}</p>` : ""}</div>${partStrip()}</div>`;
    const st = $("#hw-stage", m)!;
    if (hwMode === "3d") load3d(st);
  }
  async function load3d(st: HTMLElement) {
    const my = ++token;
    const [{ createRuntime, webglAvailable }, { buildHardware }] = await Promise.all([import("../three/runtime"), import("../three/hardware")]);
    if (my !== token || v !== "hardware" || hwMode !== "3d" || load !== "available") return;
    if (!webglAvailable()) { webgl = false; hwMode = "2d"; renderMain(); return; }
    const labels = Object.fromEntries(parts.map((p) => [p.id, tl(p.name)])) as Record<PartId, string>;
    try { rt = createRuntime(st, buildHardware(labels), { reduced, label: t("sys.hw.sceneLabel"), name: "hardware" }); }
    catch { webgl = false; hwMode = "2d"; renderMain(); return; }
    $(".ws-loading", st)?.remove();
    rt.setLabels(showLabels); if (exploded) rt.setExploded(true);
    rt.onSelect((id) => { if (id !== part) { part = id as PartId | null; refreshSheet(); } });
    if (part) rt.select(part);
  }
  function refreshSheet(focusSel?: string) {
    const old = $(".sheet", view); if (old) { const d = document.createElement("div"); d.innerHTML = datasheet(); old.replaceWith(d.firstElementChild!); }
    $$("[data-part]", view).forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.part === part)));
    if (focusSel) ($(focusSel, view) as HTMLElement | null)?.focus();
  }

  // ── processes ──
  function procRows() {
    const nq = pq.q.trim().toLocaleLowerCase("tr");
    let rows = procs.filter((p) => (!nq || `${p.name} ${p.app} ${p.pid}`.toLocaleLowerCase("tr").includes(nq)) && (!pq.app || p.app === pq.app) &&
      (pq.kind === "all" || (pq.kind === "system" ? p.protected : pq.kind === "project" ? !!p.project : !p.protected)));
    rows = rows.sort((a, b) => { const x = a[pq.sort], y = b[pq.sort]; return (typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y), "tr")) * pq.dir; });
    return rows;
  }
  function th(k: keyof Proc, label: string, numCol = false) {
    const cur = pq.sort === k; return `<th scope="col" aria-sort="${cur ? (pq.dir < 0 ? "descending" : "ascending") : "none"}" class="${numCol ? "num" : ""}"><button type="button" data-sort="${k}">${esc(label)}${cur ? `<span aria-hidden="true">${pq.dir < 0 ? " ↓" : " ↑"}</span>` : ""}</button></th>`;
  }
  function procRow(p: Proc) {
    const proj = p.project ? projectById(p.project) : null;
    return `<tr data-key="${p.pid}"><td><b class="mono">${esc(p.name)}</b>${p.protected ? ` <span class="tag" data-tip="${esc(t("sys.p.protectedTip"))}" tabindex="0">${esc(t("sys.p.protected"))}</span>` : ""}</td><td>${esc(p.app)}</td><td class="num mono">${p.pid}</td>
      <td class="num">${num(p.cpu, 1)} %<span class="meter meter--row" aria-hidden="true"><i style="--p:${Math.min(100, p.cpu * 20)}%"></i></span></td><td class="num">${num(p.memMB)} MB</td>
      <td>${proj ? `<a href="#/projects/${proj.id}">${esc(proj.name)}</a>` : `<span class="muted">—</span>`}</td>
      <td class="acts"><button type="button" class="btn btn--ghost btn--sm" data-kill="${p.pid}" ${p.protected ? `disabled aria-disabled="true" title="${esc(t("sys.p.protectedTip"))}"` : ""}>${esc(t("sys.p.kill"))}</button></td></tr>`;
  }
  function processesView() {
    const apps = [...new Set(procs.map((p) => p.app))].sort((a, b) => a.localeCompare(b, "tr"));
    const rows = procRows();
    const totCpu = rows.reduce((a, p) => a + p.cpu, 0), totMem = rows.reduce((a, p) => a + p.memMB, 0);
    let body = "";
    if (!rows.length) body = `<tr><td colspan="7"><div class="empty">${esc(t("sys.p.none"))} <button type="button" class="btn btn--sm" data-pclear>${esc(t("projects.clear"))}</button></div></td></tr>`;
    else if (pq.group) {
      const groups = new Map<string, Proc[]>(); rows.forEach((p) => groups.set(p.app, [...(groups.get(p.app) ?? []), p]));
      [...groups.entries()].sort((a, b) => b[1].reduce((s, p) => s + p.memMB, 0) - a[1].reduce((s, p) => s + p.memMB, 0)).forEach(([app, ps]) => {
        body += `<tr class="grp"><th scope="rowgroup" colspan="3">${esc(app)} <span class="muted">· ${ps.length}</span></th><td class="num">${num(ps.reduce((a, p) => a + p.cpu, 0), 1)} %</td><td class="num">${num(ps.reduce((a, p) => a + p.memMB, 0))} MB</td><td colspan="2"></td></tr>` + ps.map(procRow).join("");
      });
    } else body = rows.map(procRow).join("");
    return `<div class="tblview"><div class="toolbar" role="toolbar" aria-label="${esc(t("sys.p.tools"))}">
        <label class="field"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><input id="pq" type="search" value="${esc(pq.q)}" placeholder="${esc(t("sys.p.search"))}" aria-label="${esc(t("sys.p.search"))}"></label>
        <label class="field"><span class="sr-only">${esc(t("sys.p.app"))}</span><select id="papp"><option value="">${esc(t("sys.p.allApps"))}</option>${apps.map((a) => `<option ${a === pq.app ? "selected" : ""}>${esc(a)}</option>`).join("")}</select></label>
        <div class="seg" role="radiogroup" aria-label="${esc(t("sys.p.kind"))}">${(["all", "user", "project", "system"] as const).map((k) => `<button type="button" role="radio" data-pkind="${k}" aria-checked="${pq.kind === k}">${esc(t(`sys.p.k.${k}`))}</button>`).join("")}</div>
        <label class="chk"><input type="checkbox" id="pgroup" ${pq.group ? "checked" : ""}> ${esc(t("sys.p.group"))}</label></div>
      <p class="tblview__sum" role="status">${esc(t("sys.p.summary", { n: rows.length, cpu: num(totCpu, 1), mem: gb(totMem) }))}</p>
      <div class="tblwrap"><table class="dtable"><caption class="sr-only">${esc(t("sys.v.processes"))}</caption><thead><tr>${th("name", t("sys.p.name"))}${th("app", t("sys.p.app"))}${th("pid", "PID", true)}${th("cpu", "CPU", true)}${th("memMB", t("sys.p.mem"), true)}<th scope="col">${esc(t("kn.project"))}</th><th scope="col"><span class="sr-only">${esc(t("projects.more"))}</span></th></tr></thead>
      <tbody>${body}</tbody>${!pq.q && !pq.app && pq.kind === "all" ? `<tfoot><tr><td colspan="3">${esc(t("sys.p.kernel"))}</td><td></td><td class="num">${num(KERNEL_MB)} MB</td><td colspan="2" class="muted">${esc(t("sys.p.total", { mem: gb(RAM_USED_MB) }))}</td></tr></tfoot>` : ""}</table></div></div>`;
  }

  // ── other views ──
  const stateTag = (on: boolean) => `<span class="state state--${on ? "on" : "off"}">${esc(t(on ? "project.svc.running" : "project.svc.stopped"))}</span>`;
  const projLink = (id?: string) => { const p = id ? projectById(id) : null; return p ? `<a href="#/projects/${p.id}">${esc(p.name)}</a>` : `<span class="muted">—</span>`; };
  function servicesView() {
    return `<div class="tblview"><p class="tblview__sum">${esc(t("sys.s.summary", { run: services.filter((s) => s.state === "running").length, n: services.length }))}</p><div class="tblwrap"><table class="dtable"><thead><tr><th scope="col">${esc(t("sys.s.name"))}</th><th scope="col">${esc(t("sys.s.kind"))}</th><th scope="col">${esc(t("projects.col.status"))}</th><th scope="col" class="num">Port</th><th scope="col">${esc(t("kn.project"))}</th><th scope="col"><span class="sr-only">${esc(t("projects.more"))}</span></th></tr></thead><tbody>
      ${services.map((s) => `<tr data-key="${esc(s.id)}"><td><b>${esc(s.name)}</b></td><td>${esc(t(`sys.s.k.${s.kind}`))}</td><td>${stateTag(s.state === "running")}</td><td class="num mono">${s.port ? `<a href="#/system/ports/${s.port}">${s.port}</a>` : "—"}</td><td>${projLink(s.project)}</td>
      <td class="acts"><button type="button" class="btn btn--ghost btn--sm" data-svc="${esc(s.id)}" ${s.protected ? `disabled title="${esc(t("sys.p.protectedTip"))}"` : ""}>${esc(t(s.state === "running" ? "sys.s.stop" : "sys.s.start"))}</button></td></tr>`).join("")}</tbody></table></div></div>`;
  }
  function networkView() {
    return `<div class="netview"><ol class="netpath" aria-label="${esc(t("sys.v.network"))}">${network.map((n) => `<li data-key="${n.id}" class="netnode ${n.state.s === "available" ? "" : "is-off"}"><b>${esc(n.name)}</b><span>${av(n.state)}</span>${n.down ? `<span class="mono">↓ ${esc(n.down)} · ↑ ${esc(n.up!)}</span>` : ""}</li>`).join("")}</ol>
      <p class="muted">${esc(t("sys.n.note"))}</p></div>`;
  }
  function portsView() {
    return `<div class="tblview"><div class="tblwrap"><table class="dtable"><thead><tr><th scope="col" class="num">Port</th><th scope="col">${esc(t("sys.o.proto"))}</th><th scope="col">${esc(t("sys.o.addr"))}</th><th scope="col">${esc(t("sys.o.owner"))}</th><th scope="col">PID</th></tr></thead><tbody>
      ${ports.map((p) => `<tr data-key="${p.port}"><td class="num mono"><b>${p.port}</b></td><td>${p.proto}</td><td class="mono">${esc(p.addr)}</td><td>${p.container ? `<a href="#/system/docker/${p.container}">${esc(p.owner)}</a>` : esc(p.owner)}${p.protected ? ` <span class="tag">${esc(t("sys.p.protected"))}</span>` : ""}</td><td class="mono">${p.pid ? `<a href="#/system/processes/${p.pid}">${p.pid}</a>` : "—"}</td></tr>`).join("")}</tbody></table></div>
      <p class="muted">${esc(t("sys.o.note"))}</p></div>`;
  }
  function dockerView() {
    const vols = Object.entries(DOCKER_VOLUMES_MB);
    return `<div class="dockview"><section><h2 class="h-sec">${esc(t("sys.d.containers"))}</h2><ul class="cards">${containers.map((c) => `<li class="ccard" data-key="${c.id}"><div class="ccard__top"><b class="mono">${esc(c.name)}</b>${stateTag(c.state === "running")}</div><p class="mono muted">${esc(c.image)}${c.port ? ` · :${c.port}` : ""}</p><p>${projLink(c.project)}${c.provides === "local-ai" ? ` <a href="#/ai/providers">Local AI</a>` : ""}</p>
        <button type="button" class="btn btn--ghost btn--sm" data-ctr="${c.id}">${esc(t(c.state === "running" ? "sys.s.stop" : "sys.s.start"))}</button></li>`).join("")}</ul></section>
      <section><h2 class="h-sec">${esc(t("sys.d.images"))} · ${gb(dockerImages.reduce((a, i) => a + i.sizeMB, 0))}</h2><ul class="sizelist">${dockerImages.map((i) => `<li><span class="mono">${esc(i.name)}</span><span class="num">${gb(i.sizeMB)}</span></li>`).join("")}</ul></section>
      <section><h2 class="h-sec">${esc(t("sys.d.volumes"))}</h2><ul class="sizelist">${vols.map(([n, s]) => `<li><span class="mono">${esc(n)}</span><span class="num">${gb(s)}</span></li>`).join("")}</ul><a class="btn btn--sm" href="#/storage/clean">${esc(t("sys.d.toStorage"))}</a></section></div>`;
  }
  function wslView() {
    return `<div class="tblview"><div class="tblwrap"><table class="dtable"><thead><tr><th scope="col">${esc(t("sys.w.distro"))}</th><th scope="col">${esc(t("projects.col.status"))}</th><th scope="col">WSL</th><th scope="col" class="num">${esc(t("sys.w.disk"))}</th></tr></thead><tbody>
      ${wsl.map((d) => `<tr data-key="${d.name}"><td><b class="mono">${esc(d.name)}</b></td><td>${stateTag(d.state === "running")}</td><td>${d.version}</td><td class="num">${gb(d.sizeMB)}</td></tr>`).join("")}</tbody></table></div><p class="muted">${esc(t("sys.w.note"))}</p></div>`;
  }

  // ── events ──
  const onClick = async (e: Event) => {
    const el = e.target as HTMLElement;
    const pb = el.closest("[data-part]") as HTMLElement | null;
    if (pb) { const id = pb.dataset.part as PartId; part = part === id ? null : id; rt?.select(part); refreshSheet(`[data-part="${id}"]`); return; }
    const hm = el.closest("[data-hwmode]") as HTMLElement | null; if (hm) { const m = hm.dataset.hwmode as "3d" | "2d"; if (m !== hwMode) { hwMode = m; renderMain(); ($(`[data-hwmode="${m}"]`, view) as HTMLElement | null)?.focus(); } return; }
    if (el.closest("[data-explode]")) { exploded = !exploded; rt?.setExploded(exploded); const b = $("[data-explode]", view)!; b.setAttribute("aria-pressed", String(exploded)); b.textContent = t(exploded ? "sys.hw.assemble" : "sys.hw.explode"); return; }
    if (el.closest("[data-labels]")) { showLabels = !showLabels; rt?.setLabels(showLabels); $("[data-labels]", view)!.setAttribute("aria-pressed", String(showLabels)); return; }
    const cam = el.closest("[data-cam]") as HTMLElement | null; if (cam && rt) { const c = cam.dataset.cam; if (c === "in") rt.zoom(0.8); else if (c === "out") rt.zoom(1.25); else rt.reset(); return; }
    if (el.closest("[data-hw-focus]") && rt && part) { rt.focus(part); return; }
    const srt = el.closest("[data-sort]") as HTMLElement | null; if (srt) { const k = srt.dataset.sort as keyof Proc; if (pq.sort === k) pq.dir = -pq.dir as 1 | -1; else { pq.sort = k; pq.dir = k === "name" || k === "app" ? 1 : -1; } renderMain(); ($(`[data-sort="${k}"]`, view) as HTMLElement | null)?.focus(); return; }
    const pk = el.closest("[data-pkind]") as HTMLElement | null; if (pk) { pq.kind = pk.dataset.pkind as typeof pq.kind; renderMain(); ($(`[data-pkind="${pq.kind}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (el.closest("[data-pclear]")) { pq.q = ""; pq.app = ""; pq.kind = "all"; renderMain(); ($("#pq", view) as HTMLElement | null)?.focus(); return; }
    const kill = el.closest("[data-kill]") as HTMLElement | null;
    if (kill) {
      const p = procs.find((x) => x.pid === +kill.dataset.kill!); if (!p) return;
      const okd = await confirmDialog({ title: t("sys.p.killTitle", { name: p.name }), danger: true, confirm: t("sys.p.killConfirm"),
        body: `<p>${esc(t("sys.p.killBody", { name: p.name, pid: p.pid, app: p.app }))}</p><ul class="kv-list"><li>${esc(t("sys.p.mem"))}: <b>${num(p.memMB)} MB</b></li><li>${esc(t("sys.p.killRisk"))}</li></ul>`, detail: t("sys.p.killNote") });
      if (okd) { procs = procs.filter((x) => x.pid !== p.pid); renderMain(); toast(t("sys.p.killed", { name: p.name })); ($("#pq", view) as HTMLElement | null)?.focus(); }
      return;
    }
    const svc = el.closest("[data-svc],[data-ctr]") as HTMLElement | null;
    if (svc) { const name = svc.closest("tr,li")?.querySelector("b")?.textContent ?? ""; const okd = await confirmDialog({ title: t("sys.s.confirmTitle", { name }), confirm: t("sys.s.confirm"), body: `<p>${esc(t("sys.s.confirmBody"))}</p>`, detail: t("sys.p.killNote") }); if (okd) toast(t("cmd.protoToast", { label: name })); return; }
    if (el.closest("[data-demo-retry]")) { load = "available"; shell(); return; }
  };
  const onInput = (e: Event) => { const i = e.target as HTMLInputElement; if (i.id === "pq") { pq.q = i.value; const pos = i.selectionStart; renderMain(); const n = $("#pq", view) as HTMLInputElement; n.focus(); n.setSelectionRange(pos, pos); } };
  const onChange = (e: Event) => {
    const s = e.target as HTMLSelectElement | HTMLInputElement;
    if (s.id === "papp") { pq.app = s.value; renderMain(); ($("#papp", view) as HTMLElement).focus(); }
    else if (s.id === "pgroup") { pq.group = (s as HTMLInputElement).checked; renderMain(); ($("#pgroup", view) as HTMLElement).focus(); }
    else if (s.matches("[data-demo-state]")) { load = asLoadState(s.value); renderMain(); }
  };
  const onKey = (e: KeyboardEvent) => {
    const g = (e.target as Element).closest('[role="radiogroup"]'); if (!g || !view.contains(g) || (e.key !== "ArrowRight" && e.key !== "ArrowLeft")) return;
    e.preventDefault(); const bs = $$<HTMLButtonElement>("button:not([disabled])", g); const i = bs.indexOf(e.target as HTMLButtonElement); bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length].click();
  };
  view.addEventListener("click", onClick); view.addEventListener("input", onInput); view.addEventListener("change", onChange); view.addEventListener("keydown", onKey);
  shell();
  const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) { destroy3d(); shell(); } });
  return {
    update(r: Route) {
      const nv = (VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "hardware";
      sel = r.params.sel || "";
      if (nv !== v) { v = nv; $$(".sys__railitem", view).forEach((a) => (a.getAttribute("href") === `#/system/${v}` ? a.setAttribute("aria-current", "page") : a.removeAttribute("aria-current"))); $(".sys", view)!.dataset.view = v; $("#sys-main", view)!.setAttribute("aria-label", t(`sys.v.${v}`)); }
      renderMain();
    },
    destroy() { destroy3d(); view.removeEventListener("click", onClick); view.removeEventListener("input", onInput); view.removeEventListener("change", onChange); view.removeEventListener("keydown", onKey); off(); },
  };
}
