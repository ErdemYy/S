// Native shell for the main window: custom title bar (drag region + Windows caption buttons), close/quit
// handling, tray navigation, native window title and minimise → "hidden" for rendering. Browser: no-op.
import "../core/i18n-native";
import "../styles/native.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { commands } from "../ipc/bindings";
import { t } from "../core/i18n";
import { esc, $$ } from "../core/dom";
import { animate } from "../core/motion";
import { router } from "../core/router";
import { store } from "../core/store";
import { setNativeHidden, pageHidden } from "../core/visibility";
import { toast } from "../components/ui";
import { kv } from "./kv";
import { runtime } from "./runtime";

const win = getCurrentWindow();
let bar: HTMLElement | null = null;
let dialogOpen = false;

// Segoe Fluent Icons / Segoe MDL2 Assets caption glyphs (system font; the same marks Windows draws)
const GLYPH = { min: "", max: "", restore: "", close: "" };

function renderBar(maximized: boolean) {
  if (!bar) {
    bar = document.createElement("div");
    bar.className = "titlebar";
    bar.setAttribute("data-tauri-drag-region", "");
    // after the content in DOM order: Tab reaches the page first, the caption buttons last (as in Windows apps)
    document.body.append(bar);
    bar.addEventListener("click", (e) => {
      const b = (e.target as Element).closest("[data-win]") as HTMLElement | null; if (!b) return;
      const a = b.dataset.win;
      if (a === "min") void win.minimize(); else if (a === "max") void win.toggleMaximize(); else if (a === "close") void win.close();
    });
  }
  bar.innerHTML = `<div class="wincaps" role="group" aria-label="${esc(t("win.controls"))}">
    <button type="button" class="wincap" data-win="min" aria-label="${esc(t("win.min"))}" data-tip="${esc(t("win.min"))}"><span aria-hidden="true">${GLYPH.min}</span></button>
    <button type="button" class="wincap" data-win="max" aria-label="${esc(t(maximized ? "win.restore" : "win.max"))}" data-tip="${esc(t(maximized ? "win.restore" : "win.max"))}"><span aria-hidden="true">${maximized ? GLYPH.restore : GLYPH.max}</span></button>
    <button type="button" class="wincap wincap--close" data-win="close" aria-label="${esc(t("win.close"))}" data-tip="${esc(t("win.close"))}"><span aria-hidden="true">${GLYPH.close}</span></button></div>`;
  document.documentElement.dataset.maximized = String(maximized);
}

let lastMax = false;
async function syncWindowState() {
  const [maximized, minimized] = await Promise.all([win.isMaximized(), win.isMinimized()]);
  setNativeHidden(minimized); // WebView2 may not report a minimised window as hidden: stop 3D + Focus ticks anyway
  if (maximized !== lastMax || !bar) { lastMax = maximized; renderBar(maximized); }
}

/** Close dialog: keep running in the tray, quit, or cancel. Safe default focus: Cancel. */
function askClose(): Promise<{ action: "tray" | "quit" | "cancel"; remember: boolean }> {
  return new Promise((resolve) => {
    dialogOpen = true;
    const back = document.activeElement as HTMLElement | null;
    const scrim = document.createElement("div"); scrim.className = "dlg-scrim dlg-scrim--native";
    scrim.innerHTML = `<div class="dlg" role="alertdialog" aria-modal="true" aria-labelledby="cl-t" aria-describedby="cl-b">
      <h2 id="cl-t">${esc(t("close.title"))}</h2><div id="cl-b" class="dlg__b"><p>${esc(t("close.body"))}</p></div>
      <label class="dlg__remember"><input type="checkbox" id="cl-rem"> <span>${esc(t("close.remember"))}</span></label>
      <div class="dlg__acts"><button type="button" class="btn btn--ghost" data-r="cancel">${esc(t("close.cancel"))}</button><button type="button" class="btn" data-r="quit">${esc(t("close.quit"))}</button><button type="button" class="btn btn--primary" data-r="tray">${esc(t("close.tray"))}</button></div></div>`;
    document.body.append(scrim);
    const focusables = $$<HTMLElement>("input, button", scrim);
    (scrim.querySelector('[data-r="cancel"]') as HTMLElement).focus();
    animate(scrim.firstElementChild!, [{ opacity: 0, transform: "translateY(8px) scale(.98)" }, { opacity: 1, transform: "none" }], "smooth");
    const done = (action: "tray" | "quit" | "cancel") => {
      const remember = (scrim.querySelector("#cl-rem") as HTMLInputElement).checked && action !== "cancel";
      dialogOpen = false; scrim.remove(); if (document.contains(back)) back?.focus?.(); resolve({ action, remember });
    };
    scrim.addEventListener("click", (e) => { const b = (e.target as Element).closest("[data-r]") as HTMLElement | null; if (b) done(b.dataset.r as "tray" | "quit" | "cancel"); else if (e.target === scrim) done("cancel"); });
    scrim.addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); done("cancel"); }
      if (e.key === "Tab") { const i = focusables.indexOf(document.activeElement as HTMLElement); e.preventDefault(); focusables[(i + (e.shiftKey ? focusables.length - 1 : 1)) % focusables.length].focus(); }
    });
  });
}

async function onCloseRequested(action: string) {
  if (dialogOpen) { void commands.appCloseMain("handling", false); return; }
  await kv.flush(); // everything queued reaches SQLite before the window can go away
  if (action === "tray" || action === "quit") { await commands.appCloseMain(action, false); return; }
  void commands.appCloseMain("handling", false);
  const r = await askClose();
  await kv.flush();
  await commands.appCloseMain(r.action, r.remember);
  if (r.remember) store.setPrefs({ app: { closeAction: r.action as "tray" | "quit" } }); // keep the UI copy in step
}

export async function installNativeShell(setTitleHook: (fn: (title: string) => void) => void) {
  document.documentElement.dataset.native = "true";
  renderBar(false);
  void syncWindowState();
  // Restoring a minimised window at the same size may not emit "resized": also re-check on focus/move/pointer,
  // and — only while minimised — every 2 s, so rendering can never stay frozen after a restore.
  void win.onResized(() => void syncWindowState());
  void win.onMoved(() => void syncWindowState());
  void win.onFocusChanged(() => void syncWindowState());
  window.addEventListener("focus", () => void syncWindowState());
  document.addEventListener("pointermove", () => { if (pageHidden()) void syncWindowState(); }, { passive: true });
  window.setInterval(() => { if (pageHidden() && !document.hidden) void syncWindowState(); }, 2000);
  setTitleHook((title) => void win.setTitle(title));

  void listen<string>("app://close-requested", (e) => void onCloseRequested(e.payload));
  void listen("app://quit-requested", async () => { await kv.flush(); await commands.appQuit(); });
  // Phase 13: "#/command" is not a screen — the Island / global shortcut ask for the S Command palette
  const go = (r: string, replace = false) => { if (r === "#/command") void import("../components/command").then((m) => m.openCommand()); else router.go(r, replace ? { replace: true } : undefined); };
  void listen<string>("app://navigate", (e) => { if (/^#\/[a-z0-9/_.~%-]*$/i.test(e.payload)) go(e.payload); }); // typed routes; "%" only from the Island draft hand-off

  let lastErr = 0;
  window.addEventListener("s:persist-error", () => { if (Date.now() - lastErr > 10_000) { lastErr = Date.now(); toast(t("nat.persistErr")); } });
  store.subscribe((_s, ch) => { if (ch.includes("lang")) renderBar(lastMax); });

  const soft = <T,>(p: Promise<T>) => p.catch(() => null);
  const [info, caps, route] = await Promise.all([soft(commands.appGetInfo()), soft(commands.appGetCapabilities()), soft(commands.appTakePendingRoute())]);
  runtime.info = info; runtime.caps = caps;
  if (route && /^#\/[a-z0-9/_-]*$/i.test(route)) go(route, true);
}
