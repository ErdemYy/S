// System Atlas — live layer (native only). Lists only relations S can verify on this computer right now:
// Computer → hardware / network adapter, Process → Application (file description), Process → Port (owning PID),
// Service → Process (SCM PID), Container → Published port (Docker API), and (Phase 04) Project → running
// components only where the projects engine has evidence (program inside the project folder, Compose label).
// Demo projects are never connected to real processes. Phase 05: Workspace → Project / Application / Monitor come
// from S's own records (declared), Application → Process only from an open window S verified (observed).
import { t, lang } from "../core/i18n";
import { esc } from "../core/dom";
import { subscribe, live } from "./telemetry";
import { bytes, type Lang } from "./format";
import type { LiveState } from "./types";
import { onProjects, projectsState, refreshRunning } from "../projects/live";
import { onWorkspaces, workspacesState, appKey } from "../workspaces/live";
import { onStorage, storageState, bytes as stBytes } from "../storage/live";
import { onAi, aiState, isOpen, providerName, shortId } from "../ai/live";
import { onKnowledge, knowledgeState } from "../knowledge/live";
import { onAuto, autoState } from "../automation/live";
import * as focus from "../core/focus";
import "../core/i18n-fs";
import { commands, type Topology, type WindowInfo } from "../ipc/bindings";

export interface Rel { from: string; verb: string; to: string; href?: string; evidence: "observed" | "declared" }

/** Pure: derive verifiable relations from the shared live state (unit-tested). */
export function relations(s: LiveState, l: Lang = "tr"): Record<string, Rel[]> {
  const out: Record<string, Rel[]> = { hardware: [], ports: [], services: [], containers: [], apps: [] };
  const inv = s.inventory;
  const pc = inv?.computer.model ?? "PC";
  if (inv) {
    if (inv.cpu.model) out.hardware.push({ from: pc, verb: "at.live.has", to: inv.cpu.model, href: "#/system/hardware/cpu", evidence: "observed" });
    for (const g of inv.gpus) out.hardware.push({ from: pc, verb: "at.live.has", to: g.name, href: "#/system/hardware/gpu", evidence: "observed" });
    for (const d of inv.disks) out.hardware.push({ from: pc, verb: "at.live.has", to: `${d.model ?? `Disk ${d.index}`}${d.sizeBytes != null ? ` · ${bytes(d.sizeBytes, l, 0)}` : ""}`, href: "#/system/hardware/ssd", evidence: "observed" });
  }
  for (const a of s.network?.adapters ?? []) out.hardware.push({ from: pc, verb: "at.live.adapter", to: a.name, href: "#/system/network", evidence: "observed" });
  const procs = new Map((s.processes?.procs ?? []).map((p) => [p.pid, p]));
  for (const p of (s.ports?.ports ?? []).filter((x) => x.proto === "tcp")) {
    const pr = procs.get(p.pid);
    out.ports.push({ from: pr ? `${pr.name} (${p.pid})` : `PID ${p.pid}`, verb: "at.live.listens", to: `${p.addr}:${p.port}`, href: `#/system/ports/${p.port}`, evidence: "observed" });
  }
  for (const sv of (s.services?.services ?? []).filter((x) => x.pid != null)) {
    const pr = procs.get(sv.pid!);
    out.services.push({ from: sv.display, verb: "at.live.runsIn", to: pr ? `${pr.name} (${sv.pid})` : `PID ${sv.pid}`, href: `#/system/processes/${sv.pid}`, evidence: "observed" });
  }
  for (const c of s.docker?.containers ?? []) for (const pm of c.ports.filter((x) => x.public != null)) {
    out.containers.push({ from: c.name, verb: "at.live.publishes", to: `${pm.public}/${pm.proto} → ${pm.private}`, href: `#/system/ports/${pm.public}`, evidence: "observed" });
  }
  const groups = new Map<string, number>();
  for (const p of procs.values()) groups.set(p.group, (groups.get(p.group) ?? 0) + 1);
  for (const [g, n] of [...groups].sort((a, b) => b[1] - a[1]).slice(0, 40)) out.apps.push({ from: g, verb: "at.live.procs", to: String(n), evidence: "observed" });
  return out;
}

/** Verified project runtime states from the projects engine (one process walk, evidence rules in Rust). */
function projectRels(): Rel[] {
  const st = projectsState();
  return st.projects.filter((p) => { const s = st.running.get(p.id); return s === "running" || s === "partial"; })
    .map((p) => ({ from: p.name, verb: "at.live.projRun", to: t(`pl.rt.${st.running.get(p.id)}`), href: `#/projects/${p.id}/runtime`, evidence: "observed" as const }));
}

/** Workspace relations: one window/topology read when Atlas opens (no polling). */
let wsWins: WindowInfo[] = []; let wsTopo: Topology | null = null;
function workspaceRels(): Rel[] {
  const out: Rel[] = [];
  const labels = new Map<string, string>();
  for (const w of wsWins) if (w.app && w.appLabel) labels.set(appKey(w.app), w.appLabel);
  for (const w of workspacesState().list.filter((x) => !x.archived && x.spec)) {
    const href = `#/workspaces/${w.category}/${w.id}`;
    if (w.project?.name) out.push({ from: w.name, verb: "at.live.wsProject", to: w.project.name, href: `#/projects/${w.project.id}`, evidence: "declared" });
    for (const a of w.spec!.apps) {
      const k = appKey(a.app); const name = labels.get(k) ?? (a.app.kind === "known" ? a.app.id : k);
      out.push({ from: w.name, verb: "at.live.wsApp", to: name, href, evidence: "declared" });
      const mi = a.slot && wsTopo ? wsTopo.monitors.findIndex((m) => m.key === a.slot!.monitor.key) : -1;
      if (mi >= 0) out.push({ from: `${w.name} · ${name}`, verb: "at.live.wsMonitor", to: t("ls.monitor", { n: mi + 1 }), href: `${href}/layout`, evidence: "declared" });
    }
  }
  const seen = new Set<string>();
  for (const w of wsWins) {
    if (!w.app || !w.appLabel) continue; const k = `${appKey(w.app)}:${w.pid}`; if (seen.has(k)) continue; seen.add(k);
    out.push({ from: w.appLabel, verb: "at.live.appProc", to: `PID ${w.pid}`, href: `#/system/processes/${w.pid}`, evidence: "observed" });
  }
  return out;
}

/** Storage relations (Phase 06): project → volume (from its registered path) and the scanned summaries S keeps. */
function storageRels(): Rel[] {
  const out: Rel[] = [];
  for (const p of projectsState().projects.filter((x) => !x.hidden)) {
    const v = /^[A-Za-z]:/.test(p.path) ? p.path.slice(0, 2).toUpperCase() : null;
    if (v) out.push({ from: p.name, verb: "sl.at.onVolume", to: v, href: "#/storage", evidence: "declared" });
  }
  for (const r of storageState().overview?.roots ?? []) {
    if (r.last) out.push({ from: r.label, verb: "sl.at.scanned", to: stBytes(r.last.sizes.allocated ?? r.last.sizes.logical), href: "#/storage/map", evidence: "observed" });
  }
  return out;
}

/** AI relations (Phase 07): an open session → the project its hook-reported folder matched. Sessions without a
 *  verified project match are not drawn (no guessing from process names or paths). */
function aiRels(): Rel[] {
  const ps = projectsState().projects;
  return (aiState().overview?.sessions ?? []).filter((x) => isOpen(x) && x.projectId).flatMap((x) => {
    const p = ps.find((y) => y.id === x.projectId); if (!p) return [];
    return [{ from: `${providerName(x.provider)} · ${shortId(x.providerSession)}`, verb: "ail.at.project", to: p.name, href: `#/projects/${encodeURIComponent(p.id)}`, evidence: "observed" as const }];
  });
}

/** Knowledge relations (Phase 08): a granted knowledge source → its project (declared by the user's grant) with its
 *  indexed document count (observed in S's index). Ungranted projects are never shown as knowledge sources. */
function knowledgeRels(): Rel[] {
  const ps = projectsState().projects;
  return (knowledgeState().overview?.sources ?? []).flatMap((s) => {
    const p = s.projectId ? ps.find((y) => y.id === s.projectId) : undefined;
    const out: Rel[] = [];
    if (p) out.push({ from: `${t("kl.at.source")} · ${s.label}`, verb: "ail.at.project", to: p.name, href: `#/projects/${encodeURIComponent(p.id)}`, evidence: "declared" });
    out.push({ from: s.label, verb: "kl.at.docs", to: String(s.indexed), href: "#/knowledge/sources", evidence: "observed" });
    return out;
  });
}

/** Automation relations (Phase 09): a saved workflow → the registered project / workspace its nodes reference
 *  (declared by the user's workflow definition). Nothing is inferred from runs or process names. */
function automationRels(): Rel[] {
  const ps = projectsState().projects; const ws = workspacesState().list;
  return autoState().workflows.flatMap((w) => [
    ...w.projects.flatMap((id) => { const p = ps.find((y) => y.id === id); return p ? [{ from: w.name, verb: "au.at.uses", to: p.name, href: `#/projects/${encodeURIComponent(p.id)}`, evidence: "declared" as const }] : []; }),
    ...w.workspaces.flatMap((id) => { const x = ws.find((y) => y.id === id); return x ? [{ from: w.name, verb: "au.at.uses", to: x.name, href: `#/workspaces/${encodeURIComponent(x.id)}`, evidence: "declared" as const }] : []; }),
  ]);
}

/** Focus relations (Phase 10): today's Focus sessions → the registered project they were started for (declared by
 *  the user at start) with the observed work time. Nothing is inferred from apps or windows. */
function focusRels(): Rel[] {
  const ps = projectsState().projects; const by = new Map<string, number>();
  for (const x of focus.sessions()) if (x.project) by.set(x.project, (by.get(x.project) ?? 0) + x.activeSec);
  return [...by].flatMap(([id, sec]) => { const p = ps.find((y) => y.id === id); return p ? [{ from: `${t("tl.k.focus")} · ${Math.round(sec / 60)} ${t("fo.min")}`, verb: "ail.at.project", to: p.name, href: `#/projects/${encodeURIComponent(p.id)}`, evidence: "declared" as const }] : []; });
}

function html(): string {
  const r = relations(live(), lang() as Lang);
  const sec = (k: string, list: Rel[]) => `<section class="at-live__sec"><h3 class="h-sec">${esc(t(`at.live.g.${k}`))} <span class="muted">· ${list.length}</span></h3>${list.length
    ? `<ul class="at-live__list">${list.slice(0, 80).map((x) => `<li><span>${esc(x.from)}</span><span class="muted">${esc(t(x.verb, { n: x.to }))}</span>${x.verb === "at.live.procs" ? "" : x.href ? `<a href="${esc(x.href)}">${esc(x.to)}</a>` : `<span>${esc(x.to)}</span>`}<small class="at-live__ev">${esc(t(`at.ev.${x.evidence}`))}</small></li>`).join("")}</ul>`
    : `<p class="muted">${esc(t("at.live.none"))}</p>`}</section>`;
  return `<div class="at-live"><p class="at-live__note"><span class="proto-chip proto-chip--live">${esc(t("sys.live.chip"))}</span> ${esc(t("at.live.note"))}</p>
    ${sec("projects", projectRels())}${sec("workspaces", workspaceRels())}${sec("storage", storageRels())}${sec("ai", aiRels())}${sec("knowledge", knowledgeRels())}${sec("automations", automationRels())}${sec("focus", focusRels())}${sec("hardware", r.hardware)}${sec("services", r.services)}${sec("ports", r.ports)}${sec("containers", r.containers)}${sec("apps", r.apps)}
    <p class="muted">${esc(t("at.live.projects"))}</p></div>`;
}

/** Render into `host` and keep it current; returns the disposer (unsubscribes). */
export function mountAtlasLive(host: HTMLElement): () => void {
  let pending = 0;
  const paint = () => { pending = 0; host.innerHTML = html(); };
  paint();
  const off = subscribe("atlas", ["inventory", "network", "processes", "services", "ports", "docker"], "slow", () => { if (!pending) pending = window.setTimeout(paint, 250); });
  const offProj = onProjects(() => { if (!pending) pending = window.setTimeout(paint, 250); });
  const offWs = onWorkspaces(() => { if (!pending) pending = window.setTimeout(paint, 250); });
  const offSt = onStorage(() => { if (!pending) pending = window.setTimeout(paint, 250); });
  const offAi = onAi(() => { if (!pending) pending = window.setTimeout(paint, 250); });
  const offKn = onKnowledge(() => { if (!pending) pending = window.setTimeout(paint, 250); });
  const offAu = onAuto(() => { if (!pending) pending = window.setTimeout(paint, 250); });
  let fk = ""; const offFo = focus.onFocus(() => { const k = `${focus.focusState().status}|${focus.sessions().length}`; if (k !== fk) { fk = k; if (!pending) pending = window.setTimeout(paint, 250); } });
  let dead = false;
  void Promise.all([commands.workspacesListWindows().catch(() => [] as WindowInfo[]), commands.workspacesGetTopology().catch(() => null)])
    .then(([w, tp]) => { if (dead) return; wsWins = w; wsTopo = tp; if (!pending) pending = window.setTimeout(paint, 0); });
  const tick = () => void refreshRunning(); const first = window.setTimeout(tick, 2000); const iv = window.setInterval(tick, 15000);
  return () => { dead = true; clearTimeout(pending); clearTimeout(first); clearInterval(iv); off(); offProj(); offWs(); offSt(); offAi(); offKn(); offAu(); offFo(); };
}
