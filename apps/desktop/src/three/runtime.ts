// Shared interactive 3D runtime (Workspaces, System hardware lab, AI office).
import { pageHidden } from "../core/visibility";
// Rules (ADR-0008): render ON DEMAND; nothing renders while the tab is hidden, the canvas is
// off-screen or the scene is destroyed; optional state animation is fps-capped, visible-only,
// disabled under reduced motion; destroy() frees every GPU resource. Only one runtime is alive
// at a time (the previous one is destroyed when a new one starts).
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { store } from "../core/store";
import { THREE, createRenderer, stage, disposeAll } from "./kit";

export interface SceneObject {
  id: string; node: THREE.Object3D;
  /** exploded-view offset (world units) */ explode?: [number, number, number];
  /** label anchor offset from the object's bbox top centre */ label?: string;
}
export interface SceneDef {
  group: THREE.Group;
  objects: SceneObject[];
  camera: { pos: [number, number, number]; target: [number, number, number]; fov: number };
  light: { keyIntensity: number; envIntensity: number; warm: boolean; exposure: number };
  limits?: { minDist?: number; maxDist?: number; minPolar?: number; maxPolar?: number; minAz?: number; maxAz?: number };
  /** halo style for selection: ring on the floor under the object, or a box outline */
  halo?: "ring" | "box";
  /** optional low-cost state animation; return true while it wants more frames */
  tick?: (t: number) => boolean;
  tickFps?: number;
  dispose?: () => void;
}
export interface RuntimeApi {
  select(id: string | null): void;
  focus(id: string): void;
  reset(): void;
  zoom(factor: number): void;
  setExploded(on: boolean): void;
  setLabels(on: boolean): void;
  setAnimating(on: boolean): void;
  invalidate(): void;
  onSelect(cb: (id: string | null) => void): void;
  canvas: HTMLCanvasElement;
  destroy(): void;
}
export interface SceneStats { frames: number; rendering: boolean; paused: string; drawCalls: number; triangles: number; animating: boolean; geometries: number; textures: number; scene: string }
declare global { interface Window { __S_TEST__?: boolean; __s3d?: { stats: () => SceneStats } } }

const ease = (x: number) => 1 - Math.pow(1 - x, 3);
let live: RuntimeApi | null = null;

export function webglAvailable() {
  try { const c = document.createElement("canvas"); return !!(c.getContext("webgl2") || c.getContext("webgl")); } catch { return false; }
}

export function createRuntime(host: HTMLElement, def: SceneDef, opts: { reduced: () => boolean; label: string; name: string }): RuntimeApi {
  live?.destroy(); // never two heavy WebGL scenes at once
  const canvas = document.createElement("canvas");
  canvas.tabIndex = 0; canvas.setAttribute("role", "application"); canvas.setAttribute("aria-label", opts.label);
  host.prepend(canvas);
  const renderer = createRenderer(canvas);
  // Settings › Performance: render-resolution cap and 3D quality are applied here (prototype-real)
  const perf = store.get().prefs.perf;
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, perf.renderScale));
  renderer.shadowMap.enabled = perf.quality !== "low";
  const { scene, envTex } = stage(renderer, def.light);
  renderer.toneMappingExposure = def.light.exposure;
  scene.add(def.group);

  const camera = new THREE.PerspectiveCamera(def.camera.fov, 1, 0.05, 60);
  const home = { pos: new THREE.Vector3(...def.camera.pos), target: new THREE.Vector3(...def.camera.target) };
  const L = def.limits ?? {};
  // start (and reset) just inside the distance limits: a radius sitting exactly on OrbitControls' clamp makes
  // damped update() report sub-epsilon float jitter as change forever → a 60 fps idle loop (measured in Phase 12)
  {
    const off = home.pos.clone().sub(home.target); const len = off.length();
    const lo = (L.minDist ?? 1.1) + 0.05, hi = (L.maxDist ?? 7.5) - 0.05;
    if (len > hi || len < lo) home.pos.copy(home.target).addScaledVector(off.normalize(), Math.min(hi, Math.max(lo, len)));
  }
  camera.position.copy(home.pos);
  const controls = new OrbitControls(camera, canvas);
  controls.target.copy(home.target); controls.enablePan = false;
  controls.enableDamping = !opts.reduced(); controls.dampingFactor = 0.09; controls.rotateSpeed = 0.55; controls.zoomSpeed = 0.7;
  controls.minDistance = L.minDist ?? 1.1; controls.maxDistance = L.maxDist ?? 7.5;
  controls.minPolarAngle = L.minPolar ?? 0.32; controls.maxPolarAngle = L.maxPolar ?? 1.38;
  controls.minAzimuthAngle = L.minAz ?? -0.45; controls.maxAzimuthAngle = L.maxAz ?? 1.4;
  controls.update();

  // selection halo (Signal Orange = selection)
  const haloMat = new THREE.MeshBasicMaterial({ color: 0xff6a3d, transparent: true, opacity: 0.95, depthWrite: false });
  const ring = new THREE.Mesh(new THREE.RingGeometry(0.94, 1, 64), haloMat); ring.rotation.x = -Math.PI / 2; ring.visible = false; ring.renderOrder = 2; scene.add(ring);
  const boxHelper = new THREE.Box3Helper(new THREE.Box3(), new THREE.Color(0xff6a3d)); boxHelper.visible = false; scene.add(boxHelper);

  const byId = new Map(def.objects.map((o) => [o.id, o]));
  const base = new Map(def.objects.map((o) => [o.id, o.node.position.clone()]));
  let selected: string | null = null; let selectCb: ((id: string | null) => void) | null = null;
  let exploded = 0; let explodeTarget = 0; let explodeFrom = 0; let explodeT0 = 0;
  let animating = !!def.tick && !opts.reduced(); let lastTick = 0;

  // ── label layer (HTML; positioned only when a frame is drawn) ──
  const labelLayer = document.createElement("div"); labelLayer.className = "s3d-labels"; labelLayer.setAttribute("aria-hidden", "true"); labelLayer.hidden = true;
  host.append(labelLayer);
  const labels = def.objects.filter((o) => o.label).map((o) => { const el = document.createElement("button"); el.type = "button"; el.tabIndex = -1; el.className = "s3d-label"; el.dataset.obj = o.id; el.textContent = o.label!; labelLayer.append(el); return { o, el }; });
  const v3 = new THREE.Vector3(); const lb = new THREE.Box3();
  function placeLabels() {
    if (labelLayer.hidden) return;
    const w = canvas.clientWidth, h = canvas.clientHeight;
    // sizes are read for all labels before anything is written (one layout per frame at most)
    const at = labels.map(({ o, el }) => {
      lb.setFromObject(o.node); lb.getCenter(v3); v3.y = lb.max.y; v3.project(camera);
      return { o, el, vis: v3.z < 1 && Math.abs(v3.x) < 1.05 && Math.abs(v3.y) < 1.05, x: ((v3.x + 1) / 2) * w, y: ((1 - v3.y) / 2) * h - 6, w: el.offsetWidth, h: el.offsetHeight };
    });
    // a label that would cover another one moves up until it is free
    const put: typeof at = [];
    for (const a of at.filter((x) => x.vis).sort((p, q) => q.y - p.y)) {
      for (let i = 0; i < put.length; i++) { const b = put[i]; if (Math.abs(a.x - b.x) < (a.w + b.w) / 2 + 2 && a.y > b.y - b.h - 2 && a.y - a.h < b.y + 2) { a.y = b.y - b.h - 3; i = -1; } }
      put.push(a);
    }
    for (const { o, el, vis, x, y } of at) {
      el.style.visibility = vis ? "" : "hidden";
      el.style.transform = `translate(${x}px, ${y}px) translate(-50%, -100%)`;
      el.classList.toggle("is-sel", o.id === selected);
    }
  }

  // ── render-on-demand loop ──
  let raf = 0; let frames = 0; let destroyed = false; let inView = true;
  let tween: { t0: number; dur: number; fromP: THREE.Vector3; toP: THREE.Vector3; fromT: THREE.Vector3; toT: THREE.Vector3 } | null = null;
  const pausedReason = () => (destroyed ? "destroyed" : pageHidden() ? "hidden" : !inView ? "offscreen" : "");
  // first frame waits for parallel shader compilation (KHR_parallel_shader_compile) instead of blocking the main thread
  let compiled = false;
  const invalidate = () => { if (compiled && !raf && !pausedReason()) raf = requestAnimationFrame(frame); };
  function frame(now: number) {
    raf = 0;
    const b = canvas.getBoundingClientRect(); // IntersectionObserver reports after rAF; check synchronously
    if (b.bottom <= 0 || b.top >= innerHeight || b.right <= 0 || b.left >= innerWidth) inView = false;
    if (pausedReason()) return;
    let moving = false;
    if (tween) {
      const k = Math.min(1, (now - tween.t0) / tween.dur); const e = ease(k);
      camera.position.lerpVectors(tween.fromP, tween.toP, e); controls.target.lerpVectors(tween.fromT, tween.toT, e);
      if (k >= 1) tween = null; else moving = true;
    }
    if (exploded !== explodeTarget) {
      const k = opts.reduced() ? 1 : Math.min(1, (now - explodeT0) / 650);
      exploded = explodeFrom + (explodeTarget - explodeFrom) * ease(k);
      if (k >= 1) exploded = explodeTarget; else moving = true;
      for (const o of def.objects) if (o.explode) { const p = base.get(o.id)!; o.node.position.set(p.x + o.explode[0] * exploded, p.y + o.explode[1] * exploded, p.z + o.explode[2] * exploded); }
      if (selected) placeHalo();
    }
    let ticking = false;
    if (animating && def.tick) {
      const fps = def.tickFps ?? 12;
      if (now - lastTick >= 1000 / fps - 2) { lastTick = now; ticking = def.tick(now / 1000); }
      else ticking = true;
    }
    if (controls.update()) moving = true;
    renderer.render(scene, camera); frames++; placeLabels();
    if (moving) invalidate();
    else if (ticking) setTimeout(invalidate, 1000 / (def.tickFps ?? 12)); // capped: no 60 fps loop for ambient motion
  }
  controls.addEventListener("change", invalidate);
  controls.addEventListener("start", () => { tween = null; invalidate(); });

  const resize = () => {
    const w = host.clientWidth, h = host.clientHeight; if (!w || !h) return;
    renderer.setSize(w, h, false); camera.aspect = w / h;
    camera.fov = def.camera.fov * Math.max(1, 1.45 / camera.aspect);
    camera.updateProjectionMatrix(); invalidate();
  };
  const ro = new ResizeObserver(resize); ro.observe(host);
  renderer.compileAsync(scene, camera).catch(() => { /* fall back to compiling on first render */ }).finally(() => { compiled = true; invalidate(); });
  const io = new IntersectionObserver((es) => { inView = es.some((e) => e.isIntersecting); if (inView) invalidate(); });
  io.observe(canvas);
  const onVis = () => { if (!pageHidden()) invalidate(); };
  document.addEventListener("visibilitychange", onVis);

  // ── picking ──
  const ray = new THREE.Raycaster(); const ndc = new THREE.Vector2();
  const pickables = def.objects.map((o) => o.node);
  function pick(ev: PointerEvent | MouseEvent): string | null {
    const r = canvas.getBoundingClientRect();
    ndc.set(((ev.clientX - r.left) / r.width) * 2 - 1, -((ev.clientY - r.top) / r.height) * 2 + 1);
    ray.setFromCamera(ndc, camera);
    const hit = ray.intersectObjects(pickables, true)[0]; if (!hit) return null;
    let o: THREE.Object3D | null = hit.object;
    while (o && !(o.userData.id && byId.has(o.userData.id))) o = o.parent;
    return o ? (o.userData.id as string) : null;
  }
  let down: { x: number; y: number } | null = null; let hoverRaf = 0; let lastMove: PointerEvent | null = null;
  canvas.addEventListener("pointerdown", (e) => { down = { x: e.clientX, y: e.clientY }; });
  canvas.addEventListener("pointerup", (e) => { if (down && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 5) api.select(pick(e)); down = null; });
  canvas.addEventListener("dblclick", (e) => { const id = pick(e); if (id) { api.select(id); api.focus(id); } });
  canvas.addEventListener("pointermove", (e) => {
    if (e.buttons) return; lastMove = e;
    if (!hoverRaf) hoverRaf = requestAnimationFrame(() => { hoverRaf = 0; if (lastMove) canvas.style.cursor = pick(lastMove) ? "pointer" : ""; });
  });
  labelLayer.addEventListener("click", (e) => { const b = (e.target as Element).closest("[data-obj]") as HTMLElement | null; if (b) api.select(b.dataset.obj!); });

  // ── keyboard ──
  const sph = new THREE.Spherical(); const off = new THREE.Vector3();
  function orbit(dTheta: number, dPhi: number) {
    off.subVectors(camera.position, controls.target); sph.setFromVector3(off);
    sph.theta = THREE.MathUtils.clamp(sph.theta + dTheta, controls.minAzimuthAngle, controls.maxAzimuthAngle);
    sph.phi = THREE.MathUtils.clamp(sph.phi + dPhi, controls.minPolarAngle, controls.maxPolarAngle);
    off.setFromSpherical(sph); moveTo(off.add(controls.target), controls.target.clone(), 220);
  }
  canvas.addEventListener("keydown", (e) => {
    const k = e.key; let used = true;
    if (k === "ArrowLeft") orbit(-0.14, 0); else if (k === "ArrowRight") orbit(0.14, 0);
    else if (k === "ArrowUp") orbit(0, -0.1); else if (k === "ArrowDown") orbit(0, 0.1);
    else if (k === "+" || k === "=") api.zoom(0.82); else if (k === "-" || k === "_") api.zoom(1.22);
    else if (k === "0" || k === "Home") api.reset();
    else if (k === "Escape" && selected) api.select(null);
    else if (k === "Enter" && selected) api.focus(selected);
    else used = false;
    if (used) { e.preventDefault(); e.stopPropagation(); }
  });

  function moveTo(pos: THREE.Vector3, target: THREE.Vector3, dur = 700) {
    if (opts.reduced()) { tween = null; camera.position.copy(pos); controls.target.copy(target); controls.update(); invalidate(); return; }
    tween = { t0: performance.now(), dur, fromP: camera.position.clone(), toP: pos, fromT: controls.target.clone(), toT: target };
    invalidate();
  }
  const box = new THREE.Box3(); const size = new THREE.Vector3(); const center = new THREE.Vector3();
  function placeHalo() {
    ring.visible = false; boxHelper.visible = false; if (!selected) return;
    box.setFromObject(byId.get(selected)!.node); box.getSize(size); box.getCenter(center);
    if ((def.halo ?? "ring") === "box") { boxHelper.box.copy(box).expandByScalar(0.01); boxHelper.visible = true; return; }
    const r = Math.max(size.x, size.z) * 0.62 + 0.05;
    ring.scale.set(r, r, 1); ring.position.set(center.x, box.min.y + 0.006, center.z); ring.visible = true;
  }

  const api: RuntimeApi = {
    canvas,
    select(id) { selected = id && byId.has(id) ? id : null; placeHalo(); invalidate(); selectCb?.(selected); },
    focus(id) {
      const o = byId.get(id); if (!o) return;
      box.setFromObject(o.node); box.getSize(size); box.getCenter(center);
      const fit = Math.max(size.x, size.y * 1.3, size.z) / (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2));
      const dist = THREE.MathUtils.clamp(fit * 2.1 + 0.35, controls.minDistance, controls.maxDistance);
      const dir = new THREE.Vector3().subVectors(home.pos, home.target).normalize();
      moveTo(center.clone().addScaledVector(dir, dist), center.clone());
    },
    reset() { moveTo(home.pos.clone(), home.target.clone()); },
    zoom(f) {
      off.subVectors(camera.position, controls.target);
      const d = THREE.MathUtils.clamp(off.length() * f, controls.minDistance, controls.maxDistance);
      moveTo(controls.target.clone().add(off.setLength(d)), controls.target.clone(), 260);
    },
    setExploded(on) { explodeFrom = exploded; explodeTarget = on ? 1 : 0; explodeT0 = performance.now(); invalidate(); },
    setLabels(on) { labelLayer.hidden = !on; invalidate(); },
    setAnimating(on) { animating = on && !!def.tick && !opts.reduced(); invalidate(); },
    invalidate,
    onSelect(cb) { selectCb = cb; },
    destroy() {
      if (destroyed) return;
      destroyed = true; cancelAnimationFrame(raf); cancelAnimationFrame(hoverRaf); raf = 0;
      ro.disconnect(); io.disconnect(); document.removeEventListener("visibilitychange", onVis);
      controls.dispose(); def.dispose?.(); disposeAll(scene);
      ring.geometry.dispose(); haloMat.dispose(); boxHelper.geometry.dispose(); (boxHelper.material as THREE.Material).dispose(); envTex.dispose();
      renderer.dispose(); renderer.forceContextLoss(); canvas.remove(); labelLayer.remove();
      if (window.__s3d?.stats === stats) delete window.__s3d;
      if (live === api) live = null;
    },
  };
  const stats = (): SceneStats => ({ frames, rendering: raf !== 0, paused: pausedReason(), drawCalls: renderer.info.render.calls, triangles: renderer.info.render.triangles, animating, geometries: renderer.info.memory.geometries, textures: renderer.info.memory.textures, scene: opts.name });
  if (window.__S_TEST__) window.__s3d = { stats };
  live = api;
  resize();
  return api;
}
