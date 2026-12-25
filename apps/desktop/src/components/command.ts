import { store, type HomeState } from "../core/store";
import { isNative } from "../platform/native";
import "../core/i18n-storage-core";
import { cmdSub } from "../system/glance";
import { t, locale } from "../core/i18n";
import { router } from "../core/router";
import { $, $$, esc } from "../core/dom";
import { animate } from "../core/motion";
import { projects } from "../data/projects";
import { projectsState, reload as reloadProjects, stackOf, TECH_LABEL } from "../projects/live";
import { workspacesState, reload as reloadWorkspaces, activate as activateWs } from "../workspaces/live";
import { commands as ipc } from "../ipc/bindings";
import "../core/i18n-knowledge-core";
import { aiState, reload as reloadAi } from "../ai/live";
import "../core/i18n-orch";
import { autoState, reload as reloadAuto, runWorkflow } from "../automation/live";
import { toast } from "./ui";
import * as focus from "../core/focus";
import "../core/i18n-uni";
import "../core/i18n-bkp-core";
import "../core/i18n-dev-core";
import "../core/i18n-vis-core";
import "../core/i18n-res-core";
import "../core/i18n-ses-core";
import "../core/i18n-not-core";
import { openToday } from "../core/notes";
import { moduleOff } from "../core/modules";
import { context as uniContext } from "../core/context";

interface Cmd { id: string; group: string; icon: string; label: string; sub?: string; hint?: string; proto?: boolean; risky?: boolean; run?: () => void; keywords?: string }

const ROOMS: [string, HomeState | null][] = [["development", "development"], ["gamedev", "gamedev"], ["study", "study"], ["creative", null], ["gaming", null], ["personal", null]];
const norm = (s: string) => s.toLocaleLowerCase("tr-TR").normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ı/g, "i");

function commands(): Cmd[] {
  const s = store.get();
  const nav: Cmd[] = [
    { id: "nav.home", group: "cmd.group.nav", icon: "home", label: t("nav.home"), hint: "G H", run: () => router.go("#/home") },
    { id: "nav.projects", group: "cmd.group.nav", icon: "projects", label: t("nav.projects"), hint: "G P", run: () => router.go("#/projects") },
    { id: "nav.workspaces", group: "cmd.group.nav", icon: "workspaces", label: t("nav.workspaces"), hint: "G W", run: () => router.go("#/workspaces") },
    { id: "nav.system", group: "cmd.group.nav", icon: "system", label: t("nav.system"), sub: t("sys.title"), hint: "G S", keywords: "hardware donanim", run: () => router.go("#/system") },
    { id: "nav.storage", group: "cmd.group.nav", icon: "storage", label: t("nav.storage"), sub: t("st.title"), hint: "G D", keywords: "disk", run: () => router.go("#/storage") },
    { id: "nav.ai", group: "cmd.group.nav", icon: "ai", label: t("nav.ai"), sub: t("ai.title"), hint: "G A", keywords: "claude codex office ofis", run: () => router.go("#/ai") },
    { id: "nav.knowledge", group: "cmd.group.nav", icon: "knowledge", label: t("nav.knowledge"), sub: t("kn.title"), hint: "G K", keywords: "notes notlar graph", run: () => router.go("#/knowledge") },
    { id: "nav.atlas", group: "cmd.group.nav", icon: "atlas", label: t("nav.atlas"), sub: t("at.title"), hint: "G T", keywords: "ecosystem ekosistem", run: () => router.go("#/atlas") },
    { id: "nav.automations", group: "cmd.group.nav", icon: "automations", label: t("nav.automations"), sub: t("au.title"), hint: "G O", keywords: "otomasyon workflow akis studio", run: () => router.go("#/automations") },
    { id: "nav.timeline", group: "cmd.group.nav", icon: "timeline", label: t("nav.timeline"), sub: t("tl.title"), hint: "G L", keywords: "gecmis history zaman", run: () => router.go("#/timeline") },
    { id: "nav.focus", group: "cmd.group.nav", icon: "focus", label: t("nav.focus"), sub: t("fo.kicker"), hint: "G F", keywords: "odak pomodoro deep work", run: () => router.go("#/focus") },
    { id: "nav.assistant", group: "cmd.group.nav", icon: "assistant", label: t("nav.assistant"), sub: t("as.title"), hint: "G I", keywords: "asistan intelligence soru", run: () => router.go("#/assistant") },
    { id: "nav.settings", group: "cmd.group.nav", icon: "settings", label: t("nav.settings"), sub: t("se.kicker"), keywords: "ayarlar tercihler preferences", run: () => router.go("#/settings") },
    // Phase 19: the desktop-only screens were missing here (Universal Command reaches every module)
    ...(isNative ? [
      { id: "nav.control", group: "cmd.group.nav", icon: "control", label: t("nav.control"), hint: "G C", keywords: "windows kontrol control ses parlaklik", run: () => router.go("#/control") },
      { id: "nav.intelligence", group: "cmd.group.nav", icon: "memory", label: t("nav.intelligence"), hint: "G M", keywords: "kisisel zeka personal intelligence hafiza memory hedef goal", run: () => router.go("#/intelligence") },
      { id: "nav.research", group: "cmd.group.nav", icon: "globe", label: t("nav.research"), hint: "G R", keywords: "arastirma research web intelligence kaynak source makale paper belge docs", run: () => router.go("#/research") },
      { id: "nav.sessions", group: "cmd.group.nav", icon: "session", label: t("nav.sessions"), hint: "G J", keywords: "oturum session calisma ortami geri yukle restore workspace devam continue", run: () => router.go("#/sessions") },
      { id: "nav.vision", group: "cmd.group.nav", icon: "eye", label: t("nav.vision"), hint: "G N", keywords: "vision ekran goruntu screen image ocr metin text cevir translate", run: () => router.go("#/vision") },
      { id: "nav.backup", group: "cmd.group.nav", icon: "backup", label: t("nav.backup"), hint: "G B", keywords: "yedek backup geri yukle restore", run: () => router.go("#/backup") },
      { id: "nav.developer", group: "cmd.group.nav", icon: "code", label: t("nav.developer"), hint: "G V", keywords: "gelistirici developer git docker wsl test build", run: () => router.go("#/developer") },
      { id: "nav.center", group: "cmd.group.nav", icon: "list", label: t("nav.center"), hint: "G E", keywords: "merkez center etkinlik activity onay approval gizlilik privacy", run: () => router.go("#/center") },
    ] as Cmd[] : []),
  ];
  const fs = focus.focusState();
  const prod: Cmd[] = [
    fs.status === "running" ? { id: "p.focusPause", group: "cmd.group.prod", icon: "pause", label: t("cmd.p.focusPause"), sub: `${t("nav.focus")} · ${focus.fmt()}`, run: () => focus.pause() }
      : fs.status === "paused" ? { id: "p.focusResume", group: "cmd.group.prod", icon: "play", label: t("cmd.p.focusResume"), sub: `${t("nav.focus")} · ${focus.fmt()}`, run: () => focus.resume() }
      : { id: "p.focus25", group: "cmd.group.prod", icon: "focus", label: t("cmd.p.focus25"), sub: t("cmd.p.sharedTimer"), keywords: "odak baslat pomodoro start", run: () => { focus.reset(); focus.start({ preset: "25/5" }); router.go("#/focus"); } },
    { id: "p.focus50", group: "cmd.group.prod", icon: "focus", label: t("cmd.p.focus50"), sub: t("cmd.p.sharedTimer"), keywords: "odak baslat start", run: () => { focus.reset(); focus.start({ preset: "50/10" }); router.go("#/focus"); } },
    ...(fs.status !== "idle" ? [{ id: "p.focusEnd", group: "cmd.group.prod", icon: "focus", label: t("cmd.p.focusEnd"), run: () => focus.end() } as Cmd] : []),
    { id: "p.autoNew", group: "cmd.group.prod", icon: "automations", label: t("cmd.p.autoTpl"), sub: t("au.title"), keywords: "sablon template", run: () => router.go(isNative ? "#/automations/editor" : "#/automations/editor/dev-startup") },
    // Phase 09: run a saved, valid manually-triggered workflow (a user action; risky steps still ask for approval)
    ...(isNative ? autoCmds() : []),
    { id: "p.autoRuns", group: "cmd.group.prod", icon: "automations", label: t("cmd.p.autoRuns"), run: () => router.go("#/automations/runs") },
    { id: "p.tlToday", group: "cmd.group.prod", icon: "timeline", label: t("cmd.p.tlToday"), run: () => router.go("#/timeline/day") },
    { id: "p.tlWeek", group: "cmd.group.prod", icon: "timeline", label: t("cmd.p.tlWeek"), keywords: "haftalik degerlendirme review", run: () => router.go("#/timeline/week") },
    // Phase 16: opens the Assistant and starts listening (explicit user action; refused while voice is off)
    ...(isNative ? [{ id: "p.voice", group: "cmd.group.prod", icon: "mic", label: t("cmd.p.voice"), sub: t("nav.assistant"), keywords: "ses mikrofon konus voice speak mic",
      run: () => { router.go("#/assistant"); void ipc.voiceStart("button").catch(() => router.go("#/settings/voice")); } } as Cmd] : []),
    { id: "p.asRam", group: "cmd.group.prod", icon: "assistant", label: t("cmd.p.asRam"), sub: t("as.noLlm"), run: () => router.go(`#/assistant/ask/${encodeURIComponent(t("cmd.p.asRam"))}`) },
    { id: "p.seKeys", group: "cmd.group.prod", icon: "settings", label: t("se.s.keyboard"), sub: t("nav.settings"), keywords: "kisayol shortcut", run: () => router.go("#/settings/keyboard") },
    { id: "p.seIsland", group: "cmd.group.prod", icon: "island", label: t("cmd.p.seIsland"), sub: t("nav.settings"), run: () => router.go("#/settings/island") },
  ];
  const intel: Cmd[] = [
    // Phase 03: read-only system navigation (native = live data; browser prototype = labelled demo)
    ...(isNative ? [
      { id: "i.cpu", group: "cmd.group.intel", icon: "system", label: t("cmd.i.cpu"), sub: cmdSub("cpu"), keywords: "cpu islemci processor kullanim", run: () => router.go("#/system/hardware/cpu") },
      { id: "i.ram", group: "cmd.group.intel", icon: "system", label: t("cmd.i.ram"), sub: cmdSub("ram"), keywords: "ram bellek memory", run: () => router.go("#/system/hardware/ram") },
      { id: "i.ports", group: "cmd.group.intel", icon: "app", label: t("cmd.i.ports"), sub: t("cmd.live"), keywords: "port dinleyen listening", run: () => router.go("#/system/ports") },
      { id: "i.wsl", group: "cmd.group.intel", icon: "command", label: t("cmd.i.wsl"), sub: t("cmd.live"), keywords: "wsl linux dagitim distro", run: () => router.go("#/system/wsl") },
      { id: "i.services", group: "cmd.group.intel", icon: "automations", label: t("cmd.i.services"), sub: t("cmd.live"), keywords: "servis service", run: () => router.go("#/system/services") },
      { id: "i.network", group: "cmd.group.intel", icon: "sparkline", label: t("cmd.i.network"), sub: t("cmd.live"), keywords: "ag network wifi ethernet", run: () => router.go("#/system/network") },
    ] as Cmd[] : []),
    { id: "i.procs", group: "cmd.group.intel", icon: "timeline", label: t("cmd.i.procs"), sub: isNative ? t("cmd.live") : t("app.demoData"), run: () => router.go("#/system/processes") },
    { id: "i.docker", group: "cmd.group.intel", icon: "cube", label: t("cmd.i.docker"), sub: isNative ? t("cmd.live") : t("app.demoData"), run: () => router.go("#/system/docker") },
    { id: "i.explode", group: "cmd.group.intel", icon: "system", label: t("cmd.i.hardware"), sub: isNative ? t("sys.live.chip") : t("sys.hw.sampleChip"), run: () => router.go("#/system/hardware") },
    { id: "i.clean", group: "cmd.group.intel", icon: "storage", label: t("cmd.i.clean"), sub: isNative ? t("sl.cmd.dryRun") : t("st.dlgNote"), run: () => router.go("#/storage/clean") },
    { id: "i.map", group: "cmd.group.intel", icon: "storage", label: t("cmd.i.map"), sub: isNative ? t("sl.cmd.mapSub") : undefined, run: () => router.go("#/storage/map") },
    // Phase 06: live storage navigation only — S Command never deletes, moves or cleans files
    ...(isNative ? [
      { id: "i.stFiles", group: "cmd.group.intel", icon: "storage", label: t("sl.cmd.files"), keywords: "buyuk dosya large files disk", run: () => router.go("#/storage/files") },
      { id: "i.stProjects", group: "cmd.group.intel", icon: "storage", label: t("sl.cmd.projects"), keywords: "proje boyut project size node_modules target library", run: () => router.go("#/storage/projects") },
      { id: "i.stHistory", group: "cmd.group.intel", icon: "storage", label: t("sl.cmd.history"), keywords: "gecmis history disk usage kullanim", run: () => router.go("#/storage/history") },
    ] as Cmd[] : []),
    // Phase 07: live AI Center navigation only — S Command never sends prompts, tasks or approvals to an AI tool
    ...(isNative ? knCmds() : []),
    ...(isNative ? aiCmds() : [
      { id: "i.office", group: "cmd.group.intel", icon: "ai", label: t("cmd.i.office"), sub: t("ai.demoScenario"), run: () => router.go("#/ai/office") },
      { id: "i.prompts", group: "cmd.group.intel", icon: "ai", label: t("ai.v.prompts"), run: () => router.go("#/ai/prompts") },
    ] as Cmd[]),
    // the demo container node exists only in the browser prototype's sample Atlas
    ...(isNative ? [] : [{ id: "i.atlasDocker", group: "cmd.group.intel", icon: "atlas", label: t("cmd.i.atlasPg"), run: () => router.go("#/atlas/map/c:agnobet-postgres") } as Cmd]),
  ];
  const rooms: Cmd[] = ROOMS.map(([id, hs]) => ({
    id: `ws.${id}`, group: "cmd.group.workspaces", icon: "workspaces", label: t(`ws.${id}`), sub: t(`ws.d.${id}`), keywords: id,
    run: () => { if (hs) { store.set({ homeState: hs }); router.go("#/home"); } else router.go(`#/workspaces/${id}`); },
  }));
  // native: S's real projects (never the demo set); browser prototype: the labelled demo projects
  const projs: Cmd[] = isNative ? liveProjectCmds() : projects.map((p) => ({ id: `p.${p.id}`, group: "cmd.group.projects", icon: "repo", label: p.name, sub: p.tagline[s.lang], keywords: p.stack.join(" "), run: () => router.go(`#/projects/${p.id}`) }));
  const files: Cmd[] = [
    { id: "f.report", group: "cmd.group.files", icon: "file", label: "PHASE_01B_1_REPORT.md", sub: "S · docs/reports", proto: true },
    { id: "f.tokens", group: "cmd.group.files", icon: "file", label: "tokens.json", sub: "S · design/tokens", proto: true },
    { id: "f.gdd", group: "cmd.group.files", icon: "file", label: "GDD.md", sub: "Cloud Comber · docs", proto: true },
  ];
  const actions: Cmd[] = [
    { id: "a.focus", group: "cmd.group.actions", icon: "focus", label: t("cmd.a.focus"), hint: "Ctrl Shift F", run: () => router.go("#/focus") },
    { id: "a.theme", group: "cmd.group.actions", icon: "settings", label: t("cmd.a.theme"), run: () => { const dark = matchMedia("(prefers-color-scheme: dark)").matches; const cur = s.theme === "system" ? (dark ? "dark" : "light") : s.theme; store.set({ theme: cur === "dark" ? "light" : "dark" }); } },
    { id: "a.lang", group: "cmd.group.actions", icon: "settings", label: t("cmd.a.lang"), run: () => store.set({ lang: s.lang === "tr" ? "en" : "tr" }) },
    { id: "a.motion", group: "cmd.group.actions", icon: "settings", label: t("cmd.a.motion"), run: () => store.set({ motion: s.motion === "reduced" ? "full" : "reduced" }) },
    { id: "a.dock", group: "cmd.group.actions", icon: "settings", label: t("cmd.a.dock"), run: () => store.set({ dock: { ...s.dock, position: s.dock.position === "bottom" ? "left" : "bottom" } }) },
    // cycling demo Island scenarios is a prototype-only tool; the native Island shows real activity
    ...(isNative ? [] : [{ id: "a.island", group: "cmd.group.actions", icon: "island", label: t("cmd.a.island"), run: () => { const order = ["idle", "workspace", "focus", "ai", "background", "warning", "automation"] as const; store.set({ island: order[(order.indexOf(s.island) + 1) % order.length] }); } } as Cmd]),
    isNative ? { id: "a.cleanup", group: "cmd.group.actions", icon: "storage", label: t("cmd.a.cleanup"), sub: t("sl.cmd.dryRun"), run: () => router.go("#/storage/clean") }
      : { id: "a.cleanup", group: "cmd.group.actions", icon: "storage", label: t("cmd.a.cleanup"), risky: true, hint: t("cmd.proto") },
  ];
  const wss: Cmd[] = isNative ? liveWorkspaceCmds() : [];
  // Phase 14: Windows control (desktop app only). Views open the Control Center; Settings links and a clipboard
  // screenshot are direct, reversible user actions; anything with side effects is approved inside the Control Center.
  const ctl: Cmd[] = !isNative ? [] : [
    ...(["audio", "display", "network", "devices", "power", "apps", "files", "capture", "profiles"] as const).map((v) => ({
      id: `ctl.v.${v}`, group: "cmd.group.control", icon: "control", label: `${t("nav.control")} · ${t(`cmd.ctl.${v}`)}`,
      keywords: `windows kontrol control ${t(`cmd.ctl.${v}`)} ses volume parlaklik brightness wifi bluetooth guc power pencere window dosya file pano clipboard profil`,
      run: () => router.go(`#/control/${v}`),
    })),
    { id: "ctl.shot", group: "cmd.group.control", icon: "control", label: t("cmd.ctl.shot"), keywords: "screenshot ekran goruntusu capture",
      run: () => void import("../ipc/bindings").then(async (m) => { const d = (await m.commands.controlGetDisplays()).list; const k = d.find((x) => x.primary)?.key ?? d[0]?.key; if (k) await m.commands.controlDirect({ kind: "screenshot", target: { kind: "display", display: k }, to: "clipboard" }); }).catch(() => {}) },
    ...(["sound", "display", "bluetooth", "wifi", "power", "notifications", "windowsUpdate", "privacy"] as const).map((p) => ({
      id: `ctl.sp.${p}`, group: "cmd.group.control", icon: "settings", label: `${t("cmd.ctl.settings")} · ${t(`cmd.ctl.sp.${p}`)}`, keywords: "windows ayarlar settings",
      run: () => void import("../ipc/bindings").then((m) => m.commands.controlDirect({ kind: "openSettings", page: p })).catch(() => {}),
    })),
  ];
  // Phase 21: nothing that leads into a module the user turned off
  const off = (c: Cmd) => (c.id.startsWith("nav.") && moduleOff(c.id.slice(4))) || (c.id.startsWith("pi.") && moduleOff("intelligence")) || (c.id.startsWith("dv.") && moduleOff(c.id === "dv.termShow" ? "terminal" : "developer")) || (c.id.startsWith("vs.") && moduleOff("vision")) || (c.id.startsWith("br.") && moduleOff("browser")) || (c.id.startsWith("rsc.") && moduleOff("research")) || (c.id.startsWith("sesc.") && moduleOff("sessions")) || (c.id.startsWith("ntc.") && moduleOff("notes"));
  return [...nav, ...prod, ...wss, ...rooms, ...projs, ...intel, ...(isNative ? [...centerCmds(), ...backupCmds(), ...devCmds(), ...visCmds(), ...browserCmds(), ...researchCmds(), ...sessionCmds(), ...noteCmds()] : []), ...ctl, ...(isNative ? [] : files), ...actions].filter((c) => !off(c));
}

/** Phase 22: Developer Hub — links, and the terminal window. Nothing here runs a program. */
function devCmds(): Cmd[] {
  const c = (id: string, view: string, keywords: string): Cmd => ({ id: `dv.${id}`, group: "cmd.group.developer", icon: "terminal", label: t(`dvc.cmd.${id}`), keywords, run: () => router.go(`#/developer/${view}`) });
  return [
    c("terminal", "terminal", "terminal powershell cmd bash kabuk shell ac open"),
    { id: "dv.termShow", group: "cmd.group.developer", icon: "terminal", label: t("dvc.cmd.termShow"), keywords: "terminal pencere window goster show", run: () => void import("../ipc/bindings").then((m) => m.commands.terminalShow(null)).catch(() => {}) },
    c("git", "git", "git dal branch commit degisiklik"), c("services", "services", "port localhost servis service"), c("runs", "runs", "calistir run profil profile"),
    c("tests", "tests", "test build derleme sonuc result"), c("docker", "docker", "docker container imaj image"), c("tools", "tools", "arac tool surum version kurulu"),
  ];
}

/** Phase 23: S Vision — each one opens a visible step; nothing is captured or sent from here. */
function visCmds(): Cmd[] {
  const c = (id: string, href: string, keywords: string): Cmd => ({ id: `vs.${id}`, group: "cmd.group.vision", icon: "eye", label: t(`visc.cmd.${id}`), keywords, run: () => router.go(href) });
  return [
    c("region", "#/vision/capture", "alan sec region select ekran screen yakala capture"), c("studio", "#/vision", "vision studio goruntu image"),
    c("text", "#/vision/capture/ocr", "ocr metin text oku read"), c("file", "#/vision/capture", "dosya file goruntu image png jpeg"), c("history", "#/vision/history", "gecmis history analiz"),
  ];
}

/** Phase 25: S Web Intelligence — links into the Studio; nothing is searched from here (a plan needs approval). */
/** Phase 27: S Note Studio — open, new, today's note, search (S Command's knowledge search already lists note hits). */
function noteCmds(): Cmd[] {
  const c = (id: string, keywords: string, run: () => void): Cmd => ({ id: `ntc.${id}`, group: "cmd.group.notes", icon: "note", label: t(`ntc.cmd.${id}`), keywords, run });
  return [
    c("studio", "not note studio notlar notes yaz write", () => router.go("#/notes")),
    c("new", "yeni not new note hizli quick", () => router.go("#/notes/home")),
    c("today", "bugun gunluk today daily gunce journal", () => void openToday().then((id) => router.go(`#/notes/note/${id}`), () => router.go("#/notes/daily"))),
    c("search", "ara search notlarda find", () => router.go("#/notes/all")),
  ];
}

function researchCmds(): Cmd[] {
  const c = (id: string, href: string, keywords: string): Cmd => ({ id: `rsc.${id}`, group: "cmd.group.research", icon: "globe", label: t(`resc.cmd.${id}`), keywords, run: () => router.go(href) });
  return [
    c("studio", "#/research", "arastirma research studio web"), c("new", "#/research/new", "yeni new arastirma research plan"),
    c("sessions", "#/research/sessions", "arastirmalarim my research gecmis history"), c("collections", "#/research/collections", "koleksiyon collection"),
    c("academic", "#/research/new/academic/", "akademik academic makale paper doi bilimsel"), c("developer", "#/research/new/developer/", "gelistirici developer github docs belge"),
    c("providers", "#/research/providers", "saglayici provider anahtar key brave tavily openalex crossref arxiv"),
  ];
}

/** Phase 26: S Session Studio — links only; a restore is planned and approved in the Studio. */
function sessionCmds(): Cmd[] {
  const c = (id: string, href: string, keywords: string): Cmd => ({ id: `sesc.${id}`, group: "cmd.group.sessions", icon: "session", label: t(`sesc.cmd.${id}`), keywords, run: () => router.go(href) });
  return [
    c("studio", "#/sessions", "oturum session studio calisma ortami"), c("last", "#/sessions/preview/last", "son last oturum session devam continue hazirla prepare"),
    c("open", "#/sessions/list", "oturumlarim kayitli sessions list"), c("new", "#/sessions/capture", "yeni kaydet save capture oturum session"),
  ];
}

/** Phase 24: S Browser — a separate program (SBrowser.exe). Each entry is a typed action; no free command line. */
function browserCmds(): Cmd[] {
  const run = (a: import("../ipc/bindings").BrowserAction) => () => void import("../ipc/bindings").then((m) => m.commands.browserLaunch(a)).catch(() => {});
  const c = (id: string, a: import("../ipc/bindings").BrowserAction, keywords: string): Cmd => ({ id: `br.${id}`, group: "cmd.group.browser", icon: "globe", label: t(`brc.cmd.${id}`), keywords, run: run(a) });
  return [
    c("open", { kind: "open" }, "tarayici browser web internet ac open sbrowser"),
    c("newTab", { kind: "newTab" }, "yeni sekme new tab tarayici browser"),
    c("private", { kind: "private" }, "gizli private incognito pencere window tarayici browser"),
    c("lastTab", { kind: "lastTab" }, "son sekme last tab geri don back"),
  ];
}

/** Phase 21: S Backup — links only; creating and restoring are decided on its own screen. */
function backupCmds(): Cmd[] {
  const c = (id: string, href: string, keywords: string): Cmd => ({ id: `bk.${id}`, group: "cmd.group.backup", icon: "backup", label: t(`bkc.cmd.${id}`), keywords, run: () => router.go(href) });
  return [
    c("create", "#/backup/create", "yedek backup olustur create kaydet save"), c("library", "#/backup/library", "yedek backup liste list dogrula verify"),
    c("restore", "#/backup/restore", "yedek backup geri yukle restore kurtar recover"), c("schedule", "#/backup/schedule", "yedek backup zamanla schedule otomatik automatic"),
    c("modules", "#/settings/modules", "modul module eklenti extension ac kapat enable disable"),
  ];
}

/** Phase 19: the unified Center, Personal Intelligence entries (PI-09) and work plans. Counts come from the shared
 *  context when a surface has loaded it; nothing here reads personal content. */
function centerCmds(): Cmd[] {
  const c = uniContext();
  const pending = c?.approvals ?? 0;
  const pi = c ? c.personal.enabled : true;
  const piSub = pi ? t("nav.intelligence") : t("uni.cmd.intelOff");
  return [
    { id: "c.approvals", group: "cmd.group.center", icon: "list", label: t("uni.cmd.approvals"), sub: pending ? t("uni.cmd.pending", { n: pending }) : undefined, keywords: "onay approval bekleyen pending izin", run: () => router.go("#/center/approvals") },
    { id: "c.activity", group: "cmd.group.center", icon: "timeline", label: t("uni.cmd.activity"), sub: c?.unread ? t("uni.home.unread", { n: c.unread }) : undefined, keywords: "etkinlik activity bildirim notification olay", run: () => router.go("#/center/activity") },
    { id: "c.privacy", group: "cmd.group.center", icon: "permission", label: t("uni.cmd.privacy"), keywords: "gizlilik privacy veri data izin permission sil delete", run: () => router.go("#/center/privacy") },
    { id: "pi.briefing", group: "cmd.group.personal", icon: "memory", label: t("uni.cmd.briefing"), sub: piSub, keywords: "ozet brief gunluk daily oncelik priority", run: () => router.go("#/intelligence/briefing") },
    { id: "pi.resume", group: "cmd.group.personal", icon: "memory", label: t("uni.cmd.resume"), sub: c?.activeProject ? c.activeProject.name : piSub, keywords: "devam resume continue proje project", run: () => router.go(c?.activeProject ? `#/projects/${encodeURIComponent(c.activeProject.id)}` : "#/intelligence/continuity") },
    { id: "pi.goals", group: "cmd.group.personal", icon: "memory", label: t("uni.cmd.goals"), sub: c && pi ? t("uni.pl.goals", { n: c.personal.goalsOpen }) : piSub, keywords: "hedef goal ilerleme progress", run: () => router.go("#/intelligence/goals") },
    { id: "pi.memories", group: "cmd.group.personal", icon: "memory", label: t("uni.cmd.memories"), sub: piSub, keywords: "hafiza memory karar decision tercih preference", run: () => router.go("#/intelligence/memory") },
    { id: "pi.suggestions", group: "cmd.group.personal", icon: "memory", label: t("uni.cmd.suggestions"), sub: piSub, keywords: "oneri suggestion tavsiye recommendation", run: () => router.go("#/intelligence/suggestions") },
    { id: "pi.privacy", group: "cmd.group.personal", icon: "permission", label: t("uni.cmd.piPrivacy"), keywords: "kisisel gizlilik personal privacy unut forget", run: () => router.go("#/intelligence/privacy") },
    ...(["dev", "review", "study", "daily", "gaming"] as const).map((p) => ({ id: `plan.${p}`, group: "cmd.group.plans", icon: "list", label: t("uni.cmd.plan", { p: t(`uni.pl.${p}.t`) }), sub: t("uni.pl.draft"), keywords: "plan sablon template oturum session", run: () => router.go("#/center/plans") })),
  ];
}
// Phase 19: personal search (memory + goals). Local, debounced, engine-gated: off / revoked → no hits.
let piQ = ""; let piHits: Cmd[] = []; let piTimer = 0;
function piSearch(q: string) {
  clearTimeout(piTimer);
  piTimer = window.setTimeout(async () => {
    try {
      const r = await ipc.unifiedSearchPersonal(q, 5);
      piHits = r.map((h) => ({ id: `pi.${h.kind}.${h.id}`, group: "cmd.group.personal", icon: "memory", label: h.title, sub: t(h.kind === "goal" ? "uni.cmd.goal" : "uni.cmd.memory"), run: () => { if (/^#\/intelligence\/(memory|goals)\/[A-Za-z0-9_-]{1,64}$/.test(h.href)) router.go(h.href); } }));
    } catch { piHits = []; }
    piQ = q; if (scrim) render();
  }, 180);
}

/** Phase 08: knowledge navigation. Search results are added by render() from a local FTS query (debounced). */
function knCmds(): Cmd[] {
  return [
    { id: "i.knNote", group: "cmd.group.intel", icon: "knowledge", label: t("kl.cmd.newNote"), keywords: "not note yeni new yaz write", run: () => router.go("#/knowledge/notes/new") },
    { id: "i.knSources", group: "cmd.group.intel", icon: "knowledge", label: t("kl.cmd.sources"), keywords: "bilgi knowledge kaynak source izin permission belge document", run: () => router.go("#/knowledge/sources") },
    { id: "i.knGraph", group: "cmd.group.intel", icon: "knowledge", label: t("kl.cmd.graph"), keywords: "bilgi knowledge grafik graph iliski relation", run: () => router.go("#/knowledge/graph") },
  ];
}
// last knowledge search for the palette: query → hits (local only; nothing leaves the computer)
let knQ = ""; let knHits: Cmd[] = []; let knTimer = 0;
function knSearch(q: string) {
  clearTimeout(knTimer);
  knTimer = window.setTimeout(async () => {
    try {
      const r = await ipc.knowledgeSearch({ text: q, scope: "all", projectId: null, kind: null, tag: null, sourceId: null, from: null, to: null, offset: 0, limit: 5 });
      knHits = r.hits.map((h) => ({ id: `kn.${h.kind}.${h.id}`, group: "cmd.group.knowledge", icon: h.kind === "note" ? "knowledge" : "file", label: h.title, sub: `${t(h.kind === "note" ? "kl.cmd.note" : "kl.cmd.doc")} · ${h.snippet.map((x) => x.text).join("").slice(0, 90)}`, run: () => router.go(h.kind === "note" ? (moduleOff("notes") ? `#/knowledge/notes/${h.id}` : `#/notes/note/${h.id}`) : `#/knowledge/documents/${h.id}`) }));
    } catch { knHits = []; }
    knQ = q; if (scrim) render();
  }, 160);
}

/** Live workspace commands (Phase 05): activation always goes through the plan → confirmation dialog. */
/** Phase 07: AI Center navigation; the "waiting" entry appears only when real hook events say so. */
function aiCmds(): Cmd[] {
  const go = (v: string) => () => router.go(`#/ai/${v}`);
  const waiting = (aiState().overview?.sessions ?? []).filter((s) => s.state === "waitingForUser").length;
  const out: Cmd[] = [
    { id: "i.office", group: "cmd.group.intel", icon: "ai", label: t("ail.cmd.office"), sub: t("ail.cmd.sub"), keywords: "ai ofis office claude codex oturum", run: go("office") },
    { id: "i.aiSessions", group: "cmd.group.intel", icon: "ai", label: t("ail.cmd.sessions"), keywords: "ai session oturum", run: go("sessions") },
    { id: "i.aiActivity", group: "cmd.group.intel", icon: "ai", label: t("ail.cmd.activity"), keywords: "ai etkinlik activity olay event", run: go("activity") },
    { id: "i.aiProviders", group: "cmd.group.intel", icon: "ai", label: t("ail.cmd.providers"), keywords: "ai hook saglayici provider ollama claude codex", run: go("providers") },
    { id: "i.aiPrivacy", group: "cmd.group.intel", icon: "ai", label: t("ail.cmd.privacy"), keywords: "ai gizlilik privacy izin permission", run: go("privacy") },
    // Phase 15: AI Task Studio (opening a view or a new draft form never runs anything)
    { id: "i.aiTasks", group: "cmd.group.intel", icon: "ai", label: `${t("nav.ai")} · ${t("ail.v.tasks")}`, keywords: "ai gorev task gorevler tasks studio claude codex", run: go("tasks") },
    { id: "i.aiTaskNew", group: "cmd.group.intel", icon: "ai", label: `${t("nav.ai")} · ${t("ot.new")}`, keywords: "ai gorev ver yeni task new draft taslak claude codex", run: go("tasks/new") },
    { id: "i.aiReview", group: "cmd.group.intel", icon: "ai", label: `${t("nav.ai")} · ${t("ail.v.review")}`, keywords: "ai inceleme review sonuc result kabul accept", run: go("review") },
    { id: "i.aiTeams", group: "cmd.group.intel", icon: "ai", label: `${t("nav.ai")} · ${t("ail.v.teams")}`, keywords: "ai ekip team ajan agent profil", run: go("teams") },
  ];
  if (waiting) out.unshift({ id: "i.aiWaiting", group: "cmd.group.intel", icon: "ai", label: t("ail.cmd.waiting", { n: waiting }), run: go("sessions") });
  return out;
}

function liveWorkspaceCmds(): Cmd[] {
  const list = workspacesState().list.filter((w) => !w.archived && w.spec);
  const out: Cmd[] = [];
  const ctx = projectsState().context;
  const forProject = ctx ? list.find((w) => w.project?.id === ctx.id) : undefined;
  if (forProject) out.push({ id: "wsl.project", group: "cmd.group.wsLive", icon: "workspaces", label: t("cmd.ws.project", { name: forProject.name }), sub: ctx!.name, keywords: "proje project calisma alani workspace", run: () => void activateWs(forProject.id) });
  const dev = list.filter((w) => w.category === "development").sort((a, b) => Number(b.current) - Number(a.current) || Number(b.favorite) - Number(a.favorite) || (b.lastActivated ?? 0) - (a.lastActivated ?? 0))[0];
  if (dev) out.push({ id: "wsl.dev", group: "cmd.group.wsLive", icon: "workspaces", label: t("cmd.ws.dev"), sub: dev.name, keywords: "development gelistirme gec switch", run: () => void activateWs(dev.id) });
  for (const w of list) {
    out.push({ id: `wsl.a.${w.id}`, group: "cmd.group.wsLive", icon: "workspaces", label: t("cmd.ws.open", { name: w.name }), sub: t(`ws.${w.category}`), keywords: `${w.category} workspace calisma alani etkinlestir activate`, run: () => void activateWs(w.id) });
    out.push({ id: `wsl.l.${w.id}`, group: "cmd.group.wsLive", icon: "grid", label: t("cmd.ws.layout", { name: w.name }), keywords: "layout duzen pencere window", run: () => router.go(`#/workspaces/${w.category}/${w.id}/layout`) });
  }
  return out;
}

/** Live project commands: open, folder, Git, verified processes, installed IDE. Launches go through the typed
 *  `projects_open` command (Rust decides executable and arguments); nothing here builds a command line. */
function liveProjectCmds(): Cmd[] {
  const st = projectsState(); const out: Cmd[] = [];
  const openWith = async (id: string, tools: ("folder" | "vsCode" | "visualStudio" | "jetBrains" | "unity")[]) => {
    try {
      const avail = await ipc.projectsListTools(id);
      const tool = tools.map((x) => avail.find((a) => a.id === x && a.available)).find(Boolean);
      if (!tool) { toast(t("cmd.pj.noIde")); return; }
      await ipc.projectsOpen(id, tool.id); toast(t("cmd.pj.opened", { tool: tool.label }));
    } catch { toast(t("cmd.pj.failed")); }
  };
  for (const p of st.projects.filter((x) => !x.hidden && x.status === "available")) {
    const kw = stackOf(p.techs).map((x) => TECH_LABEL[x]).join(" ");
    out.push({ id: `p.${p.id}`, group: "cmd.group.projects", icon: "repo", label: p.name, sub: kw || t("hp.unknown"), keywords: `${kw} ${p.category}`, run: () => router.go(`#/projects/${p.id}`) });
    out.push({ id: `pf.${p.id}`, group: "cmd.group.projects", icon: "projects", label: t("cmd.pj.folder", { name: p.name }), keywords: "klasor folder explorer", run: () => void openWith(p.id, ["folder"]) });
    out.push({ id: `pg.${p.id}`, group: "cmd.group.projects", icon: "branch", label: t("cmd.pj.git", { name: p.name }), keywords: "git branch dal", run: () => router.go(`#/projects/${p.id}/git`) });
    out.push({ id: `pr.${p.id}`, group: "cmd.group.projects", icon: "timeline", label: t("cmd.pj.rt", { name: p.name }), keywords: "process surec port", run: () => router.go(`#/projects/${p.id}/runtime`) });
    out.push({ id: `pi.${p.id}`, group: "cmd.group.projects", icon: "command", label: t("cmd.pj.ide", { name: p.name }), keywords: "ide code editor vscode", run: () => void openWith(p.id, ["vsCode", "visualStudio", "jetBrains", "unity"]) });
  }
  return out;
}

// ── natural language (local rules; not AI) ───────────────────────────────
function understand(text: string): Cmd | null {
  const q = norm(text); if (!q.trim()) return null;
  const all = commands();
  // whole-word match, so a one-letter project name ("S") does not match every sentence containing "s"
  const words = (x: string) => ` ${x.replace(/[^a-z0-9]+/g, " ").trim()} `;
  const wq = words(q);
  // knowledge intent ("find / show / list … notes / reports / documents") → demo knowledge search (rule-based)
  if (/(\bbul\b|\bara\b|goster|listele|\bfind\b|\bshow\b|\blist\b|\bsearch\b)/.test(q) && /(not|rapor|belge|dokuman|note|report|document|proje|project)/.test(q))
    return { id: "nl.know", group: "cmd.group.nl", icon: "knowledge", label: `${t("nav.knowledge")}: “${text.trim()}”`, sub: t("kn.ruleNote"), run: () => router.go(`#/knowledge/search/${encodeURIComponent(text.trim())}`) };
  // Phase 01B.3 rules (still local rules, not AI)
  if (/(\bneden\b|\bwhy\b|\bnasil\b|\bhow\b|\bhangi\b|\bwhich\b|ozetle|summari|hazirla|prepare|kullanilmayan|unused)/.test(q) || /\?\s*$/.test(text)) return { id: "nl.ask", group: "cmd.group.nl", icon: "assistant", label: `${t("nav.assistant")}: “${text.trim()}”`, sub: t("as.noLlm"), run: () => router.go(`#/assistant/ask/${encodeURIComponent(text.trim())}`) };
  if (/(otomasyon|automation|workflow|\bakis)/.test(q)) return all.find((c) => c.id === "nav.automations")!;
  if (/(zaman cizelgesi|timeline|gecmis|history|bugun ne yaptim|what did i do)/.test(q)) return all.find((c) => c.id === "p.tlToday")!;
  if (/(haftalik|weekly)/.test(q)) return all.find((c) => c.id === "p.tlWeek")!;
  if (/(\bayar|\bsettings\b|\btercih|preference|kisayol|shortcut)/.test(q)) return all.find((c) => c.id === (/(kisayol|shortcut)/.test(q) ? "p.seKeys" : "nav.settings"))!;
  if (/(odak|focus|pomodoro)/.test(q) && /(baslat|start|ac\b|begin)/.test(q)) return all.find((c) => c.id === (/\b50\b/.test(q) ? "p.focus50" : "p.focus25"))!;
  if (/(islem|process)/.test(q)) return all.find((c) => c.id === "i.procs")!;
  if (/(docker|kapsayici|container)/.test(q)) return all.find((c) => c.id === "i.docker")!;
  if (/(atlas|ekosistem|ecosystem)/.test(q)) return all.find((c) => c.id === "nav.atlas")!;
  if (/(prompt)/.test(q)) return all.find((c) => c.id === "i.prompts")!;
  if (/(\bai\b|yapay zeka|ofis|office|claude|codex|gemini)/.test(q)) return all.find((c) => c.id === "i.office")!;
  if (/(depolama|storage|\bdisk\b|treemap)/.test(q)) return all.find((c) => c.id === "i.map")!;
  if (/(donanim|hardware|\bsistem\b|\bsystem\b|gpu|cpu|ram)/.test(q)) return all.find((c) => c.id === "i.explode")!;
  if (isNative) {
    // live project + supported verb → the matching typed action (unsupported phrases fall through, never executed)
    const lp = projectsState().projects.find((p) => !p.hidden && words(norm(p.name)).trim() && wq.includes(words(norm(p.name))));
    if (lp) {
      const verb = /(klasor|folder|explorer|gezgin)/.test(q) ? "pf" : /(git|branch|dal|commit)/.test(q) ? "pg" : /(surec|process|calisan|running|port)/.test(q) ? "pr" : /(ide|vs ?code|editor|visual studio|rider|pycharm|unity)/.test(q) ? "pi" : "p";
      return all.find((c) => c.id === `${verb}.${lp.id}`) ?? null;
    }
  } else {
    const proj = projects.find((p) => wq.includes(words(norm(p.name))) || wq.includes(words(p.id)));
    if (proj) return all.find((c) => c.id === `p.${proj.id}`)!;
  }
  if (/(odak|focus|konsantr)/.test(q)) return all.find((c) => c.id === "a.focus")!;
  if (/(temizle|clean|onbellek|cache)/.test(q)) return all.find((c) => c.id === "a.cleanup")!;
  if (/(acik tema|light|aydinlik|tema(yi)? ac)/.test(q)) return { id: "nl.light", group: "cmd.group.nl", icon: "settings", label: t("set.theme") + ": " + t("set.light"), run: () => store.set({ theme: "light" }) };
  if (/(koyu|dark|karanlik)/.test(q)) return { id: "nl.dark", group: "cmd.group.nl", icon: "settings", label: t("set.theme") + ": " + t("set.dark"), run: () => store.set({ theme: "dark" }) };
  if (/(english|ingilizce)/.test(q)) return { id: "nl.en", group: "cmd.group.nl", icon: "settings", label: "Language: English", run: () => store.set({ lang: "en" }) };
  if (/(turkce|turkish)/.test(q)) return { id: "nl.tr", group: "cmd.group.nl", icon: "settings", label: "Dil: Türkçe", run: () => store.set({ lang: "tr" }) };
  if (/(oyun|game)/.test(q)) return all.find((c) => c.id === "ws.gamedev")!;
  if (/(ders|study|calis(ma)? plan|sinav)/.test(q)) return all.find((c) => c.id === "ws.study")!;
  if (/(gelistir|develop|kod|code)/.test(q)) return all.find((c) => c.id === "wsl.dev") ?? all.find((c) => c.id === "ws.development")!;
  if (/(calisma alan|workspace|oda|room)/.test(q)) return all.find((c) => c.id === "nav.workspaces")!;
  if (/(proje|project)/.test(q)) return all.find((c) => c.id === "nav.projects")!;
  if (/(ana (ekran|alan|sayfa)|home|giris)/.test(q)) return all.find((c) => c.id === "nav.home")!;
  return null;
}

// ── UI ───────────────────────────────────────────────────────────────────
let scrim: HTMLElement | null = null; let opener: HTMLElement | null = null;
let mode: "search" | "nl" = "search"; let visible: Cmd[] = []; let active = 0; let riskFor: Cmd | null = null;

export const commandOpen = () => !!scrim;
export function openCommand(from?: HTMLElement | null) {
  if (scrim) return;
  // native: read S's project records once (no scan); the list re-renders when they arrive
  if (isNative && !projectsState().loaded) void reloadProjects().then(() => { if (scrim) render(); });
  if (isNative && !workspacesState().loaded) void reloadWorkspaces().then(() => { if (scrim) render(); });
  if (isNative && !aiState().loaded) void reloadAi().then(() => { if (scrim) render(); });
  if (isNative && !autoState().loaded) void reloadAuto().then(() => { if (scrim) render(); });
  opener = from ?? (document.activeElement as HTMLElement); mode = "search"; riskFor = null;
  scrim = document.createElement("div"); scrim.className = "cmd-scrim";
  scrim.innerHTML = `<div class="cmd" role="dialog" aria-modal="true" aria-label="S Command">
    <div class="cmd__top"><svg class="i" aria-hidden="true"><use href="#i-search"/></svg>
      <input id="cmd-input" type="text" role="combobox" aria-expanded="true" aria-controls="cmd-list" aria-autocomplete="list" autocomplete="off" spellcheck="false">
      <div class="seg cmd__mode" role="radiogroup" aria-label="Mode"><button type="button" role="radio" data-m="search"></button><button type="button" role="radio" data-m="nl"></button></div></div>
    <p class="cmd__note" id="cmd-note" hidden></p>
    <ul class="cmd__list" id="cmd-list" role="listbox"></ul>
    <div class="cmd__foot"></div></div>`;
  document.body.append(scrim);
  const input = $<HTMLInputElement>("#cmd-input", scrim)!;
  input.addEventListener("input", () => { riskFor = null; render(); });
  scrim.addEventListener("mousedown", (e) => { if (e.target === scrim) closeCommand(); });
  $(".cmd__mode", scrim)!.addEventListener("click", (e) => { const b = (e.target as Element).closest("button"); if (b) { mode = b.dataset.m as typeof mode; riskFor = null; render(); input.focus(); } });
  scrim.addEventListener("keydown", onKey);
  render(); input.focus();
  animate($(".cmd", scrim)!, [{ opacity: 0, transform: "translateY(-8px) scale(.985)" }, { opacity: 1, transform: "none" }], "smooth");
}
export function closeCommand() { scrim?.remove(); scrim = null; opener?.focus?.(); }

function onKey(e: KeyboardEvent) {
  if (!scrim) return;
  if (riskFor) {
    if (e.key === "Escape") { e.preventDefault(); riskFor = null; render(); $<HTMLInputElement>("#cmd-input", scrim)!.focus(); }
    return; // buttons in the risk panel handle themselves
  }
  if (e.key === "Escape") { e.preventDefault(); closeCommand(); }
  else if (e.key === "ArrowDown") { e.preventDefault(); if (visible.length) select((active + 1) % visible.length); }
  else if (e.key === "ArrowUp") { e.preventDefault(); if (visible.length) select((active - 1 + visible.length) % visible.length); }
  else if (e.key === "Enter") { e.preventDefault(); run(visible[active]); }
  else if (e.key === "Tab") { e.preventDefault(); mode = mode === "search" ? "nl" : "search"; render(); $<HTMLInputElement>("#cmd-input", scrim)!.focus(); }
}

function select(i: number) {
  active = i;
  $$(".cmd__opt", scrim!).forEach((o) => o.setAttribute("aria-selected", String(o.id === `cmd-opt-${i}`)));
  $("#cmd-input", scrim!)!.setAttribute("aria-activedescendant", `cmd-opt-${i}`);
  $(`#cmd-opt-${i}`, scrim!)?.scrollIntoView({ block: "nearest" });
}

function run(c?: Cmd) {
  if (!c) return;
  if (c.risky) { riskFor = c; render(); ($(".risk .btn", scrim!) as HTMLElement | null)?.focus(); return; }
  const rec = [c.id, ...store.get().recentCommands.filter((x) => x !== c.id)].slice(0, 5);
  store.set({ recentCommands: rec });
  if (c.proto || !c.run) { closeCommand(); toast(t("cmd.protoToast", { label: c.label })); return; }
  closeCommand(); c.run();
}

function render() {
  if (!scrim) return;
  const input = $<HTMLInputElement>("#cmd-input", scrim)!; const q = input.value; const list = $("#cmd-list", scrim)!;
  input.placeholder = t(mode === "nl" ? "cmd.nlPlaceholder" : "cmd.placeholder");
  $$("[data-m]", scrim).forEach((b) => { b.setAttribute("aria-checked", String(b.dataset.m === mode)); b.textContent = b.dataset.m === "nl" ? t("cmd.nl") : "⌕"; b.setAttribute("aria-label", b.dataset.m === "nl" ? t("cmd.nl") : "Search"); });
  const note = $("#cmd-note", scrim)!; note.hidden = mode !== "nl"; note.textContent = t("cmd.nlNote");
  $(".cmd__foot", scrim)!.innerHTML = `<span><kbd>↑</kbd><kbd>↓</kbd> ${esc(t("cmd.hint.nav"))}</span><span><kbd>Enter</kbd> ${esc(t("cmd.hint.run"))}</span><span><kbd>Tab</kbd> ${esc(t("cmd.hint.mode"))}</span><span><kbd>Esc</kbd> ${esc(t("cmd.hint.close"))}</span>`;

  if (riskFor) {
    list.innerHTML = `<li class="risk" role="presentation"><h3><svg class="i" aria-hidden="true"><use href="#i-warning"/></svg>${esc(t("cmd.risk.title"))}</h3>
      <p><b>${esc(riskFor.label)}</b><br>${esc(t("cmd.risk.body", { n: 4, size: (21.4).toLocaleString(locale(), { minimumFractionDigits: 1 }) + " GB" }))}</p>
      <ul><li>Cloud Comber/Library · 14,1 GB</li><li>S/spikes/tauri-smoke/src-tauri/target · 4,8 GB</li><li>AFET360/build · 1,9 GB</li><li>%LOCALAPPDATA%/pnpm-cache · 0,6 GB</li></ul>
      <p class="muted">${esc(t("cmd.risk.note"))} · ${esc(t("app.demoData"))}</p>
      <div class="acts"><button type="button" class="btn" data-risk="cancel">${esc(t("cmd.risk.cancel"))}</button><button type="button" class="btn btn--primary" data-risk="ok">${esc(t("cmd.risk.confirm"))}</button></div></li>`;
    list.querySelector('[data-risk="cancel"]')!.addEventListener("click", () => { riskFor = null; render(); input.focus(); });
    list.querySelector('[data-risk="ok"]')!.addEventListener("click", () => { closeCommand(); toast(t("cmd.protoToast", { label: riskFor?.label ?? "" })); });
    return;
  }

  let items: Cmd[] = [];
  if (mode === "nl") {
    const c = q.trim() ? understand(q) : null;
    items = c ? [{ ...c, group: "cmd.group.nl" }] : [];
    if (q.trim() && !c) { list.innerHTML = `<li class="cmd__empty" role="presentation">${esc(t("cmd.nl.unknown"))}</li>`; visible = []; input.removeAttribute("aria-activedescendant"); return; }
  } else {
    const all = commands();
    if (!q.trim()) {
      const rec = store.get().recentCommands.map((id) => all.find((c) => c.id === id)).filter(Boolean) as Cmd[];
      items = [...rec.map((c) => ({ ...c, group: "cmd.group.recent" })), ...all.filter((c) => !rec.includes(c))];
    } else {
      const nq = norm(q);
      items = all.map((c) => ({ c, score: score(nq, norm(`${c.label} ${c.sub ?? ""} ${c.keywords ?? ""}`), norm(c.label)) })).filter((x) => x.score > 0).sort((a, b) => b.score - a.score).map((x) => x.c);
      // Phase 08: local knowledge hits (documents + notes) and a "search in Knowledge" entry
      const kq = q.trim();
      if (isNative && kq.length >= 2 && kq.length <= 200) {
        if (knQ === kq) items = [...items, ...knHits];
        else knSearch(kq);
        if (piQ === kq) items = [...items, ...piHits];
        else piSearch(kq);
        items.push({ id: "kn.search", group: "cmd.group.knowledge", icon: "search", label: t("kl.cmd.search", { q: kq }), sub: t("kl.cmd.sub"), run: () => router.go(`#/knowledge/search/${encodeURIComponent(kq)}`) });
      }
    }
  }
  visible = items;
  if (!items.length) {
    list.innerHTML = q.trim() ? `<li class="cmd__empty" role="presentation">${esc(t("cmd.empty", { q }))}<small>${esc(t("cmd.emptyHint"))}</small></li>` : "";
    input.removeAttribute("aria-activedescendant"); return;
  }
  let group = ""; let html = "";
  items.forEach((c, i) => {
    if (c.group !== group) { group = c.group; html += `<li class="cmd__group" role="presentation">${esc(t(group))}</li>`; }
    const hint = c.proto ? `<span class="tag">${esc(t("cmd.proto"))}</span>` : c.hint && /^[A-Z]/.test(c.hint) && c.hint.length < 14 ? c.hint.split(" ").map((k) => `<kbd>${esc(k)}</kbd>`).join("") : c.hint ? `<span class="tag">${esc(c.hint)}</span>` : "";
    html += `<li class="cmd__opt" role="option" id="cmd-opt-${i}" aria-selected="false" data-i="${i}"><svg class="i" aria-hidden="true"><use href="#i-${c.icon}"/></svg><span class="t">${esc(c.label)}${c.sub ? `<small>${esc(c.sub)}</small>` : ""}</span><span class="h">${hint}</span></li>`;
  });
  list.innerHTML = html;
  $$(".cmd__opt", list).forEach((o) => { o.addEventListener("mousemove", () => select(+o.dataset.i!)); o.addEventListener("click", () => run(visible[+o.dataset.i!])); });
  select(0);
}
function score(q: string, hay: string, label: string) {
  if (label.startsWith(q)) return 100;
  if (hay.includes(q)) return 60;
  let i = 0; for (const ch of hay) if (ch === q[i]) i++;
  return i === q.length ? 20 : 0; // subsequence fuzzy match
}

/** Live automations for S Command (native): pending approvals first, then manual runs of valid workflows. */
function autoCmds(): Cmd[] {
  const st = autoState(); const out: Cmd[] = [];
  for (const p of st.overview?.pending ?? []) out.push({ id: `au.ap.${p.token.slice(0, 8)}`, group: "cmd.group.prod", icon: "permission", label: t("au.cmd.pending", { n: p.workflowName }), sub: t("au.title"), keywords: "onay approval otomasyon", run: () => router.go(`#/automations/editor/${p.workflowId}`) });
  for (const w of st.workflows) if (w.trigger === "manual" && w.valid && !w.damaged) out.push({ id: `au.run.${w.id}`, group: "cmd.group.prod", icon: "play", label: t("au.cmd.run", { n: w.name }), sub: t("au.title"), keywords: "otomasyon calistir run automation workflow", run: () => void runWorkflow(w.id, w.name) });
  return out;
}
