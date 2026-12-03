// Timeline — Digital History. Swimlanes on a real time axis (day), a week of columns with a weekly review,
// and a month calendar. Kinds differ by icon + pattern + lane label, never by colour alone. Durations are
// interval unions (no double counting). Demo history only: nothing about this computer is collected.
import "../core/i18n-tl";
import "../styles/timeline.css";
import { store } from "../core/store";
import { t, lang, locale } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { router, type Route } from "../core/router";
import * as focus from "../core/focus";
import { live } from "../core/live";
import { pageHead, stateSwitch, stateView, asLoadState } from "../components/intel";
import { allEvents, summarize, union, clip, sessionsOf, dayStart, dayKey, parseKey, weekStart, fmtDur, KINDS, DAYS_BACK, type ActivityEvent, type ActKind, type Iv } from "../data/activity";
import { projects, byId } from "../data/projects";
import type { LoadState } from "../data/world";
import { isNative } from "../platform/native";
import { wsHistoryHtml, loadWsHistory } from "../workspaces/timeline";
import { aiHistoryHtml, loadAiHistory } from "../ai/timeline";

type Scale = "day" | "week" | "month";
const SCALES: Scale[] = ["day", "week", "month"];
const ICON: Record<ActKind, string> = { session: "timeline", workspace: "workspaces", project: "repo", app: "app", ai: "ai", git: "branch", system: "system", focus: "focus", automation: "automations", gap: "unknown" };
const H = 3600e3;
const norm = (s: string) => s.toLocaleLowerCase("tr-TR").normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ı/g, "i");

// filters survive screen changes within the session
const f = { kinds: new Set<ActKind>(KINDS), project: "", q: "", zoom: 1, mode: "detail" as "detail" | "summary" };

export function mountTimeline(view: HTMLElement, route: Route) {
  let scale: Scale = SCALES.includes(route.params.view as Scale) ? (route.params.view as Scale) : "day";
  const [dk, evId] = (route.params.sel || "").split("/");
  let date = Math.min(dayStart(Date.now()), parseKey(dk ?? "") ?? dayStart(Date.now()));
  let sel = evId || ""; let load: LoadState = "available";
  // Phase 05: S's own workspace activations (read once per visit; the demo history stays separate)
  if (isNative) void loadWsHistory().then(() => { const h = $("#tl-ws", view); if (h) h.innerHTML = wsHistoryHtml(); });
  // Phase 07: S's AI session records (separate source; read once per visit)
  if (isNative) void loadAiHistory().then(() => { const h = $("#tl-ai", view); if (h) h.innerHTML = aiHistoryHtml(); });
  const L = () => lang();
  const time = (ts: number) => { const d = new Date(ts); return store.get().prefs.clock === "12h" ? d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" }) : `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`; };
  const dateLabel = (ts: number, opts: Intl.DateTimeFormatOptions = { weekday: "long", day: "numeric", month: "long" }) => { const fm = store.get().prefs.dateFmt; return fm === "iso" ? dayKey(ts) : fm === "numeric" ? new Date(ts).toLocaleDateString(locale()) : new Date(ts).toLocaleDateString(locale(), opts); };
  const range = (): [number, number] => {
    if (scale === "day") return [date, date + 24 * H];
    if (scale === "week") { const a = weekStart(date); return [a, a + 7 * 24 * H]; }
    const d = new Date(date); const a = new Date(d.getFullYear(), d.getMonth(), 1).getTime(); return [a, new Date(d.getFullYear(), d.getMonth() + 1, 1).getTime()];
  };
  const matches = (e: ActivityEvent) => { if (!f.q.trim()) return true; const q = norm(f.q); return norm(`${e.title[L()]} ${e.detail[L()]} ${e.project ?? ""} ${byId(e.project ?? "")?.name ?? ""} ${e.app ?? ""} ${e.tool ?? ""}`).includes(q); };
  const visible = (e: ActivityEvent) => (e.kind === "gap" || f.kinds.has(e.kind)) && (!f.project || e.project === f.project || e.kind === "gap" || e.kind === "session");
  const go = (s: Scale, d: number, ev = "") => router.go(`#/timeline/${s}/${dayKey(d)}${ev ? `/${ev}` : ""}`);

  function shell() {
    const privacy = store.get().prefs.privacy.activity;
    view.innerHTML = `<div class="tl" data-scale="${scale}">
      ${pageHead(t("tl.title"), t("tl.sub"), `<span class="tl-priv" data-tip="${esc(t("tl.privacyTip"))}" tabindex="0"><svg class="i" aria-hidden="true"><use href="#i-permission"/></svg>${esc(t(`tl.priv.${privacy}`))}</span>${stateSwitch(load)}`, t("tl.kicker"))}
      <div class="tl-bar">
        <div class="tl-nav" role="group" aria-label="${esc(t("tl.dateNav"))}"><button type="button" class="btn btn--ghost btn--sm btn--icon" data-step="-1" aria-label="${esc(t(`tl.prev.${scale}`))}"><svg class="i" aria-hidden="true"><use href="#i-chev-left"/></svg></button>
          <h2 class="tl-date" id="tl-date" aria-live="polite">${esc(heading())}</h2>
          <button type="button" class="btn btn--ghost btn--sm btn--icon" data-step="1" aria-label="${esc(t(`tl.next.${scale}`))}" ${range()[1] > Date.now() ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-chev-right"/></svg></button>
          <button type="button" class="btn btn--sm" data-today ${dayStart(Date.now()) === date ? "disabled" : ""}>${esc(t("tl.today"))}</button>
          <label class="field tl-pick"><svg class="i" aria-hidden="true"><use href="#i-calendar"/></svg><span class="sr-only">${esc(t("tl.pickDate"))}</span><input type="date" id="tl-pick" value="${dayKey(date)}" max="${dayKey(Date.now())}" aria-label="${esc(t("tl.pickDate"))}"></label></div>
        <div class="seg" role="radiogroup" aria-label="${esc(t("tl.scale"))}">${SCALES.map((s) => `<button type="button" role="radio" data-scale="${s}" aria-checked="${s === scale}">${esc(t(`tl.s.${s}`))}</button>`).join("")}</div>
      </div>
      <div class="tl-filters">
        <div class="tl-kinds" role="group" aria-label="${esc(t("tl.kinds"))}">${KINDS.map((k) => `<button type="button" class="tl-kchip tl-k--${k}" data-kind="${k}" aria-pressed="${f.kinds.has(k)}"><span class="tl-glyph" aria-hidden="true"></span>${esc(t(`tl.k.${k}`))}</button>`).join("")}</div>
        <label class="field tl-proj"><span class="sr-only">${esc(t("tl.project"))}</span><select id="tl-proj" aria-label="${esc(t("tl.project"))}"><option value="">${esc(t("tl.allProjects"))}</option>${projects.map((p) => `<option value="${p.id}" ${f.project === p.id ? "selected" : ""}>${esc(p.name)}</option>`).join("")}</select></label>
        <label class="field tl-search"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg><input type="search" id="tl-q" value="${esc(f.q)}" placeholder="${esc(t("tl.search"))}" aria-label="${esc(t("tl.search"))}" aria-describedby="tl-qn"></label><span class="tl-qn muted" id="tl-qn" aria-live="polite"></span>
      </div>
      ${isNative ? `<section class="tl-wsruns" id="tl-ws" aria-labelledby="tl-ws-h">${wsHistoryHtml()}</section><section class="tl-wsruns" id="tl-ai" aria-labelledby="tl-ai-h">${aiHistoryHtml()}</section>` : ""}
      <div class="tl-body"><section class="tl-main" id="tl-main" aria-labelledby="tl-date"></section><aside class="tl-panel" id="tl-panel" aria-label="${esc(t("tl.details"))}"></aside></div></div>`;
    renderMain();
  }
  function heading() {
    const [a, b] = range();
    if (scale === "day") return dateLabel(a);
    if (scale === "week") return `${new Date(a).toLocaleDateString(locale(), { day: "numeric", month: "short" })} – ${new Date(b - 1).toLocaleDateString(locale(), { day: "numeric", month: "short", year: "numeric" })}`;
    return new Date(a).toLocaleDateString(locale(), { month: "long", year: "numeric" });
  }
  function renderMain() {
    const main = $("#tl-main", view)!; const panel = $("#tl-panel", view)!;
    if (load !== "available") { main.innerHTML = stateView(load, t("tl.title")); panel.innerHTML = ""; return; }
    const [a, b] = range(); const evs = allEvents().filter((e) => e.end >= a && e.start < b);
    const q = $("#tl-qn", view); const hits = f.q.trim() ? evs.filter((e) => visible(e) && matches(e)).length : -1; if (q) q.textContent = hits >= 0 ? t("tl.hits", { n: hits }) : "";
    if (scale === "day") main.innerHTML = dayView(evs, a);
    else if (scale === "week") main.innerHTML = weekView(evs, a);
    else main.innerHTML = monthView(evs, a);
    panel.innerHTML = scale === "week" ? review(a) : detailPanel(evs, a);
    if (scale === "day" && f.mode === "detail") requestAnimationFrame(() => { const tr = $(".tl-scroll", view); const first = $(".tl-ev:not(.tl-ev--gap)", view) as HTMLElement | null; if (tr && first && f.zoom > 1) tr.scrollLeft = Math.max(0, first.offsetLeft - 40); });
  }

  // ── day: swimlanes ──
  function dayView(evs: ActivityEvent[], d0: number) {
    const all = evs.filter((e) => e.kind !== "session");
    const vis = all.filter(visible);
    const sess = sessionsOf(all).map((iv, i): ActivityEvent => ({ id: `sess${i}`, kind: "session", start: iv[0], end: iv[1], title: { tr: "Çalışma oturumu", en: "Work session" }, detail: { tr: "Uygulama kullanımının birleşimi (15 dk'dan kısa aralar dahil)", en: "Union of app use (gaps under 15 min joined)" }, source: "demo" }));
    const dayEvs = [...sess.filter(() => f.kinds.has("session")), ...vis];
    if (!all.length) return emptyDay(d0);
    const mode = `<div class="seg tl-mode" role="radiogroup" aria-label="${esc(t("tl.modeLabel"))}">${(["detail", "summary"] as const).map((m) => `<button type="button" role="radio" data-mode="${m}" aria-checked="${f.mode === m}">${esc(t(`tl.mode.${m}`))}</button>`).join("")}</div>`;
    if (f.mode === "summary") return mode + daySummary(all, d0);
    // window: 06:00–24:00 or wider if events fall outside
    const first = Math.min(...dayEvs.map((e) => e.start)), last = Math.max(...dayEvs.map((e) => e.end));
    const w0 = Math.min(d0 + 7 * H, Math.floor((first - d0) / H) * H + d0), w1 = Math.max(d0 + 22 * H, Math.ceil((last - d0) / H) * H + d0);
    const pct = (t0: number) => ((t0 - w0) / (w1 - w0)) * 100;
    const lanes: ActKind[] = ["session", "workspace", "project", "app", "ai", "focus", "git", "automation", "system"].filter((k) => f.kinds.has(k as ActKind)) as ActKind[];
    const hours: string[] = []; for (let h = w0; h <= w1; h += H) hours.push(`<span class="tl-hour" style="left:${pct(h)}%">${esc(time(h).replace(/:00$/, store.get().prefs.clock === "12h" ? ":00" : ""))}</span>`);
    const gaps = all.filter((e) => e.kind === "gap");
    const lane = (k: ActKind) => {
      const list = (k === "session" ? sess : vis.filter((e) => e.kind === k));
      // greedy row assignment for overlaps (apps run in parallel)
      const rows: number[] = []; const placed = list.map((e) => { let r = rows.findIndex((end) => end <= e.start); if (r < 0) { r = rows.length; rows.push(0); } rows[r] = Math.max(e.end, e.start + 6 * 60e3); return { e, r }; });
      const n = Math.max(1, rows.length);
      return `<div class="tl-lane tl-lane--${k}" style="--rows:${n}" role="group" aria-label="${esc(t(`tl.k.${k}`))}: ${list.length}"><div class="tl-lane__label"><svg class="i" aria-hidden="true"><use href="#i-${ICON[k]}"/></svg>${esc(t(`tl.k.${k}`))}</div><div class="tl-lane__track">
        ${gaps.map((g) => `<div class="tl-gapband" style="left:${pct(g.start)}%;width:${pct(g.end) - pct(g.start)}%" aria-hidden="true"></div>`).join("")}
        ${placed.map(({ e, r }) => evBtn(e, pct(e.start), Math.max(0, pct(e.end) - pct(e.start)), r)).join("")}</div></div>`;
    };
    const nowLine = Date.now() < w1 && Date.now() > w0 ? `<div class="tl-now" style="left:${pct(Date.now())}%" aria-hidden="true"><span class="live-dot"></span></div>` : "";
    return `${mode}<div class="tl-zoom" role="group" aria-label="${esc(t("tl.zoom"))}"><button type="button" class="btn btn--ghost btn--sm btn--icon" data-z="-1" aria-label="${esc(t("tl.zoomOut"))}" ${f.zoom <= 1 ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-minus"/></svg></button><span class="num">${f.zoom}×</span><button type="button" class="btn btn--ghost btn--sm btn--icon" data-z="1" aria-label="${esc(t("tl.zoomIn"))}" ${f.zoom >= 4 ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg></button></div>
      <div class="tl-scroll" tabindex="0" aria-label="${esc(t("tl.axisLabel"))}"><div class="tl-day" style="--zoom:${f.zoom}"><div class="tl-axis" aria-hidden="true"><div class="tl-lane__label"></div><div class="tl-lane__track">${hours.join("")}${nowLine}</div></div>
      ${lanes.map(lane).join("")}</div></div>
      ${gaps.length ? `<p class="tl-gapnote"><svg class="i" aria-hidden="true"><use href="#i-unknown"/></svg>${esc(t("tl.gapNote", { a: time(gaps[0].start), b: time(gaps[0].end) }))}</p>` : ""}`;
  }
  function evBtn(e: ActivityEvent, left: number, width: number, row: number) {
    const instant = e.end === e.start; const dim = f.q.trim() && !matches(e);
    const dur = instant ? time(e.start) : `${time(e.start)}–${time(e.end)} · ${fmtDur(e.end - e.start, L())}`;
    const label = e.kind === "project" ? byId(e.project!)?.name ?? e.project : e.title[L()];
    return `<button type="button" class="tl-ev tl-ev--${e.kind}${instant ? " tl-ev--instant" : ""}${sel === e.id ? " is-sel" : ""}${dim ? " is-dim" : ""}${e.source === "session" ? " tl-ev--live" : ""}" data-ev="${esc(e.id)}" style="left:${left}%;${instant ? "" : `width:${width}%;`}--row:${row}" aria-pressed="${sel === e.id}"
      aria-label="${esc(`${t(`tl.k.${e.kind}`)}: ${label}, ${dur}`)}">${instant ? `<span class="tl-ev__mark" aria-hidden="true"></span>` : ""}<span class="tl-ev__t">${esc(label)}</span></button>`;
  }
  function emptyDay(d0: number) {
    const before = d0 < dayStart(Date.now()) - (DAYS_BACK - 1) * 24 * H;
    return `<div class="lstate" role="status"><svg class="i" aria-hidden="true"><use href="#i-info"/></svg><h3>${esc(t(before ? "tl.outOfRange" : "tl.emptyDay"))}</h3><p>${esc(t(before ? "tl.outOfRange.d" : "tl.emptyDay.d"))}</p><button type="button" class="btn btn--sm" data-today>${esc(t("tl.today"))}</button></div>`;
  }
  function daySummary(all: ActivityEvent[], d0: number) {
    const s = summarize(all, d0, d0 + 24 * H); const story = all.filter((e) => visible(e) && e.kind !== "app").slice(0, 40);
    return `<div class="tl-sum"><p class="tl-sum__lede">${esc(t("tl.sumLede", { active: fmtDur(s.activeMs, L()), n: s.sessions.length, p: s.projects.length, focus: fmtDur(s.focusMs, L()), fn: s.focusCount }))}</p>
      <ol class="tl-story">${story.map((e) => `<li class="${e.kind === "gap" ? "is-gap" : ""}"><span class="num">${esc(time(e.start))}</span><span class="tl-glyph tl-k--${e.kind}" aria-hidden="true"></span><button type="button" class="linkbtn" data-ev="${esc(e.id)}">${esc(e.kind === "project" ? byId(e.project!)?.name ?? "" : e.title[L()])}</button><span class="muted">${esc(t(`tl.k.${e.kind}`))}${e.end > e.start ? ` · ${esc(fmtDur(e.end - e.start, L()))}` : ""}</span></li>`).join("")}</ol></div>`;
  }
  function detailPanel(evs: ActivityEvent[], a: number) {
    const all = [...evs, ...sessionsOf(evs).map((iv, i): ActivityEvent => ({ id: `sess${i}`, kind: "session", start: iv[0], end: iv[1], title: { tr: "Çalışma oturumu", en: "Work session" }, detail: { tr: "Uygulama kullanımının birleşimi (15 dk'dan kısa aralar dahil)", en: "Union of app use (gaps under 15 min joined)" }, source: "demo" }))];
    const e = all.find((x) => x.id === sel);
    if (!e) {
      if (scale === "month") { const s = summarize(evs, a, range()[1]); return `<div class="tl-p"><p class="overline">${esc(t("tl.monthTotal"))}</p><p class="tl-big num">${esc(fmtDur(s.activeMs, L()))}</p><p class="muted">${esc(t("tl.monthLede", { d: s.days, f: fmtDur(s.focusMs, L()) }))}</p><p class="tl-note">${esc(t("tl.notScore"))}</p></div>`; }
      const s = summarize(evs, a, a + 24 * H);
      return `<div class="tl-p"><p class="overline">${esc(t("tl.dayTotal"))}</p><p class="tl-big num">${esc(fmtDur(s.activeMs, L()))}</p>
        <dl class="tl-dl"><dt>${esc(t("tl.k.session"))}</dt><dd>${s.sessions.length}</dd><dt>${esc(t("tl.k.focus"))}</dt><dd>${esc(fmtDur(s.focusMs, L()))} · ${s.focusCount}</dd><dt>${esc(t("tl.k.ai"))}</dt><dd>${esc(fmtDur(s.aiMs, L()))}</dd><dt>${esc(t("tl.commits"))}</dt><dd>${s.commits}</dd></dl>
        ${s.projects.length ? `<h3 class="h-sec">${esc(t("tl.byProject"))}</h3>${bars(s.projects.map(([p, v]) => [byId(p)?.name ?? p, v]), s.activeMs)}` : ""}
        <p class="tl-note">${esc(t("tl.unionNote"))}</p><p class="tl-note">${esc(t("tl.pickHint"))}</p></div>`;
    }
    const rel = all.filter((x) => x.id !== e.id && x.kind !== "gap" && x.start < Math.max(e.end, e.start + 60e3) && x.end > e.start - 60e3).slice(0, 6);
    const p = e.project ? byId(e.project) : null;
    return `<div class="tl-p"><p class="overline"><span class="tl-glyph tl-k--${e.kind}" aria-hidden="true"></span> ${esc(t(`tl.k.${e.kind}`))}</p><h2>${esc(e.kind === "project" ? p?.name ?? "" : e.title[L()])}</h2>
      <dl class="tl-dl"><dt>${esc(t("tl.when"))}</dt><dd>${esc(dateLabel(e.start, { day: "numeric", month: "short" }))} · ${esc(time(e.start))}${e.end > e.start ? `–${esc(time(e.end))}` : ""}</dd>
      ${e.end > e.start ? `<dt>${esc(t("tl.duration"))}</dt><dd>${esc(fmtDur(e.end - e.start, L()))}</dd>` : ""}${e.app ? `<dt>${esc(t("tl.app"))}</dt><dd>${esc(e.app)}</dd>` : ""}${p ? `<dt>${esc(t("tl.project"))}</dt><dd>${esc(p.name)}</dd>` : ""}
      <dt>${esc(t("tl.source"))}</dt><dd>${esc(t(e.source === "session" ? "tl.src.session" : "tl.src.demo"))}</dd></dl>
      <p class="muted">${esc(e.detail[L()])}</p>
      <div class="tl-p__acts">${p ? `<a class="btn btn--sm btn--primary" href="#/projects/${p.id}">${esc(t("tl.openProject", { p: p.name }))}</a>` : ""}${e.ref && !e.ref.startsWith("#/projects/") ? `<a class="btn btn--sm" href="${esc(e.ref)}">${esc(t("tl.openRef"))}</a>` : ""}<button type="button" class="btn btn--ghost btn--sm" data-clear>${esc(t("au.done"))}</button></div>
      ${rel.length ? `<h3 class="h-sec">${esc(t("tl.related"))}</h3><ul class="tl-rel" role="list">${rel.map((r) => `<li><span class="tl-glyph tl-k--${r.kind}" aria-hidden="true"></span><button type="button" class="linkbtn" data-ev="${esc(r.id)}">${esc(r.kind === "project" ? byId(r.project!)?.name ?? "" : r.title[L()])}</button><span class="muted num">${esc(time(r.start))}</span></li>`).join("")}</ul>` : ""}</div>`;
  }
  const bars = (rows: [string, number][], max: number) => `<ul class="tl-bars" role="list">${rows.slice(0, 6).map(([k, v]) => `<li><span>${esc(k)}</span><span class="num">${esc(fmtDur(v, L()))}</span><i style="--p:${Math.round((v / Math.max(1, max)) * 100)}%" aria-hidden="true"></i></li>`).join("")}</ul>`;

  // ── week: 7 columns + weekly review ──
  function weekView(evs: ActivityEvent[], a: number) {
    const W0 = 7, W1 = 23; const y = (ts: number, d0: number) => Math.max(0, Math.min(100, ((ts - d0) / H - W0) / (W1 - W0) * 100));
    const cols = Array.from({ length: 7 }, (_, i) => {
      const d0 = dayStart(a + i * 24 * H + 12 * H); const future = d0 > Date.now(); const list = evs.filter((e) => e.start >= d0 && e.start < d0 + 24 * H);
      const s = summarize(list, d0, d0 + 24 * H); const blocks = list.filter((e) => (e.kind === "project" || e.kind === "focus" || e.kind === "gap" || e.kind === "ai") && visible(e));
      return `<div class="tl-wcol${future ? " is-future" : ""}${d0 === dayStart(Date.now()) ? " is-today" : ""}"><button type="button" class="tl-whead" data-day="${dayKey(d0)}" ${future ? "disabled" : ""} aria-label="${esc(dateLabel(d0))}: ${esc(fmtDur(s.activeMs, L()))}">
        <span>${esc(new Date(d0).toLocaleDateString(locale(), { weekday: "short" }))}</span><b class="num">${new Date(d0).getDate()}</b><small class="num">${future ? "" : list.length ? esc(fmtDur(s.activeMs, L())) : "—"}</small></button>
        <div class="tl-wtrack">${blocks.map((e) => `<button type="button" class="tl-wb tl-ev--${e.kind}${sel === e.id ? " is-sel" : ""}${f.q.trim() && !matches(e) ? " is-dim" : ""}" data-ev="${esc(e.id)}" data-evday="${dayKey(d0)}" style="top:${y(e.start, d0)}%;height:${Math.max(1.2, y(e.end, d0) - y(e.start, d0))}%" aria-label="${esc(`${t(`tl.k.${e.kind}`)}: ${e.kind === "project" ? byId(e.project!)?.name : e.title[L()]}, ${time(e.start)}–${time(e.end)}`)}"></button>`).join("")}
        ${!future && !list.length ? `<span class="tl-wempty">${esc(t("tl.noRecord"))}</span>` : ""}</div></div>`;
    });
    const ticks = [8, 12, 16, 20].map((h) => `<span style="top:${((h - W0) / (W1 - W0)) * 100}%">${String(h).padStart(2, "0")}:00</span>`).join("");
    return `<div class="tl-week"><div class="tl-wticks" aria-hidden="true">${ticks}</div>${cols.join("")}</div><p class="tl-note">${esc(t("tl.weekHint"))}</p>`;
  }
  function review(a: number) {
    // a week in progress is compared with the SAME elapsed span of the previous week (not the whole week)
    const evs = allEvents(); const curEnd = Math.min(a + 7 * 24 * H, Date.now()); const partial = curEnd < a + 7 * 24 * H;
    const cur = summarize(evs, a, curEnd), prev = summarize(evs, a - 7 * 24 * H, curEnd - 7 * 24 * H);
    const delta = (x: number, y: number) => { if (!y) return `<span class="tl-delta">${esc(t("tl.noPrev"))}</span>`; const d = Math.round(((x - y) / y) * 100); return `<span class="tl-delta">${d === 0 ? "=" : d > 0 ? "▲" : "▼"} ${Math.abs(d)}% <span class="sr-only">${esc(t(d > 0 ? "tl.more" : "tl.less"))}</span>${esc(t("tl.vsPrev"))}</span>`; };
    const wsTotal = cur.workspaces.reduce((s, [, v]) => s + v, 0) || 1;
    return `<div class="tl-p tl-review"><p class="overline">${esc(t("tl.review"))}</p>
      <div class="tl-kv"><span>${esc(t("tl.activeTotal"))}</span><b class="num">${esc(fmtDur(cur.activeMs, L()))}</b>${delta(cur.activeMs, prev.activeMs)}</div>
      <div class="tl-kv"><span>${esc(t("tl.k.focus"))}</span><b class="num">${esc(fmtDur(cur.focusMs, L()))} · ${cur.focusCount}</b>${delta(cur.focusMs, prev.focusMs)}</div>
      <div class="tl-kv"><span>${esc(t("tl.inProjects"))}</span><b class="num">${esc(fmtDur(cur.projects.reduce((s, [, v]) => s + v, 0), L()))}</b>${delta(cur.projects.reduce((s, [, v]) => s + v, 0), prev.projects.reduce((s, [, v]) => s + v, 0))}</div>
      ${cur.projects.length ? `<h3 class="h-sec">${esc(t("tl.byProject"))}</h3>${bars(cur.projects.map(([p, v]) => [byId(p)?.name ?? p, v]), cur.projects[0][1])}` : ""}
      ${cur.apps.length ? `<h3 class="h-sec">${esc(t("tl.topApps"))}</h3>${bars(cur.apps, cur.apps[0][1])}` : ""}
      ${cur.workspaces.length ? `<h3 class="h-sec">${esc(t("tl.wsDist"))}</h3><div class="tl-stack" role="img" aria-label="${esc(cur.workspaces.map(([w, v]) => `${t(`ws.${w}`)} ${Math.round((v / wsTotal) * 100)}%`).join(", "))}">${cur.workspaces.map(([, v], i) => `<i class="tl-stack__s${i}" style="flex:${v}"></i>`).join("")}</div><ul class="tl-stackleg" role="list">${cur.workspaces.map(([w, v], i) => `<li><i class="tl-stack__s${i}" aria-hidden="true"></i>${esc(t(`ws.${w}`))} <span class="num muted">${Math.round((v / wsTotal) * 100)}%</span></li>`).join("")}</ul>` : ""}
      <p class="tl-note">${esc(t(partial ? "tl.samePeriod" : "tl.fullWeek"))}</p><p class="tl-note">${esc(t("tl.notScore"))}</p>${cur.gaps ? `<p class="tl-note">${esc(t("tl.gapsInWeek", { n: cur.gaps }))}</p>` : ""}</div>`;
  }

  // ── month: calendar ──
  function monthView(evs: ActivityEvent[], a: number) {
    const first = new Date(a); const lead = (first.getDay() + 6) % 7; const days = new Date(first.getFullYear(), first.getMonth() + 1, 0).getDate(); const min = dayStart(Date.now()) - (DAYS_BACK - 1) * 24 * H;
    const cells: string[] = Array.from({ length: lead }, () => `<div class="tl-mcell is-pad" aria-hidden="true"></div>`);
    for (let i = 1; i <= days; i++) {
      const d0 = new Date(first.getFullYear(), first.getMonth(), i).getTime(); const future = d0 > Date.now(); const out = d0 < min;
      const list = evs.filter((e) => e.start >= d0 && e.start < d0 + 24 * H); const s = summarize(list, d0, d0 + 24 * H); const hrs = s.activeMs / H;
      const state = future ? "future" : out ? "out" : !list.length ? "empty" : s.gaps ? "gap" : "ok";
      cells.push(`<button type="button" class="tl-mcell tl-mcell--${state}${d0 === dayStart(Date.now()) ? " is-today" : ""}" data-day="${dayKey(d0)}" ${future ? "disabled" : ""} aria-label="${esc(dateLabel(d0))}: ${esc(state === "ok" || state === "gap" ? fmtDur(s.activeMs, L()) : t(`tl.m.${state}`))}${s.focusCount ? `, ${s.focusCount} ${t("tl.k.focus")}` : ""}${state === "gap" ? `, ${t("tl.m.gap")}` : ""}">
        <span class="num tl-mday">${i}</span>${state === "ok" || state === "gap" ? `<b class="num">${esc(fmtDur(s.activeMs, L()))}</b><i class="tl-mbar" style="--p:${Math.min(100, (hrs / 10) * 100)}%" aria-hidden="true"></i><span class="tl-mfocus" aria-hidden="true">${"◆".repeat(Math.min(4, s.focusCount))}</span>${state === "gap" ? `<span class="tl-mtag">${esc(t("tl.m.gap"))}</span>` : ""}` : `<span class="tl-mtag">${esc(t(`tl.m.${state}`))}</span>`}</button>`);
    }
    const wd = Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i).toLocaleDateString(locale(), { weekday: "short" }));
    return `<div class="tl-month" role="group" aria-label="${esc(heading())}">${wd.map((w) => `<span class="tl-mwd" aria-hidden="true">${esc(w)}</span>`).join("")}${cells.join("")}</div><p class="tl-note">${esc(t("tl.monthLegend"))}</p>`;
  }

  // ── events ──
  const onClick = (e: Event) => {
    const b = (e.target as Element).closest("[data-step],[data-today],[data-scale],[data-kind],[data-ev],[data-day],[data-mode],[data-z],[data-clear],[data-demo-retry]") as HTMLElement | null; if (!b) return;
    if (b.dataset.step) { const n = +b.dataset.step; const d = new Date(date); if (scale === "day") d.setDate(d.getDate() + n); else if (scale === "week") d.setDate(d.getDate() + 7 * n); else d.setMonth(d.getMonth() + n, 1); go(scale, Math.min(dayStart(Date.now()), d.getTime())); return; }
    if (b.hasAttribute("data-today")) return go(scale, Date.now());
    if (b.dataset.scale) return go(b.dataset.scale as Scale, date);
    if (b.dataset.kind) { const k = b.dataset.kind as ActKind; if (f.kinds.has(k)) f.kinds.delete(k); else f.kinds.add(k); b.setAttribute("aria-pressed", String(f.kinds.has(k))); renderMain(); return; }
    if (b.dataset.mode) { f.mode = b.dataset.mode as typeof f.mode; renderMain(); ($(`[data-mode="${f.mode}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (b.dataset.z) { f.zoom = Math.max(1, Math.min(4, f.zoom * (+b.dataset.z > 0 ? 2 : 0.5))); renderMain(); ($(`[data-z="${b.dataset.z}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (b.hasAttribute("data-clear")) { const was = sel; sel = ""; router.go(`#/timeline/${scale}/${dayKey(date)}`, { replace: true }); renderMain(); ($(`[data-ev="${was}"]`, view) as HTMLElement | null)?.focus(); return; }
    if (b.hasAttribute("data-demo-retry")) { load = "available"; shell(); return; }
    if (b.dataset.day && !b.dataset.ev) return go("day", parseKey(b.dataset.day)!);
    if (b.dataset.ev) { const id = b.dataset.ev; if (b.dataset.evday) return go("day", parseKey(b.dataset.evday)!, id); sel = sel === id ? "" : id; router.go(`#/timeline/${scale}/${dayKey(date)}${sel ? `/${sel}` : ""}`, { replace: true }); renderMain(); ($(`[data-ev="${id}"]`, view) as HTMLElement | null)?.focus(); }
  };
  const onChange = (e: Event) => {
    const tg = e.target as HTMLInputElement | HTMLSelectElement;
    if (tg.id === "tl-pick") { const d = parseKey(tg.value); if (d != null) go(scale, Math.min(d, dayStart(Date.now()))); }
    else if (tg.id === "tl-proj") { f.project = tg.value; renderMain(); }
    else if (tg.matches("[data-demo-state]")) { load = asLoadState(tg.value); renderMain(); }
  };
  const onInput = (e: Event) => { const tg = e.target as HTMLInputElement; if (tg.id === "tl-q") { f.q = tg.value; renderMain(); } };
  const onKey = (e: KeyboardEvent) => {
    const tg = e.target as HTMLElement;
    if (tg.id === "tl-q" && e.key === "Enter") { const first = $(".tl-ev:not(.is-dim), .tl-wb:not(.is-dim)", view) as HTMLElement | null; first?.click(); return; }
    // arrows walk events of the same lane (day view)
    if (tg.classList.contains("tl-ev") && (e.key === "ArrowRight" || e.key === "ArrowLeft")) {
      const list = $$<HTMLElement>(".tl-ev", tg.closest(".tl-lane__track")!).sort((x, y) => parseFloat(x.style.left) - parseFloat(y.style.left)); const i = list.indexOf(tg);
      const n = list[i + (e.key === "ArrowRight" ? 1 : -1)]; if (n) { e.preventDefault(); n.focus(); n.scrollIntoView({ block: "nearest", inline: "nearest" }); }
    }
    if (e.key === "Escape" && sel) { sel = ""; renderMain(); }
  };
  view.addEventListener("click", onClick); view.addEventListener("change", onChange); view.addEventListener("input", onInput); view.addEventListener("keydown", onKey);
  const off = store.subscribe((_s, ch) => { if (ch.includes("lang") || ch.includes("prefs")) shell(); });
  const offF = focus.onFocus(() => { if (focus.focusState().status === "workDone" && scale === "day" && date === dayStart(Date.now())) renderMain(); });
  const offL = live.subscribe(() => { if (scale === "day" && date === dayStart(Date.now()) && !live.run()) renderMain(); });
  shell();
  (window as unknown as { __stl: unknown }).__stl = { summarize, allEvents, union, clip };
  return {
    update(r: Route) {
      const ns = SCALES.includes(r.params.view as Scale) ? (r.params.view as Scale) : "day"; const [k, ev] = (r.params.sel || "").split("/");
      scale = ns; date = Math.min(dayStart(Date.now()), parseKey(k ?? "") ?? dayStart(Date.now())); sel = ev || ""; shell();
    },
    destroy() { view.removeEventListener("click", onClick); view.removeEventListener("change", onChange); view.removeEventListener("input", onInput); view.removeEventListener("keydown", onKey); off(); offF(); offL(); },
  };
}
export type { Iv };
