// Settings › S Island (native, Phase 13). Every control here changes the real desktop integration immediately:
// the whole settings object goes to Rust (`desktop_set_settings`), which validates/clamps it, persists it, applies
// it (Island window, media/visualizer, shortcuts, Dock, HKCU Run) and answers with the resulting live status. The
// mini preview reuses the Island's own size table, so what is shown is what the Island will use.
// Two opt-ins ask first: the audio visualizer (system output loopback) and start-up with Windows.
import "../core/i18n-desk";
import "../core/i18n-vis-core";
import {
  commands, type DeskStatus_Serialize as Status, type DeskSettings_Serialize as Settings, type ActivityKind, type QuickCard,
  type ShortcutAction, type DockModule, type RegisteredApp_Serialize as App, type ProjectSummary_Serialize as Project,
} from "../ipc/bindings";
import { t } from "../core/i18n";
import { esc } from "../core/dom";
import { confirmDialog } from "../components/intel";
import { toast } from "../components/ui";

const ORDERABLE: ActivityKind[] = ["focus", "automation", "ai", "media"];
const QUICK: QuickCard[] = ["media", "volume", "brightness", "wifi", "bluetooth", "audioDevice", "screenshot", "focus", "system", "battery", "workspace", "ai", "automation", "assistant", "notifications"];
const ACTIONS: ShortcutAction[] = ["command", "assistant", "island", "main", "voice", "visionRegion", "visionOpen", "visionText", "visionAsk"];
const MODULES: DockModule[] = ["home", "projects", "workspaces", "system", "ai", "assistant", "focus", "settings", "control", "intelligence", "knowledge", "atlas", "center"];
const NOTIFY = ["focus", "automation", "approval", "ai", "system", "battery", "devices", "volumeHud", "control"] as const;
const appKey = (a: App) => (a.app.kind === "known" ? `k:${a.app.id}` : a.app.id);
const hm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const parseHm = (v: string) => { const m = /^(\d{1,2}):(\d{2})$/.exec(v); return m ? Math.min(23, +m[1]) * 60 + Math.min(59, +m[2]) : null; };
// mirrors island/main.ts compactSize/openSize and desktop_cmd::target_size
const CAP: Record<string, [number, number]> = { s: [184, 34], m: [220, 38], l: [260, 42] };

export async function fillDesktop(el: HTMLElement) {
  let st: Status;
  try { st = await commands.desktopGetStatus(); } catch { el.removeAttribute("aria-busy"); el.textContent = t("dk.err"); return; }
  let apps: App[] = []; let projects: Project[] = [];
  const loadLists = async () => {
    [apps, projects] = await Promise.all([commands.workspacesListApps().catch(() => [] as App[]), commands.projectsList().catch(() => [] as Project[])]);
    apps = apps.filter((a) => a.status === "available"); draw();
  };

  const sw = (id: string, on: boolean, label: string, dis = false) => `<input class="switch" type="checkbox" data-dk="${esc(id)}" ${on ? "checked" : ""} ${dis ? "disabled" : ""} aria-label="${esc(label)}">`;
  // same control styling as the other Settings sections (screens/settings.ts `sel`)
  const sel = (id: string, label: string, opts: [string, string][], cur: string) => `<label class="field se-sel"><span class="sr-only">${esc(label)}</span><select data-dk="${esc(id)}" aria-label="${esc(label)}">${opts.map(([v, l]) => `<option value="${esc(v)}" ${v === cur ? "selected" : ""}>${esc(l)}</option>`).join("")}</select></label>`;
  const row = (title: string, desc: string, ctl: string) => `<div class="set-group__row"><div class="se-txt"><b>${esc(title)}</b>${desc ? `<span>${esc(desc)}</span>` : ""}</div><div class="se-ctl">${ctl}</div></div>`;
  const group = (title: string, body: string, note = "") => `<section class="set-group"><h3>${esc(title)}</h3>${body}${note ? `<p class="se-note">${esc(note)}</p>` : ""}</section>`;
  const secs = (ms: number) => t("dk.sec", { n: Math.round(ms / 1000) });

  function preview(s: Settings): string {
    const [w, h] = CAP[s.island.size]; const cw = s.island.style === "wide" ? w + 96 : w;
    return `<div class="dk-prev" role="img" aria-label="${esc(t("se.islPreview"))}"><div class="dk-prev__bar"><span class="dk-prev__cap" style="width:${cw / 2}px;height:${h / 2}px;margin-top:${s.island.offsetY / 2}px;border-radius:${h / 4}px"><i></i></span></div>
      <p class="se-note">${esc(st.surface === "hidden" || st.surface === "suppressed" ? t("dk.islandHidden") : t("dk.islandMon", { m: monLabel(st.islandMonitor) }))}${st.monitorFallback ? ` · ${esc(t("dk.fallback"))}` : ""}</p></div>`;
  }
  function monLabel(key: string | null) {
    const m = st.monitors.find((x) => x.key === key); if (!m) return "—";
    return t("dk.monItem", { n: m.index + 1, w: m.width, h: m.height, s: Math.round((m.dpi / 96) * 100), p: m.primary ? t("dk.monPrimary") : "" });
  }

  function draw() {
    const s = st.settings; const i = s.island; const m = s.media; const n = s.notify; const k = s.shortcuts; const d = s.dock; const up = s.startup;
    el.removeAttribute("aria-busy");
    const order = [...i.order.filter((x) => ORDERABLE.includes(x)), ...ORDERABLE.filter((x) => !i.order.includes(x))];
    const hk = (a: ShortcutAction) => st.hotkeys.find((x) => x.action === a);
    el.innerHTML = `<p class="se-lede">${esc(t("dk.lede"))}</p>${st.persisted ? "" : `<p class="se-status se-status--warn" role="status">${esc(t("dk.notPersisted"))}</p>`}
      ${preview(s)}
      ${group(t("dk.g.island"),
        row(t("dk.enabled"), t("dk.enabled.d"), sw("island.enabled", i.enabled, t("dk.enabled")) + (i.enabled ? ` <button type="button" class="btn btn--sm" data-dkact="${st.surface === "hidden" ? "show" : "hide"}">${esc(t(st.surface === "hidden" ? "dk.show" : "dk.hide"))}</button>` : "")) +
        row(t("dk.expand"), t("dk.expand.d"), sel("island.expand", t("dk.expand"), [["click", t("dk.x.click")], ["hover", t("dk.x.hover")], ["hoverDelayed", t("dk.x.hoverDelayed")]], i.expand)) +
        row(t("dk.size"), "", sel("island.size", t("dk.size"), [["s", t("dk.s")], ["m", t("dk.m")], ["l", t("dk.l")]], i.size)) +
        row(t("dk.style"), "", sel("island.style", t("dk.style"), [["minimal", t("dk.minimal")], ["wide", t("dk.wide")]], i.style)) +
        row(t("dk.monitor"), t("dk.monitor.d"), sel("island.monitor", t("dk.monitor"), [["primary", t("dk.mon.primary")], ["active", t("dk.mon.active")], ["cursor", t("dk.mon.cursor")], ...(st.monitors.length > 1 ? [["chosen", t("dk.mon.chosen")] as [string, string]] : [])], i.monitor) +
          (i.monitor === "chosen" ? " " + sel("island.monitorKey", t("dk.mon.chosen"), st.monitors.map((x) => [x.key, monLabel(x.key)]), i.monitorKey) : "")) +
        row(t("dk.offset"), t("dk.offset.d"), `<input type="number" data-dk="island.offsetY" min="0" max="48" step="2" value="${i.offsetY}" aria-label="${esc(t("dk.offset"))}"> px`) +
        row(t("dk.top"), t("dk.top.d"), sw("island.alwaysOnTop", i.alwaysOnTop, t("dk.top"))) +
        row(t("dk.fs"), t("dk.fs.d"), sw("island.hideFullscreen", i.hideFullscreen, t("dk.fs"))) +
        row(t("dk.fsEx"), t("dk.fsEx.d"), `<input type="text" data-dk="island.fullscreenExceptions" value="${esc(i.fullscreenExceptions.join(", "))}" maxlength="600" spellcheck="false" aria-label="${esc(t("dk.fsEx"))}">`) +
        row(t("dk.motion"), "", sel("island.motion", t("dk.motion"), [["full", t("dk.mo.full")], ["reduced", t("dk.mo.reduced")], ["off", t("dk.mo.off")]], i.motion)) +
        row(t("dk.collapse"), t("dk.collapse.d"), sel("island.autoCollapseMs", t("dk.collapse"), [2000, 4000, 6000, 10000, 20000].map((x) => [String(x), secs(x)]), String(i.autoCollapseMs))) +
        row(t("dk.noticeMs"), "", sel("island.notifyMs", t("dk.noticeMs"), [2000, 4000, 6000, 10000].map((x) => [String(x), secs(x)]), String(i.notifyMs))) +
        row(t("dk.privacy"), t("dk.privacy.d"), sw("island.privacy", i.privacy, t("dk.privacy"))))}
      ${group(t("dk.g.content"),
        (["focus", "automation", "ai", "system"] as const).map((x) => row(t(`dk.c.${x}`), "", sw(`island.${x}`, i[x], t(`dk.c.${x}`)))).join("") +
        `<div class="set-group__row"><div class="se-txt"><b>${esc(t("dk.order"))}</b><span>${esc(t("dk.order.d"))}</span></div></div>
        <ol class="se-mods" role="list">${order.map((x, ix) => `<li><span>${esc(t(`dk.k.${x}`))}</span>
          <button type="button" class="btn btn--ghost btn--sm btn--icon" data-ord="${x}" data-dir="-1" aria-label="${esc(t("dk.up"))}: ${esc(t(`dk.k.${x}`))}" ${ix === 0 ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-chev-left" transform="rotate(90 10 10)"/></svg></button>
          <button type="button" class="btn btn--ghost btn--sm btn--icon" data-ord="${x}" data-dir="1" aria-label="${esc(t("dk.down"))}: ${esc(t(`dk.k.${x}`))}" ${ix === order.length - 1 ? "disabled" : ""}><svg class="i" aria-hidden="true"><use href="#i-chev-right" transform="rotate(90 10 10)"/></svg></button></li>`).join("")}</ol>`)}
      ${group(t("dk.g.quick"), `<ul class="se-mods" role="list">${QUICK.map((q) => `<li><span>${esc(t(`dk.q.${q}`))}</span>${sw(`quick.${q}`, i.quick.includes(q), t(`dk.q.${q}`))}</li>`).join("")}</ul>`, t("dk.quick.d"))}
      ${group(t("dk.g.media"),
        row(t("dk.media"), t("dk.media.d"), sw("media.enabled", m.enabled, t("dk.media"))) +
        row(t("dk.viz"), t("dk.viz.d"), sw("media.visualizer", m.visualizer, t("dk.viz"), !m.enabled)) +
        row(t("dk.vizStyle"), "", sel("media.vizStyle", t("dk.vizStyle"), (["bars", "wave", "pulse", "glow"] as const).map((x) => [x, t(`dk.vz.${x}`)]), m.vizStyle)) +
        row(t("dk.vizColor"), "", sel("media.vizColor", t("dk.vizColor"), (["signal", "artwork", "mono"] as const).map((x) => [x, t(`dk.vc.${x}`)]), m.vizColor)) +
        row(t("dk.tint"), t("dk.tint.d"), sw("media.artworkTint", m.artworkTint, t("dk.tint"), !m.enabled)) +
        row(t("dk.volume"), t("dk.volume.d"), sw("media.volume", m.volume, t("dk.volume"))))}
      ${group(t("dk.g.notify"),
        NOTIFY.map((x) => row(t(`dk.n.${x}`), "", sw(`notify.${x}`, n[x], t(`dk.n.${x}`)))).join("") +
        row(t("dk.quiet"), t("dk.quiet.d"), sw("notify.quiet", n.quiet, t("dk.quiet")) + ` <input type="time" data-dk="notify.quietStart" value="${hm(n.quietStart)}" aria-label="${esc(t("dk.quietFrom"))}"> – <input type="time" data-dk="notify.quietEnd" value="${hm(n.quietEnd)}" aria-label="${esc(t("dk.quietTo"))}">`) +
        row(t("dk.nfs"), "", sel("notify.fullscreen", t("dk.nfs"), [["suppress", t("dk.nfs.suppress")], ["show", t("dk.nfs.show")]], n.fullscreen)) +
        row(t("dk.rate"), "", `<input type="number" data-dk="notify.perMinute" min="1" max="10" value="${n.perMinute}" aria-label="${esc(t("dk.rate"))}">`), t("dk.notifyNote"))}
      ${group(t("dk.g.keys"),
        row(t("dk.keys"), t("dk.keys.d"), sw("shortcuts.enabled", k.enabled, t("dk.keys"))) +
        ACTIONS.map((a) => { const h = hk(a); const bad = h && h.status !== "registered" && h.status !== "disabled";
          return row(t(`dk.a.${a}`), "", `<input type="text" class="se-hk" data-dk="shortcuts.${a}" value="${esc(k[a])}" maxlength="40" spellcheck="false" aria-label="${esc(t(`dk.a.${a}`))}" ${bad ? 'aria-invalid="true"' : ""}> <span class="${bad ? "au-bad" : "muted"}">${esc(t(`dk.hk.${h?.status ?? "unavailable"}`))}</span>`); }).join(""), t("dk.keys.hint"))}
      ${group(t("dk.g.dock"),
        row(t("dk.dock"), t("dk.dock.d"), sw("dock.enabled", d.enabled, t("dk.dock"))) +
        (d.enabled ? row(t("dk.edge"), "", sel("dock.edge", t("dk.edge"), (["bottom", "left", "right"] as const).map((x) => [x, t(`dk.e.${x}`)]), d.edge)) +
          row(t("dk.dockTop"), "", sw("dock.alwaysOnTop", d.alwaysOnTop, t("dk.dockTop"))) + row(t("dk.dockFs"), "", sw("dock.hideFullscreen", d.hideFullscreen, t("dk.dockFs"))) +
          `<h4 class="se-sub">${esc(t("dk.dockMods"))}</h4><ul class="se-mods" role="list">${MODULES.map((x) => `<li><span>${esc(t(`dk.dm.${x}`))}</span>${sw(`dockmod.${x}`, d.modules.includes(x), t(`dk.dm.${x}`))}</li>`).join("")}</ul>
          <h4 class="se-sub">${esc(t("dk.dockApps"))}</h4><p class="se-note">${esc(t("dk.dockApps.d"))}</p>${apps.length ? `<ul class="se-mods" role="list">${apps.map((a) => `<li><span>${esc(a.label)}</span>${sw(`dockapp.${appKey(a)}`, d.apps.includes(appKey(a)), a.label, !d.apps.includes(appKey(a)) && d.apps.length >= 8)}</li>`).join("")}</ul>` : `<p class="muted">${esc(t("dk.noApps"))}</p>`}
          <h4 class="se-sub">${esc(t("dk.dockProjects"))}</h4>${projects.filter((p) => p.favorite || d.projects.includes(p.id)).length ? `<ul class="se-mods" role="list">${projects.filter((p) => p.favorite || d.projects.includes(p.id)).map((p) => `<li><span>${esc(p.name)}</span>${sw(`dockproj.${p.id}`, d.projects.includes(p.id), p.name, !d.projects.includes(p.id) && d.projects.length >= 8)}</li>`).join("")}</ul>` : `<p class="muted">${esc(t("dk.noProjects"))}</p>`}` : ""))}
      ${group(t("dk.g.startup"),
        row(t("dk.start"), t("dk.start.d"), sw("startup.enabled", up.enabled, t("dk.start"))) +
        row(t("dk.startHidden"), "", sw("startup.hidden", up.hidden, t("dk.startHidden"), !up.enabled)) +
        row(t("dk.startIsland"), "", sw("startup.island", up.island, t("dk.startIsland"), !up.enabled)),
        t("dk.startState", { s: t(st.startupRegistered == null ? "dk.reg.unknown" : st.startupRegistered ? "dk.reg.yes" : "dk.reg.no") }))}
      ${group(t("dk.g.status"), `<dl class="dk-st">
        <dt>${esc(t("dk.st.media"))}</dt><dd>${esc(t(`dk.av.${st.media}`))}</dd>
        <dt>${esc(t("dk.st.audio"))}</dt><dd>${esc(t(`dk.av.${st.audio}`))}</dd>
        <dt>${esc(t("dk.st.viz"))}</dt><dd>${esc(t(st.vizRunning ? "dk.viz.on" : "dk.viz.off"))}</dd>
        <dt>${esc(t("dk.st.battery"))}</dt><dd>${esc(t(st.batteryPresent ? "dk.bat.yes" : "dk.bat.no"))}</dd>
        <dt>${esc(t("dk.st.toasts"))}</dt><dd>${esc(t("dk.toasts.no"))}</dd></dl>`)}
      <div class="se-acts"><button type="button" class="btn btn--sm" data-dkact="reset">${esc(t("dk.reset"))}</button></div>`;
  }

  async function save(next: Settings, focusSel?: string) {
    try { st = await commands.desktopSetSettings(next); } catch { toast(t("dk.err")); }
    draw();
    if (focusSel) el.querySelector<HTMLElement>(focusSel)?.focus();
  }
  const clone = (): Settings => JSON.parse(JSON.stringify(st.settings));
  const toggleIn = <T,>(list: T[], v: T, on: boolean) => (on ? (list.includes(v) ? list : [...list, v]) : list.filter((x) => x !== v));

  el.addEventListener("change", async (e) => {
    const tg = e.target as HTMLInputElement | HTMLSelectElement; const id = tg.dataset.dk; if (!id) return;
    const s = clone(); const [grp, key] = id.split(/\.(.*)/s) as [string, string]; const on = tg instanceof HTMLInputElement && tg.type === "checkbox" ? tg.checked : false; const val = tg.value;
    const focusSel = `[data-dk="${CSS.escape(id)}"]`;
    if (grp === "quick") s.island.quick = toggleIn(s.island.quick, key as QuickCard, on);
    else if (grp === "dockmod") s.dock.modules = toggleIn(s.dock.modules, key as DockModule, on);
    else if (grp === "dockapp") s.dock.apps = toggleIn(s.dock.apps, key, on);
    else if (grp === "dockproj") s.dock.projects = toggleIn(s.dock.projects, key, on);
    else if (id === "media.visualizer" && on) {
      const ok = await confirmDialog({ title: t("dk.viz.confirm"), body: `<p>${esc(t("dk.viz.body"))}</p>`, confirm: t("dk.viz.ok") });
      if (!ok) { (tg as HTMLInputElement).checked = false; return; } s.media.visualizer = true;
    } else if (id === "startup.enabled" && on) {
      const ok = await confirmDialog({ title: t("dk.start.confirm"), body: `<p>${esc(t("dk.start.body"))}</p>`, confirm: t("dk.start.ok") });
      if (!ok) { (tg as HTMLInputElement).checked = false; return; } s.startup.enabled = true;
    } else {
      const target = (s as unknown as Record<string, Record<string, unknown>>)[grp]; if (!target || !(key in target)) return;
      const cur = target[key];
      if (typeof cur === "boolean") target[key] = on;
      else if (typeof cur === "number") { const x = key === "quietStart" || key === "quietEnd" ? parseHm(val) : Number(val); if (x == null || !Number.isFinite(x)) { draw(); return; } target[key] = x; }
      else if (Array.isArray(cur)) target[key] = val.split(",").map((x) => x.trim().toLowerCase()).filter(Boolean);
      else target[key] = val.trim();
    }
    if (grp === "dock" && key === "enabled" && on && !apps.length && !projects.length) void loadLists();
    await save(s, focusSel);
    // an invalid shortcut is not stored (Rust clears it → off); say so instead of silently showing "Off"
    if (grp === "shortcuts" && key !== "enabled" && val.trim() && !(st.settings.shortcuts as unknown as Record<string, string>)[key]) toast(t("dk.hk.invalid"));
  });
  el.addEventListener("click", async (e) => {
    const b = (e.target as Element).closest<HTMLElement>("[data-ord],[data-dkact]"); if (!b) return;
    if (b.dataset.ord) {
      const s = clone(); const order = [...s.island.order.filter((x) => ORDERABLE.includes(x)), ...ORDERABLE.filter((x) => !s.island.order.includes(x))];
      const ix = order.indexOf(b.dataset.ord as ActivityKind); const to = ix + Number(b.dataset.dir);
      if (ix < 0 || to < 0 || to >= order.length) return; [order[ix], order[to]] = [order[to], order[ix]];
      s.island.order = order; await save(s, `[data-ord="${b.dataset.ord}"][data-dir="${b.dataset.dir}"]`); return;
    }
    const act = b.dataset.dkact;
    if (act === "show" || act === "hide") { await commands.desktopIslandInput(act).catch(() => {}); try { st = await commands.desktopGetStatus(); } catch { /* keep */ } draw(); return; }
    if (act === "reset") {
      const ok = await confirmDialog({ title: t("dk.reset.confirm"), body: `<p>${esc(t("dk.reset.body"))}</p>`, confirm: t("dk.reset"), danger: true });
      if (!ok) return; try { st = await commands.desktopResetSettings(); toast(t("dk.saved")); } catch { toast(t("dk.err")); } draw();
    }
  });
  draw();
  if (st.settings.dock.enabled) void loadLists();
}
