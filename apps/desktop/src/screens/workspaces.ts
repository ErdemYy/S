// Workspaces — spatial rooms. Development is a live, on-demand-rendered 3D diorama (three.js is
// loaded lazily, only for this room). The other five rooms are pre-rendered concept images built
// from the same kit, so the art direction stays one system.
import { store } from "../core/store";
import { t } from "../core/i18n";
import { esc, $, $$ } from "../core/dom";
import { router, type Route } from "../core/router";
import { animate, reduced, transition } from "../core/motion";
import { toast } from "../components/ui";
import type { SceneApi } from "../three/devScene";
import type { ScreenKind } from "../three/kit";

type RoomId = "development" | "gamedev" | "study" | "creative" | "gaming" | "personal";
const ROOMS: RoomId[] = ["development", "gamedev", "study", "creative", "gaming", "personal"];
type Kind = "app" | "folder" | "site" | "service";
type L = string | { tr: string; en: string };
// PROTOTYPE DATA — illustrative launch sets; nothing is read from or started on this computer.
const OPENS: Record<RoomId, Partial<Record<Kind, L[]>>> = {
  development: { app: ["VS Code", "Windows Terminal", "Claude CLI"], folder: ["C:\\Proje\\S"], site: ["localhost:5174", "GitHub"], service: ["vite :5174", "tauri dev"] },
  gamedev: { app: ["Godot", "Blender", "Unity Hub"], folder: ["C:\\Proje\\Wrong Floor", "C:\\Proje\\Cloud Comber"], site: ["itch.io"] },
  study: { app: ["Obsidian", { tr: "PDF okuyucu", en: "PDF reader" }], folder: [{ tr: "Belgeler\\Ders", en: "Documents\\Courses" }], site: [{ tr: "Ders portalı", en: "Course portal" }] },
  creative: { app: ["Figma", "Affinity Designer"], folder: [{ tr: "Tasarım\\S", en: "Design\\S" }], site: [{ tr: "Referans panosu", en: "Reference board" }] },
  gaming: { app: ["Steam", "Discord"], service: [{ tr: "Oyun modu", en: "Game mode" }] },
  personal: { app: ["Spotify", { tr: "Notlar", en: "Notes" }], folder: [{ tr: "Fotoğraflar", en: "Photos" }] },
};
const KIND_ICON: Record<Kind, string> = { app: "cube", folder: "projects", site: "file", service: "sparkline" };
const lbl = (x: L) => (typeof x === "string" ? x : x[store.get().lang]);

let viewMode: "3d" | "2d" = "3d";

export function mountWorkspaces(view: HTMLElement, route: Route) {
  let roomId = (ROOMS as string[]).includes(route.params.room) ? (route.params.room as RoomId) : "development";
  let scene: SceneApi | null = null; let sceneCanvas: HTMLCanvasElement | null = null; let selected: string | null = null; let loadToken = 0;
  let webgl = true;
  const objIds = ["monitorMain", "monitorSide", "keyboard", "pc", "lamp", "mug", "chair"];
  const screenOf: Record<string, ScreenKind> = { monitorMain: "code", monitorSide: "docs" };
  const lampOn: Record<string, boolean> = { lamp: true };

  const shell = () => {
    view.innerHTML = `<div class="ws">
      <div class="ws__intro" id="ws-intro"></div>
      <section class="stage3d" aria-labelledby="stage-title">
        <div class="stage3d__view" id="stage" data-theme="dark"></div>
        <div class="ws-opens" id="opens"></div>
      </section></div>`;
    renderIntro(); renderStage(); renderOpens();
  };
  function renderIntro() {
    $("#ws-intro", view)!.innerHTML = `<h1>${esc(t("ws.title"))}</h1><p>${esc(t("ws.lede"))}</p>
        <ul class="rooms">${ROOMS.map((r) => `<li><a class="room" href="#/workspaces/${r}" data-room="${r}" ${r === roomId ? 'aria-current="true"' : ""}>
          <img src="concepts/${r}.webp" alt="" loading="lazy" decoding="async"><span class="room__txt"><b lang="en">${esc(t(`ws.${r}`))}</b><span>${esc(t(`ws.d.${r}`))}</span></span></a></li>`).join("")}</ul>`;
  }

  function renderOpens() {
    const o = OPENS[roomId]; const host = $("#opens", view)!;
    host.innerHTML = `<div class="ws-opens__head"><p class="overline">${esc(t("ws.opens"))}</p><span class="proto-chip">${esc(t("app.demoData"))}</span></div>
      ${(Object.keys(o) as Kind[]).map((k) => `<div class="ws-opens__grp"><p class="ws-opens__k">${esc(t(`ws.kind.${k}`))}</p><ul>${o[k]!.map((x) => `<li class="tag"><svg class="i" aria-hidden="true"><use href="#i-${KIND_ICON[k]}"/></svg>${esc(lbl(x))}</li>`).join("")}</ul></div>`).join("")}
      <div class="ws-opens__cta"><button type="button" class="btn btn--primary" data-prepare>${esc(t("ws.prepare"))}</button><small class="muted">${esc(t("ws.prepareNote"))}</small></div>`;
  }

  function bar() {
    const interactive = roomId === "development";
    return `<div class="stage3d__bar">
      <span class="proto-chip stage3d__chip">${esc(t(interactive ? "ws.interactive" : "ws.concept"))}</span>
      ${interactive ? `<div class="glassbar">
        <div class="seg" role="radiogroup" aria-label="${esc(t("ws.viewMode"))}">
          <button type="button" role="radio" data-mode="3d" aria-checked="${viewMode === "3d"}" ${webgl ? "" : "disabled"}>${esc(t("ws.view3d"))}</button>
          <button type="button" role="radio" data-mode="2d" aria-checked="${viewMode === "2d"}">${esc(t("ws.view2d"))}</button></div>
        ${viewMode === "3d" ? `<span class="glassbar__sep" aria-hidden="true"></span>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="out" aria-label="${esc(t("ws.zoomOut"))}" data-tip="${esc(t("ws.zoomOut"))}" data-kbd="−"><svg class="i" aria-hidden="true"><use href="#i-minus"/></svg></button>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="in" aria-label="${esc(t("ws.zoomIn"))}" data-tip="${esc(t("ws.zoomIn"))}" data-kbd="+"><svg class="i" aria-hidden="true"><use href="#i-plus"/></svg></button>
        <button type="button" class="btn btn--ghost btn--sm btn--icon" data-cam="reset" aria-label="${esc(t("ws.reset"))}" data-tip="${esc(t("ws.reset"))}" data-kbd="0"><svg class="i" aria-hidden="true"><use href="#i-reset"/></svg></button>` : ""}
      </div>` : ""}</div>`;
  }

  function inspector() {
    if (roomId !== "development") return `<aside class="inspector inspector--concept" aria-label="${esc(t(`ws.${roomId}`))}"><p>${esc(t("ws.conceptNote"))}</p></aside>`;
    const sel = selected;
    const head = sel ? `<p class="overline">${esc(t("ws.objects"))}</p><h3 id="insp-h">${esc(t(`ws.obj.${sel}`))}</h3><p>${esc(t(`ws.obj.d.${sel}`))}</p>` : `<h3 id="insp-h">${esc(t("ws.objects"))}</h3><p>${esc(t("ws.selectHint"))}</p>`;
    let acts = "";
    if (sel) {
      const parts: string[] = [];
      if (viewMode === "3d") parts.push(`<button type="button" class="btn btn--sm" data-focus>${esc(t("ws.focusObj"))}</button>`);
      if (sel in screenOf) parts.push(`<div class="seg seg--sm" role="radiogroup" aria-label="${esc(t("ws.screen"))}">${(["code", "terminal", "docs"] as ScreenKind[]).map((k) => `<button type="button" role="radio" data-screen="${k}" aria-checked="${screenOf[sel] === k}">${esc(t(`ws.screen.${k}`))}</button>`).join("")}</div>`);
      if (sel === "lamp") parts.push(`<button type="button" class="btn btn--sm" data-lamp aria-pressed="${!lampOn.lamp}">${esc(t(lampOn.lamp ? "ws.lamp.on" : "ws.lamp.off"))}</button>`);
      acts = `<div class="acts">${parts.join("")}</div>`;
    }
    return `<aside class="inspector" aria-labelledby="insp-h">${head}${acts}
      <ul class="objlist">${objIds.map((id) => `<li><button type="button" data-obj="${id}" aria-pressed="${id === sel}"><span>${esc(t(`ws.obj.${id}`))}</span>${id === sel ? '<span class="live-dot" aria-hidden="true"></span>' : ""}</button></li>`).join("")}</ul></aside>`;
  }

  function plan2d() {
    return `<div class="plan2d">${webgl ? "" : `<p class="plan2d__warn">${esc(t("ws.webglMissing"))}</p>`}
      <ul>${objIds.map((id) => `<li><button type="button" data-obj="${id}" aria-pressed="${id === selected}"><b>${esc(t(`ws.obj.${id}`))}</b><span>${esc(t(`ws.obj.d.${id}`))}</span></button></li>`).join("")}</ul></div>`;
  }

  function renderStage() {
    const stage = $("#stage", view)!;
    const keepCanvas = roomId === "development" && viewMode === "3d" && scene;
    const canvas = keepCanvas ? sceneCanvas : null;
    if (!keepCanvas) destroyScene();
    const title = `<div class="stage3d__title"><h2 id="stage-title" lang="en">${esc(t(`ws.${roomId}`))}</h2><p>${esc(t(`ws.d.${roomId}`))}</p></div>`;
    let body = "";
    if (roomId !== "development") body = `<img class="concept" src="concepts/${roomId}.webp" alt="${esc(t(`ws.d.${roomId}`))}" decoding="async">`;
    else if (viewMode === "2d") body = plan2d();
    else if (!scene) body = `<div class="ws-loading" role="status">${esc(t("ws.loading"))}</div>`;
    stage.innerHTML = body + bar() + title + inspector() + (roomId === "development" && viewMode === "3d" ? `<p class="ctl-hint">${esc(t("ws.controls"))} · ${esc(t("ws.keys"))}</p>` : "");
    stage.dataset.room = roomId; stage.dataset.view = roomId === "development" ? viewMode : "concept";
    if (canvas) stage.prepend(canvas);
    else if (roomId === "development" && viewMode === "3d") loadScene(stage);
  }

  async function loadScene(stage: HTMLElement) {
    const token = ++loadToken;
    const mod = await import("../three/devScene");
    if (token !== loadToken || roomId !== "development" || viewMode !== "3d") return;
    if (!mod.webglAvailable()) { webgl = false; viewMode = "2d"; renderStage(); return; }
    try {
      scene = mod.createScene(stage, "development", { reduced, label: t("ws.sceneLabel") });
    } catch { webgl = false; viewMode = "2d"; renderStage(); return; }
    sceneCanvas = stage.querySelector("canvas"); $(".ws-loading", stage)?.remove();
    scene.onSelect((id) => { if (id !== selected) { selected = id; refreshInspector(); } });
    Object.entries(screenOf).forEach(([id, k]) => scene!.setScreen(id, k));
    if (!lampOn.lamp) scene.toggleLamp("lamp");
    if (selected) scene.select(selected);
  }
  function destroyScene() { loadToken++; scene?.destroy(); scene = null; sceneCanvas = null; }

  function refreshInspector(focusSel?: string) {
    const stage = $("#stage", view); if (!stage) return;
    const old = $(".inspector", stage); if (!old) return;
    const tmp = document.createElement("div"); tmp.innerHTML = inspector(); old.replaceWith(tmp.firstElementChild!);
    $$(".plan2d [data-obj]", stage).forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.obj === selected)));
    if (focusSel) ($(focusSel, stage) as HTMLElement | null)?.focus();
  }

  function selectObj(id: string | null, from?: string) {
    selected = id === selected && from === "list" ? null : id;
    if (scene) scene.select(selected); // triggers onSelect → refreshInspector (no-op if unchanged)
    refreshInspector(from === "list" && id ? `.objlist [data-obj="${id}"], .plan2d [data-obj="${id}"]` : undefined);
  }

  const onClick = (e: Event) => {
    const el = e.target as HTMLElement;
    const roomA = el.closest("a.room") as HTMLAnchorElement | null;
    if (roomA) { e.preventDefault(); const r = roomA.dataset.room!; if (r !== roomId) transition(() => router.go(`#/workspaces/${r}`)); return; }
    const mode = el.closest("[data-mode]") as HTMLElement | null;
    if (mode) { const m = mode.dataset.mode as "3d" | "2d"; if (m !== viewMode) { viewMode = m; renderStage(); ($(`[data-mode="${m}"]`, view) as HTMLElement | null)?.focus(); } return; }
    const cam = el.closest("[data-cam]") as HTMLElement | null;
    if (cam && scene) { const c = cam.dataset.cam; if (c === "in") scene.zoom(0.8); else if (c === "out") scene.zoom(1.25); else scene.reset(); return; }
    const ob = el.closest("[data-obj]") as HTMLElement | null; if (ob) { selectObj(ob.dataset.obj!, "list"); return; }
    if (el.closest("[data-focus]") && scene && selected) { scene.focus(selected); return; }
    const sc = el.closest("[data-screen]") as HTMLElement | null;
    if (sc && selected) { screenOf[selected] = sc.dataset.screen as ScreenKind; scene?.setScreen(selected, screenOf[selected]); refreshInspector(`[data-screen="${sc.dataset.screen}"]`); return; }
    if (el.closest("[data-lamp]")) { lampOn.lamp = !lampOn.lamp; scene?.toggleLamp("lamp"); refreshInspector("[data-lamp]"); return; }
    if (el.closest("[data-prepare]")) { toast(`${t(`ws.${roomId}`)} · ${t("ws.prepareNote")}`); return; }
  };
  const onKey = (e: KeyboardEvent) => {
    const g = (e.target as Element).closest('[role="radiogroup"]'); if (!g || !view.contains(g)) return;
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    e.preventDefault(); const bs = $$<HTMLButtonElement>("button:not([disabled])", g); const i = bs.indexOf(e.target as HTMLButtonElement);
    bs[(i + (e.key === "ArrowRight" ? 1 : bs.length - 1)) % bs.length].click();
  };
  view.addEventListener("click", onClick); view.addEventListener("keydown", onKey);

  shell();
  const offStore = store.subscribe((_s, ch) => {
    if (ch.includes("lang")) { sceneCanvas?.setAttribute("aria-label", t("ws.sceneLabel")); renderIntro(); renderStage(); renderOpens(); }
  });

  return {
    update(r: Route) {
      const next = (ROOMS as string[]).includes(r.params.room) ? (r.params.room as RoomId) : "development";
      if (next === roomId) return;
      roomId = next; if (next !== "development") selected = null;
      $$("a.room", view).forEach((a) => (a.dataset.room === roomId ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current")));
      renderStage(); renderOpens();
      const st = $("#stage", view); if (st) animate(st, [{ opacity: 0.4 }, { opacity: 1 }], "smooth");
    },
    destroy() { destroyScene(); view.removeEventListener("click", onClick); view.removeEventListener("keydown", onKey); offStore(); },
  };
}
