// Phase 13 — the native S Island (separate frameless window, ADR-0023). It renders the snapshot the Rust hub emits
// (`desktop://island`); it decides nothing about priority, notices or placement itself. Timers run only while
// something real counts on screen (Focus, media position); there is no idle animation and nothing renders while
// the window is hidden. All text is escaped (SECURITY_MODEL §15).
import "../../../../design/tokens/tokens.css";
import "./island.css";
import spriteRaw from "../../../../design/brand/icons/sprite.svg?raw";
import { listen } from "@tauri-apps/api/event";
import { commands } from "../ipc/bindings";
import type {
  DeskView_Serialize as View, ActivityKind, MediaSession_Serialize as Session, VizFrame,
  AsstPlanView_Serialize as Plan, AsstRow, AssistantEvent_Serialize as AssistantEvent, IslandSize, IslandStyle, Input, MediaAction, DeskFocusAction, DeskRoute, QuickCard, CtlAction, CtlDisplays_Serialize, CtlNetwork_Serialize, CtlPlan,
  UniIslandPersonal_Serialize as UniPersonal,
} from "../ipc/bindings";
import { esc } from "../core/dom";
import { t, setLang, has } from "./i18n";
import { Viz } from "./viz";
import { extract } from "./palette";

// ── sizes: must match `desktop_cmd::Worker::target_size` (logical px) ──
function compactSize(size: IslandSize, style: IslandStyle): [number, number] {
  const [w, h] = size === "s" ? [184, 34] : size === "l" ? [260, 42] : [220, 38];
  return [style === "wide" ? w + 96 : w, h];
}
function openSize(size: IslandSize): [number, number] { return size === "s" ? [380, 268] : size === "l" ? [460, 330] : [420, 300]; }

let v: View | null = null;
let tab: ActivityKind | "quick" | "assistant" | "personal" | null = null;
let err = ""; let errTimer = 0;
let art: { token: string; rev: number; url: string | null } = { token: "", rev: -1, url: null };
let tickTimer = 0;
let hoverTimer = 0; let leaveTimer = 0;
let viz: Viz | null = null; let vizBig: Viz | null = null;
let asst: { conv: string | null; turn: string | null; state: "idle" | "busy" | "done" | "error"; text: string; plan: Plan | null; rows: AsstRow[]; consent: boolean } =
  { conv: null, turn: null, state: "idle", text: "", plan: null, rows: [], consent: false };
let lastShape = "";
/** The Assistant quick-input draft lives here, not in the DOM: collapsing the Island removes the input element.
 *  Phase 19: draft + conversation are also kept in the shell hub (memory only), so they survive the Island window
 *  being destroyed when it hides, and the main window can continue the same conversation. */
let draft = "";
let saveTimer = 0;
const saveSession = (now = false) => {
  clearTimeout(saveTimer);
  const put = () => void commands.desktopIslandSessionSet({ draft: draft.slice(0, 4000), conversationId: asst.conv }).catch(() => {});
  if (now) put(); else saveTimer = window.setTimeout(put, 500);
};
/** Phase 19 personal layer: counts only, read when the Personal tab opens (≤ every 30 s); never memory text. */
let pers: { data: UniPersonal | null; at: number; loading: boolean } = { data: null, at: 0, loading: false };
async function ensurePersonal() {
  if (pers.loading || Date.now() - pers.at < 30_000 || tab !== "personal" || !v?.personal) return;
  pers.loading = true;
  const data = await commands.unifiedIslandPersonal().catch(() => null);
  pers = { data, at: Date.now(), loading: false };
  render();
}
/** Panel scroll position per tab, so live updates (media position, volume, Focus) never jump back to the top. */
const scrollByTab = new Map<string, number>();
/** Phase 14 quick controls: Windows Control state, read only while the Controls tab is shown (≤ every 10 s). */
let ctl: { displays: CtlDisplays_Serialize | null; network: CtlNetwork_Serialize | null; at: number; loading: boolean } = { displays: null, network: null, at: 0, loading: false };
/** A Wi-Fi / Bluetooth change waiting for the user's approval inside the Island (single-use plan token). */
let ctlPlan: CtlPlan | null = null;
const usesCtl = () => !!v?.settings.island.quick.some((q) => q === "brightness" || q === "wifi" || q === "bluetooth" || q === "audioDevice");
async function ensureCtl() {
  if (ctl.loading || Date.now() - ctl.at < 10_000 || tab !== "quick" || !usesCtl()) return;
  ctl.loading = true;
  const [displays, network] = await Promise.all([commands.controlGetDisplays().catch(() => null), commands.controlGetNetwork().catch(() => null)]);
  ctl = { displays, network, at: Date.now(), loading: false };
  render();
}
async function ctlDirect(a: CtlAction) { try { await commands.controlDirect(a); } catch (e) { fail(e); } ctl.at = 0; void ensureCtl(); }

/** A range slider is being dragged: re-rendering would replace it mid-drag, so updates wait until release. */
let dragging = false; let pendingRender = false;

const root = document.getElementById("island")!;
const holder = document.createElement("div"); holder.hidden = true; holder.innerHTML = spriteRaw; document.body.prepend(holder);
holder.querySelector("svg")!.insertAdjacentHTML("beforeend", `
  <symbol id="i-play" viewBox="0 0 20 20"><path d="M6.5 4.5v11l9-5.5Z"/></symbol>
  <symbol id="i-pause" viewBox="0 0 20 20"><path d="M7 4.5v11M13 4.5v11"/></symbol>
  <symbol id="i-next" viewBox="0 0 20 20"><path d="M5 5l7 5-7 5ZM15 5v10"/></symbol>
  <symbol id="i-prev" viewBox="0 0 20 20"><path d="M15 5l-7 5 7 5ZM5 5v10"/></symbol>
  <symbol id="i-shuffle" viewBox="0 0 20 20"><path d="M3 6h3l8 8h3M14 4l3 2-3 2M3 14h3l2-2M11 8l3-2h3M14 12l3 2-3 2"/></symbol>
  <symbol id="i-repeat" viewBox="0 0 20 20"><path d="M4 9V7.5A2.5 2.5 0 0 1 6.5 5H16M14 3l2 2-2 2M16 11v1.5a2.5 2.5 0 0 1-2.5 2.5H4M6 17l-2-2 2-2"/></symbol>
  <symbol id="i-vol" viewBox="0 0 20 20"><path d="M3.5 8v4h3l4 3.5v-11l-4 3.5ZM13.5 7.5a3.5 3.5 0 0 1 0 5M15.5 5.5a6.3 6.3 0 0 1 0 9"/></symbol>
  <symbol id="i-mute" viewBox="0 0 20 20"><path d="M3.5 8v4h3l4 3.5v-11l-4 3.5ZM13.5 8l4 4M17.5 8l-4 4"/></symbol>
  <symbol id="i-bat" viewBox="0 0 20 20"><rect x="2.5" y="6" width="13.5" height="8" rx="1.6"/><path d="M17.5 8.5v3"/></symbol>
  <symbol id="i-bolt" viewBox="0 0 20 20"><path d="M11 3 5 11h4.5L8.5 17 15 9h-4.5Z"/></symbol>
  <symbol id="i-pin" viewBox="0 0 20 20"><path d="M7.5 3.5h5l-1 4 3 3H5.5l3-3ZM10 10.5v6"/></symbol>
  <symbol id="i-close" viewBox="0 0 20 20"><path d="m5 5 10 10M15 5 5 15"/></symbol>
  <symbol id="i-eq" viewBox="0 0 20 20"><path d="M5 14V9M10 14V5M15 14v-3"/></symbol>
  <symbol id="i-music" viewBox="0 0 20 20"><path d="M8 14.5V4.5l8-1.5v10"/><circle cx="6" cy="14.5" r="2"/><circle cx="14" cy="13" r="2"/></symbol>
  <symbol id="i-chev-up" viewBox="0 0 20 20"><path d="m5 12.5 5-5 5 5"/></symbol>
  <symbol id="i-sun" viewBox="0 0 20 20"><circle cx="10" cy="10" r="3.2"/><path d="M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M4.7 15.3l1.4-1.4M13.9 6.1l1.4-1.4"/></symbol>
  <symbol id="i-eye" viewBox="0 0 20 20"><path d="M2.5 10s2.8-5 7.5-5 7.5 5 7.5 5-2.8 5-7.5 5-7.5-5-7.5-5Z"/><circle cx="10" cy="10" r="2.2"/></symbol>
  <symbol id="i-mic" viewBox="0 0 20 20"><rect x="7.5" y="3" width="5" height="9" rx="2.5"/><path d="M4.8 9.6a5.2 5.2 0 0 0 10.4 0M10 14.8V17M7.4 17h5.2"/></symbol>
  <symbol id="i-send" viewBox="0 0 20 20"><path d="M3.5 10 16.5 4l-4 12-2.5-5Z"/></symbol>`);
const ic = (n: string) => `<svg class="i" aria-hidden="true" focusable="false"><use href="#i-${n}"/></svg>`;

// ── helpers ──
const motion = () => v?.settings.island.motion === "off" || matchMedia("(prefers-reduced-motion: reduce)").matches ? "off" : v?.settings.island.motion ?? "full";
const fmtMs = (ms: number) => { const s = Math.max(0, Math.round(ms / 1000)); const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), x = s % 60; return h ? `${h}:${String(m).padStart(2, "0")}:${String(x).padStart(2, "0")}` : `${m}:${String(x).padStart(2, "0")}`; };
const pct = (n: number | null | undefined) => (n == null ? t("nisl.sys.unknown") : `${Math.round(n)}%`);
const media = (): Session | null => { const m = v?.media; if (!m || !m.selected) return null; return m.sessions.find((s) => s.token === m.selected) ?? null; };
const input = (i: Input) => commands.desktopIslandInput(i).catch(() => {});
const open = (r: DeskRoute) => commands.desktopOpen(r).catch(() => {});
function fail(e: unknown) {
  const k = (e as { messageKey?: string })?.messageKey ?? "";
  err = k === "desk.err.stale" ? t("nisl.err.stale") : k === "desk.err.unsupported" || k === "desk.err.refused" ? t("nisl.err.unsupported") : t("nisl.err");
  clearTimeout(errTimer); errTimer = window.setTimeout(() => { err = ""; render(); }, 3000); render();
}
function ruleText(rule: string) { const r = rule.split(".")[0]; return t(r === "mem" ? "nisl.rule.ram" : r === "cpu" ? "nisl.rule.cpu" : r === "disk" ? "nisl.rule.disk" : "nisl.rule.other"); }

/** Focus numbers counted locally from the engine's own status (`at` = engine clock); no second timer in S. */
function focusTimes() {
  const f = v?.focus; if (!f) return null;
  const now = Date.now(); const run = f.ticking ? Math.max(0, now - (f.at ?? now)) : 0;
  if (f.state === "break") { const used = (f.breakMs ?? 0) + run; const left = f.breakPlannedMs != null ? f.breakPlannedMs - used : null; return { main: left != null ? left : used, left: left != null, p: f.breakPlannedMs ? Math.min(1, used / f.breakPlannedMs) : null }; }
  const used = (f.activeMs ?? 0) + run; const left = f.plannedMs != null ? f.plannedMs - used : null;
  return { main: left != null ? left : used, left: left != null, p: f.plannedMs ? Math.min(1, used / f.plannedMs) : null };
}
function mediaPos(m: Session) {
  if (m.positionMs == null) return null;
  const run = m.status === "playing" && m.positionAtMs != null ? (Date.now() - m.positionAtMs) * (m.rate ?? 1) : 0;
  return Math.min(m.durationMs ?? Infinity, m.positionMs + Math.max(0, run));
}
function ring(p: number | null, size = 18) {
  const r = size / 2 - 2, c = 2 * Math.PI * r;
  return `<svg class="ring" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" aria-hidden="true"><circle cx="${size / 2}" cy="${size / 2}" r="${r}" class="ring__bg"/>` +
    (p != null ? `<circle cx="${size / 2}" cy="${size / 2}" r="${r}" class="ring__fg" stroke-dasharray="${c}" stroke-dashoffset="${c * (1 - p)}"/>` : "") + `</svg>`;
}

// ── compact capsule ──
function capsule(): string {
  if (!v) return `<span class="cap__lead">${ic("island")}</span>`;
  const k = v.arbitration.primary;
  const dots = v.arbitration.secondary.slice(0, 3).map((s) => `<i class="dot" data-k="${s}" title="${esc(t(`nisl.k.${s}`))}"></i>`).join("");
  const right = dots ? `<span class="cap__dots" aria-hidden="true">${dots}</span>` : "";
  // Phase 16: the voice session (its own slot — never the music visualizer; bars come from the open microphone)
  if (k === "voice" && v.voice?.active) {
    const vb = v.voice;
    const lead = vb.micOpen && !vb.wakeListening ? `<span class="live-dot" aria-hidden="true"></span>` : ic(vb.speaking ? "vol" : "mic");
    const wave = vb.state === "listening" ? `<svg class="cap__vw" data-vw="${vb.session}" viewBox="0 0 48 16" role="img" aria-label="${esc(t("voi.ui.wave"))}">${vbars(12, 16)}</svg>` : "";
    return `<span class="cap__lead">${lead}</span><span class="cap__t">${esc(t(vb.speaking && vb.state === "speaking" ? "voi.st.speaking" : `voi.st.${vb.state}`))}</span>${vb.synthetic ? `<span class="cap__v mono">${esc(t("voi.ui.syntheticShort"))}</span>` : ""}${wave}${right}`;
  }
  if (k === "approval" && v.approval) {
    const n = v.approval.automation + v.approval.assistant;
    return `<span class="cap__lead cap__lead--warn">${ic("warning")}</span><span class="cap__t">${esc(t("nisl.approval.v", { n }))}</span>${right}`;
  }
  if (k === "alert" && v.alert) return `<span class="cap__lead cap__lead--warn">${ic("warning")}</span><span class="cap__t">${esc(ruleText(v.alert.rule))}</span>${right}`;
  if (k === "focus" && v.focus) {
    const f = focusTimes()!;
    const lbl = v.focus.state === "paused" ? t("nisl.focus.paused") : v.focus.state === "break" ? t("nisl.focus.break") : t("nisl.focus.run");
    return `<span class="cap__lead">${v.focus.state === "running" ? `<span class="live-dot" aria-hidden="true"></span>` : ""}${ring(f.p)}</span><span class="cap__t">${esc(lbl)}</span><span class="cap__v mono" data-tick="focus">${esc(fmtMs(f.main))}</span>${right}`;
  }
  // Phase 23: the step S Vision is in — never the picture, text or answer
  if (k === "vision" && v.vision) {
    const live = v.vision === "capturing" || v.vision === "ocr" || v.vision === "analyzing";
    return `<span class="cap__lead${v.vision === "approval" ? " cap__lead--warn" : ""}">${live ? `<span class="live-dot" aria-hidden="true"></span>` : ic("eye")}</span><span class="cap__t">${esc(t(`nisl.vis.${v.vision}`))}</span>${right}`;
  }
  if (k === "automation" && v.automation) {
    return `<span class="cap__lead">${ic("automations")}</span><span class="cap__t">${esc(v.automation.workflow)}</span><span class="cap__v mono">${esc(t("nisl.auto.steps", { n: v.automation.steps }))}</span>${right}`;
  }
  if (k === "ai" && v.ai) {
    return `<span class="cap__lead cap__lead--ai" data-state="${v.ai.state}">${ic("ai")}</span><span class="cap__t">${esc(provider(v.ai.provider))}</span><span class="cap__v">${esc(t(`nisl.ai.${v.ai.state}`))}</span>${right}`;
  }
  // Phase 15: S-orchestrated tasks — count, provider and real state only (no title / prompt / code)
  if (k === "ai" && v.aiTasks.length) {
    const a = v.aiTasks[0];
    const st = v.aiTasks.length > 1 ? t("nisl.task.n", { n: v.aiTasks.length }) : provider(a.provider);
    return `<span class="cap__lead cap__lead--ai" data-state="${a.state === "running" ? "working" : "waitingForUser"}">${ic("ai")}</span><span class="cap__t">${esc(st)}</span><span class="cap__v">${esc(t(`nisl.task.${a.state}`))}</span>${right}`;
  }
  if (k === "media") {
    const m = media();
    if (m) {
      const lead = art.url && art.token === m.token ? `<img class="cap__art" src="${esc(art.url)}" alt="">` : `<span class="cap__lead">${ic("music")}</span>`;
      const title = m.title || (v.settings.island.privacy ? m.app : t("nisl.media.unknownTitle"));
      const meter = v.viz ? `<canvas class="cap__viz" data-viz="cap" role="img" aria-label="${esc(t("nisl.viz.label"))}"></canvas>`
        : `<span class="cap__eq" title="${esc(t("nisl.viz.decor"))}" aria-hidden="true">${ic(m.status === "playing" ? "eq" : "pause")}</span>`;
      return `${lead}<span class="cap__t">${esc(title)}</span>${meter}${right}`;
    }
  }
  const ctx = v.context.workspace ?? v.context.project ?? "";
  return `<span class="cap__lead cap__logo">${ic("island")}</span><span class="cap__t cap__t--muted">${esc(ctx)}</span>${right}`;
}
const vbars = (n: number, h: number) => Array.from({ length: n }, (_, i) => `<rect x="${i * 4 + 0.75}" y="${h / 2 - 0.75}" width="2.5" height="1.5" rx="1"/>`).join("");
const provider = (p: string) => ({ claude: "Claude", codex: "Codex", antigravity: "Antigravity", gemini: "Gemini", ollama: "Ollama" } as Record<string, string>)[p] ?? p;

function notice(): string {
  const n = v?.notice; if (!n) return "";
  const hud = n.kind === "volume" || n.kind.startsWith("battery");
  const title = has(n.title) ? t(n.title) : n.title;
  const detail = n.kind === "systemAlert" ? ruleText(n.detail) : n.detail;
  return `<div class="ntc" data-kind="${n.kind}" role="status">
    <span class="ntc__t">${esc(title)}</span>${detail ? `<span class="ntc__d">${esc(detail)}</span>` : ""}
    ${hud && n.value != null ? `<span class="ntc__bar" aria-hidden="true"><i style="width:${Math.min(100, n.value)}%"></i></span><span class="ntc__v mono">${n.value}%</span>` : ""}
    <button type="button" class="ntc__x" data-act="dismiss" data-id="${n.id}" aria-label="${esc(t("nisl.dismiss"))}">${ic("close")}</button></div>`;
}

// ── expanded panel ──
function tabs(): (ActivityKind | "quick" | "assistant" | "personal")[] {
  if (!v) return ["quick"];
  const live = [v.arbitration.primary, ...v.arbitration.secondary].filter(Boolean) as ActivityKind[];
  return [...live, "quick", "assistant", ...(v.personal ? (["personal"] as const) : [])];
}
function panel(): string {
  if (!v) return "";
  const list = tabs();
  if (!tab || !list.includes(tab)) tab = list[0];
  const pinnable = tab === "focus" || tab === "automation" || tab === "ai" || tab === "media";
  const pinned = v.arbitration.pinned === tab;
  const head = `<div class="pnl__tabs" role="tablist" aria-label="${esc(t("nisl.label"))}">
    ${list.map((k) => `<button type="button" role="tab" class="tab" data-tab="${k}" aria-selected="${k === tab}">${esc(k === "quick" ? t("nisl.quick") : k === "assistant" ? t("nisl.asst.label") : k === "personal" ? t("nisl.pi.label") : t(`nisl.k.${k}`))}</button>`).join("")}
    <span class="pnl__sp"></span>
    ${pinnable ? `<button type="button" class="ib" data-act="pin" aria-pressed="${pinned}" aria-label="${esc(t(pinned ? "nisl.unpin" : "nisl.pin"))}" title="${esc(t(pinned ? "nisl.unpin" : "nisl.pin"))}">${ic("pin")}</button>` : ""}
    <button type="button" class="ib" data-act="collapse" aria-label="${esc(t("nisl.collapse"))}" title="${esc(t("nisl.collapse"))}">${ic("chev-up")}</button></div>`;
  let body = "";
  switch (tab) {
    case "media": body = mediaPanel(); break;
    case "focus": body = focusPanel(); break;
    case "ai": body = aiPanel(); break;
    case "automation": body = autoPanel(); break;
    case "approval": body = approvalPanel(); break;
    case "voice": body = voicePanel(); break;
    case "vision": body = visionPanel(); break;
    case "alert": body = alertPanel(); break;
    case "assistant": body = asstPanel(); break;
    case "personal": body = personalPanel(); break;
    default: body = quickPanel();
  }
  return `${head}<div class="pnl__body" role="tabpanel">${body}</div>${err ? `<p class="pnl__err" role="alert">${esc(err)}</p>` : ""}${v.monitorFallback ? `<p class="pnl__note">${esc(t("nisl.fallback"))}</p>` : ""}`;
}

function mediaPanel(): string {
  if (!v) return "";
  if (v.media.availability === "disabled") return `<p class="muted">${esc(t("nisl.media.off"))}</p>`;
  const m = media();
  if (!m) return `<p class="muted">${esc(t("nisl.media.none"))}</p>`;
  const c = m.caps; const pos = mediaPos(m);
  const sessions = v.media.sessions.length > 1 ? `<label class="fld"><span>${esc(t("nisl.media.session"))}</span><select data-act="session">${v.media.sessions.map((s) => `<option value="${esc(s.token)}"${s.token === m.token ? " selected" : ""}>${esc(s.app)}</option>`).join("")}</select></label>` : "";
  const artEl = art.url && art.token === m.token ? `<img class="md__art" src="${esc(art.url)}" alt="">` : `<span class="md__art md__art--empty">${ic("music")}</span>`;
  const playing = m.status === "playing";
  return `<div class="md">
    ${artEl}
    <div class="md__meta">
      <strong class="md__title">${esc(m.title || (v.settings.island.privacy ? t("nisl.media.private") : t("nisl.media.unknownTitle")))}</strong>
      <span class="md__sub">${esc([m.artist, m.album].filter(Boolean).join(" · "))}</span>
      <span class="md__app">${esc(m.app)} · ${esc(t(`nisl.media.${m.status}`))}</span>
    </div>
    ${v.viz ? `<canvas class="md__viz" data-viz="big" role="img" aria-label="${esc(t("nisl.viz.label"))}"></canvas>` : ""}
  </div>
  ${m.durationMs ? `<div class="md__time"><span class="mono" data-tick="pos">${esc(fmtMs(pos ?? 0))}</span>
    <input type="range" class="rng" data-act="seek" min="0" max="${Math.round(m.durationMs / 1000)}" value="${Math.round((pos ?? 0) / 1000)}" aria-label="${esc(t("nisl.media.seek"))}" ${c.seek ? "" : "disabled"}>
    <span class="mono">${esc(fmtMs(m.durationMs))}</span></div>` : ""}
  <div class="md__ctl">
    <button type="button" class="ib" data-act="shuffle" aria-pressed="${!!m.shuffle}" aria-label="${esc(t("nisl.media.shuffle"))}" ${c.shuffle ? "" : "disabled"}>${ic("shuffle")}</button>
    <button type="button" class="ib" data-act="prev" aria-label="${esc(t("nisl.media.prev"))}" ${c.previous ? "" : "disabled"}>${ic("prev")}</button>
    <button type="button" class="ib ib--main" data-act="toggle" aria-label="${esc(t(playing ? "nisl.media.pause" : "nisl.media.play"))}" ${(playing ? c.pause : c.play) || c.toggle ? "" : "disabled"}>${ic(playing ? "pause" : "play")}</button>
    <button type="button" class="ib" data-act="next" aria-label="${esc(t("nisl.media.next"))}" ${c.next ? "" : "disabled"}>${ic("next")}</button>
    <button type="button" class="ib" data-act="repeat" aria-pressed="${m.repeat != null && m.repeat !== "none"}" aria-label="${esc(t("nisl.media.repeat"))}" ${c.repeat ? "" : "disabled"}>${ic("repeat")}</button>
  </div>
  ${volume()}${sessions}`;
}

function volume(): string {
  if (!v || !v.settings.media.volume) return "";
  const a = v.audio;
  if (a.availability !== "available" || a.volume == null) return `<p class="muted small">${esc(t("nisl.vol.unknown"))}</p>`;
  const muted = !!a.muted;
  return `<div class="vol">
    <button type="button" class="ib" data-act="mute" aria-pressed="${muted}" aria-label="${esc(t(muted ? "nisl.vol.unmute" : "nisl.vol.mute"))}">${ic(muted ? "mute" : "vol")}</button>
    <input type="range" class="rng" data-act="volume" min="0" max="100" value="${a.volume}" aria-label="${esc(t("nisl.vol.label"))}">
    <span class="mono vol__v">${muted ? "—" : `${a.volume}%`}</span></div>
    ${a.device ? `<p class="muted small">${esc(t("nisl.vol.device"))}: ${esc(a.device.name)}</p>` : ""}`;
}

function focusPanel(): string {
  const f = v?.focus; if (!f) return "";
  const x = focusTimes()!;
  const b = (act: DeskFocusAction, k: string, primary = false) => `<button type="button" class="btn${primary ? " btn--primary" : ""}" data-focus="${act}">${esc(t(k))}</button>`;
  const acts = f.state === "running" ? b("pause", "nisl.focus.pause") + b("break", "nisl.focus.breakStart") + b("complete", "nisl.focus.complete", true)
    : f.state === "paused" ? b("resume", "nisl.focus.resume", true) + b("complete", "nisl.focus.complete")
    : b("skipBreak", "nisl.focus.skip", true);
  return `<div class="fc">${ring(x.p, 64)}<div><strong class="fc__time mono" data-tick="focus">${esc(fmtMs(x.main))}</strong>
    <span class="muted">${esc(x.left ? t("nisl.focus.left") : t("nisl.focus.elapsed"))} · ${esc(f.state === "break" ? t("nisl.focus.break") : f.state === "paused" ? t("nisl.focus.paused") : t("nisl.focus.run"))}</span></div></div>
    <div class="acts">${acts}<button type="button" class="btn btn--ghost" data-route="focus">${esc(t("nisl.openS"))}</button></div>`;
}

function taskRows(): string {
  const list = v?.aiTasks ?? []; if (!list.length) return "";
  const now = Date.now();
  const rows = list.map((x) => {
    const el = x.startedAt ? fmtMs(now - x.startedAt) : "";
    const live = x.state === "running" || x.state === "starting" || x.state === "queued" || x.state === "waitingForDependency" || x.state === "waitingForUser";
    return `<li><strong>${esc(provider(x.provider))}</strong><span>${esc(x.cancelRequested ? t("nisl.task.cancelling") : t(`nisl.task.${x.state}`))}</span>${el ? `<span class="mono muted">${esc(el)}</span>` : ""}
      ${live && !x.cancelRequested ? `<button type="button" class="btn btn--ghost" data-act="taskCancel" data-task="${esc(x.id)}">${esc(t("nisl.task.cancel"))}</button>` : ""}</li>`;
  }).join("");
  return `<p class="muted small">${esc(t("nisl.task.title"))}</p><ul class="tasks">${rows}</ul><p class="muted small">${esc(t("nisl.task.note"))}</p>`;
}

// Phase 16: finish / cancel the session, stop a reply. Approval cards are never decided by voice.
function voicePanel(): string {
  const vb = v?.voice; if (!vb?.active) return "";
  const listening = vb.state === "listening";
  return `<div class="kv"><strong>${esc(t(`voi.st.${vb.state}`))}</strong>${vb.synthetic ? `<span class="muted">${esc(t("voi.ui.synthetic"))}</span>` : ""}</div>
    ${listening ? `<svg class="pnl__vw" data-vw="${vb.session}" viewBox="0 0 96 24" role="img" aria-label="${esc(t("voi.ui.wave"))}">${vbars(24, 24)}</svg>` : ""}
    ${vb.state === "awaitingApproval" ? `<p class="muted small">${esc(t("voi.ui.noApproval"))}</p>` : ""}
    <div class="acts">${listening ? `<button type="button" class="btn" data-act="voiceStop" data-s="${vb.session}">${esc(t("voi.ui.stop"))}</button>` : ""}
    ${vb.speaking ? `<button type="button" class="btn" data-act="voiceQuiet">${esc(t("voi.ui.stopSpeaking"))}</button>` : ""}
    <button type="button" class="btn" data-act="voiceCancel">${esc(t("voi.ui.cancel"))}</button>
    <button type="button" class="btn" data-route="assistant">${esc(t("nisl.openS"))}</button></div>`;
}
// Phase 23: S Vision's step, cancel and the Studio. The picture is never shown here; approval happens only in S.
function visionPanel(): string {
  const p = v?.vision; if (!p) return "";
  const stop = p === "capturing" || p === "ocr" || p === "approval" || p === "analyzing";
  return `<div class="kv"><strong>${esc(t(`nisl.vis.${p}`))}</strong></div>${p === "approval" ? `<p class="muted small">${esc(t("nisl.vis.approveInS"))}</p>` : ""}
    <div class="acts">${stop ? `<button type="button" class="btn" data-act="visCancel">${esc(t("vis.cancel.isl"))}</button>` : ""}
    <button type="button" class="btn${p === "approval" || p === "completed" ? " btn--primary" : ""}" data-route="${p === "completed" ? "visionAsk" : "vision"}">${esc(t("nisl.openS"))}</button></div>`;
}
function aiPanel(): string {
  const a = v?.ai;
  if (!a) return v?.aiTasks.length ? `${taskRows()}<div class="acts"><button type="button" class="btn" data-route="ai">${esc(t("nisl.openS"))}</button></div>` : "";
  return `${taskRows()}<div class="kv"><strong>${esc(provider(a.provider))}</strong><span>${esc(t(`nisl.ai.${a.state}`))}</span>
    ${a.project ? `<span class="muted">${esc(a.project)}</span>` : ""}${a.others ? `<span class="muted">${esc(t("nisl.ai.others", { n: a.others }))}</span>` : ""}</div>
    <p class="muted small">${esc(t("nisl.ai.observed"))}</p>
    <div class="acts"><button type="button" class="btn" data-route="ai">${esc(t("nisl.openS"))}</button></div>`;
}

function autoPanel(): string {
  const a = v?.automation; if (!a) return "";
  return `<div class="kv"><strong>${esc(a.workflow)}</strong><span>${esc(t("nisl.auto.steps", { n: a.steps }))}</span>
    ${a.failedSteps ? `<span class="warn">${esc(t("nisl.auto.failed", { n: a.failedSteps }))}</span>` : ""}${a.running > 1 ? `<span class="muted">${esc(t("nisl.auto.more", { n: a.running - 1 }))}</span>` : ""}</div>
    <div class="acts"><button type="button" class="btn" data-act="autoCancel" data-run="${esc(a.runId)}">${esc(t("nisl.auto.cancel"))}</button>
    <button type="button" class="btn btn--ghost" data-route="automations">${esc(t("nisl.openS"))}</button></div>`;
}

function approvalPanel(): string {
  const a = v?.approval; if (!a) return "";
  return `${a.title ? `<strong>${esc(a.title)}</strong>` : ""}
    ${a.automation ? `<p>${esc(t("nisl.approval.auto", { n: a.automation }))}</p>` : ""}${a.assistant ? `<p>${esc(t("nisl.approval.asst", { n: a.assistant }))}</p>` : ""}
    <p class="muted small">${esc(t("nisl.approval.note"))}</p>
    <div class="acts">${a.automation ? `<button type="button" class="btn btn--primary" data-route="automations">${esc(t("nisl.openS"))}</button>` : ""}
    ${a.assistant ? `<button type="button" class="btn${a.automation ? "" : " btn--primary"}" data-route="assistant">${esc(t("nisl.asst.open"))}</button>` : ""}</div>`;
}

function alertPanel(): string {
  const a = v?.alert; if (!a) return "";
  return `<strong>${esc(ruleText(a.rule))}</strong>${a.count > 1 ? `<p class="muted">${esc(t("nisl.alert.v", { n: a.count }))}</p>` : ""}
    <div class="kv kv--row"><span>${esc(t("nisl.sys.cpu"))} <b class="mono">${esc(pct(v!.system.cpu))}</b></span><span>${esc(t("nisl.sys.mem"))} <b class="mono">${esc(pct(v!.system.mem))}</b></span><span>${esc(t("nisl.sys.disk"))} <b class="mono">${esc(pct(v!.system.disk))}</b></span></div>
    <div class="acts"><button type="button" class="btn" data-route="system">${esc(t("nisl.openS"))}</button></div>`;
}

function quickPanel(): string {
  if (!v) return "";
  void ensureCtl();
  const cards = v.settings.island.quick.map((q: QuickCard) => quickCard(q)).filter(Boolean);
  const p = ctlPlan;
  const plan = p ? `<div class="plan" role="group" aria-label="${esc(t("nisl.ctl.approve"))}"><p><b>${esc(t(p.risk === "highRisk" ? "nisl.ctl.highRisk" : "nisl.ctl.needs"))}</b></p>
    ${p.warnings.map((w) => `<p class="muted small">${esc(has(w) ? t(w) : w)}</p>`).join("")}
    <div class="acts"><button type="button" class="btn btn--primary" data-act="ctlApprove">${esc(t("nisl.asst.approve"))}</button><button type="button" class="btn" data-act="ctlReject">${esc(t("nisl.asst.reject"))}</button></div></div>` : "";
  // Phase 23: a visible way into S Vision while it is on; the selector itself shows what is captured
  const vis = v.vision != null && !v.settings.island.privacy ? `<section class="qc__c" data-q="vision"><h3>${esc(t("nisl.k.vision"))}</h3><button type="button" class="btn btn--ghost" data-act="visRegion" ${v.vision === "idle" || v.vision === "completed" || v.vision === "cancelled" || v.vision === "error" || v.vision === "reviewing" ? "" : "disabled"}>${esc(t("nisl.vis.region"))}</button><button type="button" class="lnk" data-route="vision">${esc(t("nisl.openS"))}</button></section>` : "";
  return `${plan}<div class="qc">${cards.join("")}${vis}</div>`;
}
function quickCard(q: QuickCard): string {
  if (!v) return "";
  const card = (k: string, inner: string, route?: DeskRoute) => `<section class="qc__c" data-q="${q}"><h3>${esc(t(k))}</h3>${inner}${route ? `<button type="button" class="lnk" data-route="${route}">${esc(t("nisl.openS"))}</button>` : ""}</section>`;
  switch (q) {
    case "media": { const m = media(); if (!v.settings.media.enabled) return ""; return card("nisl.k.media", m ? `<p class="ell">${esc(m.title || m.app)}</p><div class="md__ctl md__ctl--sm"><button type="button" class="ib" data-act="prev" ${m.caps.previous ? "" : "disabled"} aria-label="${esc(t("nisl.media.prev"))}">${ic("prev")}</button><button type="button" class="ib" data-act="toggle" aria-label="${esc(t(m.status === "playing" ? "nisl.media.pause" : "nisl.media.play"))}">${ic(m.status === "playing" ? "pause" : "play")}</button><button type="button" class="ib" data-act="next" ${m.caps.next ? "" : "disabled"} aria-label="${esc(t("nisl.media.next"))}">${ic("next")}</button></div>` : `<p class="muted">${esc(t("nisl.media.none"))}</p>`); }
    case "volume": return v.settings.media.volume ? card("nisl.vol.label", volume()) : "";
    case "focus": return card("nisl.k.focus", v.focus ? `<p class="mono" data-tick="focus">${esc(fmtMs(focusTimes()!.main))}</p>` : `<p class="muted">—</p>`, "focus");
    case "system": return card("nisl.sys.label", `<p class="kv kv--row"><span>${esc(t("nisl.sys.cpu"))} <b class="mono">${esc(pct(v.system.cpu))}</b></span><span>${esc(t("nisl.sys.mem"))} <b class="mono">${esc(pct(v.system.mem))}</b></span></p>`, "system");
    case "battery": {
      const b = v.battery; if (!b.present) return ""; // desktops without a battery: nothing is invented
      const state = b.charging ? t("nisl.bat.charging") : b.ac ? t("nisl.bat.ac") : b.ac === false ? t("nisl.bat.battery") : t("nisl.bat.unknown");
      const left = !b.charging && b.secondsLeft != null ? ` · ${t("nisl.bat.left", { t: fmtMs(b.secondsLeft * 1000) })}` : "";
      return card("nisl.bat.label", `<p><span class="bat">${ic(b.charging ? "bolt" : "bat")}</span> <b class="mono">${b.percent != null ? `${b.percent}%` : esc(t("nisl.bat.unknown"))}</b> <span class="muted">${esc(state + left)}</span></p>${b.saver ? `<p class="muted small">${esc(t("nisl.bat.saver"))}</p>` : ""}`);
    }
    case "workspace": return card("nisl.ws.label", `<p class="ell">${esc(v.context.workspace ?? t("nisl.ws.none"))}</p>${v.context.project ? `<p class="muted small ell">${esc(t("nisl.proj.last"))}: ${esc(v.context.project)}</p>` : ""}`, "workspaces");
    case "ai": return card("nisl.k.ai", v.ai ? `<p>${esc(provider(v.ai.provider))} · ${esc(t(`nisl.ai.${v.ai.state}`))}</p>` : `<p class="muted">—</p>`, "ai");
    case "automation": return card("nisl.k.automation", v.automation ? `<p class="ell">${esc(v.automation.workflow)}</p>` : `<p class="muted">—</p>`, "automations");
    case "assistant": return card("nisl.asst.label", `<button type="button" class="btn btn--ghost" data-tab-go="assistant">${esc(t("nisl.asst.ph"))}</button>`);
    case "notifications": return card("nisl.notif.label", `<p class="muted small">${esc(t("nisl.notif.note"))}</p>`);
    case "brightness": {
      const d = ctl.displays?.list.find((x) => x.internal && x.brightness.avail === "available") ?? ctl.displays?.list.find((x) => x.brightness.avail === "available");
      if (!ctl.displays) return card("nisl.ctl.brightness", `<p class="muted small">${esc(t("nisl.ctl.reading"))}</p>`);
      return card("nisl.ctl.brightness", d && d.brightness.percent != null
        ? `<div class="vol"><span class="ib" aria-hidden="true">${ic("sun")}</span><input type="range" class="rng" data-act="brightness" data-display="${esc(d.key)}" min="0" max="100" value="${d.brightness.percent}" aria-label="${esc(t("nisl.ctl.brightness"))}"><span class="mono vol__v">${d.brightness.percent}%</span></div>`
        : `<p class="muted small">${esc(t("nisl.ctl.noBrightness"))}</p>`, "control");
    }
    case "wifi": case "bluetooth": {
      const r = ctl.network?.radios.find((x) => x.kind === q);
      if (!ctl.network) return card(`nisl.ctl.${q}`, `<p class="muted small">${esc(t("nisl.ctl.reading"))}</p>`);
      const state = r?.on == null ? t("nisl.sys.unknown") : t(r.on ? "nisl.ctl.on" : "nisl.ctl.off");
      const name = q === "wifi" && ctl.network.wifi.connected ? ` · ${esc(ctl.network.wifi.connected)}` : "";
      return card(`nisl.ctl.${q}`, `<p>${esc(state)}${name}</p>${r?.controllable && r.on != null ? `<button type="button" class="btn btn--ghost" data-radio="${q}" data-on="${!r.on}">${esc(t(r.on ? "nisl.ctl.turnOff" : "nisl.ctl.turnOn"))}</button>` : ""}`, "control");
    }
    case "audioDevice": return card("nisl.vol.device", `<p class="ell">${esc(v.audio.device?.name ?? t("nisl.sys.unknown"))}</p>`, "control");
    case "screenshot": return card("nisl.ctl.screenshot", `<button type="button" class="btn btn--ghost" data-act="shot">${esc(t("nisl.ctl.toClipboard"))}</button>`);
  }
  return "";
}

function rowsHtml(rows: AsstRow[]) {
  return rows.slice(0, 8).map((r) => `<li><span>${esc(r.literal ? r.k : has(r.k) ? t(r.k) : r.k)}</span><b>${esc(r.literal ? r.v : has(r.v) ? t(r.v) : r.v)}</b></li>`).join("");
}
function asstPanel(): string {
  const p = asst.plan;
  const status = asst.state === "busy" ? `<p class="muted" role="status">${esc(t("nisl.asst.thinking"))}</p>`
    : asst.state === "error" ? `<p class="warn" role="alert">${esc(t("nisl.asst.err"))}</p>`
    : asst.consent ? `<p class="muted">${esc(t("nisl.asst.consent"))}</p>` : "";
  const plan = p ? `<div class="plan"><strong>${esc(has(p.titleKey) ? t(p.titleKey) : p.title)}</strong> <span class="muted">${esc(p.title)}</span>
      <ul class="rows">${rowsHtml(p.steps.flatMap((s) => s.rows))}</ul>
      ${p.warnings.map((w) => `<p class="muted small">${esc(has(w) ? t(w) : w)}</p>`).join("")}
      ${p.status === "proposed" && p.token ? `<div class="acts"><button type="button" class="btn btn--primary" data-act="approve">${esc(t("nisl.asst.approve"))}</button><button type="button" class="btn" data-act="reject">${esc(t("nisl.asst.reject"))}</button></div>`
        : p.status === "done" ? `<p>${esc(t("nisl.asst.done"))}</p><ul class="rows">${rowsHtml(p.result)}</ul>` : p.status === "failed" ? `<p class="warn">${esc(t("nisl.asst.failed"))}</p>` : ""}</div>`
    : asst.rows.length ? `<ul class="rows">${rowsHtml(asst.rows)}</ul>` : asst.state === "done" && !p ? `<p class="muted">${esc(t("nisl.asst.ready"))}</p>` : "";
  const asked = asst.text && asst.state !== "idle" ? `<p class="aq__q"><span class="muted">${esc(t("nisl.asst.asked"))}</span> ${esc(asst.text)}</p>` : "";
  return `<form class="aq" data-form="asst"><input class="aq__in" name="q" maxlength="400" autocomplete="off" placeholder="${esc(t("nisl.asst.ph"))}" aria-label="${esc(t("nisl.asst.label"))}">
    <button type="submit" class="ib ib--main" aria-label="${esc(t("nisl.asst.send"))}">${ic("send")}</button></form>${asked}${status}${plan}
    <div class="acts">${asst.conv ? `<button type="button" class="lnk" data-act="asstNew">${esc(t("nisl.asst.new"))}</button>` : ""}
      <button type="button" class="lnk" data-act="handoff">${esc(t(asst.conv || draft.trim() ? "nisl.asst.continue" : "nisl.asst.open"))}</button></div>`;
}

/** Phase 19: what the user turned on for the Island — counts and the project to resume; never content. */
function personalPanel(): string {
  void ensurePersonal();
  const d = pers.data;
  if (!d) return `<p class="muted">${esc(t(pers.loading || !pers.at ? "nisl.ctl.reading" : "nisl.pi.none"))}</p>`;
  if (!d.enabled) return `<p class="muted">${esc(t("nisl.pi.off"))}</p>`;
  const row = (k: string, val: string, route: DeskRoute) => `<li><button type="button" class="lnk pi__row" data-route="${route}"><span>${esc(t(k))}</span><b class="mono">${esc(val)}</b></button></li>`;
  return `<ul class="rows pi">
    ${row("nisl.pi.brief", String(d.prioritiesOpen), "intelBriefing")}
    ${d.resumeProject ? `<li><button type="button" class="lnk pi__row" data-route="intelContinuity"><span>${esc(t("nisl.pi.resume"))}</span><b class="ell">${esc(d.resumeProject)}</b></button></li>` : ""}
    ${row("nisl.pi.goals", d.goalsPercent != null ? `${d.goalsOpen} · %${Math.round(d.goalsPercent)}` : String(d.goalsOpen), "intelGoals")}
    ${d.suggestions != null ? row("nisl.pi.suggestions", String(d.suggestions), "intelSuggestions") : ""}
    ${d.aiAwaiting ? row("nisl.pi.ai", String(d.aiAwaiting), "approvals") : ""}
  </ul><p class="muted small">${esc(t("nisl.pi.note"))}</p>`;
}

// ── render ──
function render() {
  if (!v) { root.innerHTML = `<button type="button" class="cap" data-act="cap">${capsule()}</button>`; return; }
  setLang(v.lang);
  document.documentElement.dataset.theme = v.dark ? "dark" : "light";
  document.documentElement.dataset.motion = motion();
  const s = v.settings.island; const surface = v.surface;
  const isOpen = surface === "expanded" || surface === "preview";
  const [cw, ch] = compactSize(s.size, s.style);
  const [w, h] = isOpen ? openSize(s.size) : v.notice ? [Math.max(cw, 340), ch + 34] : [cw, ch];
  root.style.setProperty("--w", `${w}px`); root.style.setProperty("--h", `${h}px`); root.style.setProperty("--ch", `${ch}px`);
  root.dataset.surface = surface; root.dataset.primary = v.arbitration.primary ?? "idle"; root.dataset.size = s.size;
  // keep focus inside the panel across re-renders (assistant input, sliders)
  const active = document.activeElement as HTMLElement | null; const keep = active?.dataset.act ?? (active?.classList.contains("aq__in") ? "aq" : "");
  if (dragging) { pendingRender = true; return; }
  const prevIn = root.querySelector<HTMLInputElement>(".aq__in"); const sel = prevIn && document.activeElement === prevIn ? [prevIn.selectionStart, prevIn.selectionEnd] as const : null;
  const shape = `${surface}|${tab}|${!!v.notice}`;
  root.innerHTML = `<button type="button" class="cap" data-act="cap" aria-expanded="${isOpen}" aria-label="${esc(t(isOpen ? "nisl.collapse" : "nisl.expand"))}">${capsule()}</button>${v.notice && !isOpen ? notice() : ""}${isOpen ? `<div class="pnl">${panel()}</div>` : ""}`;
  if (draft) { const i = root.querySelector(".aq__in") as HTMLInputElement | null; if (i) i.value = draft; }
  if (keep === "aq" && sel) { const i = root.querySelector<HTMLInputElement>(".aq__in"); if (i) queueMicrotask(() => i.setSelectionRange(sel[0], sel[1])); }
  const nb = root.querySelector<HTMLElement>(".pnl__body"); if (nb) nb.scrollTop = scrollByTab.get(String(tab)) ?? 0;
  if (keep) (keep === "aq" ? root.querySelector<HTMLElement>(".aq__in") : root.querySelector<HTMLElement>(`[data-act="${keep}"]`))?.focus({ preventScroll: true });
  if (shape !== lastShape) { lastShape = shape; }
  bindViz(); syncArt(); syncTick();
}

function bindViz() {
  const color = getComputedStyle(root).getPropertyValue(v?.settings.media.vizColor === "mono" ? "--viz-mono" : v?.settings.media.vizColor === "artwork" ? "--viz-art" : "--viz-signal").trim() || "#FF6A3D";
  const dim = getComputedStyle(root).getPropertyValue("--viz-dim").trim() || "rgba(255,255,255,.2)";
  const style = v?.settings.media.vizStyle ?? "bars"; const reduced = motion() !== "full";
  const cap = root.querySelector<HTMLCanvasElement>('[data-viz="cap"]'); const big = root.querySelector<HTMLCanvasElement>('[data-viz="big"]');
  viz = cap ? new Viz(cap, { style, color, dim, bars: v?.settings.island.size === "s" ? 5 : v?.settings.island.size === "l" ? 9 : 7, reduced }) : null;
  vizBig = big ? new Viz(big, { style, color, dim, bars: 24, reduced }) : null;
}

async function syncArt() {
  const m = media();
  if (!m || !m.hasArt || !v?.settings.media.enabled) { if (art.url) { art = { token: "", rev: -1, url: null }; root.style.removeProperty("--art"); } return; }
  if (art.token === m.token && art.rev === m.artRev) return;
  art = { token: m.token, rev: m.artRev, url: null };
  const url = await commands.desktopMediaArt(m.token).catch(() => null);
  if (art.token !== m.token || art.rev !== m.artRev) return;
  art.url = url;
  if (url && v?.settings.media.artworkTint) { const tint = await extract(url); if (tint) root.style.setProperty("--art", tint.css); } else root.style.removeProperty("--art");
  render();
}

/** One 1-second tick only while a real counter is on screen (Focus running, media position while playing). */
function syncTick() {
  const f = v?.focus; const m = media();
  const need = !!v && v.surface !== "hidden" && v.surface !== "suppressed" && !document.hidden &&
    ((!!f && f.ticking && !!root.querySelector('[data-tick="focus"]')) || (!!m && m.status === "playing" && !!root.querySelector('[data-tick="pos"]')));
  if (need && !tickTimer) tickTimer = window.setInterval(tick, 1000);
  if (!need && tickTimer) { clearInterval(tickTimer); tickTimer = 0; }
}
function tick() {
  const x = focusTimes(); if (x) root.querySelectorAll<HTMLElement>('[data-tick="focus"]').forEach((e) => { e.textContent = fmtMs(x.main); });
  const m = media(); const pos = m ? mediaPos(m) : null;
  if (pos != null) {
    root.querySelectorAll<HTMLElement>('[data-tick="pos"]').forEach((e) => { e.textContent = fmtMs(pos); });
    const r = root.querySelector<HTMLInputElement>('[data-act="seek"]'); if (r && document.activeElement !== r) r.value = String(Math.round(pos / 1000));
  }
}

// ── interaction ──
async function mediaAct(a: MediaAction) { const m = media(); if (!m) return; try { await commands.desktopMediaControl(m.token, a); } catch (e) { fail(e); } }

root.addEventListener("click", async (e) => {
  const el = (e.target as Element).closest<HTMLElement>("[data-act],[data-route],[data-tab],[data-focus],[data-tab-go],[data-radio]"); if (!el || !v) return;
  if (el.dataset.radio) { try { ctlPlan = await commands.controlPlan({ kind: "setRadio", radio: el.dataset.radio as "wifi" | "bluetooth", on: el.dataset.on === "true" }); } catch (x) { fail(x); } render(); return; }
  if (el.dataset.route) { void open(el.dataset.route as DeskRoute); return; }
  if (el.dataset.act === "handoff") { saveSession(true); void open("assistantSession"); return; }
  if (el.dataset.act === "asstNew") { asst = { conv: null, turn: null, state: "idle", text: "", plan: null, rows: [], consent: false }; saveSession(true); render(); return; }
  if (el.dataset.tab) { tab = el.dataset.tab as typeof tab; render(); return; }
  if (el.dataset.tabGo) { tab = "assistant"; render(); root.querySelector<HTMLElement>(".aq__in")?.focus(); return; }
  if (el.dataset.focus) { try { await commands.desktopFocus(el.dataset.focus as DeskFocusAction); } catch (x) { fail(x); } return; }
  const m = media(); const playing = m?.status === "playing";
  switch (el.dataset.act) {
    case "cap": clearTimeout(hoverTimer); void input(v.surface === "expanded" ? "collapse" : "expand"); break;
    case "collapse": void input("collapse"); break;
    case "dismiss": void commands.desktopNoticeDismiss(Number(el.dataset.id)).catch(() => {}); break;
    case "pin": { const k = tab as ActivityKind; void commands.desktopIslandPin(v.arbitration.pinned === k ? null : k).catch(() => {}); break; }
    case "toggle": if (m) void mediaAct(m.caps.toggle ? { kind: "togglePlay" } : playing ? { kind: "pause" } : { kind: "play" }); break;
    case "next": void mediaAct({ kind: "next" }); break;
    case "prev": void mediaAct({ kind: "previous" }); break;
    case "shuffle": if (m) void mediaAct({ kind: "shuffle", on: !m.shuffle }); break;
    case "repeat": if (m) void mediaAct({ kind: "setRepeat", mode: m.repeat === "none" || m.repeat == null ? "list" : m.repeat === "list" ? "track" : "none" }); break;
    case "mute": void commands.desktopSetMute(!v.audio.muted).catch(fail); break;
    case "autoCancel": if (el.dataset.run) void commands.desktopAutomationCancel(el.dataset.run).catch(fail); break;
    // graceful cancel only (Ctrl+C / never starts); stopping a hung process needs the main window's approval
    case "taskCancel": if (el.dataset.task && /^tk[0-9a-f]{16}$/.test(el.dataset.task)) void commands.orchCancelTask(el.dataset.task).catch(fail); break;
    case "approve": if (asst.plan?.token) { const tok = asst.plan.token; asst.plan = { ...asst.plan, token: null, status: "running" }; render(); try { asst.plan = await commands.assistantApprove(tok); } catch (x) { fail(x); } render(); } break;
    case "shot": { const d = ctl.displays?.list.find((x) => x.primary) ?? ctl.displays?.list[0]; if (d) void ctlDirect({ kind: "screenshot", target: { kind: "display", display: d.key }, to: "clipboard" }); break; }
    case "ctlApprove": if (ctlPlan) { const tok = ctlPlan.token; ctlPlan = null; render(); try { await commands.controlExecute(tok); } catch (x) { fail(x); } ctl.at = 0; void ensureCtl(); } break;
    case "ctlReject": if (ctlPlan) { void commands.controlReject(ctlPlan.token).catch(() => {}); ctlPlan = null; render(); } break;
    case "voiceStop": void commands.voiceStop(Number(el.dataset.s)).catch(fail); break;
    case "voiceCancel": void commands.voiceCancel().catch(fail); break;
    case "visCancel": void commands.visionCancel().catch(fail); break;
    case "visRegion": void commands.visionSelectRegion("review").catch(fail); break;
    case "voiceQuiet": void commands.voiceStopSpeaking().catch(fail); break;
    case "reject": if (asst.plan?.token) { const tok = asst.plan.token; void commands.assistantReject(tok).catch(() => {}); asst.plan = null; render(); } break;
  }
});
root.addEventListener("change", (e) => {
  const el = e.target as HTMLInputElement | HTMLSelectElement;
  if (el.dataset.act === "volume") void commands.desktopSetVolume(Number(el.value)).catch(fail);
  if (el.dataset.act === "brightness" && el.dataset.display) void ctlDirect({ kind: "setBrightness", display: el.dataset.display, percent: Number(el.value) });
  if (el.dataset.act === "seek") void mediaAct({ kind: "seek", positionMs: Number(el.value) * 1000 });
  if (el.dataset.act === "session") void commands.desktopMediaSelect(el.value).catch(fail);
});
root.addEventListener("submit", async (e) => {
  e.preventDefault();
  const i = root.querySelector<HTMLInputElement>(".aq__in"); const text = i?.value.trim() ?? ""; if (!text || !v) return;
  // Phase 19: a follow-up continues the Island's conversation (the engine keeps it in memory; never saved)
  const prev = asst.conv; const projectId = v.context.projectId ?? null; const lang = v.lang === "en" ? "en" : "tr";
  asst = { conv: prev, turn: null, state: "busy", text, plan: null, rows: [], consent: false }; early = []; render();
  const send = (conversationId: string | null) => commands.assistantSend({ conversationId, text, context: { projectId, documents: [], kinds: [] }, lang, ephemeral: true });
  try {
    // the conversation may be gone (engine restarted / cleared): start a new one instead of failing
    const r = await send(prev).catch((e) => (prev ? send(null) : Promise.reject(e)));
    if (r.kind === "started") { asst.conv = r.conversationId; asst.turn = r.turnId; }
    // an external provider needs the consent preview of the Assistant screen: never sent from here
    else { asst.state = "done"; asst.consent = true; }
  } catch { asst.state = "error"; }
  const missed = early ?? []; early = null;
  if (asst.state === "busy") missed.forEach(onAssistant);
  if (i) i.value = ""; draft = "";
  saveSession(true);
  render();
});
root.addEventListener("input", (e) => { const el = e.target as HTMLElement; if (el.classList.contains("aq__in")) { draft = (el as HTMLInputElement).value; saveSession(); } });
root.addEventListener("scroll", (e) => { const el = e.target as HTMLElement; if (el.classList?.contains("pnl__body")) scrollByTab.set(String(tab), el.scrollTop); }, true);
root.addEventListener("pointerdown", (e) => { if ((e.target as HTMLInputElement).type === "range") dragging = true; });
window.addEventListener("pointerup", () => { if (!dragging) return; dragging = false; if (pendingRender) { pendingRender = false; render(); } });
window.addEventListener("pointercancel", () => { if (!dragging) return; dragging = false; if (pendingRender) { pendingRender = false; render(); } });
// hover preview (only when enabled) — never takes focus
root.addEventListener("pointerenter", () => {
  clearTimeout(leaveTimer); if (!v || v.surface !== "compact") return;
  const mode = v.settings.island.expand; if (mode === "click") return;
  hoverTimer = window.setTimeout(() => void input("preview"), mode === "hoverDelayed" ? 450 : 60);
});
root.addEventListener("pointerleave", () => {
  clearTimeout(hoverTimer); if (!v) return;
  if (v.surface === "preview") void input("leave");
  // expanded and not focused: auto-collapse after the user's delay
  if (v.surface === "expanded" && !document.hasFocus()) leaveTimer = window.setTimeout(() => void input("leave"), v.settings.island.autoCollapseMs);
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") { e.preventDefault(); void input("collapse"); }
});
document.addEventListener("visibilitychange", () => syncTick());

// ── data ──
// a quick local answer can arrive before `assistantSend` returned the conversation id: kept until then
let early: AssistantEvent[] | null = null;
function onAssistant(ev: AssistantEvent) {
  if (early) { if (early.length < 200 && ev.type !== "delta") early.push(ev); return; }
  if (ev.type === "changed" || !asst.conv || ev.conversationId !== asst.conv) return;
  if (ev.type === "message" && ev.message.role === "assistant") {
    asst.state = "done"; asst.plan = ev.message.meta.plan ?? null; asst.rows = ev.message.meta.local?.rows ?? []; render();
  } else if (ev.type === "turn" && (ev.state === "failed" || ev.state === "timeout")) { asst.state = "error"; render(); }
}

async function boot() {
  await listen<View>("desktop://island", (e) => { v = e.payload; render(); });
  await listen<VizFrame>("desktop://viz", (e) => { viz?.push(e.payload); vizBig?.push(e.payload); });
  await listen<AssistantEvent>("assistant://event", (e) => onAssistant(e.payload));
  // Phase 16: real levels of the open microphone → the bars on screen (DOM only, no re-render)
  await listen<{ session: number; wave: number[]; speech: boolean }>("voice://level", (e) => {
    if (document.hidden) return;
    root.querySelectorAll<SVGSVGElement>(`svg[data-vw="${e.payload.session}"]`).forEach((svg) => {
      const h = svg.viewBox.baseVal.height; const bars = svg.querySelectorAll("rect"); const step = Math.max(1, Math.floor(e.payload.wave.length / bars.length));
      bars.forEach((b, i) => { const x = Math.max(1.5, Math.min(1, (e.payload.wave[i * step] ?? 0) * 4) * (h - 2)); b.setAttribute("height", x.toFixed(1)); b.setAttribute("y", (h / 2 - x / 2).toFixed(1)); });
      svg.dataset.speech = e.payload.speech ? "1" : "0";
    });
  });
  v = await commands.desktopGetView().catch(() => null);
  // Phase 19: restore the draft / conversation the hub kept while this window was destroyed
  const sess = await commands.desktopIslandSessionGet().catch(() => null);
  if (sess) { draft = sess.draft; asst.conv = sess.conversationId ?? null; }
  render();
}
void boot();
