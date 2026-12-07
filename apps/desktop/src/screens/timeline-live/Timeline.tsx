// Live Timeline — Digital History (Phase 10, ADR-0012). Keeps the approved layout (.tl: header, date bar, kind
// filters, main view + side panel; day swimlanes, week columns, month calendar) and replaces the demo history with
// S's own records, assembled natively (s-activity): Focus sessions/breaks, project opens, workspace activations, AI
// sessions (hooks), automation runs, storage scans, knowledge indexing, system warnings and — only with consent —
// app intervals.
// - Calendar boundaries come from the local calendar (a DST day is 23 or 25 hours); all figures are interval unions
//   computed in Rust. "Not observed" (S was not running) is drawn as a hatched band and is never shown as zero.
// - Human Focus, AI (reported by hooks) and automation time are separate figures; none is added to another.
// - Untrusted strings (subjects) are React text, never HTML.
import { useCallback, useEffect, useMemo, useRef, useState, type ReactElement } from "react";
import { commands, type TimelineEvent_Serialize as Ev, type TimelineResult_Serialize as Res, type BucketSummary_Serialize as Sum, type TlKind } from "../../ipc/bindings";
import { t, lang, locale } from "../../core/i18n";
import { store } from "../../core/store";
import { router, type Route } from "../../core/router";
import { projectsState, onProjects } from "../../projects/live";
import { workspacesState, onWorkspaces } from "../../workspaces/live";

type Scale = "day" | "week" | "month";
const SCALES: Scale[] = ["day", "week", "month"];
export const KINDS: TlKind[] = ["focus", "break", "project", "workspace", "ai", "automation", "storage", "knowledge", "system", "app"];
const ICON: Record<TlKind, string> = { focus: "focus", break: "focus", project: "repo", workspace: "workspaces", ai: "ai", automation: "automations", storage: "storage", knowledge: "knowledge", system: "system", app: "app" };
const H = 3_600_000;
// local calendar helpers (DST-safe: always via Date, never by adding 24 h)
const dayStart = (ts: number) => new Date(ts).setHours(0, 0, 0, 0);
const addDays = (ts: number, n: number) => { const d = new Date(ts); d.setDate(d.getDate() + n); return d.setHours(0, 0, 0, 0); };
const weekStart = (ts: number) => addDays(dayStart(ts), -((new Date(ts).getDay() + 6) % 7));
const monthStart = (ts: number) => { const d = new Date(ts); return new Date(d.getFullYear(), d.getMonth(), 1).getTime(); };
const addMonths = (ts: number, n: number) => { const d = new Date(ts); return new Date(d.getFullYear(), d.getMonth() + n, 1).getTime(); };
export const dayKey = (ts: number) => { const d = new Date(ts); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; };
const parseKey = (k: string) => { const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(k); if (!m) return null; const v = new Date(+m[1], +m[2] - 1, +m[3]).getTime(); return Number.isFinite(v) ? v : null; };
const fmtDur = (ms: number) => { const m = Math.round(ms / 60_000); if (m < 60) return lang() === "tr" ? `${m} dk` : `${m} min`; const h = Math.floor(m / 60), r = m % 60; return lang() === "tr" ? `${h} sa${r ? ` ${r} dk` : ""}` : `${h} h${r ? ` ${r} min` : ""}`; };
const time = (ts: number) => { const d = new Date(ts); return store.get().prefs.clock === "12h" ? d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" }) : `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`; };
const errKey = (e: unknown) => { const k = (e as { messageKey?: string } | null)?.messageKey; return typeof k === "string" && /^errors\.[a-zA-Z_.]+$/.test(k) ? k : "errors.activity.db"; };

function range(scale: Scale, date: number): [number, number] {
  if (scale === "day") return [date, addDays(date, 1)];
  if (scale === "week") { const a = weekStart(date); return [a, addDays(a, 7)]; }
  const a = monthStart(date); return [a, addMonths(a, 1)];
}
function dayBuckets(a: number, b: number) { const out: { from: number; to: number; day: string }[] = []; for (let d = a; d < b; d = addDays(d, 1)) out.push({ from: d, to: addDays(d, 1), day: dayKey(d) }); return out; }
/** spans of [a, b) not covered by `cov` (S was not running) */
function notObserved(cov: { start: number | null; end: number | null }[], a: number, b: number): [number, number][] {
  const out: [number, number][] = []; let cur = a;
  for (const c of cov) { const s = c.start ?? a, e = c.end ?? a; if (s > cur) out.push([cur, Math.min(s, b)]); cur = Math.max(cur, e); }
  if (cur < b) out.push([cur, b]);
  return out.filter(([x, y]) => y - x >= 60_000);
}
function totals(s: Sum[]) {
  const z = { focusMs: 0, breakMs: 0, aiMs: 0, automationMs: 0, observedMs: 0, done: 0, cancelled: 0, interrupted: 0, ai: 0, runs: 0, ws: 0, opens: 0, appMs: 0, goal: 0, plansTotal: 0, plansDone: 0, hours: new Array(24).fill(0) as number[] };
  for (const b of s) {
    z.focusMs += b.focusMs ?? 0; z.breakMs += b.breakMs ?? 0; z.aiMs += b.aiMs ?? 0; z.automationMs += b.automationMs ?? 0; z.observedMs += b.observedMs ?? 0;
    z.done += b.sessionsCompleted; z.cancelled += b.sessionsCancelled; z.interrupted += b.sessionsInterrupted; z.ai += b.aiSessions; z.runs += b.automationRuns;
    z.ws += b.workspaceActivations; z.opens += b.projectOpens; z.appMs += b.appMs ?? 0; z.goal += b.goalMin ?? 0; z.plansTotal += b.plansTotal; z.plansDone += b.plansDone;
    b.focusByHour.forEach((m, i) => { const h = b.from != null ? new Date(b.from + i * H).getHours() : i; z.hours[h] += m; });
  }
  return z;
}

export function useRerender(sub: (f: () => void) => () => void) { const [, set] = useState(0); useEffect(() => sub(() => set((x) => x + 1)), [sub]); }
const projName = (id: string | null | undefined) => (id ? projectsState().projects.find((p) => p.id === id)?.name ?? id : "");
const wsName = (id: string | null | undefined) => (id ? workspacesState().list.find((w) => w.id === id)?.name ?? id : "");
function label(e: Ev) {
  if (e.kind === "project") return projName(e.projectId) || e.subject || t("tlv.ev.projectOpened");
  if (e.kind === "focus") return `${t("tl.k.focus")}${e.subject ? ` · ${t(`fs.m.${e.subject}`)}` : ""}`;
  if (e.kind === "break") return t("tl.k.break");
  // Phase 16: a voice session carries only its outcome (never the words spoken)
  if (e.event === "voiceSession") { const o = /^voice\.(completed|cancelled|error|empty|noSpeech)$/.exec(e.subject ?? "")?.[1]; return `${t("tlv.ev.voiceSession")}${o ? ` · ${t(`tlv.voice.${o}`)}` : ""}`; }
  return e.subject || t(`tlv.ev.${e.event}`);
}

// filters survive screen changes within the session
const F = { kinds: new Set<TlKind>(KINDS), project: "", q: "" };

export function Timeline({ route }: { route: Route }) {
  const scale: Scale = SCALES.includes(route.params.view as Scale) ? (route.params.view as Scale) : "day";
  const [dk, selId = ""] = (route.params.sel || "").split("/");
  const today = dayStart(Date.now());
  const date = Math.min(today, parseKey(dk ?? "") ?? today);
  const [a, b] = range(scale, date);
  const [kinds, setKinds] = useState(() => new Set(F.kinds));
  const [project, setProject] = useState(F.project);
  const [q, setQ] = useState(F.q); const [qq, setQq] = useState(F.q);
  const [res, setRes] = useState<Res | null>(null);
  const [sum, setSum] = useState<Sum[]>([]); const [prev, setPrev] = useState<Sum[]>([]);
  const [err, setErr] = useState<string | null>(null); const [loading, setLoading] = useState(true);
  const [tick, setTick] = useState(0);
  useRerender(onProjects); useRerender(onWorkspaces);
  useRerender(useCallback((f: () => void) => store.subscribe((_s, ch) => { if (ch.includes("lang") || ch.includes("prefs")) f(); }), []));
  useEffect(() => { const h = setTimeout(() => setQq(q), 200); F.q = q; return () => clearTimeout(h); }, [q]);
  useEffect(() => { F.kinds = kinds; F.project = project; }, [kinds, project]);
  // live refresh on S's own change events (Focus transitions, settings, clears); no polling
  useEffect(() => {
    let off: (() => void)[] = []; let dead = false;
    void import("@tauri-apps/api/event").then(async ({ listen }) => {
      const u = await Promise.all(["focus://changed", "activity://changed"].map((n) => listen(n, () => setTick((x) => x + 1))));
      if (dead) u.forEach((f) => f()); else off = u;
    });
    return () => { dead = true; off.forEach((f) => f()); };
  }, []);

  useEffect(() => {
    let dead = false; setLoading(true);
    const pa = scale === "month" ? addMonths(a, -1) : scale === "week" ? addDays(a, -7) : addDays(a, -1);
    const kindsArr = kinds.size === KINDS.length ? [] : [...kinds];
    const pid = project || null;
    const tl = scale === "month" ? Promise.resolve(null) : commands.activityGetTimeline({ from: a, to: b, kinds: kindsArr, projectId: pid, workspaceId: null, text: qq.trim() || null, limit: 5000 });
    Promise.all([tl, commands.activityGetSummary({ buckets: dayBuckets(a, b), projectId: pid }), commands.activityGetSummary({ buckets: dayBuckets(pa, a), projectId: pid })])
      .then(([r, s, p]) => { if (dead) return; setRes(r); setSum(s); setPrev(p); setErr(null); })
      .catch((e) => { if (!dead) setErr(errKey(e)); })
      .finally(() => { if (!dead) setLoading(false); });
    return () => { dead = true; };
  }, [scale, a, b, kinds, project, qq, tick]);

  const go = (s: Scale, d: number, ev = "") => router.go(`#/timeline/${s}/${dayKey(d)}${ev ? `/${ev}` : ""}`);
  const step = (n: number) => go(scale, scale === "day" ? addDays(date, n) : scale === "week" ? addDays(date, 7 * n) : addMonths(date, n));
  const heading = scale === "day" ? new Date(a).toLocaleDateString(locale(), { weekday: "long", day: "numeric", month: "long", year: "numeric" })
    : scale === "week" ? `${new Date(a).toLocaleDateString(locale(), { day: "numeric", month: "short" })} – ${new Date(b - 1).toLocaleDateString(locale(), { day: "numeric", month: "short", year: "numeric" })}`
      : new Date(a).toLocaleDateString(locale(), { month: "long", year: "numeric" });
  const events = res?.events ?? [];
  const sel = events.find((e) => e.id === selId) ?? null;
  const appTracking = res?.appTracking ?? false;
  const projects = projectsState().projects.filter((p) => !p.hidden);

  return (
    <div className="tl" data-scale={scale} data-live="true">
      <header className="in-head"><p className="overline">{t("tlv.kicker")}</p><h1>{t("tl.title")}</h1><p className="in-head__sub">{t("tlv.sub")}</p>
        <div className="in-head__tools"><a className="tl-priv" href="#/settings/privacy" title={t("tlv.privTip")}><svg className="i" aria-hidden="true"><use href="#i-permission" /></svg>{t(appTracking ? "tlv.priv.on" : "tlv.priv.off")}</a><a className="btn btn--sm btn--ghost" href="#/assistant/about/activity" data-tip={t("ask.assistantTip")}>{t("ask.assistant")}</a></div></header>
      <div className="tl-bar">
        <div className="tl-nav" role="group" aria-label={t("tl.dateNav")}>
          <button type="button" className="btn btn--ghost btn--sm btn--icon" onClick={() => step(-1)} aria-label={t(`tl.prev.${scale}`)}><svg className="i" aria-hidden="true"><use href="#i-chev-left" /></svg></button>
          <h2 className="tl-date" id="tl-date" aria-live="polite">{heading}</h2>
          <button type="button" className="btn btn--ghost btn--sm btn--icon" onClick={() => step(1)} aria-label={t(`tl.next.${scale}`)} disabled={b > Date.now()}><svg className="i" aria-hidden="true"><use href="#i-chev-right" /></svg></button>
          <button type="button" className="btn btn--sm" onClick={() => go(scale, today)} disabled={date === today}>{t("tl.today")}</button>
          <label className="field tl-pick"><svg className="i" aria-hidden="true"><use href="#i-calendar" /></svg><span className="sr-only">{t("tl.pickDate")}</span>
            <input type="date" value={dayKey(date)} max={dayKey(Date.now())} aria-label={t("tl.pickDate")} onChange={(e) => { const v = parseKey(e.target.value); if (v != null) go(scale, v); }} /></label>
        </div>
        <div className="seg" role="radiogroup" aria-label={t("tl.scale")}>{SCALES.map((s) => <button key={s} type="button" role="radio" aria-checked={s === scale} onClick={() => go(s, date)}>{t(`tl.s.${s}`)}</button>)}</div>
      </div>
      <div className="tl-filters">
        <div className="tl-kinds" role="group" aria-label={t("tl.kinds")}>{KINDS.filter((k) => k !== "app" || appTracking).map((k) => (
          <button key={k} type="button" className={`tl-kchip tl-k--${k}`} aria-pressed={kinds.has(k)} onClick={() => setKinds((s) => { const n = new Set(s); if (n.has(k)) n.delete(k); else n.add(k); return n.size ? n : new Set(KINDS); })}>
            <span className="tl-glyph" aria-hidden="true"></span>{t(`tl.k.${k}`)}</button>))}</div>
        <label className="field tl-proj"><span className="sr-only">{t("tl.project")}</span>
          <select value={project} aria-label={t("tl.project")} onChange={(e) => setProject(e.target.value)}><option value="">{t("tl.allProjects")}</option>{projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
        {scale !== "month" && <><label className="field tl-search"><svg className="i" aria-hidden="true"><use href="#i-search" /></svg>
          <input type="search" value={q} maxLength={80} placeholder={t("tl.search")} aria-label={t("tl.search")} aria-describedby="tl-qn" onChange={(e) => setQ(e.target.value)} /></label>
          <span className="tl-qn muted" id="tl-qn" aria-live="polite">{qq.trim() && res ? t("tl.hits", { n: events.length }) : ""}</span></>}
      </div>
      <div className="tl-body">
        <section className="tl-main" aria-labelledby="tl-date" aria-busy={loading}>
          {err ? <div className="lstate" role="alert"><svg className="i" aria-hidden="true"><use href="#i-warning" /></svg><h3>{t(err)}</h3></div>
            : scale === "day" ? <DayView a={a} b={b} res={res} sel={selId} onSel={(id) => go("day", date, id === selId ? "" : id)} kinds={kinds} />
              : scale === "week" ? <WeekView a={a} res={res} sum={sum} sel={selId} onDay={(d, id) => go("day", d, id)} />
                : <MonthView a={a} b={b} sum={sum} onDay={(d) => go("day", d)} />}
          {res?.truncated && <p className="tl-note">{t("tlv.truncated")}</p>}
        </section>
        <aside className="tl-panel" aria-label={t("tl.details")}>
          {sel ? <Detail e={sel} onClose={() => go(scale, date)} /> : <Insights scale={scale} sum={sum} prev={prev} appTracking={appTracking} />}
        </aside>
      </div>
    </div>
  );
}

function evClass(e: Ev, instant: boolean, sel: boolean) {
  return `tl-ev tl-ev--${e.kind}${instant ? " tl-ev--instant" : ""}${sel ? " is-sel" : ""}${e.state === "running" || e.state === "paused" || e.state === "break" ? " tl-ev--live" : ""}`;
}

function DayView({ a, b, res, sel, onSel, kinds }: { a: number; b: number; res: Res | null; sel: string; onSel: (id: string) => void; kinds: Set<TlKind> }) {
  const scroll = useRef<HTMLDivElement>(null);
  if (!res) return <div className="lstate" role="status"><p>{t("tlv.loading")}</p></div>;
  const now = Date.now(); const end = Math.min(b, now);
  const gaps = a < now ? notObserved(res.coverage, a, end) : [];
  const evs = res.events;
  if (!evs.length) {
    const never = gaps.length === 1 && gaps[0][0] === a && gaps[0][1] >= end - 60_000;
    return <div className="lstate" role="status"><svg className="i" aria-hidden="true"><use href="#i-info" /></svg>
      <h3>{t(never ? "tlv.notObserved" : "tl.emptyDay")}</h3><p>{t(never ? "tlv.notObserved.d" : "tlv.emptyDay.d")}</p></div>;
  }
  const pct = (x: number) => ((Math.max(a, Math.min(b, x)) - a) / (b - a)) * 100;
  const hours: number[] = []; for (let h = a; h < b; h += H) hours.push(h);
  const lanes = KINDS.filter((k) => kinds.has(k) && evs.some((e) => e.kind === k));
  return <>
    <div className="tl-scroll" ref={scroll} tabIndex={0} aria-label={t("tl.axisLabel")}><div className="tl-day" style={{ ["--zoom" as string]: 1 }}>
      <div className="tl-axis" aria-hidden="true"><div className="tl-lane__label"></div><div className="tl-lane__track">
        {hours.filter((_, i) => i % 2 === 0).map((h) => <span key={h} className="tl-hour" style={{ left: `${pct(h)}%` }}>{time(h)}</span>)}
        {now > a && now < b && <div className="tl-now" style={{ left: `${pct(now)}%` }}><span className="live-dot"></span></div>}</div></div>
      {lanes.map((k) => {
        const list = evs.filter((e) => e.kind === k);
        const rows: number[] = [];
        const placed = list.map((e) => { const s = e.start ?? a; const en = Math.max(e.end ?? s, s + 6 * 60_000); let r = rows.findIndex((x) => x <= s); if (r < 0) { r = rows.length; rows.push(0); } rows[r] = en; return { e, r }; });
        return <div key={k} className={`tl-lane tl-lane--${k}`} style={{ ["--rows" as string]: Math.max(1, rows.length) }} role="group" aria-label={`${t(`tl.k.${k}`)}: ${list.length}`}>
          <div className="tl-lane__label"><svg className="i" aria-hidden="true"><use href={`#i-${ICON[k]}`} /></svg>{t(`tl.k.${k}`)}</div>
          <div className="tl-lane__track">
            {gaps.map(([x, y]) => <div key={x} className="tl-gapband" style={{ left: `${pct(x)}%`, width: `${pct(y) - pct(x)}%` }} aria-hidden="true"></div>)}
            {placed.map(({ e, r }) => {
              const s = e.start ?? a; const instant = e.end == null || e.end <= s;
              const lbl = label(e); const dur = instant ? time(s) : `${time(s)}–${time(e.end!)} · ${fmtDur((e.end ?? s) - s)}`;
              return <button key={e.id} type="button" className={evClass(e, instant, sel === e.id)} data-ev={e.id} aria-pressed={sel === e.id} aria-label={`${t(`tl.k.${e.kind}`)}: ${lbl}, ${dur}`}
                style={{ left: `${pct(s)}%`, ...(instant ? {} : { width: `${Math.max(0, pct(e.end!) - pct(s))}%` }), ["--row" as string]: r }} onClick={() => onSel(e.id)}>
                {instant && <span className="tl-ev__mark" aria-hidden="true"></span>}<span className="tl-ev__t">{lbl}</span></button>;
            })}
          </div></div>;
      })}
    </div></div>
    {gaps.length > 0 && <p className="tl-gapnote"><svg className="i" aria-hidden="true"><use href="#i-unknown" /></svg>{t("tlv.gapNote", { n: gaps.length, d: fmtDur(gaps.reduce((s, [x, y]) => s + y - x, 0)) })}</p>}
  </>;
}

function WeekView({ a, res, sum, sel, onDay }: { a: number; res: Res | null; sum: Sum[]; sel: string; onDay: (d: number, id?: string) => void }) {
  const now = Date.now(); const days = Array.from({ length: 7 }, (_, i) => addDays(a, i));
  const blocks = (res?.events ?? []).filter((e) => e.kind === "focus" || e.kind === "ai" || e.kind === "workspace" || e.kind === "project");
  return <div className="tl-week">
    <div className="tl-wticks" aria-hidden="true">{[0, 6, 12, 18, 24].map((h) => <span key={h} style={{ top: `${(h / 24) * 100}%` }}>{String(h).padStart(2, "0")}</span>)}</div>
    {days.map((d) => {
      const d1 = addDays(d, 1); const s = sum.find((x) => x.day === dayKey(d)); const future = d > now;
      const mine = blocks.filter((e) => (e.start ?? 0) < d1 && (e.end ?? e.start ?? 0) >= d);
      const pct = (x: number) => ((Math.max(d, Math.min(d1, x)) - d) / (d1 - d)) * 100;
      return <div key={d} className={`tl-wcol${d === dayStart(now) ? " is-today" : ""}${future ? " is-future" : ""}`}>
        <button type="button" className="tl-whead" onClick={() => onDay(d)} disabled={future}><small>{new Date(d).toLocaleDateString(locale(), { weekday: "short" })}</small><b className="num">{new Date(d).getDate()}</b>
          <small className="num">{s && (s.focusMs ?? 0) > 0 ? fmtDur(s.focusMs ?? 0) : ""}</small></button>
        <div className="tl-wtrack">
          {!future && s?.coverage === "notObserved" && <span className="tl-wempty">{t("tlv.notObservedShort")}</span>}
          {mine.map((e) => { const st = e.start ?? d; const en = Math.max(e.end ?? st, st + 10 * 60_000);
            return <button key={e.id} type="button" className={`tl-wb tl-ev--${e.kind}${sel === e.id ? " is-sel" : ""}`} style={{ top: `${pct(st)}%`, height: `${Math.max(0.8, pct(en) - pct(st))}%` }}
              aria-label={`${t(`tl.k.${e.kind}`)}: ${label(e)}, ${time(st)}`} onClick={() => onDay(d, e.id)}></button>; })}
        </div></div>;
    })}
  </div>;
}

function MonthView({ a, b, sum, onDay }: { a: number; b: number; sum: Sum[]; onDay: (d: number) => void }) {
  const pad = (new Date(a).getDay() + 6) % 7; const max = Math.max(1, ...sum.map((s) => s.focusMs ?? 0));
  const wd = Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i).toLocaleDateString(locale(), { weekday: "short" }));
  const cells: ReactElement[] = [];
  for (let i = 0; i < pad; i++) cells.push(<span key={`p${i}`} className="tl-mcell is-pad" aria-hidden="true"></span>);
  for (let d = a; d < b; d = addDays(d, 1)) {
    const s = sum.find((x) => x.day === dayKey(d)); const cov = s?.coverage ?? "future"; const f = s?.focusMs ?? 0;
    const state = cov === "future" ? "out" : cov === "notObserved" ? "empty" : "ok";
    cells.push(<button key={d} type="button" className={`tl-mcell tl-mcell--${state}${d === dayStart(Date.now()) ? " is-today" : ""}`} disabled={cov === "future"} onClick={() => onDay(d)}
      aria-label={`${new Date(d).toLocaleDateString(locale(), { day: "numeric", month: "long" })}: ${cov === "notObserved" ? t("tlv.notObservedShort") : `${t("tl.k.focus")} ${fmtDur(f)}`}`}>
      <span className="num tl-mday">{new Date(d).getDate()}</span>
      {cov === "observed" && <><b className="num">{f > 0 ? fmtDur(f) : "—"}</b><i className="tl-mbar" style={{ ["--p" as string]: `${Math.round((f / max) * 100)}%` }} aria-hidden="true"></i>
        {(s?.aiSessions ?? 0) > 0 && <span className="tl-mtag">{t("tl.k.ai")} · {s!.aiSessions}</span>}</>}
      {cov === "notObserved" && <span className="tl-mtag">{t("tlv.notObservedShort")}</span>}
    </button>);
  }
  return <><div className="tl-month">{wd.map((w) => <span key={w} className="tl-mwd">{w}</span>)}{cells}</div><p className="tl-note">{t("tlv.monthLegend")}</p></>;
}

function Detail({ e, onClose }: { e: Ev; onClose: () => void }) {
  const s = e.start ?? 0;
  return <div className="tl-p">
    <p className="overline"><span className={`tl-glyph tl-k--${e.kind}`} aria-hidden="true"></span>{t(`tl.k.${e.kind}`)}</p>
    <h2>{label(e)}</h2>
    <dl className="tl-dl">
      <dt>{t("tl.when")}</dt><dd>{new Date(s).toLocaleDateString(locale(), { day: "numeric", month: "short" })} · {time(s)}{e.end != null && e.end > s ? `–${time(e.end)}` : ""}</dd>
      {e.durationMs != null && <><dt>{t("tl.duration")}</dt><dd>{fmtDur(e.durationMs)}{e.kind === "focus" ? ` · ${t("tlv.activeOnly")}` : ""}</dd></>}
      {e.state && <><dt>{t("tlv.state")}</dt><dd>{t(`tlv.st.${e.state}`)}</dd></>}
      {e.projectId && <><dt>{t("tl.project")}</dt><dd>{projName(e.projectId)}</dd></>}
      {e.workspaceId && <><dt>{t("nav.workspaces")}</dt><dd>{wsName(e.workspaceId)}</dd></>}
      <dt>{t("tl.source")}</dt><dd>{t(`tlv.src.${e.source}`)}</dd>
      <dt>{t("tlv.evidence")}</dt><dd>{t(`tlv.conf.${e.confidence}`)} · <code>{e.evidence}</code></dd>
    </dl>
    {e.kind === "ai" && <p className="tl-note">{t("tlv.aiNote")}</p>}
    {e.kind === "app" && <p className="tl-note">{t("tlv.appNote")}</p>}
    <p>{e.route && /^#\/[a-z]+(\/[a-z0-9]+)*$/.test(e.route) && <a className="btn btn--sm" href={e.route}>{t("tl.openRef")}</a>} <button type="button" className="btn btn--ghost btn--sm" onClick={onClose}>{t("tlv.close")}</button></p>
  </div>;
}

function Insights({ scale, sum, prev, appTracking }: { scale: Scale; sum: Sum[]; prev: Sum[]; appTracking: boolean }) {
  const c = useMemo(() => totals(sum), [sum]); const p = useMemo(() => totals(prev), [prev]);
  const observedDays = sum.filter((s) => s.coverage === "observed").length; const pastDays = sum.filter((s) => s.coverage !== "future").length;
  const prevObserved = prev.some((s) => s.coverage === "observed");
  const delta = (x: number, y: number) => !prevObserved ? <span className="tl-delta">{t("tl.noPrev")}</span> : <span className="tl-delta">{t("tlv.vsPrev", { d: `${x >= y ? "+" : "−"}${fmtDur(Math.abs(x - y))}` })}</span>;
  const maxH = Math.max(1, ...c.hours);
  if (!observedDays && pastDays) return <div className="tl-p"><p className="overline">{t(`tlv.sum.${scale}`)}</p><h2>{t("tlv.notObserved")}</h2><p className="muted">{t("tlv.notObserved.d")}</p></div>;
  return <div className="tl-p">
    <p className="overline">{t(`tlv.sum.${scale}`)}</p>
    <p className="tl-big num">{fmtDur(c.focusMs)}</p>
    <p className="muted">{t("tlv.focusLede", { n: c.done })}{scale === "day" && c.goal ? ` · ${t("tlv.goal", { g: c.goal })}` : ""}</p>
    <div className="tl-kv"><span>{t("tl.k.focus")}</span><b className="num">{fmtDur(c.focusMs)}</b>{delta(c.focusMs, p.focusMs)}</div>
    <div className="tl-kv"><span>{t("tl.k.break")}</span><b className="num">{fmtDur(c.breakMs)}</b></div>
    <div className="tl-kv"><span>{t("tlv.sessions")}</span><b className="num">{c.done} / {c.cancelled} / {c.interrupted}</b><span className="tl-delta">{t("tlv.sessionsLegend")}</span></div>
    {c.plansTotal > 0 && <div className="tl-kv"><span>{t("fs.plan")}</span><b className="num">{c.plansDone}/{c.plansTotal}</b></div>}
    <div className="tl-kv"><span>{t("tl.k.ai")}</span><b className="num">{fmtDur(c.aiMs)} · {c.ai}</b><span className="tl-delta">{t("tlv.aiSeparate")}</span></div>
    <div className="tl-kv"><span>{t("tl.k.automation")}</span><b className="num">{c.runs}</b><span className="tl-delta">{t("tlv.autoSeparate")}</span></div>
    <div className="tl-kv"><span>{t("tl.k.workspace")}</span><b className="num">{c.ws}</b></div>
    <div className="tl-kv"><span>{t("tlv.opens")}</span><b className="num">{c.opens}</b></div>
    {appTracking && <div className="tl-kv"><span>{t("tl.k.app")}</span><b className="num">{fmtDur(c.appMs)}</b></div>}
    <div className="tl-kv"><span>{t("tlv.observed")}</span><b className="num">{fmtDur(c.observedMs)}</b>{scale !== "day" && <span className="tl-delta">{t("tlv.observedDays", { n: observedDays, m: pastDays })}</span>}</div>
    {c.focusMs > 0 && <><p className="overline" style={{ marginTop: 14 }}>{t("tlv.byHour")}</p>
      <div className="tlv-heat" role="img" aria-label={t("tlv.byHourLabel")}>{c.hours.map((m, h) => <i key={h} style={{ ["--a" as string]: m / maxH }} title={`${String(h).padStart(2, "0")}:00 · ${m} ${t("fo.min")}`}></i>)}</div>
      <div className="tlv-heatax" aria-hidden="true"><span>00</span><span>06</span><span>12</span><span>18</span><span>23</span></div></>}
    <p className="tl-note">{t("tlv.honest")}</p>
  </div>;
}
