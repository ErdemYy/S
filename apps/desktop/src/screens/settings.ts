// Settings — Control Preferences. A plain, sectioned settings centre (standard interactions on purpose).
// Every control either really applies in this prototype, or is labelled as a future native preference
// (stored, not yet applied). Preferences are versioned and validated (core/store.ts, schema 2).
import "../core/i18n-se";
import "../styles/settings.css";
import { store, DEFAULT_PREFS, GO_DEFAULT, loadReport, type Prefs, type State } from "../core/store";
import { t, lang } from "../core/i18n";
import "../core/i18n-bkp-core";
import { moduleOff } from "../core/modules";
import { esc, $, $$ } from "../core/dom";
import { router, type Route } from "../core/router";
import { live } from "../core/live";
import { logoSvg, toast } from "../components/ui";
import { confirmDialog } from "../components/intel";
import "../core/i18n-native";
import { kv } from "../platform/kv";
import { isNative } from "../platform/native";
import "../core/i18n-uni";
import { runtime } from "../platform/runtime";
import "../core/i18n-sys";
import "../styles/system-live.css";
import * as tel from "../system/telemetry";
import { bytes as fmtBytes } from "../system/format";
import "../core/i18n-storage";
import "../core/i18n-knowledge-core";
import { commands } from "../ipc/bindings";

const SECTIONS = ["general", "appearance", "dock", "island", "keyboard", "voice", "remote", "performance", "system", "privacy", "providers", "modules", "backup", "about"] as const;
type Section = (typeof SECTIONS)[number];
const ICON: Record<Section, string> = { general: "settings", appearance: "eye", dock: "grid", island: "island", keyboard: "command", voice: "mic", remote: "permission", performance: "sparkline", system: "system", privacy: "permission", providers: "ai", modules: "grid", backup: "backup", about: "info" };
const MODS = ["home", "projects", "workspaces", "system", "storage", "ai", "knowledge", "atlas", "automations", "timeline", "focus", "assistant", "command", "island"];
const ICONS: Record<string, string> = { home: "home", projects: "projects", workspaces: "workspaces", system: "system", storage: "storage", ai: "ai", knowledge: "knowledge", atlas: "atlas", automations: "automations", timeline: "timeline", focus: "focus", assistant: "assistant", control: "control", intelligence: "memory", center: "list", backup: "backup", developer: "code", vision: "eye", command: "command", island: "island", settings: "settings" };
const PROVIDERS = [["claude", "Claude"], ["codex", "Codex"], ["chatgpt", "ChatGPT"], ["gemini", "Gemini"], ["deepseek", "DeepSeek"], ["local", "Local AI"]] as const;
export const BUILD = { version: __S_VERSION__, mode: import.meta.env.MODE };

export function mountSettings(view: HTMLElement, route: Route) {
  let sec: Section = (SECTIONS as readonly string[]).includes(route.params.view) ? (route.params.view as Section) : "general";
  const P = () => store.get().prefs; const S = () => store.get();
  const set = (patch: Partial<Prefs>) => store.setPrefs(patch);

  // ── control builders (standard, accessible) ──
  const seg = (id: string, label: string, opts: [string, string][], cur: string) => `<div class="seg" role="radiogroup" aria-label="${esc(label)}" data-seg="${esc(id)}">${opts.map(([v, l]) => `<button type="button" role="radio" data-v="${esc(v)}" aria-checked="${v === cur}" tabindex="${v === cur ? 0 : -1}">${esc(l)}</button>`).join("")}</div>`;
  const sw = (id: string, on: boolean, label: string, disabled = false) => `<input class="switch" type="checkbox" id="${esc(id)}" data-sw="${esc(id)}" ${on ? "checked" : ""} ${disabled ? "disabled" : ""} aria-label="${esc(label)}">`;
  const sel = (id: string, label: string, opts: [string, string][], cur: string) => `<label class="field se-sel"><span class="sr-only">${esc(label)}</span><select id="${esc(id)}" data-sel="${esc(id)}" aria-label="${esc(label)}">${opts.map(([v, l]) => `<option value="${esc(v)}" ${v === cur ? "selected" : ""}>${esc(l)}</option>`).join("")}</select></label>`;
  const future = (phase: string) => `<span class="se-future" data-tip="${esc(t("se.futureTip"))}" tabindex="0">${esc(t("se.future", { p: phase }))}</span>`;
  const applied = () => `<span class="se-live">${esc(t("se.applied"))}</span>`;
  // Phase 19: in the desktop app a prototype-only preference either links to where S really handles it, or says
  // plainly that it is not supported (never a "coming in phase N" badge for something that already exists)
  const elsewhere = (href: string, label: string) => `<a class="btn btn--sm" href="${esc(href)}">${esc(label)}</a>`;
  const row = (title: string, desc: string, control: string, tag = "") => `<div class="set-group__row"><div class="se-txt"><b>${esc(title)}${tag ? ` ${tag}` : ""}</b>${desc ? `<span>${esc(desc)}</span>` : ""}</div><div class="se-ctl">${control}</div></div>`;
  const group = (title: string, body: string, note = "") => `<section class="set-group"><h3>${esc(title)}</h3>${body}${note ? `<p class="se-note">${esc(note)}</p>` : ""}</section>`;

  function shell() {
    view.innerHTML = `<div class="se"><header class="se-head"><p class="overline">${esc(t("se.kicker"))}</p><h1>${esc(t("nav.settings"))}</h1><p class="in-head__sub">${esc(t("se.sub"))}</p></header>
      <div class="se-body"><nav class="se-nav" aria-label="${esc(t("se.sections"))}"><ul role="list">${SECTIONS.map((s) => `<li><a href="#/settings/${s}" class="se-navitem" ${s === sec ? 'aria-current="page"' : ""}><svg class="i" aria-hidden="true"><use href="#i-${esc(ICON[s])}"/></svg>${esc(t(`se.s.${s}`))}</a></li>`).join("")}</ul>
        <div class="se-nav__foot">${loadNote()}<button type="button" class="btn btn--ghost btn--sm" data-resetall>${esc(t("se.resetAll"))}</button></div></nav>
      <section class="se-main" id="se-main" aria-labelledby="se-h">${section()}</section></div></div>`;
  }
  const loadNote = () => loadReport.status === "ok" || loadReport.status === "fresh" ? `<p class="se-status"><svg class="i" aria-hidden="true"><use href="#i-ok"/></svg>${esc(t(`se.load.${loadReport.status}`))}</p>` : `<p class="se-status se-status--warn" role="status"><svg class="i" aria-hidden="true"><use href="#i-warning"/></svg>${esc(t(`se.load.${loadReport.status}`, { k: loadReport.repaired.join(", ") }))}</p>`;
  function section(): string {
    const p = P(), s = S(); const h = `<h2 id="se-h">${esc(t(`se.s.${sec}`))}</h2>`;
    switch (sec) {
      case "general": return h + group(t("se.g.lang"), row(t("se.lang"), t("se.lang.d"), seg("lang", t("se.lang"), [["tr", "Türkçe"], ["en", "English"]], s.lang), applied()) +
          row(t("se.start"), t("se.start.d"), sel("startScreen", t("se.start"), (["home", "projects", "workspaces", "focus", "timeline", "assistant"] as const).map((x) => [x, t(`nav.${x}`)]), p.startScreen), applied()) +
          row(t("se.clock"), t("se.clock.d"), seg("clock", t("se.clock"), [["24h", "14:30"], ["12h", "2:30 PM"]], p.clock), applied()) +
          row(t("se.date"), t("se.date.d"), seg("dateFmt", t("se.date"), [["long", new Date().toLocaleDateString(lang() === "tr" ? "tr-TR" : "en-GB", { day: "numeric", month: "long" })], ["numeric", new Date().toLocaleDateString(lang() === "tr" ? "tr-TR" : "en-GB")], ["iso", new Date().toISOString().slice(0, 10)]], p.dateFmt), applied())) +
        group(t("se.g.notify"), (isNative
            ? row(t("se.n.system"), t("uni.se.notifyIsland"), elsewhere("#/settings/island", t("uni.se.island"))) + row(t("se.n.ai"), t("uni.se.notifyIsland"), elsewhere("#/settings/island", t("uni.se.island")))
            : row(t("se.n.system"), t("se.n.system.d"), sw("notify.system", p.notify.system, t("se.n.system")), future("12")) + row(t("se.n.ai"), t("se.n.ai.d"), sw("notify.ai", p.notify.ai, t("se.n.ai")), future("09"))) +
          row(t("se.n.auto"), t("se.n.auto.d"), sw("notify.automations", p.notify.automations, t("se.n.auto")), applied()) + row(t("se.n.quiet"), t("se.n.quiet.d"), sw("notify.quietInFocus", p.notify.quietInFocus, t("se.n.quiet")), applied()), t("se.notifyNote")) +
        group(t("se.g.startup"), `<div class="se-preview"><p class="overline">${esc(t("se.startupPreview"))}</p><ol>${["1", "2", "3", "4"].map((n) => `<li>${esc(t(`se.startup.${n}`, { s: t(`nav.${p.startScreen}`) }))}</li>`).join("")}</ol></div>` +
          (isNative ? row(t("se.autostart"), t("se.autostart.d"), elsewhere("#/settings/island", t("uni.se.island")))
            : row(t("se.autostart"), t("se.autostart.d"), sw("island.startup", p.island.startup, t("se.autostart")), future("13")))) +
        group(t("nat.g.window"), row(t("nat.close"), t("nat.close.d"), sel("closeAction", t("nat.close"), [["ask", t("nat.close.ask")], ["tray", t("nat.close.tray")], ["quit", t("nat.close.quit")]], p.app.closeAction), isNative ? applied() : `<span class="se-fixed">${esc(t("nat.desktopOnly"))}</span>`));
      case "appearance": {
        const dark = matchMedia("(prefers-color-scheme: dark)").matches;
        return h + group(t("se.g.theme"), row(t("set.theme"), t("se.theme.d"), seg("theme", t("set.theme"), [["system", t("set.system")], ["dark", t("set.dark")], ["light", t("set.light")]], s.theme), applied()) +
            `<div class="se-themes" aria-hidden="true"><div class="se-tp se-tp--dark ${s.theme === "dark" || (s.theme === "system" && dark) ? "is-on" : ""}"><i></i><i></i><i></i><span>${esc(t("set.dark"))}</span></div><div class="se-tp se-tp--light ${s.theme === "light" || (s.theme === "system" && !dark) ? "is-on" : ""}"><i></i><i></i><i></i><span>${esc(t("set.light"))}</span></div></div>
            <p class="se-note">${esc(t("se.systemNow", { m: t(dark ? "set.dark" : "set.light") }))}</p>` +
            row(t("se.accent"), t("se.accent.d"), seg("accent", t("se.accent"), [["signal", t("se.accent.signal")], ["graphite", t("se.accent.graphite")]], p.accent), applied())) +
          group(t("se.g.layout"), row(t("se.density"), t("se.density.d"), seg("density", t("se.density"), [["compact", t("se.d.compact")], ["comfortable", t("se.d.comfortable")], ["spacious", t("se.d.spacious")]], p.density), applied()) +
            row(t("se.text"), t("se.text.d"), seg("textScale", t("se.text"), [["100", "100%"], ["110", "110%"], ["125", "125%"]], String(p.textScale)), applied())) +
          group(t("se.g.motion"), row(t("set.motion"), t("se.motion.d"), seg("motion", t("set.motion"), [["system", t("set.system")], ["full", t("set.full")], ["reduced", t("set.reduced")]], s.motion), applied()) +
            row(t("se.effects"), t("se.effects.d"), sw("perf.effects", p.perf.effects, t("se.effects")), applied()) + row(t("se.glass"), t("se.glass.d"), sw("glass", p.glass, t("se.glass")), applied()));
      }
      case "dock": {
        const d = s.dock; const hide = p.dockAlwaysHide ? "always" : d.autoHideInFocus ? "focus" : "never";
        return h + group(t("se.g.dockLayout"), row(t("set.dock"), t("se.dockPos.d"), seg("dockPos", t("set.dock"), [["bottom", t("set.bottom")], ["left", t("set.left")]], d.position), applied()) +
            row(t("se.iconSize"), "", seg("iconSize", t("se.iconSize"), [["normal", t("se.normal")], ["compact", t("set.compact")]], d.compact ? "compact" : "normal"), applied()) +
            row(t("se.autoHide"), t("se.autoHide.d"), seg("dockHide", t("se.autoHide"), [["never", t("se.never")], ["focus", t("se.inFocus")], ["always", t("se.always")]], hide), applied()) +
            row(t("se.tips"), t("se.tips.d"), seg("dockTips", t("se.tips"), [["on", t("se.on")], ["delay", t("se.delayed")], ["off", t("se.off")]], p.dockTips), applied())) +
          group(t("se.g.dockMods"), `<p class="se-note">${esc(t("se.dockMods.d"))}</p><ul class="se-mods" role="list">${d.order.filter((id) => MODS.includes(id)).map((id, i, arr) => `<li><svg class="i" aria-hidden="true"><use href="#i-${esc(ICONS[id])}"/></svg><span>${esc(t(id === "command" ? "nav.command" : id === "island" ? "nav.island" : `nav.${id}`))}</span>
            <button type="button" class="btn btn--ghost btn--sm btn--icon" data-up="${esc(id)}" aria-label="${esc(t("dock.moveUp"))}: ${esc(t(`nav.${id}`))}" ${i === 0 ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-chev-left" transform="rotate(90 10 10)"/></svg></button>
            <button type="button" class="btn btn--ghost btn--sm btn--icon" data-down="${esc(id)}" aria-label="${esc(t("dock.moveDown"))}: ${esc(t(`nav.${id}`))}" ${i === arr.length - 1 ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-chev-right" transform="rotate(90 10 10)"/></svg></button>
            ${sw(`pin.${id}`, d.pinned.includes(id), `${t("dock.pin")}: ${t(`nav.${id}`)}`)}</li>`).join("")}</ul>`);
      }
      // Phase 16: S Voice (native only; nothing loads until the user turns voice on)
      case "voice": return h + (isNative ? `<div id="voi-set" aria-busy="true"></div>` : `<p class="se-note">${esc(t("nat.desktopOnly"))}</p>`);
      // Phase 17: Remote Access (native only; off by default, loopback listener only while on)
      case "modules": return h + (isNative ? `<div id="mod-set" aria-busy="true"></div>` : `<p class="se-note">${esc(t("nat.desktopOnly"))}</p>`);
      case "backup": return h + (isNative ? group(t("nav.backup"), (["create", "library", "restore", "schedule", "settings"] as const).map((v) => row(t(`bkc.se.${v}`), t(`bkc.se.${v}D`), elsewhere(`#/backup/${v}`, t("bkc.se.open")))).join("")) : `<p class="se-note">${esc(t("nat.desktopOnly"))}</p>`);
      case "remote": return h + (isNative ? `<div id="rmt-set" aria-busy="true"></div>` : `<p class="se-note">${esc(t("nat.desktopOnly"))}</p>`);
      case "island": {
        // Phase 13: in the desktop app this section is the real Desktop Integration panel (settings-desktop.ts)
        if (isNative) return h + `<div id="dk-desk" aria-busy="true"></div>`;
        const i = p.island;
        return h + `<div class="se-isl" aria-label="${esc(t("se.islPreview"))}" role="img"><div class="se-islp se-islp--${esc(i.size)}"><span class="se-islp__k">${esc(t("se.isl.idle"))}</span><i class="se-cap se-cap--idle"></i></div><div class="se-islp se-islp--${esc(i.size)}"><span class="se-islp__k">${esc(t("se.isl.compact"))}</span><i class="se-cap se-cap--compact"><b></b><em>24:12</em></i></div><div class="se-islp se-islp--${esc(i.size)}"><span class="se-islp__k">${esc(t("se.isl.expanded"))}</span><i class="se-cap se-cap--expanded"><b></b><em>24:12</em><u></u><u></u></i></div></div>` +
          group(t("se.g.islBasic"), row(t("se.isl.enabled"), t("se.isl.enabled.d"), sw("island.enabled", i.enabled, t("se.isl.enabled")), applied()) +
            row(t("se.isl.pos"), t("se.isl.pos.d"), `<span class="se-fixed">${esc(t("se.isl.topCenter"))}</span>`) +
            row(t("se.isl.expand"), t("se.isl.expand.d"), seg("islExpand", t("se.isl.expand"), [["click", t("se.click")], ["hover", t("se.hover")]], i.expand), applied()) +
            row(t("se.isl.size"), "", seg("islSize", t("se.isl.size"), [["s", t("se.small")], ["m", t("se.medium")], ["l", t("se.large")]], i.size), applied())) +
          group(t("se.g.islContent"), row(t("se.isl.ai"), "", sw("island.ai", i.ai, t("se.isl.ai")), applied()) + row(t("se.isl.focus"), t("se.isl.focus.d"), sw("island.focus", i.focus, t("se.isl.focus")), applied()) +
            row(t("se.isl.system"), "", sw("island.system", i.system, t("se.isl.system")), applied()) + row(t("se.isl.auto"), "", sw("island.automations", i.automations, t("se.isl.auto")), applied()) +
            row(t("se.isl.media"), t("se.isl.media.d"), sw("island.media", i.media, t("se.isl.media")), future("13"))) +
          group(t("se.g.islNative"), row(t("se.isl.fullscreen"), t("se.isl.fullscreen.d"), sw("island.hideFullscreen", i.hideFullscreen, t("se.isl.fullscreen")), future("13")) +
            row(t("se.isl.monitor"), t("se.isl.monitor.d"), sel("islMonitor", t("se.isl.monitor"), [["primary", t("se.mon.primary")], ["active", t("se.mon.active")], ["cursor", t("se.mon.cursor")]], i.monitor), future("13")) +
            row(t("se.autostart"), t("se.autostart.d"), sw("island.startup2", i.startup, t("se.autostart")), future("13")), t("se.islNativeNote"));
      }
      case "keyboard": {
        const go = p.keys.go; const dup = conflicts(go);
        return h + group(t("se.g.cmdKey"), row(t("se.cmdKey"), t("se.cmdKey.d"), seg("cmdKey", t("se.cmdKey"), [["Ctrl+K", "Ctrl K"], ["Ctrl+Space", "Ctrl Space"], ["Alt+Space", "Alt Space"]], p.keys.command), applied()) +
            (isNative ? row(t("se.globalKey"), t("se.globalKey.d"), `<a class="btn btn--sm" href="#/settings/island">${esc(t("se.s.island"))}</a>`) : row(t("se.globalKey"), t("se.globalKey.d"), `<kbd>Win</kbd><kbd>Alt</kbd><kbd>S</kbd>`, future("13")))) +
          group(t("se.g.goKeys"), `<p class="se-note">${esc(t("se.goKeys.d"))}</p>${dup.size ? `<p class="se-conflict" role="alert"><svg class="i" aria-hidden="true"><use href="#i-warning"/></svg>${esc(t("se.conflict", { k: [...dup].map((x) => `G ${x.toUpperCase()}`).join(", ") }))}</p>` : ""}
            <table class="dtable se-keys"><caption class="sr-only">${esc(t("se.g.goKeys"))}</caption><thead><tr><th>${esc(t("se.col.module"))}</th><th>${esc(t("se.col.key"))}</th><th>${esc(t("se.col.state"))}</th></tr></thead><tbody>
            ${Object.keys(GO_DEFAULT).map((id) => `<tr ${dup.has(go[id]) ? 'class="is-conflict"' : ""}><td><svg class="i" aria-hidden="true"><use href="#i-${esc(ICONS[id])}"/></svg> ${esc(t(`nav.${id}`))}</td><td><span class="se-chord"><kbd>G</kbd><input class="se-key" data-key="${esc(id)}" value="${esc(go[id].toUpperCase())}" maxlength="1" aria-label="${esc(t("se.keyFor", { m: t(`nav.${id}`) }))}" ${dup.has(go[id]) ? 'aria-invalid="true"' : ""}></span></td><td>${dup.has(go[id]) ? `<span class="au-bad">${esc(t("se.conflictShort"))}</span>` : go[id] !== GO_DEFAULT[id] ? esc(t("se.changed")) : `<span class="muted">${esc(t("se.default"))}</span>`}</td></tr>`).join("")}</tbody></table>
            <div class="se-acts"><button type="button" class="btn btn--sm" data-resetkeys>${esc(t("se.resetKeys"))}</button></div>`);
      }
      case "performance": {
        const pf = p.perf;
        return h + group(t("se.g.profile"), row(t("se.profile"), t("se.profile.d"), seg("profile", t("se.profile"), [["low", t("se.p.low")], ["standard", t("se.p.standard")], ["high", t("se.p.high")], ...(pf.profile === "custom" ? [["custom", t("se.p.custom")] as [string, string]] : [])], pf.profile), applied())) +
          group(t("se.g.3d"), row(t("se.quality"), t("se.quality.d"), seg("quality", t("se.quality"), [["low", t("se.q.low")], ["medium", t("se.q.medium")], ["high", t("se.q.high")]], pf.quality), applied()) +
            row(t("se.scale"), t("se.scale.d", { dpr: String(Math.round((window.devicePixelRatio || 1) * 100) / 100) }), seg("renderScale", t("se.scale"), [["1", "1×"], ["1.25", "1,25×"], ["1.5", "1,5×"], ["1.75", "1,75×"], ["2", "2×"]], String(pf.renderScale)), applied()) +
            row(t("se.effects"), t("se.effects.d"), sw("perf.effects", pf.effects, t("se.effects")), applied()), t("se.3dNote")) +
          group(t("se.g.bg"), isNative ? row(t("se.bg"), t("se.bg.d"), `<span>${esc(t("se.bg.pause"))}</span>`, applied()) : row(t("se.bg"), t("se.bg.d"), seg("background", t("se.bg"), [["pause", t("se.bg.pause")], ["reduce", t("se.bg.reduce")]], pf.background), pf.background === "pause" ? applied() : future("02")), t("se.perfNote"));
      }
      case "system": {
        // Phase 03: every switch here changes native behaviour immediately (Rust re-validates and reconfigures the sampler)
        if (!isNative) return h + `<p class="se-lede">${esc(t("nat.desktopOnly"))}</p>`;
        const y = p.system; const th = (id: string, label: string, cur: number) => seg(id, label, [["80", "%80"], ["90", "%90"], ["95", "%95"]], String(cur));
        return h + group(t("set.g.system"), row(t("set.sys.enabled"), t("set.sys.enabled.d"), sw("sys.enabled", y.enabled, t("set.sys.enabled")), applied()) +
            row(t("set.sys.profile"), "", seg("sysProfile", t("set.sys.profile"), [["balanced", t("set.sys.p.balanced")], ["economy", t("set.sys.p.economy")], ["detailed", t("set.sys.p.detailed")]], y.profile), applied()) +
            row(t("set.sys.background"), t("set.sys.background.d"), sw("sys.background", y.background, t("set.sys.background")), applied())) +
          group(t("sys.hist.title"), row(t("set.sys.history"), t("set.sys.history.d"), sw("sys.history", y.history, t("set.sys.history")), applied()) +
            row(t("set.sys.days"), "", seg("sysDays", t("set.sys.days"), [["1", t("set.sys.days.v", { n: 1 })], ["7", t("set.sys.days.v", { n: 7 })], ["30", t("set.sys.days.v", { n: 30 })]], String(y.historyDays)), applied()) +
            `<p class="se-note" id="sys-hstats" role="status">…</p><div class="se-acts"><button type="button" class="btn btn--sm btn--danger" data-sysclear>${esc(t("set.sys.clear"))}</button></div>`) +
          group(t("set.sys.alerts"), row(t("set.sys.alerts"), "", sw("sys.alerts", y.alerts.enabled, t("set.sys.alerts")), applied()) +
            row(t("set.sys.th.cpu"), "", th("sysCpu", t("set.sys.th.cpu"), y.alerts.cpuPct), applied()) + row(t("set.sys.th.ram"), "", th("sysRam", t("set.sys.th.ram"), y.alerts.ramPct), applied()) +
            row(t("set.sys.th.disk"), "", th("sysDisk", t("set.sys.th.disk"), y.alerts.diskPct), applied())) +
          group(t("sl.set.title"), `<p class="se-note">${esc(t("sl.set.d"))}</p><div id="sys-storage" aria-busy="true"></div><div class="se-acts"><a class="btn btn--sm" href="#/storage">${esc(t("nav.storage"))}</a><button type="button" class="btn btn--sm btn--danger" data-stclear>${esc(t("sl.set.clear"))}</button></div>`) +
          group(t("kl.set.title"), `<p class="se-note">${esc(t("kl.set.sub"))}</p><div id="sys-knowledge" aria-busy="true"></div><div class="se-acts"><a class="btn btn--sm" href="#/knowledge/sources">${esc(t("nav.knowledge"))}</a></div>`) +
          group(t("perm.title"), `<p class="se-note">${esc(t("perm.d"))}</p><div id="sys-perm" aria-busy="true"></div>`) +
          group(t("perm.audit"), `<p class="se-note">${esc(t("perm.audit.d"))}</p><div id="sys-audit" aria-busy="true"></div>`);
      }
      case "privacy": {
        const pr = p.privacy; const keys = storedKeys();
        return h + (isNative
          ? group(t("se.g.files"), row(t("nav.knowledge"), t("uni.pv.knowledge.c"), elsewhere("#/knowledge/sources", t("nav.knowledge"))) + row(t("nav.projects"), "", elsewhere("#/projects", t("nav.projects"))))
          : group(t("se.g.files"), `<ul class="se-roots" role="list"><li><code>C:/Proje</code><span>${esc(t("se.root.rw"))}</span></li><li><code>%USERPROFILE%/Downloads</code><span>${esc(t("se.root.ro"))}</span></li></ul>`, t("se.filesNote"))) +
          group(t("se.g.activity"), (isNative ? `<div id="act-priv" aria-busy="true"></div>` : row(t("se.activity"), t("se.activity.d"), seg("activity", t("se.activity"), [["off", t("se.off")], ["projects", t("se.act.projects")], ["apps", t("se.act.apps")]], pr.activity), future("10"))) +
            (isNative
              ? row(t("se.aiShare"), t("uni.se.aiShareNative"), elsewhere("#/assistant", t("uni.se.assistant"))) +
                row(t("se.telemetry"), t("uni.se.telemetryNone"), `<span class="se-fixed">${esc(t("se.off"))}</span>`) +
                row(t("uni.se.privacyCenter"), t("uni.se.privacyCenter.d"), elsewhere("#/center/privacy", t("uni.se.privacyCenter")))
              : row(t("se.aiShare"), t("se.aiShare.d"), seg("aiShare", t("se.aiShare"), [["never", t("se.never")], ["ask", t("se.ask")]], pr.aiShare), future("09")) +
                row(t("se.telemetry"), t("se.telemetry.d"), sw("privacy.telemetry", pr.telemetry, t("se.telemetry")), future("—")))) +
          group(t("se.g.safety"), row(t("se.confirmRisky"), t("se.confirmRisky.d"), sw("confirmRisky", true, t("se.confirmRisky"), true), `<span class="se-fixed">${esc(t("se.locked"))}</span>`) +
            row(t("se.logs"), t("se.logs.d"), sw("privacy.logs", pr.logs, t("se.logs")), applied()) + logsPreview(pr.logs)) +
          group(t("se.g.local"), `<p class="se-note">${esc(t("se.local.d"))}</p><table class="dtable"><thead><tr><th>${esc(t("se.col.key"))}</th><th>${esc(t("se.col.what"))}</th><th class="num">${esc(t("se.col.size"))}</th></tr></thead><tbody>${keys.map(([k, n]) => `<tr><td><code>${esc(k)}</code></td><td>${esc(t(`se.key.${k}`))}</td><td class="num">${n.toLocaleString()} B</td></tr>`).join("") || `<tr><td colspan="3" class="muted">${esc(t("se.local.none"))}</td></tr>`}</tbody></table>
            <div class="se-acts"><button type="button" class="btn btn--sm btn--danger" data-wipe>${esc(t("se.wipe"))}</button></div>`, t("se.localNote")) + dbGroup();
      }
      // Phase 12 reality audit: the desktop app shows no static provider list — real states live in AI Center and the Assistant
      case "providers": if (isNative) return h + `<p class="se-lede">${esc(t("se.prov.native"))}</p><div class="se-acts"><a class="btn btn--sm" href="#/ai/providers">${esc(t("se.prov.toAi"))}</a><a class="btn btn--sm" href="#/assistant">${esc(t("se.prov.toAsst"))}</a></div>`;
        return h + `<p class="se-lede">${esc(t("se.prov.d"))}</p><ul class="se-provs" role="list">${PROVIDERS.map(([id, name]) => `<li class="se-prov"><b>${esc(name)}</b><span class="se-pstate se-pstate--${id === "local" ? "unavailable" : "nc"}"><svg class="i" aria-hidden="true"><use href="#i-${id === "local" ? "unknown" : "permission"}"/></svg>${esc(t(id === "local" ? "se.prov.unavailable" : "se.prov.nc"))}</span><span class="muted">${esc(t(id === "local" ? "se.prov.local.d" : "se.prov.nc.d"))}</span><button type="button" class="btn btn--sm" disabled aria-describedby="se-prov-why">${esc(t("se.prov.connect"))}</button></li>`).join("")}</ul><p class="se-note" id="se-prov-why">${esc(t("se.prov.why"))}</p>`;
      case "about": return h + `<div class="se-about">${logoSvg("se-logo")}<div><p class="se-about__n">S</p><p class="muted">${esc(t("se.about.tag"))}</p></div></div>` +
        group(t("se.g.build"), `<dl class="tl-dl"><dt>${esc(t("se.version"))}</dt><dd><code>${esc(BUILD.version)}</code></dd><dt>${esc(t("se.mode"))}</dt><dd><code>${esc(BUILD.mode)}</code></dd><dt>${esc(t("se.schema"))}</dt><dd>prefs schema 2</dd>${runtime.info ? `<dt>Build</dt><dd><code>${esc(runtime.info.build)}</code> · Tauri ${esc(runtime.info.tauriVersion)}${runtime.info.webviewVersion ? ` · WebView2 ${esc(runtime.info.webviewVersion)}` : ""}</dd>` : ""}</dl>`) + sourcesGroup() +
        group(t("se.g.tech"), `<table class="dtable"><thead><tr><th>${esc(t("se.col.tech"))}</th><th>${esc(t("se.col.use"))}</th><th>${esc(t("se.col.license"))}</th></tr></thead><tbody>${[["TypeScript 6", "se.use.lang", "Apache-2.0"], ["Vite 8", "se.use.build", "MIT"], ["three.js 0.187", "se.use.3d", "MIT"], ["Inter", "se.use.font", "OFL-1.1"], ["Space Grotesk", "se.use.font", "OFL-1.1"], ["JetBrains Mono", "se.use.font", "OFL-1.1"], ["Tauri 2", "se.use.native", "MIT / Apache-2.0"], ["Rust", "se.use.native", "MIT / Apache-2.0"], ["SQLite (rusqlite)", "se.use.native", "Public domain / MIT"]].map(([a, b, c]) => `<tr><td>${esc(a)}</td><td>${esc(t(b))}</td><td><code>${esc(c)}</code></td></tr>`).join("")}</tbody></table>`) +
        group(t("se.g.localFirst"), `<p class="se-lede">${esc(t("se.localFirst"))}</p>`);
    }
  }
  function conflicts(go: Record<string, string>) { const seen = new Map<string, number>(); Object.values(go).forEach((k) => seen.set(k, (seen.get(k) ?? 0) + 1)); const out = new Set([...seen].filter(([, n]) => n > 1).map(([k]) => k)); if (Object.values(go).includes("g")) out.add("g"); return out; }
  const storedKeys = (): [string, number][] => kv.entries();
  function dbGroup(): string {
    const c = runtime.caps; if (!c) return "";
    const pz = c.persistence;
    const body = pz.state === "available" ? `<dl class="tl-dl"><dt>${esc(t("nat.db"))}</dt><dd><code>${esc(pz.value.location)}</code></dd><dt>${esc(t("nat.db.schema"))}</dt><dd><code>SQLite v${pz.value.schemaVersion} · prefs schema 2</code></dd></dl>`
      : `<p class="se-status se-status--warn" role="status"><svg class="i" aria-hidden="true"><use href="#i-warning"/></svg>${esc(t("nat.db.off"))}</p>`;
    return group(t("nat.g.storage"), body);
  }
  function sourcesGroup(): string {
    const c = runtime.caps; if (!c) return "";
    return group(t("nat.g.sources"), `<p class="se-note">${esc(t("nat.sources.d"))}</p><table class="dtable"><thead><tr><th>${esc(t("nat.col.source"))}</th><th>${esc(t("nat.col.mode"))}</th></tr></thead><tbody>${c.providers.map((p) => `<tr><td>${esc(t(`nat.src.${p.id}`))}</td><td>${p.mode === "native" ? `<span class="se-live">${esc(t("nat.mode.native"))}</span>` : `<span class="proto-chip">${esc(t(`nat.mode.${p.mode}`))}</span>`}</td></tr>`).join("")}</tbody></table>`);
  }
  function logsPreview(on: boolean) {
    if (!on) return `<p class="se-note">${esc(t("se.logsOff"))}</p>`;
    const ev = live.events().slice(-5).reverse();
    return `<div class="se-preview"><p class="overline">${esc(t("se.logsPreview"))}</p>${ev.length ? `<ol>${ev.map((e) => `<li><span class="num">${new Date(e.start).toLocaleTimeString(lang() === "tr" ? "tr-TR" : "en-GB", { hour: "2-digit", minute: "2-digit" })}</span> ${esc(e.title[lang()])}</li>`).join("")}</ol>` : `<p class="muted">${esc(t("se.logsEmpty"))}</p>`}</div>`;
  }

  function refresh(focusSel?: string) { const m = $("#se-main", view); if (!m) return; m.innerHTML = section(); if (focusSel) ($(focusSel, view) as HTMLElement | null)?.focus(); void fillSystem(); }
  // Settings › System: data from the native engine (sources, audit, history size). Rendered after the static rows.
  let fillToken = 0;
  async function fillSystem() {
    if (sec === "island" && isNative) { const el = $("#dk-desk", view); if (el) void import("./settings-desktop").then((m) => m.fillDesktop(el)); return; }
    if (sec === "voice" && moduleOff("voice")) { const el = $("#voi-set", view); if (el) { el.removeAttribute("aria-busy"); el.innerHTML = `<p class="se-note">${esc(t("bkc.off.d", { m: t("se.s.voice") }))}</p><a class="btn btn--sm" href="#/settings/modules">${esc(t("bkc.off.b"))}</a>`; } return; }
    if (sec === "voice" && isNative) { const el = $("#voi-set", view); if (el) void import("./settings-voice").then((m) => m.fillVoice(el)); return; }
    if (sec === "modules" && isNative) { const el = $("#mod-set", view); if (el) void import("./settings-modules").then((m) => m.fillModules(el)); return; }
    if (sec === "remote" && isNative) { const el = $("#rmt-set", view); if (el) void import("./settings-remote").then((m) => m.fillRemote(el)); return; }
    if (sec === "privacy" && isNative) { const el = $("#act-priv", view); if (el) void import("./settings-activity").then((m) => m.fillActivity(el)); return; }
    if (sec !== "system" || !isNative) return;
    const my = ++fillToken; const l = lang();
    try {
      const [src, audit, st] = await Promise.all([tel.sources(), tel.auditLog(20), tel.historyStats()]);
      if (my !== fillToken) return;
      const hs = $("#sys-hstats", view); if (hs) hs.textContent = st.rows ? t("set.sys.stats", { rows: Math.round(st.rows ?? 0), oldest: st.oldest ? new Date(st.oldest).toLocaleDateString(l === "tr" ? "tr-TR" : "en-GB") : "—", max: fmtBytes(st.estMaxBytes ?? 0, l as "tr" | "en") }) : t("set.sys.statsNone");
      const swId: Record<string, string> = { hardware: "sys.enabled", gpuVendor: "src.gpuVendor", processes: "src.processes", services: "src.services", ports: "src.ports", docker: "src.docker", wsl: "src.wsl", history: "sys.history" };
      const pm = $("#sys-perm", view); if (pm) { pm.removeAttribute("aria-busy"); pm.innerHTML = `<table class="dtable se-perm"><thead><tr><th>${esc(t("nat.col.source"))}</th><th>${esc(t("perm.mech"))}</th><th>${esc(t("nat.col.mode"))}</th></tr></thead><tbody>${src.map((x) => `<tr data-src="${esc(x.id)}"><td><b>${esc(t(x.whatKey))}</b><small class="muted">${esc(t(x.whyKey))}</small></td><td><small class="mono">${esc(x.mechanisms.join(" · "))}</small></td><td><span class="tag">${esc(t(`perm.access.${x.access}`))}</span> ${x.id === "hardware" || x.id === "history" ? `<span class="muted">${esc(t(x.enabled ? "perm.on" : "perm.off"))}</span>` : sw(swId[x.id], x.enabled, t(x.whatKey), !P().system.enabled)}</td></tr>`).join("")}</tbody></table>`; }
      const au = $("#sys-audit", view); if (au) { au.removeAttribute("aria-busy"); au.innerHTML = audit.length ? `<ol class="se-audit">${audit.map((a) => `<li><span class="num">${new Date(a.at ?? 0).toLocaleString(l === "tr" ? "tr-TR" : "en-GB")}</span> <code>${esc(a.kind)}</code> ${esc(a.subject)} <span class="muted">${esc(a.detail)}</span></li>`).join("")}</ol>` : `<p class="muted">${esc(t("perm.audit.none"))}</p>`; }
    } catch { /* engine unavailable: the static rows still say what each switch does */ }
    // Phase 06 storage: granted roots, S's storage history size and the cleanup capability (dry run)
    try {
      const o = await commands.storageGetOverview(); if (my !== fillToken) return;
      const el = $("#sys-storage", view); if (!el) return; el.removeAttribute("aria-busy");
      el.innerHTML = `<ul class="se-roots" role="list">${o.roots.length ? o.roots.map((r) => `<li><code>${esc(r.path)}</code><span>${esc(t(`sl.rk.${r.kind}`))} · ${esc(t("sl.set.readOnly"))}</span></li>`).join("") : `<li><span>${esc(t("sl.set.noRoots"))}</span></li>`}</ul>
        <p class="se-note" role="status">${esc(t("sl.set.stats", { scans: o.historyScans, samples: o.historySamples, per: o.limits.scansPerRoot, days: o.limits.volumeHistoryDays }))}</p>
        <p class="se-note"><b>${esc(t("sl.clean.mode"))}</b> ${esc(t(o.cleanup.reason))}</p>`;
    } catch { const el = $("#sys-storage", view); if (el) { el.removeAttribute("aria-busy"); el.textContent = t("errors.storage.noDatabase"); } }
    // Phase 08 knowledge: granted content sources (managed — and revoked — on the Knowledge screen) and index size
    try {
      const k = await commands.knowledgeGetOverview(); if (my !== fillToken) return;
      const el = $("#sys-knowledge", view); if (!el) return; el.removeAttribute("aria-busy");
      el.innerHTML = `<ul class="se-roots" role="list">${k.sources.length ? k.sources.map((x) => `<li><code>${esc(x.location)}</code><span>${esc(x.label)} · ${esc(String(x.indexed))}/${esc(String(x.docs))}</span></li>`).join("") : `<li><span>${esc(t("kl.set.none"))}</span></li>`}</ul>
        <p class="se-note" role="status">${esc(t("kl.set.index", { size: `${((k.indexBytes ?? 0) / 1048576).toLocaleString(l === "tr" ? "tr-TR" : "en-GB", { maximumFractionDigits: 1 })} MB` }))}</p>`;
    } catch (e) { const el = $("#sys-knowledge", view); if (el) { el.removeAttribute("aria-busy"); el.textContent = t((e as { messageKey?: string })?.messageKey?.startsWith("errors.knowledge.") ? (e as { messageKey: string }).messageKey : "errors.knowledge.db"); } }
  }
  const applySeg = (id: string, v: string) => {
    const p = P(), s = S(); const d = s.dock;
    const perfPreset: Record<string, Partial<Prefs["perf"]>> = { low: { quality: "low", renderScale: 1, effects: false }, standard: { quality: "medium", renderScale: 1.75, effects: true }, high: { quality: "high", renderScale: 2, effects: true } };
    switch (id) {
      case "lang": store.set({ lang: v as State["lang"] }); break; case "theme": store.set({ theme: v as State["theme"] }); break; case "motion": store.set({ motion: v as State["motion"] }); break;
      case "clock": set({ clock: v as Prefs["clock"] }); break; case "dateFmt": set({ dateFmt: v as Prefs["dateFmt"] }); break;
      case "accent": set({ accent: v as Prefs["accent"] }); break; case "density": set({ density: v as Prefs["density"] }); break; case "textScale": set({ textScale: +v as Prefs["textScale"] }); break;
      case "dockPos": store.set({ dock: { ...d, position: v as "bottom" | "left" } }); break; case "iconSize": store.set({ dock: { ...d, compact: v === "compact" } }); break;
      case "dockHide": store.set({ dock: { ...d, autoHideInFocus: v !== "never" }, prefs: { ...p, dockAlwaysHide: v === "always" } }); break;
      case "dockTips": set({ dockTips: v as Prefs["dockTips"] }); break;
      case "islExpand": set({ island: { ...p.island, expand: v as "click" | "hover" } }); break; case "islSize": set({ island: { ...p.island, size: v as "s" | "m" | "l" } }); break;
      case "cmdKey": set({ keys: { ...p.keys, command: v as Prefs["keys"]["command"] } }); break;
      case "profile": set({ perf: { ...p.perf, profile: v as Prefs["perf"]["profile"], ...perfPreset[v] } }); break;
      case "quality": set({ perf: { ...p.perf, profile: "custom", quality: v as Prefs["perf"]["quality"] } }); break;
      case "renderScale": set({ perf: { ...p.perf, profile: "custom", renderScale: +v as Prefs["perf"]["renderScale"] } }); break;
      case "background": set({ perf: { ...p.perf, background: v as Prefs["perf"]["background"] } }); break;
      case "sysProfile": set({ system: { ...p.system, profile: v as Prefs["system"]["profile"] } }); break;
      case "sysDays": set({ system: { ...p.system, historyDays: +v as Prefs["system"]["historyDays"] } }); break;
      case "sysCpu": set({ system: { ...p.system, alerts: { ...p.system.alerts, cpuPct: +v } } }); break;
      case "sysRam": set({ system: { ...p.system, alerts: { ...p.system.alerts, ramPct: +v } } }); break;
      case "sysDisk": set({ system: { ...p.system, alerts: { ...p.system.alerts, diskPct: +v } } }); break;
      case "activity": set({ privacy: { ...p.privacy, activity: v as Prefs["privacy"]["activity"] } }); break; case "aiShare": set({ privacy: { ...p.privacy, aiShare: v as Prefs["privacy"]["aiShare"] } }); break;
    }
  };
  const applySwitch = (id: string, on: boolean) => {
    const p = P(); const [a, b] = id.split(".");
    if (a === "pin") { const d = S().dock; const pinned = on ? [...new Set([...d.pinned, b])] : d.pinned.filter((x) => x !== b); if (!pinned.length) { toast(t("se.lastPin")); return refresh(`[data-sw="${CSS.escape(String(id))}"]`); } store.set({ dock: { ...d, pinned } }); return; }
    if (a === "glass") return set({ glass: on });
    if (a === "notify") return set({ notify: { ...p.notify, [b]: on } });
    if (a === "island") return set({ island: { ...p.island, [b === "startup2" ? "startup" : b]: on } });
    if (a === "perf") return set({ perf: { ...p.perf, profile: "custom", effects: on } });
    if (a === "privacy") return set({ privacy: { ...p.privacy, [b]: on } });
    if (a === "sys") { const y = p.system; if (b === "alerts") return set({ system: { ...y, alerts: { ...y.alerts, enabled: on } } }); return set({ system: { ...y, [b]: on } }); }
    if (a === "src") return set({ system: { ...p.system, sources: { ...p.system.sources, [b]: on } } });
  };

  const onClick = async (e: Event) => {
    const b = (e.target as Element).closest("[data-seg] button,[data-up],[data-down],[data-resetall],[data-resetkeys],[data-wipe],[data-sysclear],[data-stclear]") as HTMLElement | null; if (!b) return;
    if (b.hasAttribute("data-stclear")) { const ok = await confirmDialog({ title: t("sl.set.clearTitle"), body: `<p>${esc(t("sl.set.clearBody"))}</p>`, confirm: t("sl.set.clear"), danger: true }); if (!ok) return; try { const n = await commands.storageClearHistory(); toast(t("sl.set.cleared", { n })); } catch { toast(t("errors.storage.db")); } void fillSystem(); return; }
    if (b.hasAttribute("data-sysclear")) { const ok = await confirmDialog({ title: t("set.sys.clearTitle"), body: `<p>${esc(t("set.sys.clearBody"))}</p>`, confirm: t("set.sys.clear"), danger: true }); if (!ok) return; const n = await tel.clearHistory().catch(() => 0); toast(t("set.sys.cleared", { n })); void fillSystem(); return; }
    const segEl = b.closest("[data-seg]") as HTMLElement | null;
    if (segEl) { const id = segEl.dataset.seg!; applySeg(id, b.dataset.v!); refresh(`[data-seg="${CSS.escape(String(id))}"] [data-v="${b.dataset.v}"]`); return; }
    if (b.dataset.up || b.dataset.down) { const id = (b.dataset.up || b.dataset.down)!; const d = S().dock; const order = [...d.order]; const i = order.indexOf(id); const j = i + (b.dataset.up ? -1 : 1); if (j >= 0 && j < order.length) { [order[i], order[j]] = [order[j], order[i]]; store.set({ dock: { ...d, order } }); } refresh(`[data-${b.dataset.up ? "up" : "down"}="${CSS.escape(String(id))}"]`); return; }
    if (b.hasAttribute("data-resetkeys")) { set({ keys: { ...DEFAULT_PREFS.keys, go: { ...GO_DEFAULT } } }); refresh("[data-resetkeys]"); toast(t("se.keysReset")); return; }
    if (b.hasAttribute("data-resetall")) { const ok = await confirmDialog({ title: t("se.resetAll"), body: `<p>${esc(t("se.resetAll.d"))}</p>`, confirm: t("se.resetConfirm") }); if (!ok) return; const def = store.defaults(); store.set({ prefs: def.prefs, theme: def.theme, motion: def.motion, dock: def.dock }); shell(); toast(t("se.resetDone")); return; }
    if (b.hasAttribute("data-wipe")) { const ok = await confirmDialog({ title: t("se.wipe"), body: `<p>${esc(t("se.wipe.d"))}</p>`, confirm: t("se.wipeConfirm"), danger: true }); if (!ok) return; storedKeys().forEach(([k]) => kv.remove(k)); store.reset(); toast(t("se.wiped")); router.go("#/settings/privacy", { replace: true }); shell(); }
  };
  const onChange = (e: Event) => {
    const tg = e.target as HTMLInputElement | HTMLSelectElement;
    if (tg.dataset.sw) { applySwitch(tg.dataset.sw, (tg as HTMLInputElement).checked); refresh(`[data-sw="${tg.dataset.sw}"]`); return; }
    if (tg.dataset.sel === "startScreen") set({ startScreen: tg.value as Prefs["startScreen"] });
    else if (tg.dataset.sel === "closeAction") set({ app: { closeAction: tg.value as Prefs["app"]["closeAction"] } });
    else if (tg.dataset.sel === "islMonitor") set({ island: { ...P().island, monitor: tg.value as Prefs["island"]["monitor"] } });
    if (tg.dataset.sel) refresh(`#${tg.id}`);
  };
  const onInput = (e: Event) => {
    const tg = e.target as HTMLInputElement; if (!tg.dataset.key) return;
    const v = tg.value.toLowerCase().slice(-1); if (!/^[a-z0-9,.]$/.test(v)) { tg.value = P().keys.go[tg.dataset.key].toUpperCase(); toast(t("se.keyInvalid")); return; }
    set({ keys: { ...P().keys, go: { ...P().keys.go, [tg.dataset.key]: v } } }); refresh(`[data-key="${tg.dataset.key}"]`);
    const n = $(`[data-key="${tg.dataset.key}"]`, view) as HTMLInputElement | null; n?.select();
  };
  const onKey = (e: KeyboardEvent) => {
    const g = (e.target as Element).closest("[data-seg]") as HTMLElement | null;
    if (g && (e.key === "ArrowRight" || e.key === "ArrowLeft")) { e.preventDefault(); const bs = $$<HTMLButtonElement>("button", g); const i = bs.indexOf(e.target as HTMLButtonElement); bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length].click(); }
    if ((e.target as HTMLElement).dataset.key && e.key.length === 1) (e.target as HTMLInputElement).value = "";
  };
  view.addEventListener("click", onClick); view.addEventListener("change", onChange); view.addEventListener("input", onInput); view.addEventListener("keydown", onKey);
  const off = store.subscribe((_s, ch) => { if (ch.includes("lang")) shell(); });
  shell(); void fillSystem();
  return {
    update(r: Route) { const n = (SECTIONS as readonly string[]).includes(r.params.view) ? (r.params.view as Section) : "general"; if (n !== sec) { sec = n; shell(); void fillSystem(); ($(`.se-navitem[aria-current="page"]`, view) as HTMLElement | null)?.focus(); } },
    destroy() { view.removeEventListener("click", onClick); view.removeEventListener("change", onChange); view.removeEventListener("input", onInput); view.removeEventListener("keydown", onKey); off(); },
  };
}
