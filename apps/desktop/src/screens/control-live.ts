// S Control Center (native, Phase 14). Everything here goes through the typed Windows Control Engine:
// `control_direct` for the user's own reversible gestures (sliders, mute, Settings links, clipboard write, capture),
// `control_plan` → preview dialog → `control_execute` for anything with side effects. The risk class shown comes
// from Rust; the frontend never decides it. Values are read back from Windows; unknown stays "unknown".
import "../core/i18n-ctl";
import "../styles/settings.css";
import "../styles/control.css";
import {
  commands,
  type CtlAction, type CtlCapability_Serialize as Cap, type CtlDisplays_Serialize as Displays, type CtlNetwork_Serialize as Network,
  type CtlDevices_Serialize as Devices, type CtlPlan as Plan, type CtlOutcome_Serialize as Outcome, type ControlAudio_Serialize as Audio,
  type ControlStatus_Serialize as Status, type CtlWindow_Serialize as Win, type CtlItem_Serialize as Item, type CtlPrefs_Serialize as Prefs,
  type CtlQuickCard, type CtlSnippet as Snippet, type CtlProfile_Serialize as Profile, type CtlHistoryRow as HistoryRow,
  type CtlSettingsPage, type CtlWinOp, type CtlProfileKind, type RegisteredApp_Serialize as App, type Workspace_Serialize as Workspace,
  type CtlEvent,
} from "../ipc/bindings";
import { listen } from "@tauri-apps/api/event";
import { t } from "../core/i18n";
import { esc } from "../core/dom";
import { confirmDialog } from "../components/intel";
import { toast } from "../components/ui";
import type { Route } from "../core/router";

const VIEWS = ["quick", "audio", "display", "network", "devices", "power", "apps", "files", "capture", "profiles", "settings", "history"] as const;
type View = (typeof VIEWS)[number];
const ALL_QUICK: CtlQuickCard[] = ["volume", "mute", "brightness", "wifi", "bluetooth", "audioDevice", "battery", "powerPlan", "media", "screenshot", "focus", "assistant", "lock"];
const PAGES: CtlSettingsPage[] = ["display", "nightLight", "sound", "bluetooth", "wifi", "networkStatus", "vpn", "battery", "power", "storage", "notifications", "apps", "defaultApps", "windowsUpdate", "accessibility", "personalization", "privacy", "location", "windowsSecurity", "snip"];
const WIN_OPS: CtlWinOp[] = ["focus", "minimize", "maximize", "restore", "snapLeft", "snapRight", "center", "nextMonitor"];
const KINDS: CtlProfileKind[] = ["development", "gaming", "study", "creative", "night", "meeting", "batterySaver", "custom"];
const appKey = (a: App) => (a.app.kind === "known" ? `k:${a.app.id}` : a.app.id);
const tk = (k: string | null | undefined, fb = "") => (k ? (k.startsWith("ctl.err.invalid:") ? t("errors.ctl.invalid") : t(k)) : fb);
const errKey = (e: unknown) => (e && typeof e === "object" && "messageKey" in e ? String((e as { messageKey: string }).messageKey) : "ctl.r.failed");
const pct = (n: number | null | undefined) => (n == null ? t("ctl.unknown") : `${Math.round(n)}%`);
const mins = (ms: number) => { const s = Math.max(0, Math.round(ms / 1000)); const m = Math.floor(s / 60); return m ? `${m} dk ${s % 60} sn` : `${s} sn`; };

const GLYPHS = `
  <symbol id="i-ctl-vol" viewBox="0 0 20 20"><path d="M3.5 8v4h3l4 3.5v-11l-4 3.5ZM13.5 7.5a3.5 3.5 0 0 1 0 5"/></symbol>
  <symbol id="i-ctl-sun" viewBox="0 0 20 20"><circle cx="10" cy="10" r="3.2"/><path d="M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M4.7 15.3l1.4-1.4M13.9 6.1l1.4-1.4"/></symbol>
  <symbol id="i-ctl-wifi" viewBox="0 0 20 20"><path d="M3 8a10 10 0 0 1 14 0M5.5 10.8a6.4 6.4 0 0 1 9 0M8 13.5a2.8 2.8 0 0 1 4 0"/><circle cx="10" cy="15.8" r=".6"/></symbol>
  <symbol id="i-ctl-bt" viewBox="0 0 20 20"><path d="m6 6.5 8 7-4 3.5v-14l4 3.5-8 7"/></symbol>
  <symbol id="i-ctl-power" viewBox="0 0 20 20"><path d="M10 3v6.5M6.2 5.6a6 6 0 1 0 7.6 0"/></symbol>
  <symbol id="i-ctl-monitor" viewBox="0 0 20 20"><rect x="3" y="4" width="14" height="9.5" rx="1.4"/><path d="M7.5 16.5h5M10 13.5v3"/></symbol>
  <symbol id="i-ctl-cam" viewBox="0 0 20 20"><rect x="3" y="6" width="14" height="10" rx="1.6"/><path d="M7.5 6 8.6 4h2.8l1.1 2"/><circle cx="10" cy="11" r="2.6"/></symbol>
  <symbol id="i-ctl-lock" viewBox="0 0 20 20"><rect x="4.5" y="9" width="11" height="8" rx="1.5"/><path d="M7 9V6.8a3 3 0 0 1 6 0V9"/></symbol>
  <symbol id="i-ctl-head" viewBox="0 0 20 20"><path d="M4 12V10a6 6 0 0 1 12 0v2"/><rect x="3" y="11.5" width="3.5" height="5" rx="1"/><rect x="13.5" y="11.5" width="3.5" height="5" rx="1"/></symbol>
  <symbol id="i-ctl-bat" viewBox="0 0 20 20"><rect x="2.5" y="6" width="13.5" height="8" rx="1.6"/><path d="M17.5 8.5v3"/></symbol>
  <symbol id="i-ctl-folder" viewBox="0 0 20 20"><path d="M3 6a1 1 0 0 1 1-1h4l1.5 1.5H16a1 1 0 0 1 1 1V15a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1Z"/></symbol>
  <symbol id="i-ctl-kbd" viewBox="0 0 20 20"><rect x="2.5" y="5.5" width="15" height="9" rx="1.4"/><path d="M5.5 8.5h.01M8.5 8.5h.01M11.5 8.5h.01M14.5 8.5h.01M6.5 11.5h7"/></symbol>
  <symbol id="i-ctl-mouse" viewBox="0 0 20 20"><rect x="6" y="3" width="8" height="14" rx="4"/><path d="M10 3v5"/></symbol>
  <symbol id="i-ctl-phone" viewBox="0 0 20 20"><rect x="6" y="2.5" width="8" height="15" rx="1.6"/><path d="M9 15h2"/></symbol>`;
let glyphs = false;
function installGlyphs() {
  if (glyphs) return; glyphs = true;
  document.querySelector("body > div[hidden] svg")?.insertAdjacentHTML("beforeend", GLYPHS);
}
const ic = (n: string) => `<svg class="i" aria-hidden="true" focusable="false"><use href="#i-${n}"/></svg>`;
const DEV_ICON: Record<string, string> = { headset: "ctl-head", speaker: "ctl-vol", microphone: "ctl-head", keyboard: "ctl-kbd", mouse: "ctl-mouse", phone: "ctl-phone", controller: "app", storage: "storage", other: "app" };

export function mountControlLive(view: HTMLElement, route: Route) {
  installGlyphs();
  let cur: View = (VIEWS as readonly string[]).includes(route.params.view) ? (route.params.view as View) : "quick";
  let dead = false;
  let caps: Cap[] = []; let status: Status | null = null; let prefs: Prefs | null = null;
  let audio: Audio | null = null; let displays: Displays | null = null; let net: Network | null = null; let devices: Devices | null = null;
  let wins: Win[] = []; let apps: App[] = []; let workspaces: Workspace[] = [];
  let roots: Item[] = []; let folder: Item | null = null; let trail: Item[] = []; let items: Item[] = []; let found: Item[] | null = null;
  let pick: { action: "copyItem" | "moveItem"; item: Item } | null = null;
  let snippets: Snippet[] = []; let clipText: string | null | undefined; let profiles: Profile[] = []; let editing: Profile | null = null; let results: { k: string; v: string; result: string; ok: boolean }[] | null = null;
  let history: HistoryRow[] = []; let editQuick = false; let busy = false;
  const cap = (id: Cap["id"]) => caps.find((c) => c.id === id);

  view.innerHTML = `<section class="ctl" aria-busy="true"><header class="in-head"><p class="overline">${esc(t("ctl.kicker"))}</p><h1>${esc(t("ctl.title"))}</h1>
    <p class="in-head__sub">${esc(t("ctl.sub"))}</p><div class="in-head__tools"><button type="button" class="btn btn--sm" data-a="refresh">${esc(t("ctl.refresh"))}</button></div></header>
    <nav class="in-tabs ctl-tabs" aria-label="${esc(t("ctl.title"))}"></nav><div class="ctl-test" hidden></div><div class="ctl-body" tabindex="-1"></div></section>`;
  const root = view.querySelector<HTMLElement>(".ctl")!; const body = view.querySelector<HTMLElement>(".ctl-body")!;

  function tabs() {
    view.querySelector(".ctl-tabs")!.innerHTML = VIEWS.map((v) => `<a href="#/control/${v}" class="in-tab" ${v === cur ? 'aria-current="page"' : ""}>${esc(t(`ctl.v.${v}`))}</a>`).join("");
  }

  // ── loading per view (nothing polls; refresh on demand, on focus and after an action) ──
  async function load(v: View = cur) {
    try {
      if (!caps.length || v === "quick") caps = await commands.controlGetCapabilities();
      status = await commands.controlGetStatus(); prefs ??= await commands.controlGetPrefs();
      if (v === "quick" || v === "audio") audio = await commands.controlGetAudio();
      if (v === "quick" || v === "display") displays = await commands.controlGetDisplays();
      if (v === "quick" || v === "network") net = await commands.controlGetNetwork();
      if (v === "devices") devices = await commands.controlGetDevices();
      if (v === "apps") { [wins, apps] = await Promise.all([commands.controlListWindows(), commands.workspacesListApps().catch(() => [] as App[])]); apps = apps.filter((a) => a.status === "available"); }
      if (v === "files" && !folder) roots = await commands.controlListRoots();
      if (v === "capture") { snippets = await commands.controlListSnippets(); if (!displays) displays = await commands.controlGetDisplays(); if (!wins.length) wins = await commands.controlListWindows().catch(() => []); }
      if (v === "profiles") { profiles = await commands.controlListProfiles(); workspaces = await commands.workspacesList().catch(() => [] as Workspace[]); }
      if (v === "history") history = await commands.controlGetHistory();
    } catch (e) { toast(tk(errKey(e), t("ctl.err.load"))); }
    if (!dead) draw();
  }

  // ── actions ──
  async function direct(a: CtlAction, quiet = false) {
    try { const o = await commands.controlDirect(a); if (!quiet) report(o); } catch (e) { toast(tk(errKey(e))); }
    await load();
  }
  function report(o: Outcome) { toast(`${t(o.result)}${o.verified ? ` · ${o.verified}` : ""}${o.pending ? ` · ${t(o.pending)}` : ""}`); }
  async function planned(a: CtlAction) {
    if (busy) return; busy = true;
    let p: Plan;
    try { p = await commands.controlPlan(a); } catch (e) { busy = false; toast(tk(errKey(e))); return; }
    const ok = await confirmDialog({
      title: t(p.title), confirm: t("ctl.plan.approve"), danger: p.risk === "highRisk",
      body: `<p><span class="ctl-risk ctl-risk--${esc(p.risk)}">${esc(t(`ctl.plan.risk.${p.risk}`))}</span></p>
        ${p.lines.length ? `<ul class="dlg__files">${p.lines.map((l: { k: string; v: string }) => `<li><b>${esc(t(l.k))}</b> — ${esc(l.v)}</li>`).join("")}</ul>` : ""}
        ${p.warnings.map((w: string) => `<p class="ctl-warn">${esc(t(w))}</p>`).join("")}`,
      detail: t("ctl.plan.expires", { s: Math.max(0, Math.round(((p.expiresAt ?? Date.now()) - Date.now()) / 1000)) }),
    });
    busy = false;
    if (!ok) { void commands.controlReject(p.token).catch(() => {}); return; }
    try { report(await commands.controlExecute(p.token)); } catch (e) { toast(tk(errKey(e))); }
    await load();
  }
  const openSettings = (page: CtlSettingsPage) => direct({ kind: "openSettings", page });

  // ── views ──
  const grp = (title: string, inner: string, note = "") => `<section class="set-group ctl-g"><h3>${esc(title)}</h3>${inner}${note ? `<p class="se-note">${esc(note)}</p>` : ""}</section>`;
  const row = (title: string, desc: string, ctl: string) => `<div class="set-group__row"><div class="se-txt"><b>${esc(title)}</b>${desc ? `<span>${esc(desc)}</span>` : ""}</div><div class="se-ctl">${ctl}</div></div>`;
  const slider = (id: string, v: number | null | undefined, label: string, extra = "") => v == null ? `<span class="muted">${esc(t("ctl.unknown"))}</span>`
    : `<input type="range" class="ctl-range" min="0" max="100" step="1" value="${Math.round(v)}" data-r="${esc(id)}" ${extra} aria-label="${esc(label)}"><output class="ctl-out">${Math.round(v)}%</output>`;
  const badge = (c: Cap | undefined) => !c ? "" : c.redirectOnly ? `<span class="ctl-badge ctl-badge--redirect">${esc(t("ctl.redirectOnly"))}</span>`
    : c.avail === "available" ? "" : `<span class="ctl-badge" title="${esc(tk(c.reason))}">${esc(t(c.avail === "permissionRequired" ? "ctl.permission" : "ctl.unsupported"))}</span>`;
  const settingsBtn = (page: CtlSettingsPage | null | undefined) => (page ? `<button type="button" class="btn btn--ghost btn--sm" data-settings="${esc(page)}">${esc(t("ctl.openSettings"))}</button>` : "");
  const unsupportedRow = (c: Cap | undefined, title: string) => c ? row(title, tk(c.reason), `${badge(c)}${settingsBtn(c.settings)}`) : "";
  const internal = () => displays?.list.find((d) => d.internal && d.brightness.avail === "available") ?? displays?.list.find((d) => d.brightness.avail === "available");

  function quickCard(q: CtlQuickCard): string {
    const card = (icon: string, title: string, value: string, ctl: string) => `<article class="ctl-card" data-q="${q}"><header>${ic(icon)}<b>${esc(title)}</b><span class="ctl-card__v">${value}</span></header><div class="ctl-card__c">${ctl}</div></article>`;
    const a = audio?.state; const radio = (k: "wifi" | "bluetooth") => net?.radios.find((r) => r.kind === k);
    switch (q) {
      case "volume": return card("ctl-vol", t("ctl.qc.volume"), esc(pct(a?.volume)), slider("master", a?.volume, t("ctl.a.master")));
      case "mute": return card("ctl-vol", t("ctl.qc.mute"), esc(a?.muted == null ? t("ctl.unknown") : a.muted ? t("ctl.on") : t("ctl.off")), a?.muted == null ? "" : `<button type="button" class="btn btn--sm" data-a="mute" aria-pressed="${a.muted}">${esc(t(a.muted ? "ctl.a.unmute" : "ctl.a.mute"))}</button>`);
      case "brightness": { const d = internal(); return card("ctl-sun", t("ctl.qc.brightness"), esc(pct(d?.brightness.percent)), d ? slider(`bright:${d.key}`, d.brightness.percent, t("ctl.d.brightness")) : `${badge(cap("internalBrightness"))}${settingsBtn("display")}`); }
      case "wifi": case "bluetooth": {
        const r = radio(q); const c = cap(q === "wifi" ? "wifiRadio" : "bluetoothRadio");
        const v = r?.on == null ? t("ctl.unknown") : r.on ? t("ctl.on") : t("ctl.off");
        const extra = q === "wifi" && net?.wifi.connected ? ` · ${esc(net.wifi.connected)}` : "";
        return card(q === "wifi" ? "ctl-wifi" : "ctl-bt", t(`ctl.qc.${q}`), esc(v) + extra, r?.controllable && r.on != null ? `<button type="button" class="btn btn--sm" data-radio="${q}" data-on="${!r.on}">${esc(r.on ? t("ctl.off") : t("ctl.on"))}…</button>` : `${badge(c)}${settingsBtn(q === "wifi" ? "wifi" : "bluetooth")}`);
      }
      case "audioDevice": return card("ctl-head", t("ctl.qc.audioDevice"), esc(a?.device?.name ?? t("ctl.unknown")), settingsBtn("sound"));
      case "battery": return card("ctl-bat", t("ctl.qc.battery"), "", `<span class="muted">${esc(t("ctl.v.power"))}</span> <a class="lnk" href="#/control/power">→</a>`);
      case "powerPlan": { const p = status?.power.plans.find((x) => x.active); return card("ctl-power", t("ctl.qc.powerPlan"), esc(p?.name ?? t("ctl.unknown")), `<a class="lnk" href="#/control/power">${esc(t("ctl.p.plans"))}</a>`); }
      case "media": return card("ctl-vol", t("ctl.qc.media"), "", `<a class="lnk" href="#/control/audio">${esc(t("ctl.v.audio"))}</a>`);
      case "screenshot": return card("ctl-cam", t("ctl.qc.screenshot"), "", `<button type="button" class="btn btn--sm" data-shot="clipboard">${esc(t("ctl.c.toClip"))}</button><button type="button" class="btn btn--sm" data-shot="file">${esc(t("ctl.c.toFile"))}</button>`);
      case "focus": return card("focus", t("ctl.qc.focus"), "", `<a class="lnk" href="#/focus">${esc(t("nav.focus"))}</a>`);
      case "assistant": return card("assistant", t("ctl.qc.assistant"), "", `<a class="lnk" href="#/assistant">${esc(t("nav.assistant"))}</a>`);
      case "lock": return card("ctl-lock", t("ctl.qc.lock"), "", `<button type="button" class="btn btn--sm" data-a="lock">${esc(t("ctl.p.lock"))}</button>`);
    }
  }

  function vQuick(): string {
    const order = prefs?.quick ?? [];
    const edit = editQuick ? grp(t("ctl.q.edit"), ALL_QUICK.map((q) => {
      const i = order.indexOf(q);
      return row(t(`ctl.qc.${q}`), "", `<input class="switch" type="checkbox" data-qshow="${q}" ${i >= 0 ? "checked" : ""} aria-label="${esc(t("ctl.q.show"))}">
        <button type="button" class="btn btn--ghost btn--sm" data-qmove="${q}" data-d="-1" ${i <= 0 ? "disabled" : ""} aria-label="${esc(t("ctl.q.up"))}">↑</button>
        <button type="button" class="btn btn--ghost btn--sm" data-qmove="${q}" data-d="1" ${i < 0 || i >= order.length - 1 ? "disabled" : ""} aria-label="${esc(t("ctl.q.down"))}">↓</button>`);
    }).join("")) : "";
    return `<div class="ctl-qbar"><button type="button" class="btn btn--sm" data-a="editQuick" aria-pressed="${editQuick}">${esc(t(editQuick ? "ctl.q.done" : "ctl.q.edit"))}</button></div>${edit}
      <div class="ctl-grid">${order.map(quickCard).join("")}</div>`;
  }

  function vAudio(): string {
    const a = audio; if (!a) return "";
    const s = a.state;
    const master = grp(t("ctl.a.master"), row(t("ctl.a.master"), s.device?.name ?? "", `${slider("master", s.volume, t("ctl.a.master"))}${s.muted == null ? "" : `<button type="button" class="btn btn--sm" data-a="mute">${esc(t(s.muted ? "ctl.a.unmute" : "ctl.a.mute"))}</button>`}`));
    const mixer = grp(t("ctl.a.mixer"), a.sessions.length ? a.sessions.map((x) => row(x.system ? t("ctl.a.system") : x.app || `PID ${x.pid}`, x.active ? "" : t("ctl.a.idle"),
      `${slider(`app:${x.id}`, x.volume, x.app || t("ctl.a.system"))}<button type="button" class="btn btn--ghost btn--sm" data-amute="${esc(x.id)}" data-m="${!x.muted}" aria-pressed="${x.muted}">${esc(t(x.muted ? "ctl.a.unmute" : "ctl.a.mute"))}</button>`)).join("")
      : `<p class="se-note">${esc(a.sessionsReason ? tk(a.sessionsReason) : t("ctl.a.mixerEmpty"))}</p>`);
    const dev = grp(t("ctl.a.output"), row(t("ctl.a.output"), s.device?.name ?? t("ctl.unknown"), `${badge(cap("defaultAudioDevice"))}${settingsBtn("sound")}`)
      + row(t("ctl.a.outputs"), s.outputs.map((o) => o.name).join(" · ") || "—", "")
      + row(t("ctl.a.input"), s.input?.name ?? t("ctl.unknown"), "") + row(t("ctl.a.inputs"), s.inputs.map((o) => o.name).join(" · ") || "—", ""), `${t("ctl.a.switchNote")} ${t("ctl.a.inputNote")}`);
    return master + mixer + dev;
  }

  function vDisplay(): string {
    const d = displays; if (!d) return "";
    const pend = d.pending ? `<div class="ctl-pending" role="alert"><p>${esc(t("ctl.d.pending", { s: Math.max(0, Math.round(((d.pending.revertAt ?? Date.now()) - Date.now()) / 1000)) }))}</p>
      <button type="button" class="btn btn--primary btn--sm" data-a="keepDisplay">${esc(t("ctl.d.keep"))}</button><button type="button" class="btn btn--sm" data-a="revertDisplay">${esc(t("ctl.d.revert"))}</button></div>` : "";
    const list = d.list.map((x) => grp(`${x.name ?? x.key} · ${t(x.internal ? "ctl.d.internal" : "ctl.d.external")}${x.primary ? ` · ${t("ctl.d.primary")}` : ""}`,
      row(t("ctl.d.brightness"), x.brightness.via ? t(`ctl.d.via.${x.brightness.via}`) : tk(x.brightness.reason), x.brightness.avail === "available" ? slider(`bright:${x.key}`, x.brightness.percent, t("ctl.d.brightness")) : settingsBtn("display"))
      + row(t("ctl.d.mode"), `${x.mode.width}×${x.mode.height} @ ${x.mode.hz} Hz · ${Math.round((x.dpi / 96) * 100)}%`,
        `<label class="field se-sel"><span class="sr-only">${esc(t("ctl.d.mode"))}</span><select data-mode="${esc(x.key)}">${x.modes.map((m) => `<option value="${m.width}x${m.height}x${m.hz}" ${m.width === x.mode.width && m.height === x.mode.height && m.hz === x.mode.hz ? "selected" : ""}>${m.width}×${m.height} @ ${m.hz} Hz</option>`).join("")}</select></label>
         <button type="button" class="btn btn--sm" data-applymode="${esc(x.key)}">${esc(t("ctl.d.apply"))}</button>`)
      + row(t("ctl.d.orientation"), t(`ctl.or.${x.orientation}`), `<label class="field se-sel"><span class="sr-only">${esc(t("ctl.d.orientation"))}</span><select data-or="${esc(x.key)}">${(["landscape", "portrait", "landscapeFlipped", "portraitFlipped"] as const).map((o) => `<option value="${o}" ${o === x.orientation ? "selected" : ""}>${esc(t(`ctl.or.${o}`))}</option>`).join("")}</select></label>
         <button type="button" class="btn btn--sm" data-applyor="${esc(x.key)}">${esc(t("ctl.d.apply"))}</button>`))).join("");
    const topo = cap("displayTopology");
    const multi = grp(t("ctl.d.topology"), topo?.avail === "available" ? row(t("ctl.d.topology"), "", `<button type="button" class="btn btn--sm" data-topo="extend">${esc(t("ctl.d.extend"))}…</button><button type="button" class="btn btn--sm" data-topo="clone">${esc(t("ctl.d.clone"))}…</button>`) : unsupportedRow(topo, t("ctl.d.topology")))
      + grp(t("ctl.d.nightLight"), unsupportedRow(cap("nightLight"), t("ctl.d.nightLight")));
    return pend + list + multi;
  }

  function vNetwork(): string {
    const n = net; if (!n) return "";
    const w = n.wifi;
    const wifi = w.avail === "available" ? row(t("ctl.n.connected"), w.connected ?? "—", w.signal != null ? `<span>${esc(t("ctl.n.signal"))} ${w.signal}%</span>` : "")
      + w.networks.map((x) => row(x.ssid, [x.known ? t("ctl.n.known") : "", x.secured ? "" : t("ctl.n.open"), `${x.signal}%`].filter(Boolean).join(" · "),
        x.connected ? `<button type="button" class="btn btn--sm" data-a="wifiDisconnect">${esc(t("ctl.n.disconnect"))}</button>` : x.known ? `<button type="button" class="btn btn--sm" data-ssid="${esc(x.ssid)}">${esc(t("ctl.n.connect"))}</button>` : settingsBtn("wifi"))).join("")
      : row(t("ctl.n.wifi"), tk(w.reason), `${w.avail === "permissionRequired" ? settingsBtn("location") : ""}${settingsBtn("wifi")}`);
    return grp(t("ctl.n.status"), row(t("ctl.n.status"), t(`ctl.n.c.${n.connectivity}`), settingsBtn("networkStatus")))
      + grp(t("ctl.n.wifi"), wifi, `${t("ctl.n.locationNote")} ${t("ctl.n.passwordNote")}`)
      + grp(t("ctl.n.radios"), n.radios.map((r) => row(t(`ctl.qc.${r.kind}`), r.on == null ? t("ctl.unknown") : t(r.on ? "ctl.on" : "ctl.off"),
        r.controllable && r.on != null ? `<button type="button" class="btn btn--sm" data-radio="${r.kind}" data-on="${!r.on}">${esc(t(r.on ? "ctl.off" : "ctl.on"))}…</button>` : `<span class="ctl-badge">${esc(tk(r.reason))}</span>`)).join(""))
      + grp(t("ctl.n.adapters"), n.adapters.map((a) => row(a.name, `${t(`ctl.k.${a.kind}`)} · ${t(a.up ? "ctl.n.up" : "ctl.n.down")}${a.ipv4.length ? ` · ${a.ipv4.join(", ")}` : ""}`, "")).join(""), "")
      + grp(t("ctl.n.vpn"), row(t("ctl.n.vpn"), "", settingsBtn("vpn")));
  }

  function vDevices(): string {
    const d = devices; if (!d) return "";
    return grp(t("ctl.dv.list"), d.list.length ? d.list.map((x) => `<div class="set-group__row"><div class="se-txt ctl-dev">${ic(DEV_ICON[x.kind] ?? "app")}<b>${esc(x.name)}</b>
      <span>${esc([t(`ctl.dk.${x.kind}`), t(`ctl.bus.${x.bus}`), x.paired ? t("ctl.dv.paired") : "", x.connected == null ? t("ctl.dv.connUnknown") : t(x.connected ? "ctl.n.up" : "ctl.n.down"), x.battery == null ? "" : `${x.battery}%`].filter(Boolean).join(" · "))}</span></div><div class="se-ctl"></div></div>`).join("")
      : `<p class="se-note">${esc(t("ctl.dv.empty"))}</p>`, `${t("ctl.dv.batteryUnknown")}. ${t("ctl.dv.note")}`) + grp(t("ctl.sp.bluetooth"), row(t("ctl.sp.bluetooth"), "", settingsBtn("bluetooth")));
  }

  function vPower(): string {
    const p = status?.power; if (!p) return "";
    const pend = p.pending ? `<div class="ctl-pending" role="alert"><p>${esc(t("ctl.p.pending", { k: t(`ctl.pk.${p.pending.kind}`), t: mins((p.pending.at ?? Date.now()) - Date.now()) }))} — ${esc(t(`ctl.p.mech.${p.pending.mechanism}`))}</p>
      <button type="button" class="btn btn--primary btn--sm" data-a="cancelPower">${esc(t("ctl.p.cancel"))}</button></div>` : "";
    const delays: [string, number][] = [["ctl.p.now", 0], ["ctl.p.m15", 900], ["ctl.p.h1", 3600], ["ctl.p.h2", 7200]];
    const when = `<label class="field se-sel"><span class="sr-only">${esc(t("ctl.p.in"))}</span><select data-delay>${delays.map(([k, s]) => `<option value="${s}">${esc(t(k))}</option>`).join("")}</select></label>`;
    return pend + grp(t("ctl.p.plans"), p.plans.map((x) => row(x.name || x.id, "", x.active ? `<span class="state state--on">${esc(t("ctl.on"))}</span>` : `<button type="button" class="btn btn--sm" data-plan="${esc(x.id)}">${esc(t("ctl.d.apply"))}</button>`)).join("") || unsupportedRow(cap("powerPlan"), t("ctl.p.plans")))
      + grp(t("ctl.p.actions"), row(t("ctl.pk.lock"), t("ctl.w.lock"), `<button type="button" class="btn btn--sm" data-a="lock">${esc(t("ctl.p.lock"))}</button>`)
        + row(t("ctl.pk.sleep"), "", p.canSleep ? `<button type="button" class="btn btn--sm" data-a="sleep">${esc(t("ctl.p.sleep"))}</button>` : badge(cap("sleep")))
        + row(t("ctl.pk.hibernate"), "", p.canHibernate ? `<button type="button" class="btn btn--sm" data-a="hibernate">${esc(t("ctl.p.hibernate"))}</button>` : badge(cap("hibernate")))
        + row(t("ctl.pk.shutdown"), t("ctl.p.mech.windowsTimer"), `${when}<button type="button" class="btn btn--sm" data-power="shutdown">${esc(t("ctl.p.shutdown"))}</button><button type="button" class="btn btn--sm" data-power="restart">${esc(t("ctl.p.restart"))}</button>`),
        t("ctl.p.unsavedNote")) + grp(t("ctl.sp.power"), row(t("ctl.sp.power"), "", settingsBtn("power")));
  }

  function vApps(): string {
    const ap = grp(t("ctl.ap.apps"), apps.length ? apps.map((a) => row(a.label, "", `<button type="button" class="btn btn--sm" data-launch="${esc(appKey(a))}">${esc(t("ctl.ap.launch"))}</button>`)).join("") : `<p class="se-note">${esc(t("ctl.ap.empty"))}</p>`);
    const opSel = (k: string) => `<label class="field se-sel ctl-sel--sm"><span class="sr-only">${esc(t("ctl.l.op"))}</span><select data-winop="${esc(k)}">${WIN_OPS.map((o) => `<option value="${o}">${esc(t(`ctl.wo.${o}`))}</option>`).join("")}</select></label>`;
    const ws = grp(t("ctl.ap.windows"), wins.map((w) => {
      const blocked = w.manage !== "manageable";
      return row(w.app || "—", blocked ? t(w.manage === "elevated" ? "ctl.ap.elevated" : w.manage === "hung" ? "ctl.ap.hung" : "ctl.ap.restricted") : w.state, blocked ? "" : `${opSel(w.key)}<button type="button" class="btn btn--sm" data-winrun="${esc(w.key)}">→</button><button type="button" class="btn btn--ghost btn--sm" data-winclose="${esc(w.key)}">${esc(t("ctl.ap.close"))}</button>`);
    }).join(""), t("ctl.ap.winNote"));
    return ap + ws;
  }

  function vFiles(): string {
    if (!roots.length && !folder) return grp(t("ctl.f.roots"), `<p class="se-note">${esc(t("ctl.f.noRoots"))}</p><a class="lnk" href="#/projects">${esc(t("nav.projects"))}</a>`);
    const search = `<form class="ctl-search" data-form="search"><input class="field" name="q" maxlength="80" placeholder="${esc(t("ctl.f.search"))}" aria-label="${esc(t("ctl.f.search"))}">
      <input class="field ctl-ext" name="ext" maxlength="10" placeholder="${esc(t("ctl.f.ext"))}" aria-label="${esc(t("ctl.f.ext"))}"><button class="btn btn--sm" type="submit">${esc(t("ctl.f.searchBtn"))}</button></form>`;
    const itemRow = (i: Item) => {
      const acts = pick ? (i.dir ? `<button type="button" class="btn btn--sm" data-open-dir="${esc(i.id)}">→</button>` : "")
        : i.dir ? `<button type="button" class="btn btn--sm" data-open-dir="${esc(i.id)}">→</button><button type="button" class="btn btn--ghost btn--sm" data-fa="revealItem" data-id="${esc(i.id)}">${esc(t("ctl.f.reveal"))}</button>`
        : `${i.openBlocked ? "" : `<button type="button" class="btn btn--sm" data-fa="openItem" data-id="${esc(i.id)}">${esc(t("ctl.f.open"))}</button>`}<button type="button" class="btn btn--ghost btn--sm" data-fa="revealItem" data-id="${esc(i.id)}">${esc(t("ctl.f.reveal"))}</button>
          <button type="button" class="btn btn--ghost btn--sm" data-fpick="copyItem" data-id="${esc(i.id)}">${esc(t("ctl.f.copy"))}</button><button type="button" class="btn btn--ghost btn--sm" data-fpick="moveItem" data-id="${esc(i.id)}">${esc(t("ctl.f.move"))}</button>
          <button type="button" class="btn btn--ghost btn--sm" data-frename="${esc(i.id)}">${esc(t("ctl.f.rename"))}</button>`;
      return `<div class="set-group__row"><div class="se-txt ctl-dev">${ic(i.dir ? "ctl-folder" : "file")}<b>${esc(i.name)}</b><span>${esc(i.root)}${i.rel ? ` / ${esc(i.rel)}` : ""}</span></div><div class="se-ctl">${acts}</div></div>`;
    };
    const pickBar = pick ? `<div class="ctl-pending" role="status"><p>${esc(t("ctl.f.pickDest"))}: <b>${esc(pick.item.name)}</b></p>${folder ? `<button type="button" class="btn btn--primary btn--sm" data-a="pickHere">${esc(t("ctl.f.destHere"))}</button>` : ""}<button type="button" class="btn btn--sm" data-a="pickCancel">${esc(t("ctl.f.cancelPick"))}</button></div>` : "";
    if (found) return pickBar + search + grp(t("ctl.f.search"), found.length ? found.map(itemRow).join("") : `<p class="se-note">${esc(t("ctl.f.empty"))}</p>`, t("ctl.f.note"));
    if (!folder) return pickBar + search + grp(t("ctl.f.roots"), roots.map(itemRow).join(""), t("ctl.f.note"));
    return pickBar + search + grp(`${folder.root}${folder.rel ? ` / ${folder.rel}` : ""}`,
      `<div class="ctl-qbar"><button type="button" class="btn btn--ghost btn--sm" data-a="up">← ${esc(t("ctl.f.up"))}</button>${pick ? "" : `<button type="button" class="btn btn--ghost btn--sm" data-a="newFolder">${esc(t("ctl.f.newFolder"))}</button>`}</div>`
      + (items.length ? items.map(itemRow).join("") : `<p class="se-note">${esc(t("ctl.f.empty"))}</p>`), t("ctl.f.note"));
  }

  function vCapture(): string {
    const ds = displays?.list ?? [];
    const shot = grp(t("ctl.c.capture"), ds.map((d) => row(`${t("ctl.c.display")}: ${d.name ?? d.key}`, `${d.mode.width}×${d.mode.height}`,
      `<button type="button" class="btn btn--sm" data-shotd="${esc(d.key)}" data-to="clipboard">${esc(t("ctl.c.toClip"))}</button><button type="button" class="btn btn--sm" data-shotd="${esc(d.key)}" data-to="file">${esc(t("ctl.c.toFile"))}</button>`)).join("")
      + wins.filter((w) => w.manage === "manageable").slice(0, 12).map((w) => row(`${t("ctl.c.window")}: ${w.app}`, "",
        `<button type="button" class="btn btn--sm" data-shotw="${esc(w.key)}" data-to="clipboard">${esc(t("ctl.c.toClip"))}</button><button type="button" class="btn btn--sm" data-shotw="${esc(w.key)}" data-to="file">${esc(t("ctl.c.toFile"))}</button>`)).join("")
      + row(t("ctl.c.region"), tk("ctl.r.regionViaSnip"), settingsBtn("snip")), t("ctl.c.note"));
    const clip = grp(t("ctl.c.clip"), row(t("ctl.c.read"), t("ctl.c.readNote"), `<button type="button" class="btn btn--sm" data-a="clipRead">${esc(t("ctl.c.read"))}</button>`)
      + (clipText !== undefined ? `<pre class="ctl-clip">${esc(clipText ?? t("ctl.c.clipEmpty"))}</pre>${clipText ? `<button type="button" class="btn btn--ghost btn--sm" data-a="clipSave">${esc(t("ctl.c.saveSnippet"))}</button>` : ""}` : "")
      + `<form class="ctl-snip" data-form="snippet"><input class="field" name="title" maxlength="80" placeholder="${esc(t("ctl.c.snTitle"))}" aria-label="${esc(t("ctl.c.snTitle"))}" required>
         <textarea class="field" name="text" maxlength="4000" rows="3" placeholder="${esc(t("ctl.c.snText"))}" aria-label="${esc(t("ctl.c.snText"))}" required></textarea>
         <div class="ctl-qbar"><button type="submit" class="btn btn--sm">${esc(t("ctl.c.snSave"))}</button><button type="button" class="btn btn--ghost btn--sm" data-a="clipWrite">${esc(t("ctl.c.write"))}</button></div></form>`);
    const sn = grp(t("ctl.c.snippets"), snippets.length ? snippets.map((s) => row(s.title, s.text.slice(0, 80), `<button type="button" class="btn btn--sm" data-sncopy="${esc(s.id)}">${esc(t("ctl.c.snCopy"))}</button><button type="button" class="btn btn--ghost btn--sm" data-snrm="${esc(s.id)}">${esc(t("ctl.c.snRemove"))}</button>`)).join("") : `<p class="se-note">${esc(t("ctl.c.snEmpty"))}</p>`);
    return shot + clip + sn;
  }

  function vProfiles(): string {
    const res = results ? grp(t("ctl.pr.results"), results.map((r) => row(t(r.k), r.v, `<span class="state ${r.ok ? "state--on" : ""}">${esc(tk(r.result))}</span>`)).join("")) : "";
    if (editing) {
      const p = editing; const plans = status?.power.plans ?? [];
      return res + grp(editing.id ? t("ctl.pr.edit") : t("ctl.pr.new"), `<form class="ctl-prof" data-form="profile">
        ${row(t("ctl.pr.name"), "", `<input class="field" name="name" maxlength="40" required value="${esc(p.name)}" aria-label="${esc(t("ctl.pr.name"))}">`)}
        ${row(t("ctl.pr.kind"), "", `<label class="field se-sel"><select name="kind" aria-label="${esc(t("ctl.pr.kind"))}">${KINDS.map((k) => `<option value="${k}" ${k === p.kind ? "selected" : ""}>${esc(t(`ctl.pk2.${k}`))}</option>`).join("")}</select></label>`)}
        ${row(t("ctl.pr.volume"), "", `<input class="field ctl-num" name="volume" type="number" min="0" max="100" value="${p.volume ?? ""}" aria-label="${esc(t("ctl.pr.volume"))}">`)}
        ${row(t("ctl.pr.apps"), "", `<input class="field" name="apps" maxlength="400" value="${esc(p.appVolumes.map((a) => `${a.app}=${a.percent}`).join(", "))}" aria-label="${esc(t("ctl.pr.apps"))}">`)}
        ${row(t("ctl.pr.brightness"), "", `<input class="field ctl-num" name="brightness" type="number" min="0" max="100" value="${p.brightness ?? ""}" aria-label="${esc(t("ctl.pr.brightness"))}">`)}
        ${row(t("ctl.pr.plan"), "", `<label class="field se-sel"><select name="plan" aria-label="${esc(t("ctl.pr.plan"))}"><option value="">${esc(t("ctl.pr.none"))}</option>${plans.map((x) => `<option value="${esc(x.id)}" ${x.id === p.powerPlan ? "selected" : ""}>${esc(x.name)}</option>`).join("")}</select></label>`)}
        ${row(t("ctl.pr.pauseMedia"), "", `<input class="switch" type="checkbox" name="pause" ${p.pauseMedia ? "checked" : ""} aria-label="${esc(t("ctl.pr.pauseMedia"))}">`)}
        ${row(t("ctl.pr.focus"), "", `<input class="field ctl-num" name="focus" type="number" min="5" max="180" value="${p.focusMinutes ?? ""}" aria-label="${esc(t("ctl.pr.focus"))}">`)}
        ${row(t("ctl.pr.quiet"), "", `<label class="field se-sel"><select name="quiet" aria-label="${esc(t("ctl.pr.quiet"))}"><option value="">${esc(t("ctl.pr.none"))}</option><option value="on" ${p.islandQuiet === true ? "selected" : ""}>${esc(t("ctl.on"))}</option><option value="off" ${p.islandQuiet === false ? "selected" : ""}>${esc(t("ctl.off"))}</option></select></label>`)}
        ${row(t("ctl.pr.workspace"), "", `<label class="field se-sel"><select name="ws" aria-label="${esc(t("ctl.pr.workspace"))}"><option value="">${esc(t("ctl.pr.none"))}</option>${workspaces.map((w) => `<option value="${esc(w.id)}" ${w.id === p.workspaceId ? "selected" : ""}>${esc(w.name)}</option>`).join("")}</select></label>`)}
        <div class="ctl-qbar"><button type="submit" class="btn btn--primary btn--sm">${esc(t("ctl.pr.save"))}</button><button type="button" class="btn btn--sm" data-a="profCancel">${esc(t("ctl.pr.cancel"))}</button></div></form>`, t("ctl.pr.note"));
    }
    return res + grp(t("ctl.pr.title"), `<div class="ctl-qbar"><button type="button" class="btn btn--sm" data-a="profNew">${esc(t("ctl.pr.new"))}</button></div>`
      + (profiles.length ? profiles.map((p) => row(p.name, t(`ctl.pk2.${p.kind}`), `<button type="button" class="btn btn--primary btn--sm" data-papply="${esc(p.id)}">${esc(t("ctl.pr.apply"))}</button><button type="button" class="btn btn--ghost btn--sm" data-pedit="${esc(p.id)}">${esc(t("ctl.pr.edit"))}</button><button type="button" class="btn btn--ghost btn--sm" data-prm="${esc(p.id)}">${esc(t("ctl.pr.remove"))}</button>`)).join("") : `<p class="se-note">${esc(t("ctl.pr.empty"))}</p>`), t("ctl.pr.note"));
  }

  const vSettings = () => grp(t("ctl.v.settings"), `<div class="ctl-links">${PAGES.map((p) => `<button type="button" class="btn btn--sm" data-settings="${p}">${esc(t(`ctl.sp.${p}`))}</button>`).join("")}</div>`, t("ctl.s.note"));

  function vHistory(): string {
    const p = prefs;
    return grp(t("ctl.h.title"), row(t("ctl.h.keep"), t("ctl.h.keep.d"), `<input class="switch" type="checkbox" data-pref="history" ${p?.history ? "checked" : ""} aria-label="${esc(t("ctl.h.keep"))}">`)
      + row(t("ctl.h.timeline"), t("ctl.h.timeline.d"), `<input class="switch" type="checkbox" data-pref="timeline" ${p?.timeline ? "checked" : ""} aria-label="${esc(t("ctl.h.timeline"))}">`)
      + row(t("ctl.h.clear"), "", `<button type="button" class="btn btn--sm" data-a="clearHistory">${esc(t("ctl.h.clear"))}</button>`))
      + grp(t("ctl.h.title"), history.length ? [...history].reverse().map((h) => row(t(`ctl.plan.${h.kind}`), `${new Date(h.at ?? 0).toLocaleString()} · ${t(`ctl.o.${h.origin}`)}`, `<span class="state ${h.ok ? "state--on" : ""}">${esc(tk(h.result))}</span>`)).join("") : `<p class="se-note">${esc(t("ctl.h.empty"))}</p>`);
  }

  function draw() {
    root.removeAttribute("aria-busy");
    tabs();
    const tst = view.querySelector<HTMLElement>(".ctl-test")!; tst.hidden = !status?.testMode; tst.textContent = status?.testMode ? t("ctl.testMode") : "";
    const keep = document.activeElement instanceof HTMLElement && body.contains(document.activeElement) ? document.activeElement.dataset.r : undefined;
    const html = { quick: vQuick, audio: vAudio, display: vDisplay, network: vNetwork, devices: vDevices, power: vPower, apps: vApps, files: vFiles, capture: vCapture, profiles: vProfiles, settings: vSettings, history: vHistory }[cur]();
    body.innerHTML = html || `<p class="se-note" role="status">${esc(t("ctl.loading"))}</p>`;
    if (keep) body.querySelector<HTMLElement>(`[data-r="${CSS.escape(keep)}"]`)?.focus({ preventScroll: true });
    syncTick();
  }

  // ── events ──
  body.addEventListener("input", (e) => {
    const r = e.target as HTMLInputElement; if (r.dataset.r) r.nextElementSibling && ((r.nextElementSibling as HTMLOutputElement).value = `${r.value}%`);
  });
  body.addEventListener("change", (e) => {
    const el = e.target as HTMLInputElement;
    const r = el.dataset.r;
    if (r === "master") void direct({ kind: "setMasterVolume", percent: +el.value }, true);
    else if (r?.startsWith("app:")) void direct({ kind: "setAppVolume", session: r.slice(4), percent: +el.value }, true);
    else if (r?.startsWith("bright:")) void direct({ kind: "setBrightness", display: r.slice(7), percent: +el.value }, true);
    else if (el.dataset.qshow && prefs) {
      const q = el.dataset.qshow as CtlQuickCard;
      const quick = el.checked ? [...prefs.quick, q] : prefs.quick.filter((x) => x !== q);
      void savePrefs({ ...prefs, quick });
    } else if (el.dataset.pref && prefs) void savePrefs({ ...prefs, [el.dataset.pref]: el.checked });
  });
  async function savePrefs(p: Prefs) { try { prefs = await commands.controlSetPrefs(p); if (!p.history) history = []; } catch (e) { toast(tk(errKey(e))); } draw(); }

  body.addEventListener("click", async (e) => {
    const b = (e.target as Element).closest<HTMLElement>("button,a[data-x]"); if (!b) return;
    const d = b.dataset;
    if (d.settings) return void openSettings(d.settings as CtlSettingsPage);
    if (d.radio) return void planned({ kind: "setRadio", radio: d.radio as "wifi" | "bluetooth", on: d.on === "true" });
    if (d.amute) return void direct({ kind: "setAppMute", session: d.amute, muted: d.m === "true" }, true);
    if (d.ssid) return void planned({ kind: "wifiConnect", ssid: d.ssid });
    if (d.plan) return void planned({ kind: "setPowerPlan", plan: d.plan });
    if (d.power) { const s = +(body.querySelector<HTMLSelectElement>("[data-delay]")?.value ?? 0); return void planned(d.power === "restart" ? { kind: "restart", delayS: s } : { kind: "shutdown", delayS: s }); }
    if (d.topo) return void planned({ kind: "setTopology", topology: d.topo as "extend" | "clone" });
    if (d.applymode) { const v = body.querySelector<HTMLSelectElement>(`[data-mode="${CSS.escape(d.applymode)}"]`)!.value.split("x").map(Number); return void planned({ kind: "setDisplayMode", display: d.applymode, width: v[0], height: v[1], hz: v[2] }); }
    if (d.applyor) { const o = body.querySelector<HTMLSelectElement>(`[data-or="${CSS.escape(d.applyor)}"]`)!.value as "landscape"; return void planned({ kind: "setOrientation", display: d.applyor, orientation: o }); }
    if (d.launch) return void planned({ kind: "launchApp", app: d.launch });
    if (d.winrun) { const op = body.querySelector<HTMLSelectElement>(`[data-winop="${CSS.escape(d.winrun)}"]`)!.value as CtlWinOp; return void direct({ kind: "window", window: d.winrun, op }); }
    if (d.winclose) return void planned({ kind: "closeWindow", window: d.winclose });
    if (d.shot) { const k = displays?.list.find((x) => x.primary)?.key ?? displays?.list[0]?.key; if (k) return void direct({ kind: "screenshot", target: { kind: "display", display: k }, to: d.shot as "file" }); return; }
    if (d.shotd) return void direct({ kind: "screenshot", target: { kind: "display", display: d.shotd }, to: d.to as "file" });
    if (d.shotw) return void direct({ kind: "screenshot", target: { kind: "window", window: d.shotw }, to: d.to as "file" });
    if (d.openDir) { const it = [...items, ...roots, ...(found ?? [])].find((x) => x.id === d.openDir); if (it) { if (folder) trail.push(folder); folder = it; found = null; try { items = await commands.controlListItems(it.id); } catch (x) { toast(tk(errKey(x))); } draw(); } return; }
    if (d.fa) return void (d.fa === "openItem" || d.fa === "revealItem" ? direct({ kind: d.fa, item: d.id! }) : undefined);
    if (d.fpick) { const it = [...items, ...(found ?? [])].find((x) => x.id === d.id); if (it) { pick = { action: d.fpick as "copyItem", item: it }; draw(); } return; }
    if (d.frename) { const it = items.find((x) => x.id === d.frename) ?? found?.find((x) => x.id === d.frename); const name = it ? window.prompt(t("ctl.f.name"), it.name) : null; if (name && it) await planned({ kind: "renameItem", item: it.id, name }); if (folder) items = await commands.controlListItems(folder.id).catch(() => items); draw(); return; }
    if (d.sncopy) { try { report(await commands.controlCopySnippet(d.sncopy)); } catch (x) { toast(tk(errKey(x))); } return; }
    if (d.snrm) { try { snippets = await commands.controlRemoveSnippet(d.snrm); } catch (x) { toast(tk(errKey(x))); } draw(); return; }
    if (d.papply) {
      let p; try { p = await commands.controlPlanProfile(d.papply); } catch (x) { toast(tk(errKey(x))); return; }
      const ok = await confirmDialog({ title: `${t("ctl.plan.profile")}: ${p.name}`, confirm: t("ctl.plan.approve"),
        body: `<ul class="dlg__files">${p.steps.map((s) => `<li><b>${esc(t(s.k))}</b>${s.v ? ` — ${esc(s.v)}` : ""}${s.supported ? "" : ` · <span class="ctl-badge">${esc(tk(s.reason))}</span>`}</li>`).join("")}</ul>${p.warnings.map((w: string) => `<p class="ctl-warn">${esc(t(w))}</p>`).join("")}`,
        detail: t("ctl.plan.expires", { s: 120 }) });
      if (!ok) { void commands.controlReject(p.token).catch(() => {}); return; }
      try { results = await commands.controlApplyProfile(p.token); } catch (x) { toast(tk(errKey(x))); }
      draw(); return;
    }
    if (d.pedit) { editing = profiles.find((p) => p.id === d.pedit) ?? null; results = null; draw(); return; }
    if (d.prm) { try { await commands.controlRemoveProfile(d.prm); profiles = await commands.controlListProfiles(); } catch (x) { toast(tk(errKey(x))); } draw(); return; }
    if (d.qmove && prefs) { const q = d.qmove as CtlQuickCard; const list = [...prefs.quick]; const i = list.indexOf(q); const j = i + +d.d!; if (i >= 0 && j >= 0 && j < list.length) { [list[i], list[j]] = [list[j], list[i]]; void savePrefs({ ...prefs, quick: list }); } return; }
    switch (d.a) {
      case "refresh": caps = []; return void load();
      case "editQuick": editQuick = !editQuick; draw(); return;
      case "mute": return void direct({ kind: "setMasterMute", muted: !audio?.state.muted }, true);
      case "lock": return void planned({ kind: "lock" });
      case "sleep": return void planned({ kind: "sleep" });
      case "hibernate": return void planned({ kind: "hibernate" });
      case "cancelPower": return void direct({ kind: "cancelPower" });
      case "keepDisplay": return void direct({ kind: "keepDisplay" });
      case "revertDisplay": return void direct({ kind: "revertDisplay" });
      case "wifiDisconnect": return void planned({ kind: "wifiDisconnect" });
      case "up": folder = trail.pop() ?? null; found = null; if (folder) items = await commands.controlListItems(folder.id).catch(() => []); draw(); return;
      case "newFolder": { const name = folder ? window.prompt(t("ctl.f.folderName")) : null; if (name && folder) { await planned({ kind: "newFolder", parent: folder.id, name }); items = await commands.controlListItems(folder.id).catch(() => items); draw(); } return; }
      case "pickHere": if (pick && folder) { const p = pick; pick = null; await planned({ kind: p.action, item: p.item.id, dest: folder.id }); items = await commands.controlListItems(folder.id).catch(() => items); draw(); } return;
      case "pickCancel": pick = null; draw(); return;
      case "clipRead": try { clipText = await commands.controlClipboardRead(); } catch (x) { toast(tk(errKey(x))); } draw(); return;
      case "clipSave": if (clipText) { const f = body.querySelector<HTMLFormElement>("[data-form=snippet]"); if (f) { (f.elements.namedItem("text") as HTMLTextAreaElement).value = clipText; (f.elements.namedItem("title") as HTMLInputElement).focus(); } } return;
      case "clipWrite": { const f = body.querySelector<HTMLFormElement>("[data-form=snippet]"); const text = (f?.elements.namedItem("text") as HTMLTextAreaElement | null)?.value ?? ""; if (text.trim()) await direct({ kind: "clipboardWrite", text }); return; }
      case "profNew": editing = { id: "", name: "", kind: "custom", volume: null, appVolumes: [], brightness: null, powerPlan: null, pauseMedia: false, focusMinutes: null, islandQuiet: null, workspaceId: null }; results = null; draw(); return;
      case "profCancel": editing = null; draw(); return;
      case "clearHistory": try { await commands.controlClearHistory(); history = []; } catch (x) { toast(tk(errKey(x))); } draw(); return;
    }
  });

  body.addEventListener("submit", async (e) => {
    e.preventDefault();
    const f = e.target as HTMLFormElement; const v = (n: string) => (f.elements.namedItem(n) as HTMLInputElement | null)?.value.trim() ?? "";
    if (f.dataset.form === "search") {
      const q = v("q"); const ext = v("ext") || null; if (!q && !ext) { found = null; draw(); return; }
      try { found = await commands.controlSearchFiles(q, ext); } catch (x) { toast(tk(errKey(x))); } draw();
    } else if (f.dataset.form === "snippet") {
      try { snippets = await commands.controlSaveSnippet(null, v("title"), (f.elements.namedItem("text") as HTMLTextAreaElement).value); f.reset(); } catch (x) { toast(tk(errKey(x))); } draw();
    } else if (f.dataset.form === "profile" && editing) {
      const num = (n: string) => (v(n) === "" ? null : Number(v(n)));
      const appVolumes = v("apps").split(",").map((s) => s.trim()).filter(Boolean).map((s) => { const [app, p] = s.split("="); return { app: (app ?? "").trim(), percent: Number(p) }; });
      const q = v("quiet");
      const p: Profile = { ...editing, name: v("name"), kind: v("kind") as CtlProfileKind, volume: num("volume"), brightness: num("brightness"), powerPlan: v("plan") || null,
        pauseMedia: (f.elements.namedItem("pause") as HTMLInputElement).checked, focusMinutes: num("focus"), islandQuiet: q === "" ? null : q === "on", workspaceId: v("ws") || null, appVolumes };
      try { await commands.controlSaveProfile(p); editing = null; profiles = await commands.controlListProfiles(); } catch (x) { toast(tk(errKey(x))); }
      draw();
    }
  });
  view.querySelector("[data-a=refresh]")!.addEventListener("click", () => { caps = []; void load(); });

  // live engine events (display revert, power pending / cancelled) and refresh when the window regains focus
  let off: (() => void) | null = null;
  void listen<CtlEvent>("control://event", (ev) => { const x = ev.payload; if (x.type !== "done" && x.type !== "refused") void load(); }).then((u) => { if (dead) u(); else off = u; });
  const onFocus = () => void load();
  window.addEventListener("focus", onFocus);
  // a pending revert / power countdown ticks in the UI only while one is pending, shown and the window visible
  let tick = 0;
  const syncTick = () => {
    const need = !dead && !document.hidden && ((cur === "display" && !!displays?.pending) || (cur === "power" && !!status?.power.pending));
    if (need && !tick) tick = window.setInterval(() => (document.hidden ? syncTick() : draw()), 1000);
    if (!need && tick) { clearInterval(tick); tick = 0; }
  };
  document.addEventListener("visibilitychange", syncTick);

  void load();
  return {
    update(r: Route) { const v = (VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "quick"; if (v !== cur) { cur = v; found = null; draw(); void load(v); } },
    destroy() { dead = true; off?.(); window.removeEventListener("focus", onFocus); document.removeEventListener("visibilitychange", syncTick); clearInterval(tick); },
  };
}
