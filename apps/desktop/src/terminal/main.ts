// Phase 22 — S Terminal (separate window, ADR-0032, docs/TERMINAL_SECURITY_MODEL.md). The only surface of S that can
// type into a terminal, and only what the user types, pastes or confirms here.
// - Only visible sessions have an xterm instance. A session that is not shown keeps running in Rust without a renderer.
// - Terminal output is untrusted: titles, links, window operations and clipboard requests (OSC 52) are ignored.
// - Events carry a session id only; the text is fetched with the lease this window holds.
import "../../../../design/tokens/tokens.css";
import "@xterm/xterm/css/xterm.css";
import "./terminal.css";
import spriteRaw from "../../../../design/brand/icons/sprite.svg?raw";
import { Terminal, type ITheme } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { listen } from "@tauri-apps/api/event";
import { commands, type ShellKind, type TermBoot_Serialize as Boot, type TermInfo_Serialize as Info, type TermSettings_Serialize as Settings, type TermShells_Serialize as Shells } from "../ipc/bindings";
import { esc } from "../core/dom";
import { err, setLang, t } from "./i18n";
import { chunks, cleanPaste, needsConfirm, place, prune, type Panes } from "./safe";

const root = document.getElementById("term") as HTMLElement;
const PASTE_MAX = 200_000;
let boot: Boot; let shells: Shells = { shells: [], distros: [] };
let list: Info[] = []; let panes: Panes = { ids: [null], active: 0 };
const views = new Map<string, View>();
const ic = (n: string) => `<svg class="i" aria-hidden="true"><use href="#i-${n}"/></svg>`;
const info = (id: string | null) => list.find((s) => s.id === id);
const current = () => views.get(panes.ids[panes.active] ?? "");

// ── colours: surface, text, cursor and selection from the design tokens; the 16 ANSI colours are fixed per theme ──
const ANSI = {
  dark: { black: "#3a3a3e", red: "#f2777a", green: "#8fc98f", yellow: "#e5c07b", blue: "#7aa8e8", magenta: "#c99bd8", cyan: "#7cc4c4", white: "#d8d8dc", brightBlack: "#7c7c84", brightRed: "#ff9a9c", brightGreen: "#b0e0b0", brightYellow: "#f4d89c", brightBlue: "#a3c5f5", brightMagenta: "#dfbdea", brightCyan: "#a4dede", brightWhite: "#ffffff" },
  light: { black: "#1c1c1e", red: "#b3261e", green: "#2e6b34", yellow: "#7a5a00", blue: "#2457a6", magenta: "#7b3a8c", cyan: "#17686b", white: "#6a6a70", brightBlack: "#55555b", brightRed: "#c4372f", brightGreen: "#387c3f", brightYellow: "#8a6800", brightBlue: "#3169bd", brightMagenta: "#8f4ba1", brightCyan: "#1f7a7d", brightWhite: "#2c2c30" },
};
const dark = () => (boot.settings.colors === "auto" ? boot.dark : boot.settings.colors === "dark");
function theme(): ITheme {
  const c = getComputedStyle(root); const v = (n: string) => c.getPropertyValue(n).trim();
  return { ...ANSI[dark() ? "dark" : "light"], background: v("--s-bg-primary"), foreground: v("--s-text-primary"), cursor: v("--s-accent"), cursorAccent: v("--s-bg-primary"), selectionBackground: dark() ? "#4a4a52" : "#c9c9d0" };
}

// ── one visible session ──
class View {
  id: string;
  el = document.createElement("div");
  term: Terminal; fit = new FitAddon(); find = new SearchAddon();
  lease = ""; ready = false; dead = false;
  private reading = false; private again = false; private sending: Promise<unknown> = Promise.resolve();
  private ro = new ResizeObserver(() => this.refit()); private size = "";
  constructor(id: string) {
    this.id = id; this.el.className = "tw-x";
    const s = boot.settings;
    this.term = new Terminal({
      fontFamily: getComputedStyle(root).getPropertyValue("--s-font-mono"), fontSize: s.fontSize, lineHeight: 1.2, scrollback: s.scrollback, theme: theme(), minimumContrastRatio: 4.5,
      cursorBlink: false, allowProposedApi: true, windowsPty: { backend: "conpty", buildNumber: 22621 },
      // OSC 8: a program chooses both the text and the target of a link, so S opens none of them
      linkHandler: { activate: () => toast(t("tw.link")) },
    });
    // a program may not read or change the Windows clipboard
    this.term.parser.registerOscHandler(52, () => true);
    this.term.loadAddon(this.fit); this.term.loadAddon(this.find);
    this.term.attachCustomKeyEventHandler((e) => !shortcut(e, true));
    this.term.onData((d) => this.send(d));
    this.term.onBinary((d) => this.send(d));
    // capture: xterm's own paste handler must not see the raw text
    this.el.addEventListener("paste", (e) => { e.preventDefault(); e.stopImmediatePropagation(); void this.paste(e.clipboardData?.getData("text/plain") ?? ""); }, true);
    this.el.addEventListener("contextmenu", (e) => { e.preventDefault(); palette(); });
  }
  async start(host: HTMLElement) {
    host.append(this.el); this.term.open(this.el); this.fit.fit();
    try {
      const a = await commands.terminalAttach(this.id);
      if (this.dead) { void commands.terminalDetach(this.id, a.lease).catch(() => {}); return; }
      this.lease = a.lease;
      if (a.truncated) this.term.write(`\x1b[2m${t("tw.cut")}\x1b[0m\r\n`);
      // Old output can contain questions to the terminal (cursor position …). Input stays closed while it is drawn, so
      // the answers are not typed into the shell a second time.
      await new Promise<void>((ok) => this.term.write(a.replay, ok));
      if (this.dead) return;
      this.ready = true; this.ro.observe(this.el); this.refit(); void this.pull();
    } catch (e) { if (!this.dead) toast(err(e)); }
  }
  /** Fetch output; the next piece is asked for only after xterm has drawn this one. */
  async pull() {
    if (!this.ready || this.dead) return;
    if (this.reading) { this.again = true; return; }
    this.reading = true;
    try {
      do {
        this.again = false;
        const r = await commands.terminalRead(this.id, this.lease);
        if (r.data && !this.dead) await new Promise<void>((ok) => this.term.write(r.data, ok));
        if (r.more) this.again = true;
      } while (this.again && !this.dead);
    } catch { /* closed, or shown elsewhere: the next list update settles it */ }
    this.reading = false;
  }
  send(d: string) {
    if (!this.ready || this.dead || info(this.id)?.state !== "running") return;
    // one after the other: keys must arrive in the order they were pressed
    for (const c of chunks(d)) this.sending = this.sending.then(() => commands.terminalWrite(this.id, this.lease, c)).catch((e) => { if (!this.dead) toast(err(e)); });
  }
  async paste(raw: string) {
    const s = cleanPaste(raw);
    if (!s) return;
    if (s.length > PASTE_MAX) return toast(t("tw.paste.big"));
    if (needsConfirm(s)) {
      const ok = await ask(t("tw.paste.t"), `<p>${esc(t("tw.paste.d"))}</p><pre>${esc(s.slice(0, 4000))}${s.length > 4000 ? "\n…" : ""}</pre>`, [["ok", t("tw.paste.ok"), true]]);
      if (ok !== "ok" || this.dead) return;
    }
    this.term.paste(s); this.term.focus();
  }
  refit() {
    if (this.dead || !this.el.clientWidth) return;
    this.fit.fit();
    const k = `${this.term.cols}x${this.term.rows}`;
    if (!this.ready || k === this.size) return;
    this.size = k;
    void commands.terminalResize(this.id, this.lease, this.term.cols, this.term.rows).catch(() => {});
  }
  apply() { const s = boot.settings; this.term.options.theme = theme(); this.term.options.fontSize = s.fontSize; this.term.options.scrollback = s.scrollback; this.refit(); }
  stop() {
    this.dead = true; this.ro.disconnect();
    if (this.lease) void commands.terminalDetach(this.id, this.lease).catch(() => {});
    this.term.dispose(); this.el.remove();
  }
}

// ── layout ──
const BAR = [["new", "plus", "tw.new", "Ctrl+Shift+T"], ["split", "grid", "tw.split", "Ctrl+Shift+D"], ["find", "search", "tw.find", "Ctrl+Shift+F"], ["menu", "command", "tw.menu", "Ctrl+Shift+P"], ["settings", "settings", "tw.settings", ""]];
function layout() {
  root.innerHTML = `<header class="tw-bar"><div class="tw-tabs" role="tablist" aria-label="${esc(t("tw.tabs"))}"></div>
    <div class="tw-acts">${BAR.map(([a, i, k, s]) => `<button type="button" data-a="${a}" title="${esc(t(k) + (s ? ` (${s})` : ""))}" aria-label="${esc(t(k))}">${ic(i)}</button>`).join("")}</div></header>
    <form class="tw-find" role="search" hidden><input type="search" aria-label="${esc(t("tw.find.ph"))}" placeholder="${esc(t("tw.find.ph"))}"><span role="status"></span><button type="button" data-a="prev">${esc(t("tw.find.prev"))}</button><button type="submit">${esc(t("tw.find.next"))}</button><button type="button" data-a="findClose">${esc(t("tw.find.close"))}</button></form>
    <main class="tw-panes"></main><footer class="tw-foot"></footer><div class="tw-toast" role="status" aria-live="polite"></div>`;
  const f = root.querySelector(".tw-find") as HTMLFormElement;
  f.addEventListener("submit", (e) => { e.preventDefault(); search(1); });
  f.addEventListener("keydown", (e) => { if (e.key === "Escape") act("findClose"); });
}
function draw() {
  panes = prune(panes, list.map((s) => s.id));
  const keep = new Set(panes.ids.filter(Boolean) as string[]);
  for (const [id, v] of views) if (!keep.has(id)) { v.stop(); views.delete(id); }
  const host = root.querySelector(".tw-panes") as HTMLElement;
  const key = list.length ? panes.ids.join("|") : "none";
  if (host.dataset.key !== key) {
    host.dataset.key = key;
    if (!list.length) { host.innerHTML = opener(); (host.querySelector("select") as HTMLElement | null)?.focus(); }
    else {
      host.querySelector(".tw-empty")?.remove();
      const slots = panes.ids.map((id, i) => {
        let s = host.children[i] as HTMLElement | undefined;
        if (!s) { s = document.createElement("section"); s.className = "tw-pane"; host.append(s); s.addEventListener("focusin", () => { if (panes.active !== i) { panes = { ...panes, active: i }; chrome(); } }); }
        s.dataset.id = id ?? ""; return s;
      });
      slots.forEach((s, i) => {
        const id = panes.ids[i]; if (!id) return;
        const v = views.get(id);
        if (v) { if (v.el.parentElement !== s) { s.append(v.el); v.refit(); } } else { const n = new View(id); views.set(id, n); void n.start(s); }
      });
      while (host.children.length > slots.length) host.lastElementChild?.remove();
      focus();
    }
  }
  chrome();
}
const focus = () => { if (!document.querySelector("dialog[open]")) current()?.term.focus(); };
/** Tabs and status line: they change often and never touch the terminals. */
function chrome() {
  const id = panes.ids[panes.active];
  const tabs = root.querySelector(".tw-tabs") as HTMLElement;
  const had = tabs.contains(document.activeElement);
  tabs.innerHTML = list.map((s) => `<span class="tw-tab" role="presentation" data-state="${esc(s.state)}"${panes.ids.includes(s.id) ? " data-shown" : ""}><button type="button" role="tab" aria-selected="${s.id === id}" tabindex="${s.id === id ? 0 : -1}" data-tab="${esc(s.id)}" title="${esc(s.title)}"><i class="tw-dot" aria-hidden="true"></i><span class="tw-tab__n">${esc(s.title)}</span><span class="sr-only">${esc(t(`tw.${s.state}`))}</span></button><button type="button" class="tw-tab__x" data-x="${esc(s.id)}" tabindex="-1" aria-label="${esc(`${t("tw.close")}: ${s.title}`)}">${ic("close")}</button></span>`).join("");
  if (had) (tabs.querySelector('[aria-selected="true"]') as HTMLElement | null)?.focus();
  [...root.querySelectorAll<HTMLElement>(".tw-pane")].forEach((p, i) => p.toggleAttribute("data-active", panes.ids.length > 1 && i === panes.active));
  const sp = root.querySelector('[data-a="split"]') as HTMLButtonElement;
  const k = panes.ids.length > 1 ? "tw.unsplit" : "tw.split"; sp.title = `${t(k)} (Ctrl+Shift+D)`; sp.setAttribute("aria-label", t(k));
  const s = info(id);
  const st = !s ? "" : s.state === "exited" ? (s.exitCode == null ? t("tw.exitUnknown") : t("tw.exit", { c: s.exitCode })) : t(`tw.${s.state}`);
  (root.querySelector(".tw-foot") as HTMLElement).innerHTML = s ? `<span>${esc(t(`tw.s.${s.shell}`))}</span><span data-state="${esc(s.state)}">${esc(st)}</span>${s.programs.length ? `<span class="tw-foot__p">${esc(s.programs.slice(0, 4).join(", "))}</span>` : ""}${s.memoryBytes ? `<span title="${esc(t("tw.memTip"))}">${esc(t("tw.mem", { m: Math.round(s.memoryBytes / 1048576) }))}</span>` : ""}<span class="tw-foot__h">${esc(t("tw.hint"))}</span>` : "";
}
function opener(project = ""): string {
  const usable = shells.shells.filter((s) => s.shell !== "githubLogin");
  const first = usable.find((s) => s.available)?.shell;
  return `<form class="tw-empty" data-open="1"><h1>${esc(t(list.length ? "tw.new" : "tw.empty.t"))}</h1><p>${esc(t("tw.empty.d"))}</p>
    <label>${esc(t("tw.shell"))}<select name="shell">${usable.map((s) => `<option value="${esc(s.shell)}"${s.available ? "" : " disabled"}${s.shell === first ? " selected" : ""}>${esc(t(`tw.s.${s.shell}`))}${s.available ? "" : ` — ${esc(t(s.reason ?? "errors.internal"))}`}</option>`).join("")}</select></label>
    <label data-for="wsl" hidden>${esc(t("tw.distro"))}<select name="distro">${shells.distros.map((d) => `<option>${esc(d)}</option>`).join("")}</select></label>
    <label>${esc(t("tw.project"))}<select name="project"><option value="">${esc(t("tw.noProject"))}</option>${boot.projects.map((p) => `<option value="${esc(p.id)}"${p.id === project ? " selected" : ""}>${esc(p.name)}</option>`).join("")}</select></label>
    <div class="tw-btns"><button type="submit" class="tw-pri">${esc(t("tw.open"))}</button></div></form>`;
}

// ── actions ──
const guess = () => { const v = current(); const f = boot.settings.fontSize; return v ? [v.term.cols, v.term.rows] : [Math.max(40, Math.floor(innerWidth / (f * 0.62))), Math.max(10, Math.floor((innerHeight - 90) / (f * 1.5)))]; };
async function open(shell: ShellKind, projectId: string | null, distro: string | null = null, split = false) {
  const [c, r] = guess();
  try {
    const s = await commands.terminalOpen({ shell, projectId, distro: shell === "wsl" ? distro : null, venv: null }, c, r);
    if (!info(s.id)) list = [...list, s];
    panes = split ? { ids: [panes.ids[0], s.id], active: 1 } : place(panes, s.id);
    draw();
  } catch (e) { toast(err(e)); }
}
async function close(id: string) {
  await reload(); // what runs right now decides whether the user is asked
  const s = info(id); if (!s) return;
  if (s.state !== "exited" && s.programs.length && (await ask(t("tw.busy.t"), `<p>${esc(t("tw.busy.d", { p: s.programs.slice(0, 6).join(", ") }))}</p>`, [["ok", t("tw.busy.ok"), true]])) !== "ok") return;
  try {
    const r = await commands.terminalClose(id);
    if (r.forceToken && (await ask(t("tw.force.t"), `<p>${esc(t("tw.force.d"))}</p>`, [["ok", t("tw.force.ok"), true]], t("tw.force.no"))) === "ok") await commands.terminalExecuteKill(r.forceToken);
  } catch (e) { toast(err(e)); }
  await reload();
}
async function rename(id: string) {
  const s = info(id); if (!s) return;
  let name = s.title;
  const r = await ask(t("tw.rename"), `<label>${esc(t("tw.name"))}<input name="n" maxlength="60" value="${esc(name)}"></label>`, [["ok", t("tw.save"), true]], undefined, (d) => { name = (d.querySelector("input") as HTMLInputElement).value.trim(); });
  if (r === "ok" && name) { await commands.terminalRename(id, name).catch((e) => toast(err(e))); await reload(); }
}
async function save(p: Partial<Settings>) {
  try { boot.settings = await commands.terminalSetSettings({ ...boot.settings, ...p }); look(); } catch (e) { toast(err(e)); }
}
async function settings() {
  const s = boot.settings; let n: Partial<Settings> = {};
  const r = await ask(t("tw.settings"), `<label>${esc(t("tw.font"))}<input type="number" name="f" min="9" max="28" value="${s.fontSize}"></label>
    <label>${esc(t("tw.colors"))}<select name="c">${(["auto", "dark", "light"] as const).map((c) => `<option value="${c}"${c === s.colors ? " selected" : ""}>${esc(t(`tw.colors.${c}`))}</option>`).join("")}</select></label>
    <label>${esc(t("tw.scrollback"))}<input type="number" name="b" min="200" max="20000" step="100" value="${s.scrollback}"></label>
    <label class="tw-chk"><input type="checkbox" name="q"${s.askOnQuit ? " checked" : ""}><span>${esc(t("tw.ask"))}<small>${esc(t("tw.ask.d"))}</small></span></label>`, [["ok", t("tw.save"), true]], undefined, (d) => {
    const g = (k: string) => d.querySelector(`[name="${k}"]`) as HTMLInputElement;
    n = { fontSize: Math.round(Number(g("f").value)) || s.fontSize, colors: g("c").value as Settings["colors"], scrollback: Math.round(Number(g("b").value)) || s.scrollback, askOnQuit: g("q").checked };
  });
  if (r === "ok") await save({ ...n, fontSize: Math.max(1, n.fontSize ?? 13), scrollback: Math.max(1, n.scrollback ?? 5000) });
}
function copy() {
  const s = current()?.term.getSelection(); if (!s) return;
  const on = (e: ClipboardEvent) => { e.preventDefault(); e.stopImmediatePropagation(); e.clipboardData?.setData("text/plain", s); };
  document.addEventListener("copy", on, { capture: true, once: true });
  if (document.execCommand("copy")) toast(t("tw.copied"));
  document.removeEventListener("copy", on, true);
}
async function share() {
  const s = current()?.term.getSelection().trim();
  if (!s) return toast(t("tw.share.none"));
  await commands.terminalShare(s).catch((e) => toast(err(e)));
}
function search(dir: 1 | -1) {
  const v = current(); const f = root.querySelector(".tw-find") as HTMLFormElement; const q = (f.querySelector("input") as HTMLInputElement).value;
  if (!v || !q) return;
  const hit = dir > 0 ? v.find.findNext(q) : v.find.findPrevious(q);
  (f.querySelector("[role=status]") as HTMLElement).textContent = hit ? "" : t("tw.find.none");
}
function newDialog(split = false) {
  const d = document.createElement("dialog"); d.className = "tw-dlg"; d.innerHTML = opener(info(panes.ids[panes.active])?.projectId ?? ""); document.body.append(d);
  d.addEventListener("close", () => { d.remove(); focus(); });
  d.addEventListener("submit", (e) => { e.preventDefault(); const f = new FormData(e.target as HTMLFormElement); d.close(); void open(f.get("shell") as ShellKind, (f.get("project") as string) || null, f.get("distro") as string | null, split); });
  d.addEventListener("change", wslField); d.showModal();
}
function wslField(e: Event) { const s = e.target as HTMLSelectElement; if (s.name === "shell") (s.form?.querySelector('[data-for="wsl"]') as HTMLElement).hidden = s.value !== "wsl"; }
function step(n: number) { if (!list.length) return; const i = list.findIndex((s) => s.id === panes.ids[panes.active]); panes = place(panes, list[(i + n + list.length) % list.length].id); draw(); focus(); }
function act(a: string) {
  const id = panes.ids[panes.active]; const f = root.querySelector(".tw-find") as HTMLFormElement;
  switch (a) {
    case "new": if (list.length) newDialog(); break;
    case "split":
      if (panes.ids.length > 1) { panes = { ids: [panes.ids[panes.active]], active: 0 }; draw(); focus(); }
      else if (list.length > 1) { const other = list.find((s) => s.id !== id); if (other) { panes = { ids: [id, other.id], active: 1 }; draw(); focus(); } }
      else if (list.length) newDialog(true);
      break;
    case "find": if (id) { f.hidden = false; (f.querySelector("input") as HTMLInputElement).select(); } break;
    case "findClose": f.hidden = true; current()?.find.clearDecorations(); focus(); break;
    case "prev": search(-1); break;
    case "menu": palette(); break;
    case "settings": void settings(); break;
    case "close": if (id) void close(id); break;
    case "rename": if (id) void rename(id); break;
    case "copy": copy(); break;
    case "selectAll": current()?.term.selectAll(); break;
    case "clear": current()?.term.clear(); break;
    case "share": void share(); break;
    case "next": step(1); break;
    case "bigger": void save({ fontSize: boot.settings.fontSize + 1 }); break;
    case "smaller": void save({ fontSize: boot.settings.fontSize - 1 }); break;
  }
}
const SHIFT: Record<string, string> = { t: "new", d: "split", f: "find", p: "menu", w: "close", c: "copy", k: "clear" };
const PLAIN: Record<string, string> = { "+": "bigger", "=": "bigger", "-": "smaller" };
/** Window shortcuts. Everything else belongs to the program in the terminal. */
function shortcut(e: KeyboardEvent, inTerm = false): boolean {
  if (e.type !== "keydown" || !e.ctrlKey || e.altKey || e.metaKey) return false;
  const k = e.key.toLowerCase();
  // the browser turns this into a paste event, which is cleaned and, for several lines, confirmed
  if (inTerm && k === "v") return true;
  if (inTerm && k === "c" && !e.shiftKey && current()?.term.hasSelection()) { e.preventDefault(); copy(); current()?.term.clearSelection(); return true; }
  if (k === "tab") { e.preventDefault(); step(e.shiftKey ? -1 : 1); return true; }
  const a = (e.shiftKey ? SHIFT : PLAIN)[k];
  if (!a) return false;
  e.preventDefault(); act(a); return true;
}

// ── dialogs ──
/** `body` is HTML: every value in it must be escaped by the caller. Resolves to "" when the user cancels. */
function ask(title: string, body: string, buttons: [string, string, boolean][], cancel = t("tw.cancel"), read?: (d: HTMLDialogElement) => void): Promise<string> {
  return new Promise((ok) => {
    const d = document.createElement("dialog"); d.className = "tw-dlg";
    d.innerHTML = `<form method="dialog"><h2>${esc(title)}</h2>${body}<div class="tw-btns"><button value="" type="submit" formnovalidate>${esc(cancel)}</button>${buttons.map(([v, l, p]) => `<button value="${esc(v)}" type="submit"${p ? ' class="tw-pri"' : ""}>${esc(l)}</button>`).join("")}</div></form>`;
    // Enter in a field means the main button, not "cancel"
    d.addEventListener("keydown", (e) => { if (e.key === "Enter" && e.target instanceof HTMLInputElement) { e.preventDefault(); (d.querySelector(".tw-pri") as HTMLButtonElement).click(); } });
    d.addEventListener("close", () => { read?.(d); d.remove(); focus(); ok(d.returnValue); });
    document.body.append(d); d.showModal();
    (d.querySelector("input,select") as HTMLElement | null)?.focus();
  });
}
const PALETTE = [["new", "Ctrl+Shift+T"], ["split", "Ctrl+Shift+D"], ["find", "Ctrl+Shift+F"], ["copy", "Ctrl+Shift+C"], ["selectAll", ""], ["share", ""], ["clear", "Ctrl+Shift+K"], ["rename", ""], ["next", "Ctrl+Tab"], ["bigger", "Ctrl++"], ["smaller", "Ctrl+-"], ["settings", ""], ["close", "Ctrl+Shift+W"]];
function palette() {
  if (document.querySelector("dialog[open]")) return;
  type Item = [string, string, () => void];
  const items: Item[] = [
    ...PALETTE.map(([a, k]): Item => [t(a === "split" && panes.ids.length > 1 ? "tw.unsplit" : `tw.${a}`), k, () => act(a)]),
    ...list.map((s): Item => [s.title, t(`tw.${s.state}`), () => { panes = place(panes, s.id); draw(); focus(); }]),
  ];
  const d = document.createElement("dialog"); d.className = "tw-dlg tw-pal";
  d.innerHTML = `<input type="text" role="combobox" aria-expanded="true" aria-controls="tw-pl" aria-label="${esc(t("tw.palette.ph"))}" placeholder="${esc(t("tw.palette.ph"))}"><ul id="tw-pl" role="listbox" aria-label="${esc(t("tw.menu"))}"></ul>`;
  const inp = d.querySelector("input") as HTMLInputElement; const ul = d.querySelector("ul") as HTMLElement; let sel = 0; let hits = items;
  const paint = () => {
    const q = inp.value.trim().toLocaleLowerCase(); hits = items.filter((i) => i[0].toLocaleLowerCase().includes(q)); sel = Math.max(0, Math.min(sel, hits.length - 1));
    ul.innerHTML = hits.map((h, i) => `<li role="option" id="tw-o${i}" aria-selected="${i === sel}" data-i="${i}"><span>${esc(h[0])}</span><kbd>${esc(h[1])}</kbd></li>`).join("");
    inp.setAttribute("aria-activedescendant", hits.length ? `tw-o${sel}` : ""); ul.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  };
  const run = () => { const h = hits[sel]; d.close(); d.remove(); h?.[2](); };
  inp.addEventListener("input", () => { sel = 0; paint(); });
  d.addEventListener("keydown", (e) => { const n = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0; if (n) { e.preventDefault(); sel += n; paint(); } else if (e.key === "Enter") { e.preventDefault(); run(); } });
  ul.addEventListener("click", (e) => { const li = (e.target as HTMLElement).closest<HTMLElement>("[data-i]"); if (li) { sel = Number(li.dataset.i); run(); } });
  d.addEventListener("close", () => { d.remove(); focus(); });
  document.body.append(d); paint(); d.showModal(); inp.focus();
}
let toastTimer = 0;
function toast(s: string) { const e = root.querySelector(".tw-toast") as HTMLElement; e.textContent = s; clearTimeout(toastTimer); toastTimer = window.setTimeout(() => { e.textContent = ""; }, 4000); }

// ── data ──
function look() {
  setLang(boot.lang); document.documentElement.dataset.theme = dark() ? "dark" : "light";
  for (const v of views.values()) v.apply();
}
async function reload() { list = await commands.terminalList().catch(() => list); draw(); }
/** Programs start and end without an event of their own, but not without output: refresh the status line once after it. */
let quiet = 0;
function drew() { if (!quiet) quiet = window.setTimeout(async () => { list = await commands.terminalList().catch(() => list); quiet = 0; chrome(); }, 1500); }
let pending = 0;
function changed() {
  if (pending) return;
  pending = window.setTimeout(async () => {
    pending = 0;
    const b = await commands.terminalBoot().catch(() => null);
    if (b) {
      const key = (x: Boot) => JSON.stringify([x.dark, x.lang, x.settings]);
      const same = key(b) === key(boot); const relabel = b.lang !== boot.lang;
      boot = b;
      if (!same) look();
      if (relabel) { for (const v of views.values()) v.stop(); views.clear(); layout(); }
    }
    await reload();
  }, 120);
}
let closing = false;
async function closeAsked() {
  if (closing) return; closing = true; await reload();
  const n = list.filter((s) => s.state !== "exited").length;
  const r = await ask(t("tw.win.t"), `<p>${esc(t("tw.win.d", { n }))}</p>`, [["end", t("tw.win.end"), false], ["keep", t("tw.win.keep"), true]]);
  closing = false;
  if (!r) return;
  const gone = await commands.terminalCloseWindow(r === "end").catch(() => false);
  if (!gone) { toast(t("tw.win.left")); await reload(); }
}

async function main() {
  const sp = document.createElement("div"); sp.hidden = true; sp.innerHTML = spriteRaw; document.body.prepend(sp);
  // glyphs the brand sprite does not have (same 20-grid, as in components/ui.ts)
  sp.querySelector("svg")!.insertAdjacentHTML("beforeend", `<symbol id="i-plus" viewBox="0 0 20 20"><path d="M10 4.5v11M4.5 10h11"/></symbol><symbol id="i-grid" viewBox="0 0 20 20"><rect x="3.5" y="4" width="13" height="12" rx="1.5"/><path d="M10 4v12"/></symbol><symbol id="i-close" viewBox="0 0 20 20"><path d="m5.5 5.5 9 9M14.5 5.5l-9 9"/></symbol>`);
  [boot, shells, list] = await Promise.all([commands.terminalBoot(), commands.terminalListShells().catch(() => shells), commands.terminalList().catch(() => [])]);
  look(); layout();
  await Promise.all([
    listen<string>("terminal://data", (e) => { const v = views.get(e.payload); if (v) { void v.pull(); drew(); } }),
    listen("terminal://changed", changed),
    listen("terminal://close-requested", () => void closeAsked()),
    listen<string>("terminal://select", async (e) => { await reload(); if (info(e.payload)) { panes = place(panes, e.payload); draw(); focus(); } }),
  ]);
  await document.fonts.load(`${boot.settings.fontSize}px "JetBrains Mono"`).catch(() => {});
  if (boot.select && info(boot.select)) panes = { ids: [boot.select], active: 0 };
  root.addEventListener("click", (e) => {
    const g = (a: string) => (e.target as HTMLElement).closest<HTMLElement>(`[data-${a}]`)?.dataset[a];
    const x = g("x"); if (x) return void close(x);
    const tab = g("tab"); if (tab) { panes = place(panes, tab); draw(); return focus(); }
    const a = g("a"); if (a) act(a);
  });
  root.addEventListener("dblclick", (e) => { const id = (e.target as HTMLElement).closest<HTMLElement>("[data-tab]")?.dataset.tab; if (id) void rename(id); });
  root.addEventListener("change", wslField);
  root.addEventListener("submit", (e) => { const f = e.target as HTMLFormElement; if (!f.dataset.open) return; e.preventDefault(); const d = new FormData(f); void open(d.get("shell") as ShellKind, (d.get("project") as string) || null, d.get("distro") as string | null); });
  document.addEventListener("keydown", (e) => {
    const el = e.target as HTMLElement;
    if (el.closest?.(".xterm")) return;
    if (!document.querySelector("dialog[open]") && shortcut(e)) return;
    if (!el.closest?.("[role=tab]")) return;
    const n = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (n) { e.preventDefault(); step(n); (root.querySelector('[role=tab][aria-selected="true"]') as HTMLElement).focus(); }
    if (e.key === "Delete") act("close");
  });
  // a dropped file or link would otherwise navigate, or type a path the user did not write
  for (const n of ["dragover", "drop"]) document.addEventListener(n, (e) => e.preventDefault());
  draw();
}
void main();
