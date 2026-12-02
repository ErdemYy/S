// System Atlas — Digital Ecosystem. An operational map (not the Knowledge graph re-coloured):
// the computer at the centre, concentric layers (workspaces → projects → runtime → endpoints) split
// into angular sectors per workspace plus a "system" sector. Every relation shows its evidence
// (declared / observed / inferred); inferred links are never drawn as facts.
import { store } from "../core/store";
import { t } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { safeHref } from "../core/safe";
import { router, type Route } from "../core/router";
import { pageHead, stateSwitch, stateView, asLoadState } from "../components/intel";
import { panzoom, type PanZoom } from "../components/panzoom";
import { atlas, WS_OF, services, processes, sessions, containers, type AEntity, type AType, type ARel, type LoadState } from "../data/world";
import { projects } from "../data/projects";
import { isNative } from "../platform/native";
import { mountAtlasLive } from "../system/atlasLive";
import "../core/i18n-sys";
import "../styles/system-live.css";

const S = 1000, C = S / 2;
const RING: Record<AType, number> = { computer: 0, workspace: 120, storage: 120, project: 215, application: 215, service: 320, process: 320, container: 320, ai: 395, port: 450 };
const SECTOR: Record<string, [number, number]> = { development: [-112, 52], gamedev: [58, 128], study: [134, 158], system: [166, 246] };
const ICON: Record<AType, string> = { computer: "system", workspace: "workspaces", project: "repo", application: "app", process: "timeline", service: "automations", container: "cube", port: "sparkline", ai: "ai", storage: "storage" };
const deg = (a: number) => ((a - 90) * Math.PI) / 180;

function place(E: AEntity[], R: ARel[]) {
  const pos = new Map<string, { x: number; y: number; a: number }>(); const put = (id: string, a: number, r: number) => pos.set(id, { x: C + Math.cos(deg(a)) * r, y: C + Math.sin(deg(a)) * r, a });
  put("pc", 0, 0);
  const wsList = ["development", "gamedev", "study"]; wsList.forEach((w) => { const [a0, a1] = SECTOR[w]; put(`w:${w}`, (a0 + a1) / 2, RING.workspace); });
  // projects spread inside their workspace sector
  wsList.forEach((w) => { const ps = projects.filter((p) => WS_OF[p.id] === w); const [a0, a1] = SECTOR[w]; ps.forEach((p, i) => put(`p:${p.id}`, a0 + ((i + 0.5) / ps.length) * (a1 - a0), RING.project)); });
  // runtime children follow their project's angle
  const owner = (id: string): string | undefined => { const r = R.find((x) => (x.b === id && x.a.startsWith("p:") && (x.verb === "runs")) || (x.a === id && x.b.startsWith("p:") && (x.verb === "supports" || x.verb === "works"))); return r ? (r.a.startsWith("p:") ? r.a : r.b) : undefined; };
  const groups = new Map<string, AEntity[]>(); const sys: AEntity[] = [];
  E.filter((e) => ["service", "container", "process", "ai"].includes(e.type)).forEach((e) => { const o = owner(e.id) ?? (e.type === "process" ? R.find((r) => r.b === e.id && r.a.startsWith("s:"))?.a : undefined); const proj = o?.startsWith("p:") ? o : o ? owner(o) : undefined; if (proj) groups.set(proj, [...(groups.get(proj) ?? []), e]); else sys.push(e); });
  groups.forEach((list, proj) => { const a = pos.get(proj)!.a; const rt = list.filter((e) => e.type !== "ai"), ai = list.filter((e) => e.type === "ai");
    rt.forEach((e, i) => put(e.id, a + (i - (rt.length - 1) / 2) * 7.5, RING[e.type])); ai.forEach((e, i) => put(e.id, a + (i - (ai.length - 1) / 2) * 8, RING.ai)); });
  // system sector: applications, storage, unowned runtime (docker processes, ollama)
  const [s0, s1] = SECTOR.system; const sysInner = E.filter((e) => e.type === "application" || e.type === "storage");
  sysInner.forEach((e, i) => put(e.id, s0 + ((i + 0.5) / sysInner.length) * (s1 - s0), e.type === "storage" ? RING.workspace : RING.project));
  sys.forEach((e, i) => put(e.id, s0 + ((i + 0.5) / sys.length) * (s1 - s0), RING.service));
  // ports sit outward of whoever listens on them
  E.filter((e) => e.type === "port").forEach((e) => { const src = R.find((r) => r.b === e.id)?.a; const a = src && pos.get(src) ? pos.get(src)!.a : 0; put(e.id, a, RING.port); });
  return pos;
}

/** Full dependency chain through the selected entity (upstream + downstream, not via the computer hub). */
function chain(id: string, R: ARel[]) {
  const seen = new Set([id]); const q = [id];
  const hub = (x: string) => x === "pc" || x.startsWith("w:") || x.startsWith("st:") || x.startsWith("a:");
  while (q.length) { const c = q.shift()!; if (c !== id && hub(c)) continue; for (const r of R) { for (const [x, y] of [[r.a, r.b], [r.b, r.a]] as const) if (x === c && !seen.has(y) && y !== "pc" && !(c !== id && y.startsWith("w:"))) { seen.add(y); q.push(y); } } }
  if (id === "pc") R.filter((r) => r.a === "pc").forEach((r) => seen.add(r.b));
  return seen;
}
const target = (e: AEntity): string | null => {
  switch (e.type) {
    case "project": return `#/projects/${e.ref}`;
    case "workspace": return `#/workspaces/${e.ref}`;
    case "service": return `#/system/services/${e.ref}`;
    case "process": return `#/system/processes/${e.ref}`;
    case "port": return `#/system/ports/${e.ref}`;
    case "container": return `#/system/docker/${e.ref}`;
    case "ai": return `#/ai/sessions/${e.ref}`;
    case "storage": return e.ref === "C:" ? "#/storage/map" : "#/storage/map";
    case "application": return "#/system/processes";
    default: return "#/system/hardware";
  }
};

let mode: "map" | "list" | "live" = "map";
const fa = { project: "", type: "" as AType | "", passive: true };

export function mountAtlas(view: HTMLElement, route: Route) {
  const { E, R } = atlas(); const pos = place(E, R);
  if (route.params.view === "list" || route.params.view === "map" || (route.params.view === "live" && isNative)) mode = route.params.view;
  let sel = route.params.sel || ""; let load: LoadState = "available"; let pz: PanZoom | null = null; let offLive: () => void = () => {};
  const name = (e: AEntity) => (e.type === "workspace" ? t(`ws.${e.ref}`) : e.type === "computer" ? t("at.pc") : e.name);
  const visible = (e: AEntity) => (fa.passive || e.active || e.id === sel) && (!fa.type || e.type === fa.type || e.type === "computer") && (!fa.project || e.type === "computer" || chain(`p:${fa.project}`, R).has(e.id));

  function shell() {
    view.innerHTML = `<div class="atlas">${pageHead(t("at.title"), t("at.sub"), stateSwitch(load), t("at.kicker"))}
      <div class="toolbar" role="toolbar" aria-label="${esc(t("at.filters"))}">
        <label class="field"><span class="sr-only">${esc(t("kn.project"))}</span><select id="aproj"><option value="">${esc(t("kn.allProjects"))}</option>${projects.map((p) => `<option value="${p.id}" ${p.id === fa.project ? "selected" : ""}>${esc(p.name)}</option>`).join("")}</select></label>
        <label class="field"><span class="sr-only">${esc(t("at.type"))}</span><select id="atype"><option value="">${esc(t("at.allTypes"))}</option>${(["service", "process", "container", "port", "ai", "application", "project", "workspace", "storage"] as AType[]).map((x) => `<option value="${x}" ${x === fa.type ? "selected" : ""}>${esc(t(`at.t.${x}`))}</option>`).join("")}</select></label>
        <label class="chk"><input type="checkbox" id="apass" ${fa.passive ? "checked" : ""}> ${esc(t("at.showPassive"))}</label>
        <div class="seg" role="radiogroup" aria-label="${esc(t("ws.viewMode"))}"><button type="button" role="radio" data-amode="map" aria-checked="${mode === "map"}">${esc(t("at.map"))}</button><button type="button" role="radio" data-amode="list" aria-checked="${mode === "list"}">${esc(t("kn.list"))}</button>${isNative ? `<button type="button" role="radio" data-amode="live" aria-checked="${mode === "live"}">${esc(t("at.live.mode"))}</button>` : ""}</div></div>
      <ul class="at-key" aria-label="${esc(t("at.key"))}">${(["declared", "observed", "inferred"] as const).map((ev) => `<li><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" class="al al--${ev}"/></svg>${esc(t(`at.ev.${ev}`))}<small>${esc(t(`at.evd.${ev}`))}</small></li>`).join("")}<li><span class="at-dot at-dot--off" aria-hidden="true"></span>${esc(t("at.passive"))}</li></ul>
      <div id="at-main"></div></div>`;
    renderMain();
  }
  function renderMain() {
    const m = $("#at-main", view)!; pz?.destroy(); pz = null; offLive(); offLive = () => {};
    // live layer: real, verifiable relations only — kept apart from the demo map
    if (mode === "live" && isNative) { offLive = mountAtlasLive(m); return; }
    if (load !== "available") { m.innerHTML = stateView(load, t("at.title")); return; }
    m.innerHTML = mode === "map" ? map() : list();
    if (mode === "map") { const svg = $("#at-svg", m) as unknown as SVGSVGElement; pz = panzoom(svg, svg.querySelector("#at-world") as SVGGElement, { min: 0.6, max: 3 }); }
  }
  function map() {
    const vis = new Set(E.filter(visible).map((e) => e.id)); const ch = sel ? chain(sel, R) : null;
    const lit = (id: string) => !ch || ch.has(id);
    const rings = [RING.workspace, RING.project, RING.service, RING.ai, RING.port].map((r, i) => `<circle class="at-ring" cx="${C}" cy="${C}" r="${r}"/><text class="at-ringl" x="${C + 6}" y="${C - r + 14}">${esc(t(`at.ring${i}`))}</text>`).join("");
    const sectors = Object.entries(SECTOR).map(([k, [a0, a1]]) => { const r = 486; const p = (a: number) => `${C + Math.cos(deg(a)) * r} ${C + Math.sin(deg(a)) * r}`; const mid = (a0 + a1) / 2; const lx = C + Math.cos(deg(mid)) * (r + 14), ly = C + Math.sin(deg(mid)) * (r + 14);
      return `<path class="at-sector" d="M${p(a0 + 1)} A${r} ${r} 0 0 1 ${p(a1 - 1)}"/><text class="at-sectorl" x="${lx}" y="${ly}" text-anchor="middle">${esc(k === "system" ? t("at.sysSector") : t(`ws.${k}`))}</text>`; }).join("");
    const edges = R.filter((r) => vis.has(r.a) && vis.has(r.b)).map((r) => { const a = pos.get(r.a)!, b = pos.get(r.b)!; const mx = (a.x + b.x) / 2, my = (a.y + b.y) / 2; const cx = mx + (C - mx) * 0.18, cy = my + (C - my) * 0.18; const on = ch && ch.has(r.a) && ch.has(r.b);
      return `<path class="al al--${r.ev} ${ch && !on ? "is-dim" : ""} ${on ? "is-on" : ""}" d="M${a.x} ${a.y} Q${cx} ${cy} ${b.x} ${b.y}"/>${on && r.ev === "inferred" ? `<text class="at-inf" x="${cx}" y="${cy}" text-anchor="middle">${esc(t("at.ev.inferred"))}</text>` : ""}`; }).join("");
    const nodes = E.filter((e) => vis.has(e.id)).map((e) => { const p = pos.get(e.id)!; const r = e.type === "computer" ? 34 : e.type === "workspace" || e.type === "project" ? 19 : e.type === "port" ? 11 : 14; const showLabel = !(["process", "service", "ai", "port"] as AType[]).includes(e.type) || (ch?.has(e.id) ?? false) || e.id === sel; // dense layers: label on demand (hover title always)
      const outward = e.type !== "computer" && Math.cos(deg(p.a)) < -0.2 ? "end" : e.type === "computer" || Math.abs(Math.cos(deg(p.a))) <= 0.2 ? "middle" : "start";
      const lx = e.type === "computer" ? p.x : outward === "middle" ? p.x : p.x + (outward === "start" ? r + 6 : -r - 6); const ly = e.type === "computer" ? p.y + r + 16 : outward === "middle" ? p.y + r + 14 : p.y + 4;
      return `<g class="at-node at-${e.type} ${e.active ? "" : "is-off"} ${lit(e.id) ? "" : "is-dim"} ${e.id === sel ? "is-sel" : ""}" data-aid="${esc(e.id)}" data-nopan><title>${esc(`${name(e)} · ${t(`at.t.${e.type}`)}${e.active ? "" : ` · ${t("at.passive")}`}`)}</title>
        <circle cx="${p.x}" cy="${p.y}" r="${r}"/><use href="#i-${ICON[e.type]}" x="${p.x - r * 0.55}" y="${p.y - r * 0.55}" width="${r * 1.1}" height="${r * 1.1}" class="at-ico"/>${showLabel ? `<text class="at-label" x="${lx}" y="${ly}" text-anchor="${outward}">${esc(name(e))}</text>` : ""}</g>`; }).join("");
    return `<div class="at-stage" data-theme="dark"><svg id="at-svg" class="at-svg" viewBox="-40 -40 ${S + 80} ${S + 80}" role="application" tabindex="0" aria-label="${esc(t("at.mapLabel", { n: vis.size }))}" aria-describedby="at-help"><g id="at-world">${sectors}${rings}<g>${edges}</g><g>${nodes}</g></g></svg>
      <div class="kn-ctl glassbar"><button type="button" class="btn btn--ghost btn--sm btn--icon" data-az="out" aria-label="${esc(t("ws.zoomOut"))}"><svg class="i" aria-hidden="true"><use href="#i-minus"/></svg></button><button type="button" class="btn btn--ghost btn--sm btn--icon" data-az="in" aria-label="${esc(t("ws.zoomIn"))}"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg></button><button type="button" class="btn btn--ghost btn--sm btn--icon" data-az="reset" aria-label="${esc(t("kn.resetView"))}"><svg class="i" aria-hidden="true"><use href="#i-reset"/></svg></button></div>
      <p class="kn-help" id="at-help">${esc(t("at.help"))}</p>${detail()}</div>`;
  }
  const evSentence = (r: ARel) => { const a = E.find((e) => e.id === r.a)!, b = E.find((e) => e.id === r.b)!; return `${name(a)} ${t(`at.v.${r.verb}`)} ${name(b)}`; };
  function detail() {
    const e = E.find((x) => x.id === sel);
    if (!e) return `<aside class="sheet at-panel"><p class="overline">${esc(t("kn.detail"))}</p><h2>${esc(t("at.pick"))}</h2><p class="sheet__spec">${esc(t("at.pickD"))}</p>
      <dl class="sheet__dl"><div><dt>${esc(t("at.t.project"))}</dt><dd>${projects.length}</dd></div><div><dt>${esc(t("at.t.service"))}</dt><dd>${services.filter((s) => s.kind !== "windows").length}</dd></div><div><dt>${esc(t("at.t.container"))}</dt><dd>${containers.length}</dd></div><div><dt>${esc(t("at.t.ai"))}</dt><dd>${sessions.filter((s) => s.project && s.state !== "unavailable").length}</dd></div><div><dt>${esc(t("at.inferredN"))}</dt><dd>${R.filter((r) => r.ev === "inferred").length}</dd></div></dl></aside>`;
    const rels = R.filter((r) => r.a === e.id || r.b === e.id); const go = target(e);
    const proc = e.type === "process" ? processes.find((p) => String(p.pid) === e.ref) : null;
    return `<aside class="sheet at-panel" aria-labelledby="atp-h"><p class="overline">${esc(t(`at.t.${e.type}`))} · ${esc(t("app.demoData"))}</p><h2 id="atp-h">${esc(name(e))}</h2>
      <p class="sheet__spec"><span class="state state--${e.active ? "on" : "off"}">${esc(t(e.active ? "at.active" : "at.passive"))}</span>${proc ? ` · ${esc(proc.app)}` : ""}</p>
      <p class="overline">${esc(t("at.rels", { n: rels.length }))}</p><ul class="at-rlist">${rels.map((r) => { const o = r.a === e.id ? r.b : r.a; return `<li><button type="button" data-aid="${esc(o)}"><span class="at-ev"><svg viewBox="0 0 28 8" aria-hidden="true"><line x1="1" y1="4" x2="27" y2="4" class="al al--${r.ev}"/></svg>${esc(t(`at.ev.${r.ev}`))}</span><b>${esc(evSentence(r))}</b>${r.ev === "inferred" ? `<small>${esc(t("at.infWhy"))}</small>` : ""}</button></li>`; }).join("")}</ul>
      <p class="overline">${esc(t("at.chain", { n: chain(e.id, R).size - 1 }))}</p>
      <div class="sheet__acts">${go && safeHref(go) ? `<a class="btn btn--sm" href="${esc(safeHref(go))}" data-go>${esc(t(`at.open.${e.type}`))}</a>` : ""}<button type="button" class="btn btn--sm btn--ghost" data-aclear>${esc(t("kn.clearSel"))}</button></div></aside>`;
  }
  function list() {
    const types: AType[] = ["computer", "workspace", "project", "service", "process", "container", "port", "ai", "application", "storage"];
    return `<div class="at-list">${types.map((ty) => { const es = E.filter((e) => e.type === ty && visible(e)); if (!es.length) return "";
      return `<section aria-labelledby="atl-${ty}"><h3 id="atl-${ty}" class="h-sec">${esc(t(`at.t.${ty}`))} · ${es.length}</h3><ul>${es.map((e) => `<li><button type="button" data-aid="${esc(e.id)}" aria-pressed="${e.id === sel}" class="${e.active ? "" : "is-off"}"><b>${esc(name(e))}</b><span>${esc(R.filter((r) => r.a === e.id || r.b === e.id).map((r) => evSentence(r)).slice(0, 2).join(" · "))}</span></button></li>`).join("")}</ul></section>`; }).join("")}</div>${sel ? `<div class="at-list-detail">${detail()}</div>` : ""}`;
  }

  const onClick = (e: Event) => {
    const el = e.target as HTMLElement;
    if (el.closest("[data-go]")) return; // normal link → router
    const a = el.closest("[data-aid]") as HTMLElement | null; if (a) { const id = a.dataset.aid!; sel = sel === id && !el.closest(".at-rlist") ? "" : id; renderMain(); if (mode === "map") ($("#at-svg", view) as HTMLElement | null)?.focus({ preventScroll: true }); else ($(`[data-aid="${CSS.escape(id)}"]`, view) as HTMLElement | null)?.focus(); return; }
    const md = el.closest("[data-amode]") as HTMLElement | null; if (md) { mode = md.dataset.amode as typeof mode; $$("[data-amode]", view).forEach((b) => b.setAttribute("aria-checked", String(b.dataset.amode === mode))); renderMain(); return; }
    const z = el.closest("[data-az]") as HTMLElement | null; if (z && pz) { const c = z.dataset.az; c === "in" ? pz.zoom(1.25) : c === "out" ? pz.zoom(0.8) : pz.reset(); return; }
    if (el.closest("[data-aclear]")) { sel = ""; renderMain(); return; }
    if (el.closest("#at-svg")) { if (sel) { sel = ""; renderMain(); } return; }
    if (el.closest("[data-demo-retry]")) { load = "available"; shell(); }
  };
  const onKey = (e: KeyboardEvent) => {
    const el = e.target as HTMLElement;
    if (el.id === "at-svg") {
      const vis = E.filter(visible).sort((x, y) => pos.get(x.id)!.a - pos.get(y.id)!.a || RING[x.type] - RING[y.type]); const i = vis.findIndex((x) => x.id === sel);
      if (e.key === "ArrowRight" || e.key === "ArrowDown") { e.preventDefault(); sel = vis[(i + 1) % vis.length].id; renderMain(); ($("#at-svg", view) as HTMLElement).focus(); }
      else if (e.key === "ArrowLeft" || e.key === "ArrowUp") { e.preventDefault(); sel = vis[(i - 1 + vis.length) % vis.length].id; renderMain(); ($("#at-svg", view) as HTMLElement).focus(); }
      else if (e.key === "Enter" && sel) { const x = E.find((y) => y.id === sel); const go = x ? target(x) : null; if (go) router.go(go); }
      else if (e.key === "Escape" && sel) { sel = ""; renderMain(); ($("#at-svg", view) as HTMLElement).focus(); }
      else if ((e.key === "+" || e.key === "=") && pz) pz.zoom(1.25); else if (e.key === "-" && pz) pz.zoom(0.8); else if (e.key === "0" && pz) pz.reset();
      return;
    }
    const g = el.closest('[role="radiogroup"]'); if (g && view.contains(g) && (e.key === "ArrowRight" || e.key === "ArrowLeft")) { e.preventDefault(); const bs = $$<HTMLButtonElement>("button", g); const j = bs.indexOf(el as HTMLButtonElement); const n = bs[(j + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length]; n.click(); n.focus(); }
  };
  const onChange = (e: Event) => { const s = e.target as HTMLInputElement; if (s.id === "aproj") fa.project = s.value; else if (s.id === "atype") fa.type = s.value as AType | ""; else if (s.id === "apass") fa.passive = s.checked; else if (s.matches("[data-demo-state]")) load = asLoadState(s.value); else return; renderMain(); };
  view.addEventListener("click", onClick); view.addEventListener("keydown", onKey); view.addEventListener("change", onChange);
  shell();
  const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) shell(); });
  return {
    update(r: Route) { if (r.params.view === "list" || r.params.view === "map" || (r.params.view === "live" && isNative)) mode = r.params.view; sel = r.params.sel || ""; shell(); },
    destroy() { offLive(); pz?.destroy(); view.removeEventListener("click", onClick); view.removeEventListener("keydown", onKey); view.removeEventListener("change", onChange); off(); },
  };
}
