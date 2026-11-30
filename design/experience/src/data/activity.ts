// ═══════════════════════════════════════════════════════════════════════════
// PROTOTYPE ACTIVITY HISTORY (Timeline) — deterministic demo days relative to today. Nothing is collected:
// no keystrokes, no screenshots, no window titles. Real collection (Phase 10) is opt-in per
// Settings › Privacy and defaults to OFF. Durations are computed as interval UNIONS, so overlapping
// app sessions are never double-counted. Active time is not a productivity score.
// ═══════════════════════════════════════════════════════════════════════════
import type { L } from "./world";
import { WS_OF } from "./world";
import * as focus from "../core/focus";
import { live } from "../core/live";

export type ActKind = "session" | "workspace" | "project" | "app" | "ai" | "git" | "system" | "focus" | "automation" | "gap";
/** ActivityEvent — instants have end === start. */
export interface ActivityEvent { id: string; kind: ActKind; start: number; end: number; title: L; detail: L; project?: string; app?: string; tool?: string; ref?: string; source: "demo" | "session" }
export const KINDS: ActKind[] = ["session", "workspace", "project", "app", "ai", "focus", "git", "automation", "system"];
export const DAYS_BACK = 28;

const l = (tr: string, en: string): L => ({ tr, en });
const MIN = 60e3;
export const dayStart = (d: Date | number) => { const x = new Date(d); x.setHours(0, 0, 0, 0); return x.getTime(); };
export const dayKey = (t: number) => { const d = new Date(t); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; };
export const parseKey = (k: string) => { const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(k); if (!m) return null; const d = new Date(+m[1], +m[2] - 1, +m[3]); return isNaN(+d) ? null : d.getTime(); };
const hm = (s: string) => { const [h, m] = s.split(":").map(Number); return (h * 60 + m) * MIN; };

// ── day templates (minutes of day). Apps overlap on purpose. ──
type Tpl = { apps: [string, string, string, string?][]; projects: [string, string, string][]; ai: [string, string, string, string, string, string][]; git: [string, string, string, string][]; focus: [string, string, string, string?][]; ws: [string, string][]; sys: [string, string, string][]; gap?: [string, string] };
const DEV: Tpl = {
  ws: [["09:05", "development"]],
  apps: [["VS Code", "09:10", "12:05", "s"], ["Microsoft Edge", "09:20", "10:40"], ["Windows Terminal", "10:00", "11:30", "s"], ["VS Code", "13:10", "17:40", "afet360"], ["Microsoft Edge", "15:00", "16:10"], ["Docker Desktop", "13:12", "17:45"]],
  projects: [["s", "09:15", "12:00"], ["afet360", "13:15", "15:50"], ["s", "16:00", "17:35"]],
  ai: [["claude", "s", "10:10", "10:52", "Test yazımı", "Writing tests"], ["codex", "afet360", "14:00", "14:22", "Harita testlerini gözden geçirme", "Reviewing map tests"]],
  git: [["s", "11:48", "Phase prototipi: ekran iskeletleri", "Phase prototype: screen scaffolds"], ["afet360", "15:42", "Çevrimdışı kuyruk düzeltmesi", "Offline queue fix"]],
  focus: [["09:30", "09:55", "25/5", "s"], ["13:20", "14:10", "50/10", "afet360"]],
  sys: [["09:02", "Docker Desktop başladı", "Docker Desktop started"], ["12:30", "Windows Update: yeniden başlatma bekliyor", "Windows Update: restart pending"]],
};
const GAME: Tpl = {
  ws: [["10:00", "gamedev"], ["15:30", "development"]],
  apps: [["Godot Editor", "10:05", "14:40", "wrong-floor"], ["Microsoft Edge", "11:00", "11:25"], ["VS Code", "10:30", "13:50", "wrong-floor"], ["VS Code", "15:35", "18:10", "agnobet"], ["Spotify", "10:10", "13:00"]],
  projects: [["wrong-floor", "10:10", "14:30"], ["agnobet", "15:40", "18:00"]],
  ai: [["claude", "wrong-floor", "11:40", "12:21", "Bölüm 4 bulmaca dengesi", "Level 4 puzzle balance"], ["codex", "agnobet", "16:30", "16:37", "Rota kuralları", "Rota rules"]],
  git: [["wrong-floor", "14:20", "Asansör kapısı zamanlaması", "Elevator door timing"]],
  focus: [["10:20", "11:10", "50/10", "wrong-floor"], ["16:00", "16:25", "25/5", "agnobet"]],
  sys: [["16:31", "agnobet-postgres durdu", "agnobet-postgres stopped"]],
};
const STUDY: Tpl = {
  ws: [["18:55", "study"]],
  apps: [["Obsidian", "19:00", "21:10"], ["Microsoft Edge", "19:05", "20:40"]],
  projects: [], ai: [["local", "", "19:40", "19:52", "BFS özet notu", "BFS summary note"]], git: [],
  focus: [["19:05", "19:55", "50/10"], ["20:05", "20:55", "50/10"]],
  sys: [],
};
const LIGHT: Tpl = { ws: [["11:00", "gamedev"]], apps: [["Godot Editor", "11:05", "12:35", "cloud-comber"], ["Spotify", "11:00", "12:40"]], projects: [["cloud-comber", "11:10", "12:30"]], ai: [], git: [["cloud-comber", "12:28", "Rüzgâr alanı denemesi", "Wind field experiment"]], focus: [], sys: [] };

/** Which template a day uses (deterministic by weekday + offset; one weekday ~9 days back has a data gap, Sundays are empty). */
function templateFor(offset: number, weekday: number, gapOffset: number): Tpl[] {
  if (weekday === 0) return []; // Sunday: no activity (empty-day state)
  if (weekday === 6) return [LIGHT];
  const base = weekday === 2 || weekday === 4 ? [GAME] : [DEV];
  if (offset % 3 === 1) base.push(STUDY);
  if (offset === gapOffset) return [{ ...base[0], gap: ["11:00", "15:00"] }];
  return base;
}

let cache: { key: string; events: ActivityEvent[] } | null = null;
function demoEvents(): ActivityEvent[] {
  const today = dayStart(Date.now()); const key = dayKey(today);
  if (cache?.key === key) return cache.events;
  const out: ActivityEvent[] = []; let n = 0;
  // the data gap sits on the first weekday at least 8 days back (always inside the demo range, never a weekend)
  let gapOffset = 8; while ([0, 6].includes(new Date(dayStart(today - gapOffset * 864e5 + 3600e3 * 12)).getDay())) gapOffset++;
  for (let off = 0; off < DAYS_BACK; off++) {
    const d0 = dayStart(today - off * 864e5 + 3600e3 * 12); const wd = new Date(d0).getDay();
    for (const tp of templateFor(off, wd, gapOffset)) {
      const gap = tp.gap ? [d0 + hm(tp.gap[0]), d0 + hm(tp.gap[1])] : null;
      const push = (e: Omit<ActivityEvent, "id" | "source">) => {
        if (gap && e.start < gap[1] && e.end > gap[0]) { // S was closed: nothing recorded in the gap
          if (e.start >= gap[0] && e.end <= gap[1]) return;
          if (e.start < gap[0]) out.push({ ...e, end: Math.min(e.end, gap[0]), id: `d${++n}`, source: "demo" });
          if (e.end > gap[1]) out.push({ ...e, start: Math.max(e.start, gap[1]), id: `d${++n}`, source: "demo" });
          return;
        }
        out.push({ ...e, id: `d${++n}`, source: "demo" });
      };
      tp.ws.forEach(([t, ws]) => push({ kind: "workspace", start: d0 + hm(t), end: d0 + hm(t), title: l(`Çalışma alanı: ${ws}`, `Workspace: ${ws}`), detail: l("Çalışma alanı etkinleştirildi", "Workspace activated") }));
      tp.apps.forEach(([app, a, b, p]) => push({ kind: "app", start: d0 + hm(a), end: d0 + hm(b), app, project: p, title: l(app, app), detail: l("Uygulama ön planda / açık (yalnız uygulama adı; pencere başlığı yok)", "App in use (app name only; no window titles)") }));
      tp.projects.forEach(([p, a, b]) => push({ kind: "project", start: d0 + hm(a), end: d0 + hm(b), project: p, title: l(p, p), detail: l("Proje klasöründe etkinlik", "Activity in the project folder"), ref: `#/projects/${p}` }));
      tp.ai.forEach(([tool, p, a, b, tr, en]) => push({ kind: "ai", start: d0 + hm(a), end: d0 + hm(b), tool, project: p || undefined, title: l(`${tool === "local" ? "Local AI" : tool[0].toUpperCase() + tool.slice(1)}: ${tr}`, `${tool === "local" ? "Local AI" : tool[0].toUpperCase() + tool.slice(1)}: ${en}`), detail: l("Demo AI oturumu", "Demo AI session"), ref: "#/ai/sessions" }));
      tp.git.forEach(([p, t, tr, en]) => push({ kind: "git", start: d0 + hm(t), end: d0 + hm(t), project: p, title: l(`commit · ${tr}`, `commit · ${en}`), detail: l("Demo Git etkinliği", "Demo Git activity"), ref: `#/projects/${p}/git` }));
      tp.focus.forEach(([a, b, preset, p]) => push({ kind: "focus", start: d0 + hm(a), end: d0 + hm(b), project: p, title: l(`Focus ${preset}`, `Focus ${preset}`), detail: l("Tamamlanan odak oturumu", "Completed focus session"), ref: "#/focus" }));
      tp.sys.forEach(([t, tr, en]) => push({ kind: "system", start: d0 + hm(t), end: d0 + hm(t), title: l(tr, en), detail: l("Sistem olayı (demo)", "System event (demo)"), ref: /postgres|Docker/.test(en) ? "#/system/docker" : "#/system" }));
      if (gap) out.push({ id: `d${++n}`, kind: "gap", start: gap[0], end: gap[1], title: l("Veri yok — S kapalıydı", "No data — S was closed"), detail: l("Bu aralıkta kayıt tutulmadı; süre hesaplarına katılmaz.", "Nothing was recorded here; excluded from durations."), source: "demo" });
    }
  }
  cache = { key, events: out }; return out;
}

/** Demo history + this session's real prototype events (Focus sessions, automation runs, assistant actions). Future is clipped. */
export function allEvents(): ActivityEvent[] {
  const now = Date.now();
  const fs: ActivityEvent[] = focus.sessions().map((s) => ({ id: s.id, kind: "focus", start: s.start, end: s.end, project: s.project, title: l(`Focus ${s.preset}${s.goal ? ` · ${s.goal}` : ""}`, `Focus ${s.preset}${s.goal ? ` · ${s.goal}` : ""}`),
    detail: s.completed ? l(`Tamamlandı · ${Math.round(s.activeSec / 60)} dk aktif · ${s.pauses} duraklatma (bu prototip oturumu)`, `Completed · ${Math.round(s.activeSec / 60)} min active · ${s.pauses} pauses (this prototype session)`) : l(`Erken bitirildi · ${Math.round(s.activeSec / 60)} dk aktif (bu prototip oturumu)`, `Ended early · ${Math.round(s.activeSec / 60)} min active (this prototype session)`), ref: "#/focus", source: "session" }));
  const se: ActivityEvent[] = live.events().map((e) => ({ id: e.id, kind: e.kind === "automation" ? "automation" : e.kind === "workspace" ? "workspace" : "system", start: e.start, end: e.end, title: e.title, detail: e.detail, project: e.project, ref: e.ref, source: "session" }));
  return [...demoEvents(), ...fs, ...se].filter((e) => e.start <= now).map((e) => (e.end > now ? { ...e, end: now } : e)).sort((a, b) => a.start - b.start || a.end - b.end);
}

// ── interval math (unions; nothing counted twice) ──
export type Iv = [number, number];
export function union(iv: Iv[]): Iv[] {
  const s = iv.filter(([a, b]) => b > a).sort((x, y) => x[0] - y[0]); const out: Iv[] = [];
  for (const [a, b] of s) { const last = out[out.length - 1]; if (last && a <= last[1]) last[1] = Math.max(last[1], b); else out.push([a, b]); }
  return out;
}
export const total = (iv: Iv[]) => union(iv).reduce((t, [a, b]) => t + (b - a), 0);
export const clip = (iv: Iv[], a: number, b: number): Iv[] => iv.map(([x, y]) => [Math.max(a, x), Math.min(b, y)] as Iv).filter(([x, y]) => y > x);
/** Work sessions = app usage merged across gaps ≤ 15 min. */
export function sessionsOf(evs: ActivityEvent[]): Iv[] {
  const u = union(evs.filter((e) => e.kind === "app").map((e) => [e.start, e.end] as Iv)); const out: Iv[] = [];
  for (const iv of u) { const last = out[out.length - 1]; if (last && iv[0] - last[1] <= 15 * MIN) last[1] = iv[1]; else out.push([...iv] as Iv); }
  return out;
}
export interface Summary { activeMs: number; sessions: Iv[]; projects: [string, number][]; apps: [string, number][]; focusMs: number; focusCount: number; workspaces: [string, number][]; aiMs: number; commits: number; days: number; gaps: number }
export function summarize(evs: ActivityEvent[], a: number, b: number): Summary {
  const inR = evs.filter((e) => e.end >= a && e.start <= b);
  const of = (k: ActKind) => inR.filter((e) => e.kind === k);
  const by = (list: ActivityEvent[], key: (e: ActivityEvent) => string | undefined) => { const m = new Map<string, Iv[]>(); list.forEach((e) => { const k = key(e); if (k) m.set(k, [...(m.get(k) ?? []), [e.start, e.end]]); }); return [...m].map(([k, iv]) => [k, total(clip(iv, a, b))] as [string, number]).filter(([, v]) => v > 0).sort((x, y) => y[1] - x[1]); };
  const projects = by(of("project"), (e) => e.project);
  const ws = new Map<string, number>(); projects.forEach(([p, v]) => { const w = WS_OF[p] ?? "other"; ws.set(w, (ws.get(w) ?? 0) + v); });
  // study time has no project: attribute focus/app time on study days via workspace events of kind study
  const appIv = clip(of("app").map((e) => [e.start, e.end] as Iv), a, b);
  const days = new Set(inR.filter((e) => e.kind === "app").map((e) => dayKey(e.start))).size;
  const study = inR.filter((e) => e.kind === "app" && (e.app === "Obsidian")); if (study.length) ws.set("study", (ws.get("study") ?? 0) + total(clip(study.map((e) => [e.start, e.end] as Iv), a, b)));
  return { activeMs: total(appIv), sessions: clip(sessionsOf(inR), a, b), projects, apps: by(of("app"), (e) => e.app), focusMs: total(clip(of("focus").map((e) => [e.start, e.end] as Iv), a, b)), focusCount: of("focus").filter((e) => e.start >= a && e.start <= b).length,
    workspaces: [...ws].sort((x, y) => y[1] - x[1]), aiMs: total(clip(of("ai").map((e) => [e.start, e.end] as Iv), a, b)), commits: of("git").filter((e) => e.start >= a && e.start <= b).length, days, gaps: of("gap").length };
}
/** Monday-based week start. */
export const weekStart = (t: number) => { const d = new Date(dayStart(t)); const wd = (d.getDay() + 6) % 7; return dayStart(d.getTime() - wd * 864e5 + 3600e3 * 12); };
export const fmtDur = (ms: number, lang: "tr" | "en") => { const m = Math.round(ms / MIN); const h = Math.floor(m / 60), r = m % 60; return lang === "tr" ? (h ? `${h} sa ${r ? `${r} dk` : ""}`.trim() : `${r} dk`) : (h ? `${h} h ${r ? `${r} min` : ""}`.trim() : `${r} min`); };
