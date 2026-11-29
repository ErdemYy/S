// Interactive room runtime. Renders ON DEMAND only: a frame is drawn when something changed
// (input, damping, camera tween, resize, state change). Nothing renders while the tab is hidden,
// the canvas is off-screen, or the scene was destroyed. Counters are exposed for QA.
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { THREE, createRenderer, stage, disposeAll, setLamp, setScreen, type ScreenKind } from "./kit";
import { buildRoom, type RoomId, type RoomDef } from "./rooms";

export interface SceneApi {
  room: RoomDef;
  select(id: string | null): void;
  focus(id: string): void;
  reset(): void;
  zoom(factor: number): void;
  setScreen(id: string, kind: ScreenKind): void;
  toggleLamp(id: string): boolean;
  onSelect(cb: (id: string | null) => void): void;
  destroy(): void;
}

export interface SceneStats { frames: number; rendering: boolean; paused: string; drawCalls: number; triangles: number }
declare global { interface Window { __s3d?: { stats: () => SceneStats } } }

const ease = (x: number) => 1 - Math.pow(1 - x, 3);

export function webglAvailable() {
  try { const c = document.createElement("canvas"); return !!(c.getContext("webgl2") || c.getContext("webgl")); } catch { return false; }
}

export function createScene(host: HTMLElement, roomId: RoomId, opts: { reduced: () => boolean; label: string }): SceneApi {
  const canvas = document.createElement("canvas");
  canvas.tabIndex = 0; canvas.setAttribute("role", "application"); canvas.setAttribute("aria-label", opts.label);
  host.prepend(canvas);
  const renderer = createRenderer(canvas);
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.75));
  const def = buildRoom(roomId);
  const { scene, envTex } = stage(renderer, def.light);
  renderer.toneMappingExposure = def.light.exposure;
  scene.add(def.group);

  const camera = new THREE.PerspectiveCamera(def.camera.fov, 1, 0.1, 40);
  const home = { pos: new THREE.Vector3(...def.camera.pos), target: new THREE.Vector3(...def.camera.target) };
  camera.position.copy(home.pos);

  const controls = new OrbitControls(camera, canvas);
  controls.target.copy(home.target);
  controls.enablePan = false;
  controls.enableDamping = !opts.reduced(); controls.dampingFactor = 0.09;
  controls.rotateSpeed = 0.55; controls.zoomSpeed = 0.7;
  controls.minDistance = 1.1; controls.maxDistance = 7.5;
  controls.minPolarAngle = 0.32; controls.maxPolarAngle = 1.38;
  controls.minAzimuthAngle = -0.45; controls.maxAzimuthAngle = 1.4;
  controls.update();

  // ── selection halo (Signal Orange = selection, per DESIGN_MANIFESTO) ──
  const halo = new THREE.Mesh(new THREE.RingGeometry(0.94, 1, 64), new THREE.MeshBasicMaterial({ color: 0xff6a3d, transparent: true, opacity: 0.95, depthWrite: false }));
  halo.rotation.x = -Math.PI / 2; halo.visible = false; halo.renderOrder = 2; scene.add(halo);

  const byId = new Map(def.objects.map((o) => [o.id, o]));
  let selected: string | null = null; let selectCb: ((id: string | null) => void) | null = null;

  // ── render-on-demand loop ──
  let raf = 0; let frames = 0; let destroyed = false; let inView = true;
  let tween: { t0: number; dur: number; fromP: THREE.Vector3; toP: THREE.Vector3; fromT: THREE.Vector3; toT: THREE.Vector3 } | null = null;
  const pausedReason = () => (destroyed ? "destroyed" : document.hidden ? "hidden" : !inView ? "offscreen" : "");
  const invalidate = () => { if (!raf && !pausedReason()) raf = requestAnimationFrame(frame); };
  function frame(now: number) {
    raf = 0;
    // IntersectionObserver reports after rAF callbacks; check bounds synchronously so no frame slips through
    const b = canvas.getBoundingClientRect();
    if (b.bottom <= 0 || b.top >= innerHeight || b.right <= 0 || b.left >= innerWidth) inView = false;
    if (pausedReason()) return;
    let moving = false;
    if (tween) {
      const k = Math.min(1, (now - tween.t0) / tween.dur); const e = ease(k);
      camera.position.lerpVectors(tween.fromP, tween.toP, e); controls.target.lerpVectors(tween.fromT, tween.toT, e);
      if (k >= 1) tween = null; else moving = true;
    }
    if (controls.update()) moving = true;
    renderer.render(scene, camera); frames++;
    if (moving) invalidate();
  }
  controls.addEventListener("change", invalidate);
  controls.addEventListener("start", () => { tween = null; invalidate(); });

  const resize = () => {
    const w = host.clientWidth, h = host.clientHeight; if (!w || !h) return;
    renderer.setSize(w, h, false); camera.aspect = w / h;
    // keep the whole room in frame on narrow stages
    camera.fov = def.camera.fov * Math.max(1, 1.45 / camera.aspect);
    camera.updateProjectionMatrix(); invalidate();
  };
  const ro = new ResizeObserver(resize); ro.observe(host);
  const io = new IntersectionObserver((es) => { inView = es.some((e) => e.isIntersecting); if (inView) invalidate(); });
  io.observe(canvas);
  const onVis = () => { if (!document.hidden) invalidate(); };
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
  canvas.addEventListener("pointerup", (e) => {
    if (down && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 5) api.select(pick(e));
    down = null;
  });
  canvas.addEventListener("dblclick", (e) => { const id = pick(e); if (id) { api.select(id); api.focus(id); } });
  canvas.addEventListener("pointermove", (e) => {
    if (e.buttons) return; lastMove = e;
    if (!hoverRaf) hoverRaf = requestAnimationFrame(() => { hoverRaf = 0; if (lastMove) canvas.style.cursor = pick(lastMove) ? "pointer" : ""; });
  });

  // ── keyboard: arrows orbit, +/- zoom, 0 reset, Esc clears selection ──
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

  const api: SceneApi = {
    room: def,
    select(id) {
      selected = id && byId.has(id) ? id : null;
      if (selected) {
        box.setFromObject(byId.get(selected)!.node); box.getSize(size); box.getCenter(center);
        const r = Math.max(size.x, size.z) * 0.62 + 0.05;
        halo.scale.set(r, r, 1); halo.position.set(center.x, box.min.y + 0.006, center.z); halo.visible = true;
      } else halo.visible = false;
      invalidate(); selectCb?.(selected);
    },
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
    setScreen(id, kind) { const o = byId.get(id); if (o) { setScreen(o.node as THREE.Group, kind); invalidate(); } },
    toggleLamp(id) { const o = byId.get(id); if (!o) return false; const on = !o.node.userData.on; setLamp(o.node as THREE.Group, on); invalidate(); return on; },
    onSelect(cb) { selectCb = cb; },
    destroy() {
      destroyed = true; cancelAnimationFrame(raf); cancelAnimationFrame(hoverRaf); raf = 0;
      ro.disconnect(); io.disconnect(); document.removeEventListener("visibilitychange", onVis);
      controls.dispose(); disposeAll(scene); halo.geometry.dispose(); (halo.material as THREE.Material).dispose(); envTex.dispose();
      renderer.dispose(); canvas.remove();
      if (window.__s3d?.stats === stats) delete window.__s3d;
    },
  };
  const stats = (): SceneStats => ({ frames, rendering: raf !== 0, paused: pausedReason(), drawCalls: renderer.info.render.calls, triangles: renderer.info.render.triangles });
  window.__s3d = { stats };
  resize();
  return api;
}
