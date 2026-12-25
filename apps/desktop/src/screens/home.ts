import { store, type HomeState } from "../core/store";
import { isNative } from "../platform/native";
import { homeLine, mountHomeLine } from "../system/glance";
import { t, locale, ago, fmtNum } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { router } from "../core/router";
import { animate, transition } from "../core/motion";
import * as focus from "../core/focus";
import { byId, type Project } from "../data/projects";
import { coverUrl } from "../data/covers";
import { storage } from "../data/storageState";
import { openCommand } from "../components/command";
import { onProjects, projectsState, stackOf, TECH_LABEL } from "../projects/live";
import { onStorage, storageState, lowDisk, bytes as stBytes, ago as stAgo } from "../storage/live";
import { onAi, aiState, isOpen } from "../ai/live";
import { onTasks, tasksState } from "../ai/tasks";
import { onKnowledge, knowledgeState, fmtDate as knDate } from "../knowledge/live";
import { onAuto, autoState } from "../automation/live";
import { onWorkspaces, workspacesState, currentWs, favorites, activate as activateWs, running } from "../workspaces/live";
import { commands, type Plan_Serialize as Plan } from "../ipc/bindings";
import "../core/i18n-uni";
import { context, onContext } from "../core/context";
import "../core/i18n-bkp-core";
import { backupStatus, onBackup } from "../core/backup";
import "../core/i18n-dev-core";
import "../core/i18n-vis-core";
import { onVis, visState } from "../core/vision";
import { onRes, resState } from "../core/research";
import { onSes, sesState } from "../core/session";
import { notesState, onNotes } from "../core/notes";
import "../core/i18n-not-core";
import "../core/i18n-ses-core";
import { moduleOff } from "../core/modules";
import "../core/i18n-res-core";
import { devState, onDev } from "../core/developer";
import { voiceButton, bindVoice } from "../components/voice-entry";

// ── Phase 12F (native): the approved Home with real data only. The browser prototype keeps its labelled demo. ──
const dayKey = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
/** today's Focus plan, read from S's own records; null = not loaded / unreadable */
let todayPlans: Plan[] | null = null; let todayFailed = false;
function todayHtml() {
  if (todayFailed) return `<li class="muted">${esc(t("home.today.unavailable"))}</li>`;
  if (!todayPlans) return "";
  if (!todayPlans.length) return `<li class="muted">${esc(t("home.today.empty"))} <a href="#/focus">${esc(t("home.today.plan"))}</a></li>`;
  return todayPlans.slice(0, 5).map((p) => `<li data-state="${esc(p.state)}"><a href="#/focus">${esc(p.title)}</a><span class="meta">${esc(String(p.plannedMin))} ${esc(t("home.plan.min"))}</span></li>`).join("");
}
/** Phase 19: the active project is the shared context's one rule (Focus → active workspace → last used, ADR-0029);
 *  until the context has loaded, the same "last used" rule runs on the project list. */
function recentProject() {
  const st = projectsState(); if (!st.loaded) return null;
  const a = context()?.activeProject;
  if (a) { const p = st.projects.find((x) => x.id === a.id && !x.hidden); if (p) return p; }
  return st.projects.filter((p) => !p.hidden && !p.archived && p.status === "available" && p.lastInteraction).sort((a, b) => (b.lastInteraction ?? 0) - (a.lastInteraction ?? 0))[0] ?? null;
}
function liveHero() {
  const p = recentProject();
  if (!p) return `<a class="hero hero--live" href="#/projects"><div class="hero__body"><p class="hero__kicker">${esc(t("home.hero.kicker"))}</p><h2 class="hero__title">${esc(t("home.hero.none"))}</h2><p class="hero__tag">${esc(t("hp.add.d"))}</p>
    <div class="hero__actions"><span class="btn btn--primary btn--lg">${esc(t("hp.add"))}</span></div></div></a>`;
  const min = Math.max(0, Math.round((Date.now() - (p.lastInteraction ?? Date.now())) / 60000));
  return `<a class="hero hero--live" href="#/projects/${esc(encodeURIComponent(p.id))}" aria-label="${esc(t("home.hero.open"))}: ${esc(p.name)}"><span class="hero__mono" aria-hidden="true">${esc((p.name[0] ?? "?").toLocaleUpperCase("tr-TR"))}</span>
    <div class="hero__body"><p class="hero__kicker">${esc(t("home.hero.kicker"))}</p><h2 class="hero__title">${esc(p.name)}</h2>
      <p class="hero__tag">${esc(stackOf(p.techs).slice(0, 4).map((x) => TECH_LABEL[x]).join(" · ") || t("hp.unknown"))}</p>
      <div class="hero__actions"><span class="btn btn--primary btn--lg">${esc(t("home.hero.open"))}</span><span class="hero__meta">${esc(basis(p.id) ?? ago(min))}</span></div></div></a>`;
}
/** Why this project is the active one (shown, never hidden); null = the plain "last used" time is clearer. */
function basis(id: string): string | null {
  const a = context()?.activeProject; return a && a.id === id && a.basis !== "recent" ? t(`uni.ctx.basis.${a.basis}`) : null;
}
/** Phase 19: the shared status strip — pending approvals, running / to-review AI tasks, unread activity, alerts.
 *  Counts only, from the shared context; each opens the screen that owns it. */
function uniStrip(): string {
  const c = context(); if (!c) return "";
  const items: string[] = [];
  const a = (href: string, k: string, n: number) => { if (n > 0) items.push(`<li><a href="${href}">${esc(t(k, { n }))}</a></li>`); };
  a("#/center/approvals", "uni.home.approvals", c.approvals);
  a("#/ai/tasks", "uni.home.aiRunning", c.aiRunning);
  a("#/ai/review", "uni.home.review", c.aiReview);
  a("#/center/activity", "uni.home.unread", c.unread);
  a("#/system", "uni.home.alerts", c.alerts.length);
  // Phase 21: last backup or what needs attention
  const b = backupStatus();
  if (b) {
    const bad = b.pending?.state === "recoveryRequired" ? t("bkc.home.recovery") : b.op ? t("bkc.home.running") : b.last?.state === "failed" || b.last?.state === "interrupted" ? t("bkc.home.failed") : b.missed ? t("bkc.home.missed", { n: b.missed }) : "";
    const txt = bad || (b.lastBackupAt ? t("bkc.home.last", { t: new Date(b.lastBackupAt).toLocaleDateString(locale(), { day: "numeric", month: "short" }) }) : t("bkc.home.none"));
    items.push(`<li><a href="#/backup${b.pending ? "/restore" : ""}" data-backup>${esc(txt)}</a></li>`);
  }
  // Phase 22: what is active now, and the latest result when it failed
  const d = devState();
  if (d) {
    a("#/developer/tests", "dvc.home.runs", d.runs.live.length);
    a("#/developer/terminal", "dvc.home.terms", d.terms.filter((x) => x.state !== "exited").length);
    const last = d.runs.results[0]; if (last?.state === "failed") items.push(`<li><a href="#/developer/tests">${esc(t("dvc.home.failed", { m: last.name }))}</a></li>`);
  }
  // Phase 23: only when S Vision holds a picture or is working (never the picture itself)
  const vs = visState();
  if (vs?.image || (vs && vs.phase !== "idle" && vs.phase !== "completed" && vs.phase !== "cancelled" && vs.phase !== "error" && vs.phase !== "reviewing")) items.push(`<li><a href="#/vision">${esc(t(vs.image ? "visc.home.image" : "visc.home.busy"))}</a></li>`);
  // Phase 25: the research that runs now and how many are kept (the user can hide these in Research › Privacy)
  const rs = resState();
  if (rs?.settings.home) {
    if (rs.active) items.push(`<li><a href="#/research/session/${esc(rs.active.id)}">${esc(t("resc.home.active", { t: rs.active.title.slice(0, 60) }))}</a></li>`);
    else if (rs.sessions > 0) items.push(`<li><a href="#/research/sessions">${esc(t("resc.home.kept", { n: rs.sessions }))}</a></li>`);
    if (rs.collections > 0) items.push(`<li><a href="#/research/collections">${esc(t("resc.home.collections", { n: rs.collections }))}</a></li>`);
  }
  // Phase 27: today's note, a quick note and the count; titles only if the user allowed them (Note Studio › Settings)
  const nt = moduleOff("notes") ? null : notesState();
  if (nt) items.push(`<li><a href="#/notes/home">${esc(t("ntc.home.n", { n: nt.all }))}</a> · <a href="#/notes/daily" data-note-today>${esc(t("ntc.home.today"))}</a> · <a href="#/notes/home" data-note-quick>${esc(t("ntc.home.quick"))}</a></li>`);
  // Phase 26: the last work session, one that was interrupted, and (opt-in) one not saved since it was prepared
  const ss = sesState();
  if (ss?.settings.home) {
    if (ss.active) items.push(`<li><a href="#/sessions/run">${esc(t("sesc.home.active", { t: ss.active.name.slice(0, 60) }))}</a></li>`);
    if (ss.interrupted.length) items.push(`<li><a href="#/sessions/recovery">${esc(t("sesc.home.interrupted"))}</a></li>`);
    if (ss.last) items.push(`<li><a href="#/sessions/continue" data-session>${esc(t(ss.remind && ss.current === ss.last.id ? "sesc.home.remind" : "sesc.home.last", { t: ss.last.name.slice(0, 60) }))}</a></li>`);
  }
  return items.length ? `<ul class="uni-strip" aria-label="${esc(t("uni.home.strip"))}">${items.join("")}</ul>` : `<p class="uni-strip__quiet">${esc(t("uni.home.quiet"))}</p>`;
}
/** The Home mode is the user's choice, not an observation: no live dot, no invented counts. */
function nativeCtx(state: HomeState) {
  if (state === "neutral") return t("home.ctx.neutral");
  if (state === "study") return t("home.ctx.studyLive");
  const p = recentProject(); return p ? t("home.ctx.recent", { room: t(`ws.${state}`), project: p.name }) : t("home.ctx.noProject", { room: t(`ws.${state}`) });
}
function livePlan() {
  return `<div class="plan"><p class="overline plan__sub">${esc(t("home.today"))}</p><h2>${esc(t("home.plan.title"))}</h2>
    <ol class="plan__live" id="home-plan">${todayHtml()}</ol>
    <div class="plan__links"><a href="#/knowledge/notes"><svg class="i" aria-hidden="true"><use href="#i-file"/></svg>${esc(t("home.plan.notes"))}</a><a href="#/knowledge/documents"><svg class="i" aria-hidden="true"><use href="#i-knowledge"/></svg>${esc(t("home.plan.docs"))}</a></div></div>`;
}


const STATES: HomeState[] = ["neutral", "development", "gamedev", "study", "focus"];
const HERO: Partial<Record<HomeState, string>> = { development: "s", gamedev: "wrong-floor" };
const CONT: Partial<Record<HomeState, string[]>> = { development: ["afet360", "agnobet", "nobetci"], gamedev: ["cloud-comber", "s"], study: ["s"] };
const TODAY: Record<Exclude<HomeState, "focus">, { tr: string; en: string; meta: string }[]> = {
  neutral: [{ tr: "Haftalık planı gözden geçir", en: "Review the weekly plan", meta: "09:30" }, { tr: "Gelen kutusunu temizle", en: "Clear the inbox", meta: "15 dk" }, { tr: "Yürüyüş molası", en: "Walk break", meta: "17:00" }],
  development: [{ tr: "Development 3D sahnesi QA", en: "QA the Development 3D scene", meta: "S" }, { tr: "Çevrimdışı senkron kuyruğu", en: "Offline sync queue", meta: "AFET360" }, { tr: "Phase 01B.1 raporu", en: "Phase 01B.1 report", meta: "S" }],
  gamedev: [{ tr: "4. kat bulmacası", en: "Floor 4 puzzle", meta: "Wrong Floor" }, { tr: "Asansör sesi", en: "Elevator sound", meta: "Wrong Floor" }, { tr: "Rüzgâr alanı testi", en: "Wind field test", meta: "Cloud Comber" }],
  study: [{ tr: "BFS / DFS özet notu", en: "BFS / DFS summary note", meta: "50 dk" }, { tr: "Tekrar kartları · 34", en: "Review cards · 34", meta: "20 dk" }, { tr: "Deneme sınavı", en: "Practice exam", meta: "19:00" }],
};

const greetKey = (h: number) => (h < 5 ? "night" : h < 12 ? "morning" : h < 18 ? "day" : h < 22 ? "evening" : "night");

function clock() {
  const d = new Date();
  if (store.get().prefs.clock === "12h") { const h = d.getHours() % 12 || 12; return `${h}<span>:</span>${String(d.getMinutes()).padStart(2, "0")}<small class="clock__ampm">${d.getHours() < 12 ? "AM" : "PM"}</small>`; }
  const hh = String(d.getHours()).padStart(2, "0"), mm = String(d.getMinutes()).padStart(2, "0");
  return `${hh}<span>:</span>${mm}`;
}
/** Phase 01B.3: the shared Focus session, shown as one quiet line while a session is active. */
function focusChip() {
  const f = focus.focusState(); if (f.status === "idle") return "";
  return `<a class="home__focus" id="home-focus" href="#/focus"><span class="live-dot" aria-hidden="true"></span><span>${esc(t(`fo.chip.${f.status}`, { phase: t(`fo.ph.${f.phase}`) }))}</span><b class="num">${focus.fmt()}</b></a>`;
}

function heroBlock(p: Project, state: HomeState) {
  const lang = store.get().lang;
  return `<a class="hero" href="#/projects/${p.id}" data-project="${p.id}" style="--vt: cover-${p.id}" aria-label="${esc(t("home.continue"))}: ${esc(p.name)}">
    <img class="hero__img" src="${coverUrl(p.id)}" alt="" decoding="async">
    <div class="hero__body">
      <p class="hero__kicker">${esc(t(state === "gamedev" ? "ws.gamedev" : "ws.development")).toUpperCase()} · ${esc(t("app.demoData"))}</p>
      <h2 class="hero__title">${esc(p.name)}</h2>
      <p class="hero__tag">${esc(p.tagline[lang])}</p>
      <div class="phase-line" aria-label="${esc(t("project.phases"))}: ${p.phase + 1} / ${p.phases.length}">${p.phases.map((_, i) => `<span class="${i < p.phase ? "done" : i === p.phase ? "now" : ""}"></span>`).join("")}</div>
      <div class="hero__actions"><span class="btn btn--primary btn--lg">${esc(t("home.continue"))}</span>
        <span class="hero__meta">${esc(t("home.lastSession", { time: ago(p.lastWorkedMin), phase: `${t("project.phase")} ${p.phases[p.phase]}` }))}</span></div>
    </div></a>`;
}

function rightPane(state: HomeState) {
  if (state === "neutral") {
    const rooms = ["development", "gamedev", "study", "creative", "gaming", "personal"];
    return `<div class="pick"><h2>${esc(t("home.pick.title"))}</h2><p>${esc(t("home.pick.lede"))}</p>
      <div class="rooms-mini">${rooms.map((r) => `<button type="button" class="room-mini" data-room="${r}" aria-label="${esc(t("home.pick.open", { room: t(`ws.${r}`) }))}"><img src="concepts/${r}.webp" alt="" loading="lazy" decoding="async"><span>${esc(t(`ws.${r}`))}</span></button>`).join("")}</div></div>`;
  }
  if (isNative && state === "study") return livePlan();
  if (isNative) return liveHero();
  if (state === "study") {
    return `<div class="plan"><p class="overline plan__sub">${esc(t("home.study.sub"))} · ${esc(t("app.demoData"))}</p><h2>${esc(t("home.study.title"))}</h2>
      <p class="plan__next">${esc(t("home.study.next"))}</p><div class="plan__blocks" aria-hidden="true"><i class="now"></i><i></i></div>
      <div class="plan__links"><span><svg class="i" aria-hidden="true"><use href="#i-file"/></svg>${esc(t("home.study.notes"))}</span><span><svg class="i" aria-hidden="true"><use href="#i-knowledge"/></svg>${esc(t("home.study.deck"))}</span></div></div>`;
  }
  const p = byId(HERO[state]!)!;
  return heroBlock(p, state);
}

/** Native: the workspace S activated most recently + up to three favourites as a quick switch (S records only). */
function wsLine() {
  const st = workspacesState(); if (!st.loaded) return "";
  const cur = currentWs(); const favs = favorites().filter((w) => w.id !== cur?.id).slice(0, 3);
  const busy = running(st.run);
  const head = cur ? `<span>${esc(t("wh.current", { name: "" }))}<b>${esc(cur.name)}</b> · ${esc(t(`wl.st.${cur.state}`))}${cur.project?.name ? ` · ${esc(cur.project.name)}` : ""}</span>` : `<span>${esc(t("wh.none"))}</span>`;
  const btn = (id: string, label: string, primary = false) => `<button type="button" class="btn btn--sm${primary ? "" : " btn--ghost"}" data-wsact="${esc(id)}" ${busy ? "disabled" : ""}>${esc(label)}</button>`;
  return `${head}${cur ? btn(cur.id, t("wl.activate")) : ""}${favs.length ? `<span class="muted">${esc(t("wh.switch"))}:</span>${favs.map((w) => btn(w.id, w.name)).join("")}` : ""}<a class="btn btn--sm btn--ghost" href="#/workspaces">${esc(t("wh.manage"))}</a>`;
}

/** Native: S's real projects — favourites first, then the most recent S interactions (max 3). No covers are
 *  fetched; a monogram stands in. Nothing is invented when there are no projects yet. */
function liveItems() {
  const st = projectsState(); if (!st.loaded) return "";
  const l = st.projects.filter((p) => !p.hidden && !p.archived && p.status === "available");
  const pick = [...l.filter((p) => p.favorite), ...l.filter((p) => !p.favorite && p.lastInteraction).sort((a, b) => (b.lastInteraction ?? 0) - (a.lastInteraction ?? 0))].slice(0, 3);
  if (!pick.length) return `<a class="cont" href="#/projects"><span class="cont__mono" aria-hidden="true">+</span><div><b>${esc(t("hp.add"))}</b><span>${esc(t("hp.add.d"))}</span></div></a>`;
  return pick.map((p) => `<a class="cont" href="#/projects/${esc(p.id)}"><span class="cont__mono" aria-hidden="true">${esc((p.name[0] ?? "?").toLocaleUpperCase("tr-TR"))}</span><div><b>${esc(p.name)}</b><span>${esc(stackOf(p.techs).slice(0, 3).map((x) => TECH_LABEL[x]).join(" · ") || t("hp.unknown"))}${p.lastInteraction ? "" : ` · ${esc(t("hp.never"))}`}${p.git ? ` · <i class="hgit hgit--${esc(p.git.state)}" title="${esc(t("hp.git.tip"))}">${esc(p.git.state === "modified" ? t("hp.git.modified", { n: p.git.changes ?? 0 }) : t(`hp.git.${p.git.state}`))}</i>` : ""}</span></div></a>`).join("");
}

function continuing(state: HomeState) {
  if (isNative) return `<div class="continuing" id="home-projects" aria-label="${esc(t("home.inProgress"))}">${liveItems()}</div>`;
  const ids = CONT[state]; if (!ids) return "";
  const lang = store.get().lang;
  return `<div class="continuing" aria-label="${esc(t("home.inProgress"))}">${ids.map((id) => { const p = byId(id)!; return `<a class="cont" href="#/projects/${p.id}"><img src="${coverUrl(p.id)}" alt="" loading="lazy"><div><b>${esc(p.name)}</b><span>${esc(ago(p.lastWorkedMin))} · ${esc(p.tagline[lang])}</span></div></a>`; }).join("")}</div>`;
}

/** Native: storage status from S's own records — low-disk warning and the latest scan. Never starts a scan. */
function stLine() {
  const st = storageState(); if (!st.loaded || !st.overview) return "";
  const low = lowDisk();
  const last = st.overview.roots.filter((r) => r.last?.finishedAt).sort((a, b) => (b.last!.finishedAt ?? 0) - (a.last!.finishedAt ?? 0))[0];
  const a = last ? stAgo(last.last!.finishedAt) : null;
  const parts = [`<span>${esc(t("sl.home.title"))}</span>`];
  if (low) parts.push(`<a class="sysline__alert" href="#/storage">${esc(t("sl.home.low", { v: low.root.slice(0, 2), free: stBytes(low.free, 0) }))}</a>`);
  parts.push(last && a ? `<span>${esc(t("sl.home.last", { label: last.label, size: stBytes(last.last!.sizes.allocated ?? last.last!.sizes.logical), when: t(`sl.ago.${a.unit}`, { n: a.n }) }))}</span>` : `<span class="muted">${esc(t("sl.home.none"))}</span>`);
  return `${parts.join("<span aria-hidden='true'>·</span>")}<a class="btn btn--sm btn--ghost" href="#/storage">${esc(t("nav.storage"))}</a>`;
}

/** Native: observed AI sessions (Phase 07) — counts from real hook events only; nothing is estimated. */
function aiLine() {
  const a = aiState(); const ov = a.overview; if (!a.loaded || !ov) return "";
  const open = ov.sessions.filter(isOpen);
  const connected = ov.providers.some((p) => p.connection === "connected");
  const parts = [`<span>${esc(t("ail.home.title"))}</span>`];
  if (open.length) parts.push(`<span>${esc(t("ail.home.line", { n: open.length, w: open.filter((x) => x.state === "working").length, q: open.filter((x) => x.state === "waitingForUser").length }))}</span>`);
  else parts.push(`<span class="muted">${esc(t(connected ? "ail.home.none" : "ail.home.setup"))}</span>`);
  // Phase 15: S-orchestrated tasks (engine state only)
  const to = tasksState().overview;
  if (to && (to.active || to.awaitingApproval || to.waitingUser)) parts.push(`<a href="#/ai/tasks">${esc(t("ot.home", { a: to.active, p: to.awaitingApproval, w: to.waitingUser }))}</a>`);
  return `${parts.join("<span aria-hidden='true'>·</span>")}<a class="btn btn--sm btn--ghost" href="#/ai/office">${esc(t("nav.ai"))}</a>`;
}

/** Native: knowledge counts from S's own records (Phase 08). Never starts indexing. */
/** Phase 09: real automation state (engine data only; nothing shown before it loads). */
function auLine() {
  const a = autoState(); const ov = a.overview; if (!a.loaded || !ov) return "";
  const parts = [`<span>${esc(t("au.home.title"))}</span>`];
  if (!ov.workflows) parts.push(`<span class="muted">${esc(t("au.home.none"))}</span>`);
  else parts.push(`<span>${esc(t(ov.paused ? "au.home.paused" : "au.home.line", { n: ov.enabled, m: ov.workflows }))}</span>`);
  if (ov.running.length) parts.push(`<span>${esc(t("au.home.running", { n: ov.running.length }))}</span>`);
  if (ov.pending.length) parts.push(`<a class="linkbtn" href="#/automations/editor/${esc(ov.pending[0].workflowId)}">${esc(t("au.home.pending", { n: ov.pending.length }))}</a>`);
  return `${parts.join("<span aria-hidden='true'>·</span>")}<a class="btn btn--sm btn--ghost" href="#/automations">${esc(t("nav.automations"))}</a>`;
}

function knLine() {
  const k = knowledgeState(); const ov = k.overview; if (!k.loaded || !ov) return "";
  const parts = [`<span>${esc(t("kl.home.title"))}</span>`];
  parts.push(ov.sources.length || ov.notes
    ? `<span>${esc(t("kl.home.line", { d: ov.indexed, n: ov.notes, when: ov.lastIndexed ? knDate(ov.lastIndexed) : t("kl.home.never") }))}</span>`
    : `<span class="muted">${esc(t("kl.home.none"))}</span>`);
  return `${parts.join("<span aria-hidden='true'>·</span>")}<a class="btn btn--sm btn--ghost" href="#/knowledge/overview">${esc(t("nav.knowledge"))}</a>`;
}

function sysline(state: HomeState) {
  // native: live values from this computer (Phase 03); the browser prototype keeps its labelled demo line
  if (isNative) return `<div class="sysline" id="home-sys" aria-live="off" aria-label="${esc(t("home.sys.label"))} (${esc(t("home.sys.liveChip"))})">${homeLine()}</div>`;
  const n = (v: number, d = 0) => fmtNum(v, d);
  const parts = [`<b>${esc(t("home.sys.label"))}</b>`, `${esc(t("home.sys.cpu"))} %${n(state === "gamedev" ? 38 : 12)}`, `${esc(t("home.sys.ram"))} %${n(state === "gamedev" ? 61 : 44)}`];
  if (state === "gamedev") parts.push(`${esc(t("home.sys.gpu"))} %${n(57)}`);
  if (state === "development") parts.push(esc(t("home.sys.services", { n: 2 })));
  parts.push(`${esc(t("home.sys.disk"))} ${n(Math.round(storage.freeMB() / 1024))} GB`, `${esc(t("home.sys.temp"))} <span class="na">${esc(t("home.sys.unavailable"))}</span>`, `<span class="proto-chip">${esc(t("app.demoData"))}</span>`);
  return `<div class="sysline" aria-label="${esc(t("home.sys.label"))} (${esc(t("app.demoData"))})">${parts.join("<span aria-hidden='true'>·</span>")}</div>`;
}

function focusView() {
  const f = focus.focusState();
  return `<div class="focus">
    ${isNative ? `<p class="focus__now">${esc(t("home.focus.task"))}: <b>${esc(f.goal || (f.project ? t("home.focus.project", { name: projectsState().projects.find((p) => p.id === f.project)?.name ?? f.project }) : t("home.focus.noTask")))}</b></p>`
      : `<p class="focus__now">${esc(t("home.focus.task"))}: <b>${esc(store.get().lang === "tr" ? "Development 3D sahnesi QA" : "QA the Development 3D scene")}</b> · <span class="muted">${esc(t("app.demoData"))}</span></p>`}
    <p class="focus__timer num" id="focus-timer" aria-live="off">${focus.fmt()}</p>
    <div class="focus__ring" role="progressbar" aria-label="${esc(t("home.state.focus"))}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(f.progress * 100)}"><i style="--p:${f.progress * 100}%"></i></div>
    <div class="focus__actions"><button type="button" class="btn btn--primary btn--lg" data-f="toggle">${esc(t(f.running ? "home.focus.pause" : f.left < f.total ? "home.focus.resume" : "home.focus.start"))}</button>
      <button type="button" class="btn btn--lg" data-f="reset">${esc(t("home.focus.reset"))}</button>
      <button type="button" class="btn btn--ghost btn--lg" data-f="end">${esc(t("home.focus.end"))}</button></div>
    <p class="focus__hint">${esc(t("home.focus.hint"))}</p></div>`;
}

export function mountHome(view: HTMLElement) {
  const root = document.documentElement;
  let clockTimer = 0;
  const render = () => {
    const s = store.get(); const state = s.homeState; root.dataset.home = state;
    const d = new Date();
    const head = `<div class="home__head"><div class="home__states"><span class="overline" id="hs-label" data-tip="${esc(t("home.state.hint"))}" tabindex="-1">${esc(t("home.state.label"))}</span>
      <div class="seg" role="radiogroup" aria-labelledby="hs-label">${STATES.map((x) => `<button type="button" role="radio" data-state="${x}" aria-checked="${x === state}" tabindex="${x === state ? 0 : -1}">${esc(t(`home.state.${x}`))}</button>`).join("")}</div></div>
      ${isNative ? `<span class="proto-chip proto-chip--live" data-tip="${esc(t("home.live.tip"))}" tabindex="0">${esc(t("home.live.chip"))}</span>` : `<span class="proto-chip" data-tip="${esc(t("app.demoNote"))}" tabindex="0">${esc(t("app.demoData"))}</span>`}</div>`;
    if (state === "focus") { view.innerHTML = `<h1 class="sr-only">${esc(t("nav.home"))}</h1><div class="home">${head}${focusView()}</div>`; return; }
    const date = d.toLocaleDateString(locale(), { weekday: "long", day: "numeric", month: "long" });
    const heroP = HERO[state] ? byId(HERO[state]!) : null;
    view.innerHTML = `<h1 class="sr-only">${esc(t("nav.home"))}</h1><div class="home">${head}
      <div class="home__left">
        <p class="home__greet">${esc(t(`home.greet.${greetKey(d.getHours())}`))} · <span class="home__date">${esc(date)}</span></p>
        <p class="clock" id="clock" aria-label="${esc(d.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" }))}">${clock()}</p>
        <p class="home__ctx">${isNative ? esc(nativeCtx(state)) : `${state !== "neutral" ? '<span class="live-dot" aria-hidden="true"></span>' : ""}${esc(t(`home.ctx.${state}`, { project: heroP?.name ?? "" }))}`}</p>${focusChip()}${isNative ? `<div id="home-uni" aria-live="off">${uniStrip()}</div><div class="hws" id="home-ws" aria-label="${esc(t("wh.title"))}">${wsLine()}</div><div class="hws" id="home-st" aria-label="${esc(t("sl.home.title"))}">${stLine()}</div><div class="hws" id="home-ai" aria-label="${esc(t("ail.home.title"))}">${aiLine()}</div><div class="hws" id="home-kn" aria-label="${esc(t("kl.home.title"))}">${knLine()}</div><div class="hws" id="home-au" aria-label="${esc(t("au.home.title"))}">${auLine()}</div><div class="hws" id="home-ctl" aria-label="${esc(t("nav.control"))}"></div>` : ""}
        <button type="button" class="home__quick" data-quick><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><span>${esc(t("home.quick").replace(" Ctrl K", ""))}</span><kbd>Ctrl</kbd><kbd>K</kbd></button>${isNative ? `<a class="home__quick home__ask" href="#/assistant" data-tip="${esc(t("ask.assistantTip"))}"><svg class="i" aria-hidden="true"><use href="#i-assistant"/></svg><span>${esc(t("ask.assistant"))}</span></a>${voiceButton("home__quick home__ask")}` : ""}
        <section class="today" aria-labelledby="today-h"><p class="overline" id="today-h">${esc(t("home.today"))}</p>
          ${isNative ? `<ol id="home-today" class="today__live">${todayHtml()}</ol>` : `<ol>${TODAY[state].map((x, i) => `<li><input type="checkbox" id="td-${i}"><label for="td-${i}">${esc(x[s.lang])}</label><span class="meta">${esc(x.meta)}</span></li>`).join("")}</ol>`}</section>
        ${isNative ? `<div class="hi" id="home-intel" hidden aria-label="${esc(t("nav.intelligence"))}"></div>` : ""}
      </div>
      <div class="home__right">${rightPane(state)}${continuing(state)}</div>
      ${sysline(state)}</div>`;
    // Phase 18: Living Home cards (lazy chunk; nothing is shown when Personal Intelligence is off)
    if (isNative) { const hi = view.querySelector<HTMLElement>("#home-intel"); if (hi) void import("./home-intel").then((m) => m.paintHomeIntel(hi)).catch(() => {}); }
  };
  render();
  let dead = false;
  const paintToday = () => { const a = $("#home-today", view); if (a) a.innerHTML = todayHtml(); const b = $("#home-plan", view); if (b) b.innerHTML = todayHtml(); };
  const loadToday = () => { if (!isNative) return; commands.focusListPlans(dayKey()).then((p) => { if (dead) return; todayPlans = p; todayFailed = false; paintToday(); }, () => { if (dead) return; todayFailed = true; paintToday(); }); };
  loadToday();
  const offSys = isNative ? mountHomeLine(view) : () => {};
  const offProj = isNative ? onProjects(() => { const h = $("#home-projects", view); if (h) h.innerHTML = liveItems(); const hero = $(".hero--live", view); if (hero) hero.outerHTML = liveHero(); }) : () => {};
  const offWs = isNative ? onWorkspaces(() => { const h = $("#home-ws", view); if (h) h.innerHTML = wsLine(); }) : () => {};
  const offSt = isNative ? onStorage(() => { const h = $("#home-st", view); if (h) h.innerHTML = stLine(); }) : () => {};
  const offAi = isNative ? onAi(() => { const h = $("#home-ai", view); if (h) h.innerHTML = aiLine(); }) : () => {};
  const offTasks = isNative ? onTasks(() => { const h = $("#home-ai", view); if (h) h.innerHTML = aiLine(); }) : () => {};
  const offKn = isNative ? onKnowledge(() => { const h = $("#home-kn", view); if (h) h.innerHTML = knLine(); }) : () => {};
  const offAu = isNative ? onAuto(() => { const h = $("#home-au", view); if (h) h.innerHTML = auLine(); }) : () => {};
  // Phase 19: one shared context → status strip + the hero follows the one active-project rule
  let lastActive = "";
  const offDev = isNative ? onDev(() => { if (dead) return; const h = $("#home-uni", view); if (h) h.innerHTML = uniStrip(); }) : () => {};
  const offVis = isNative ? onVis(() => { if (dead) return; const h = $("#home-uni", view); if (h) h.innerHTML = uniStrip(); }) : () => {};
  const offRes = isNative && !moduleOff("research") ? onRes(() => { if (dead) return; const h = $("#home-uni", view); if (h) h.innerHTML = uniStrip(); }) : () => {};
  const offSes = isNative && !moduleOff("sessions") ? onSes(() => { if (dead) return; const h = $("#home-uni", view); if (h) h.innerHTML = uniStrip(); }) : () => {};
  const offNt = isNative && !moduleOff("notes") ? onNotes(() => { if (dead) return; const h = $("#home-uni", view); if (h) h.innerHTML = uniStrip(); }) : () => {};
  const offBkp = isNative ? onBackup(() => { if (dead) return; const h = $("#home-uni", view); if (h) h.innerHTML = uniStrip(); }) : () => {};
  const offCtx = isNative ? onContext((c) => {
    if (dead) return;
    const h = $("#home-uni", view); if (h) h.innerHTML = uniStrip();
    const key = `${c?.activeProject?.id ?? ""}|${c?.activeProject?.basis ?? ""}`;
    if (key !== lastActive) { lastActive = key; const hero = $(".hero--live", view); if (hero) hero.outerHTML = liveHero(); const cx = $(".home__ctx", view); if (cx) cx.textContent = nativeCtx(store.get().homeState); }
  }) : () => {};
  const offVoice = isNative ? bindVoice(view) : () => {};
  // Phase 14: one read when Home opens (no polling): output device and active power plan, with a Control Center link
  if (isNative) void Promise.all([commands.controlGetAudio().catch(() => null), commands.controlGetStatus().catch(() => null)]).then(([a, c]) => {
    const h = $("#home-ctl", view); if (dead || !h) return;
    const parts = [`<span>${esc(t("nav.control"))}</span>`];
    if (a?.state.device) parts.push(`<span>${esc(t("home.ctl.out"))}: <b>${esc(a.state.device.name)}</b></span>`);
    const plan = c?.power.plans.find((p) => p.active); if (plan) parts.push(`<span>${esc(t("home.ctl.plan"))}: <b>${esc(plan.name)}</b></span>`);
    if (c?.power.pending) parts.push(`<a class="linkbtn" href="#/control/power">${esc(t("home.ctl.pending"))}</a>`);
    parts.push(`<a class="linkbtn" href="#/control">${esc(t("home.ctl.open"))}</a>`);
    h.innerHTML = parts.join("");
  });
  // clock: update on minute boundaries only (no per-frame work)
  const schedule = () => { clockTimer = window.setTimeout(() => { const c = $("#clock", view); if (c) c.innerHTML = clock(); schedule(); }, 60000 - (Date.now() % 60000) + 20); };
  schedule();

  const onClick = (e: Event) => {
    const b = (e.target as Element).closest("[data-state],[data-quick],[data-room],[data-f],[data-wsact]") as HTMLElement | null; if (!b) return;
    if (b.dataset.wsact) { void activateWs(b.dataset.wsact); return; }
    if (b.dataset.state) { setState(b.dataset.state as HomeState); return; }
    if (b.hasAttribute("data-quick")) return openCommand(b);
    if (b.dataset.room) { const r = b.dataset.room; if (["development", "gamedev", "study"].includes(r)) setState(r as HomeState); else router.go(`#/workspaces/${r}`); return; }
    const f = b.dataset.f;
    if (f === "toggle") { const st = focus.focusState(); if (st.status === "running") focus.pause(); else if (st.status === "paused") focus.resume(); else { focus.reset(); focus.start(); } }
    else if (f === "reset") focus.reset();
    else if (f === "end") { focus.pause(); setState("development"); }
  };
  const onKey = (e: KeyboardEvent) => {
    const g = (e.target as Element).closest('[role="radiogroup"]'); if (!g || !view.contains(g)) return;
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    e.preventDefault(); const bs = $$<HTMLButtonElement>("button", g); const i = bs.indexOf(e.target as HTMLButtonElement);
    const n = bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length]; setState(n.dataset.state as HomeState, true);
  };
  function setState(s: HomeState, keyboard = false) {
    if (s === store.get().homeState) return;
    transition(() => store.set({ homeState: s })).then(() => {
      if (keyboard) ($(`[data-state="${s}"]`, view) as HTMLElement | null)?.focus();
      const r = $(".home__right, .focus", view); if (r) animate(r, [{ opacity: 0, transform: "translateY(10px)" }, { opacity: 1, transform: "none" }], "smooth");
    });
  }
  view.addEventListener("click", onClick); view.addEventListener("keydown", onKey);
  const offStore = store.subscribe((_s, ch) => { if (ch.includes("homeState") || ch.includes("lang")) render(); });
  let chipStatus = focus.focusState().status;
  const offFocus = focus.onFocus(() => {
    if (store.get().homeState !== "focus") {
      const st = focus.focusState().status; if (st !== chipStatus) { chipStatus = st; render(); loadToday(); return; }
      const c = $("#home-focus b", view); if (c) c.textContent = focus.fmt(); return;
    }
    const f = focus.focusState(); const tm = $("#focus-timer", view); if (tm) tm.textContent = focus.fmt();
    const ring = $(".focus__ring", view); if (ring) { ring.setAttribute("aria-valuenow", String(Math.round(f.progress * 100))); (ring.firstElementChild as HTMLElement).style.setProperty("--p", `${f.progress * 100}%`); }
    const tb = $('[data-f="toggle"]', view); if (tb) tb.textContent = t(f.running ? "home.focus.pause" : f.left < f.total ? "home.focus.resume" : "home.focus.start");
  });
  return () => { dead = true; offSes(); offNt(); clearTimeout(clockTimer); view.removeEventListener("click", onClick); view.removeEventListener("keydown", onKey); offStore(); offFocus(); offSys(); offProj(); offWs(); offSt(); offAi(); offTasks(); offKn(); offAu(); offCtx(); offBkp(); offVis(); offRes(); offDev(); offVoice(); delete root.dataset.home; };
}
