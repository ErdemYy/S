// Phase 13 — optional native S Dock (default off). Not a taskbar replacement: a small strip of S modules and the
// favourite apps / projects the user placed here. Every item is started by the backend from a validated id
// (registry key / registered project); nothing here holds a path or a command line.
import "../../../../design/tokens/tokens.css";
import "./dock.css";
import spriteRaw from "../../../../design/brand/icons/sprite.svg?raw";
import { listen } from "@tauri-apps/api/event";
import { commands } from "../ipc/bindings";
import type { DeskDock as Dock } from "../ipc/bindings";
import { esc } from "../core/dom";
import { t, setLang } from "./i18n";

const root = document.getElementById("dock")!;
const holder = document.createElement("div"); holder.hidden = true; holder.innerHTML = spriteRaw; document.body.prepend(holder);
const MOD_ICON: Record<string, string> = { home: "home", projects: "projects", workspaces: "workspaces", system: "system", ai: "ai", assistant: "command", focus: "focus", settings: "settings", knowledge: "knowledge", control: "settings", intelligence: "knowledge", atlas: "system", center: "info" };
// (the native sprite has no control / memory / atlas glyphs: the nearest existing ones are used; labels say which)
let d: Dock | null = null;

function render() {
  if (!d) { root.innerHTML = ""; return; }
  setLang(d.lang);
  document.documentElement.dataset.theme = d.dark ? "dark" : "light";
  root.dataset.edge = d.edge;
  root.innerHTML = d.items.map((it) => {
    const mod = it.kind === "module" ? it.id.slice(2) : "";
    const label = it.kind === "module" ? t(it.label) : it.label;
    const glyph = mod ? `<svg class="i" aria-hidden="true"><use href="#i-${MOD_ICON[mod] ?? "app"}"/></svg>`
      : it.kind === "project" ? `<svg class="i" aria-hidden="true"><use href="#i-repo"/></svg>` : `<span class="dk__mono" aria-hidden="true">${esc(label.slice(0, 1).toUpperCase())}</span>`;
    return `<button type="button" class="dk__i" data-id="${esc(it.id)}" data-kind="${esc(it.kind)}" aria-label="${esc(label)}" title="${esc(label)}">${glyph}</button>`;
  }).join("");
}

root.addEventListener("click", async (e) => {
  const b = (e.target as Element).closest<HTMLElement>("[data-id]"); if (!b) return;
  b.setAttribute("aria-busy", "true");
  try { await commands.desktopDockLaunch(b.dataset.id!); }
  catch { b.title = t("dock.launchFailed"); b.dataset.err = "1"; setTimeout(() => { delete b.dataset.err; }, 2500); }
  finally { b.removeAttribute("aria-busy"); }
});

async function boot() {
  await listen<Dock>("desktop://dock", (e) => { d = e.payload; render(); });
  d = await commands.desktopGetDock().catch(() => null);
  render();
}
void boot();
