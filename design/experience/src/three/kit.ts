// S miniature kit — shared art direction for all workspace rooms.
// "Premium miniature industrial design": rounded geometry, PBR-like materials, soft shadows,
// black / titanium / neutral palette with sparing Signal Orange details.
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";

export const PAL = { void: 0x080809, carbon: 0x151517, graphite: 0x29292d, titanium: 0xa1a1aa, pearl: 0xf5f5f7, signal: 0xff6a3d, floor: 0x272728, wall: 0x2e2e2f };

const mats = new Map<string, THREE.Material>();
/** Shared, cached materials (one instance per look keeps draw state small). */
export function mat(key: string, make: () => THREE.Material) { if (!mats.has(key)) mats.set(key, make()); return mats.get(key)!; }
export const M = {
  floor: () => mat("floor", () => new THREE.MeshStandardMaterial({ color: PAL.floor, roughness: 0.92 })),
  wall: () => mat("wall", () => new THREE.MeshStandardMaterial({ color: PAL.wall, roughness: 0.95 })),
  matteBlack: () => mat("matteBlack", () => new THREE.MeshStandardMaterial({ color: 0x141416, roughness: 0.55, metalness: 0.2 })),
  graphite: () => mat("graphite", () => new THREE.MeshStandardMaterial({ color: PAL.graphite, roughness: 0.6, metalness: 0.15 })),
  titanium: () => mat("titanium", () => new THREE.MeshStandardMaterial({ color: 0xb9b9c1, roughness: 0.32, metalness: 0.92 })),
  wood: () => mat("wood", () => new THREE.MeshStandardMaterial({ color: 0x3a342f, roughness: 0.7, metalness: 0.02 })),
  fabric: () => mat("fabric", () => new THREE.MeshStandardMaterial({ color: 0x232326, roughness: 0.95 })),
  ceramic: () => mat("ceramic", () => new THREE.MeshPhysicalMaterial({ color: 0xe9e9ec, roughness: 0.28, clearcoat: 0.6, clearcoatRoughness: 0.2 })),
  signal: () => mat("signal", () => new THREE.MeshStandardMaterial({ color: PAL.signal, roughness: 0.45, emissive: PAL.signal, emissiveIntensity: 0.35 })),
  signalLed: () => mat("signalLed", () => new THREE.MeshBasicMaterial({ color: PAL.signal })),
  paper: () => mat("paper", () => new THREE.MeshStandardMaterial({ color: 0xe8e5df, roughness: 0.9 })),
  glass: () => mat("glass", () => new THREE.MeshPhysicalMaterial({ color: 0x0c0c0e, roughness: 0.08, metalness: 0, transmission: 0, clearcoat: 1, clearcoatRoughness: 0.05 })),
  plant: () => mat("plant", () => new THREE.MeshStandardMaterial({ color: 0x4a5a46, roughness: 0.8, flatShading: true })),
};

/** Global rounded-box detail; large scenes (office floor) build with KIT.seg = 1. */
export const KIT = { seg: 3 };
export function rbox(w: number, h: number, d: number, r: number, material: THREE.Material, seg = KIT.seg) {
  const m = new THREE.Mesh(new RoundedBoxGeometry(w, h, d, seg, Math.min(r, w / 2, h / 2, d / 2)), material);
  m.castShadow = true; m.receiveShadow = true; return m;
}
export function cyl(rt: number, rb: number, h: number, material: THREE.Material, seg = 32) {
  const m = new THREE.Mesh(new THREE.CylinderGeometry(rt, rb, h, seg), material); m.castShadow = true; m.receiveShadow = true; return m;
}
const at = <T extends THREE.Object3D>(o: T, x: number, y: number, z: number, ry = 0) => { o.position.set(x, y, z); o.rotation.y = ry; return o; };

// ── screens: procedural UI textures (canvas; no network, no fonts required) ──
export type ScreenKind = "code" | "terminal" | "docs" | "viewport" | "nodes" | "browser" | "design" | "game" | "logo";
export function drawScreen(cv: HTMLCanvasElement, kind: ScreenKind) {
  const g = cv.getContext("2d")!; const W = cv.width, H = cv.height;
  const R = (x: number, y: number, w: number, h: number, c: string, r = 4) => { g.fillStyle = c; g.beginPath(); g.roundRect(x, y, w, h, r); g.fill(); };
  g.fillStyle = "#0d0d10"; g.fillRect(0, 0, W, H);
  let seed = kind.length * 977; const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  if (kind === "logo") { g.fillStyle = "#080809"; g.fillRect(0, 0, W, H); const p = new Path2D("M19 2H7.672L3 6.672V14H17V15.672L14.672 18H5V22H16.328L21 17.328V10H7V8.328L9.328 6H19Z"); g.save(); g.translate(W / 2 - 12 * (H / 40), H / 2 - 12 * (H / 40)); g.scale(H / 40, H / 40); g.fillStyle = "#F5F5F7"; g.fill(p); g.restore(); return; }
  if (kind === "code" || kind === "terminal") {
    if (kind === "code") { R(0, 0, W * 0.2, H, "#121215", 0); for (let i = 0; i < 14; i++) R(24, 40 + i * 34, 60 + rnd() * 90, 10, i === 3 ? "#e9e9ec" : "#3a3a40"); }
    const x0 = kind === "code" ? W * 0.2 + 40 : 40;
    for (let i = 0; i < 22; i++) {
      const y = 36 + i * 26, ind = kind === "code" ? [0, 1, 1, 2, 2, 2, 1, 0][i % 8] * 28 : 0;
      if (kind === "code") R(x0 - 30, y, 14, 9, "#2a2a30");
      let x = x0 + ind; const n = 1 + Math.floor(rnd() * 4);
      for (let k = 0; k < n; k++) { const w = 30 + rnd() * 140; R(x, y, w, 10, k === 0 && i % 5 === 0 ? "#a1a1aa" : ["#55555d", "#7b7b85", "#c9c9d0"][k % 3]); x += w + 12; }
      if (kind === "terminal" && i % 6 === 0) R(x0, y, 14, 10, "#3DD68C");
    }
    R(x0 + 120, 36 + 9 * 26 - 2, 3, 16, "#FF6A3D", 1); // caret
    R(0, H - 26, W, 26, "#16161a", 0); R(16, H - 18, 80, 10, "#FF6A3D", 3);
    return;
  }
  if (kind === "docs" || kind === "browser") {
    R(0, 0, W, 44, "#17171b", 0); R(20, 14, W * 0.5, 16, "#2a2a30", 8);
    R(60, 90, W * 0.42, 26, "#e9e9ec"); for (let i = 0; i < 10; i++) R(60, 140 + i * 24, W * (0.5 + rnd() * 0.3), 9, "#5a5a62");
    R(60, 420, W * 0.36, H * 0.22, "#1f1f24", 8); R(W * 0.62, 90, W * 0.3, H * 0.55, "#1a1a1e", 10);
    return;
  }
  if (kind === "viewport") {
    g.strokeStyle = "#26262c"; g.lineWidth = 1; for (let i = -20; i < 40; i++) { g.beginPath(); g.moveTo(i * 60, H); g.lineTo(W / 2 + (i - 10) * 12, H * 0.45); g.stroke(); }
    g.fillStyle = "#c9c9d0"; g.beginPath(); g.moveTo(W * 0.5, H * 0.18); g.lineTo(W * 0.62, H * 0.5); g.lineTo(W * 0.5, H * 0.66); g.lineTo(W * 0.38, H * 0.5); g.closePath(); g.fill();
    g.fillStyle = "#8a8a94"; g.beginPath(); g.moveTo(W * 0.5, H * 0.18); g.lineTo(W * 0.62, H * 0.5); g.lineTo(W * 0.5, H * 0.42); g.closePath(); g.fill();
    g.strokeStyle = "#FF6A3D"; g.lineWidth = 3; g.strokeRect(W * 0.36, H * 0.16, W * 0.28, H * 0.52);
    R(0, 0, W, 34, "#141418", 0); R(0, 0, 170, H, "#121215", 0); for (let i = 0; i < 10; i++) R(18, 54 + i * 30, 110, 9, "#3a3a40");
    return;
  }
  if (kind === "nodes") {
    const nodes: [number, number][] = [[0.15, 0.3], [0.15, 0.65], [0.42, 0.45], [0.7, 0.3], [0.7, 0.68]];
    g.strokeStyle = "#6b6b75"; g.lineWidth = 3;
    [[0, 2], [1, 2], [2, 3], [2, 4]].forEach(([a, b]) => { const [ax, ay] = nodes[a], [bx, by] = nodes[b]; g.beginPath(); g.moveTo(ax * W + 110, ay * H); g.bezierCurveTo(ax * W + 200, ay * H, bx * W - 80, by * H, bx * W, by * H); g.stroke(); });
    nodes.forEach(([x, y], i) => { R(x * W, y * H - 34, 150, 68, i === 2 ? "#2a2a30" : "#1c1c21", 10); R(x * W + 14, y * H - 20, 70, 9, i === 3 ? "#FF6A3D" : "#9a9aa3"); R(x * W + 14, y * H, 110, 7, "#4a4a52"); });
    return;
  }
  if (kind === "design") {
    R(0, 0, 70, H, "#141418", 0); for (let i = 0; i < 8; i++) R(18, 30 + i * 46, 34, 34, "#26262c", 8);
    R(W * 0.18, H * 0.12, W * 0.52, H * 0.76, "#e9e7e2", 6);
    g.fillStyle = "#151517"; g.font = `600 ${H * 0.16}px sans-serif`; g.fillText("Aa", W * 0.24, H * 0.42);
    R(W * 0.24, H * 0.52, W * 0.38, 12, "#55555d"); R(W * 0.24, H * 0.58, W * 0.3, 12, "#8a8a94");
    ["#151517", "#29292D", "#A1A1AA", "#F5F5F7", "#FF6A3D"].forEach((c, i) => R(W * 0.24 + i * 58, H * 0.7, 46, 46, c, 23));
    R(W * 0.76, H * 0.12, W * 0.2, H * 0.76, "#141418", 8);
    return;
  }
  if (kind === "game") {
    const sky = g.createLinearGradient(0, 0, 0, H); sky.addColorStop(0, "#1a2233"); sky.addColorStop(1, "#3b2a26"); g.fillStyle = sky; g.fillRect(0, 0, W, H);
    g.fillStyle = "#0f1015"; g.beginPath(); g.moveTo(0, H * 0.7); for (let x = 0; x <= W; x += 40) g.lineTo(x, H * (0.55 + Math.sin(x * 0.01) * 0.08 + rnd() * 0.04)); g.lineTo(W, H); g.lineTo(0, H); g.fill();
    g.fillStyle = "#FF6A3D"; g.beginPath(); g.arc(W * 0.72, H * 0.38, H * 0.07, 0, Math.PI * 2); g.fill();
    R(30, 30, 160, 12, "#e9e9ec"); R(30, 52, 110, 8, "#7b7b85"); R(W - 140, H - 60, 110, 30, "#ffffff22", 8);
    return;
  }
}
const screenCache = new Map<string, THREE.CanvasTexture>();
export function screenTexture(kind: ScreenKind, key: string = kind, w = 1024, h = 640) {
  let tex = screenCache.get(key);
  if (!tex) { const cv = document.createElement("canvas"); cv.width = w; cv.height = h; tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = 4; screenCache.set(key, tex); }
  drawScreen(tex.image as HTMLCanvasElement, kind); tex.needsUpdate = true; return tex;
}

// ── objects ─────────────────────────────────────────────────────────────
/** Plinth + two walls. The plinth is centred at z = zOff so furniture placed against the back wall (z ≈ -1.95) keeps its coordinates. */
export function room(w = 5.4, d = 3.1, walls = true, wallH = 2.3, zOff = -0.5) {
  const g = new THREE.Group(); g.position.z = zOff;
  const plinth = rbox(w, 0.24, d, 0.06, M.floor(), 4); plinth.position.y = -0.12; g.add(plinth);
  const base = rbox(w - 0.16, 0.08, d - 0.16, 0.03, M.matteBlack(), 2); base.position.y = -0.28; base.castShadow = false; g.add(base);
  const sh = new THREE.Mesh(new THREE.PlaneGeometry(w * 1.6, d * 1.9), new THREE.MeshBasicMaterial({ map: blobTexture(), transparent: true, depthWrite: false, toneMapped: false }));
  sh.rotation.x = -Math.PI / 2; sh.position.y = -0.325; g.add(sh);
  if (walls) {
    const back = rbox(w, wallH, 0.1, 0.03, M.wall()); back.position.set(0, wallH / 2, -d / 2 + 0.05); g.add(back);
    const side = rbox(0.1, wallH, d, 0.03, M.wall()); side.position.set(-w / 2 + 0.05, wallH / 2, 0); g.add(side);
    // window on the side wall: titanium frame + soft daylight pane (unlit, so it costs no extra light)
    const win = new THREE.Group(); const ww = 1.25, wh = 1.05;
    const pane = new THREE.Mesh(new THREE.PlaneGeometry(ww, wh), mat("daylight", () => new THREE.MeshBasicMaterial({ map: skyTexture(), toneMapped: false })));
    pane.rotation.y = Math.PI / 2; win.add(pane);
    const bar = (len: number, vertical: boolean, y: number, z: number) => { const b = rbox(0.03, vertical ? len : 0.03, vertical ? 0.03 : len, 0.006, M.titanium(), 1); b.position.set(0.005, y, z); b.castShadow = false; win.add(b); };
    bar(wh + 0.03, true, 0, -ww / 2); bar(wh + 0.03, true, 0, ww / 2); bar(wh + 0.03, true, 0, 0); bar(ww, false, wh / 2, 0); bar(ww, false, -wh / 2, 0);
    const sill = rbox(0.12, 0.025, ww + 0.1, 0.008, M.titanium(), 1); sill.position.set(0.05, -wh / 2 - 0.02, 0); win.add(sill);
    win.position.set(-w / 2 + 0.106, 1.3, 0.05); g.add(win);
  }
  return g;
}
function skyTexture() {
  const c = document.createElement("canvas"); c.width = 64; c.height = 256; const x = c.getContext("2d")!;
  const gr = x.createLinearGradient(0, 0, 0, 256); gr.addColorStop(0, "#7d7f84"); gr.addColorStop(0.62, "#5c5a58"); gr.addColorStop(0.63, "#2e2d2c"); gr.addColorStop(1, "#242322");
  x.fillStyle = gr; x.fillRect(0, 0, 64, 256); const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; return t;
}
let blob: THREE.CanvasTexture | null = null;
function blobTexture() {
  if (blob) return blob;
  const c = document.createElement("canvas"); c.width = c.height = 256; const x = c.getContext("2d")!;
  const gr = x.createRadialGradient(128, 128, 20, 128, 128, 128); gr.addColorStop(0, "rgba(0,0,0,.55)"); gr.addColorStop(0.55, "rgba(0,0,0,.22)"); gr.addColorStop(1, "rgba(0,0,0,0)");
  x.fillStyle = gr; x.fillRect(0, 0, 256, 256); blob = new THREE.CanvasTexture(c); blob.colorSpace = THREE.SRGBColorSpace; return blob;
}
export function rug(w: number, d: number, color = 0x26262a) {
  return rbox(w, 0.012, d, 0.005, mat(`rug${color}`, () => new THREE.MeshStandardMaterial({ color, roughness: 1 })), 2);
}
export function desk(w = 2.6, d = 0.95, h = 0.74, top: THREE.Material = M.graphite()) {
  const g = new THREE.Group();
  const t = rbox(w, 0.05, d, 0.018, top); t.position.y = h - 0.025; g.add(t);
  for (const sx of [-1, 1]) {
    const frame = new THREE.Group();
    const leg1 = rbox(0.05, h - 0.05, 0.05, 0.012, M.titanium()); leg1.position.set(0, (h - 0.05) / 2, -d / 2 + 0.1);
    const leg2 = leg1.clone(); leg2.position.z = d / 2 - 0.1;
    const foot = rbox(0.05, 0.04, d - 0.1, 0.012, M.titanium()); foot.position.y = 0.02;
    const brace = rbox(0.04, 0.04, d - 0.2, 0.01, M.titanium()); brace.position.y = h - 0.09;
    frame.add(leg1, leg2, foot, brace); frame.position.x = sx * (w / 2 - 0.14); g.add(frame);
  }
  g.userData.top = h; return g;
}
/** texKey lets many monitors share one screen texture (office floor); default keeps one per monitor. */
export function monitor(id: string, kind: ScreenKind, sw = 0.66, sh = 0.38, standH = 0.16, texKey = id) {
  const g = new THREE.Group(); g.userData.id = id;
  const body = rbox(sw + 0.024, sh + 0.024, 0.03, 0.01, M.matteBlack()); body.position.y = standH + sh / 2 + 0.03; g.add(body);
  const screen = new THREE.Mesh(new THREE.PlaneGeometry(sw, sh), new THREE.MeshBasicMaterial({ map: screenTexture(kind, texKey), toneMapped: false }));
  screen.position.set(0, body.position.y, 0.0155); screen.userData.screen = true; g.add(screen);
  const neck = rbox(0.045, standH + 0.08, 0.025, 0.01, M.titanium()); neck.position.set(0, (standH + 0.08) / 2, -0.04); g.add(neck);
  const base = rbox(0.24, 0.014, 0.16, 0.007, M.titanium()); base.position.set(0, 0.007, -0.03); g.add(base);
  g.userData.screenMesh = screen; return g;
}
export function setScreen(mon: THREE.Group, kind: ScreenKind) {
  const s = mon.userData.screenMesh as THREE.Mesh; (s.material as THREE.MeshBasicMaterial).map = screenTexture(kind, mon.userData.id); (s.material as THREE.MeshBasicMaterial).needsUpdate = true; mon.userData.kind = kind;
}
export function keyboard(id = "keyboard", w = 0.42) {
  const g = new THREE.Group(); g.userData.id = id;
  const base = rbox(w, 0.016, 0.135, 0.006, M.matteBlack()); base.position.y = 0.008; g.add(base);
  const cols = 15, rows = 5, kw = (w - 0.03) / cols;
  const keys = new THREE.InstancedMesh(new RoundedBoxGeometry(kw * 0.86, 0.008, kw * 0.86, 1, 0.002), mat("key", () => new THREE.MeshStandardMaterial({ color: 0x2a2a2f, roughness: 0.6 })), cols * rows);
  const m4 = new THREE.Matrix4(); let i = 0;
  for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) { m4.setPosition(-w / 2 + 0.015 + kw / 2 + c * kw, 0.02, -0.0475 + r * 0.024); keys.setMatrixAt(i++, m4); }
  keys.setColorAt(0, new THREE.Color(PAL.signal)); // Esc key — the one Signal accent
  keys.castShadow = true; g.add(keys); return g;
}
export function mouse() { const m = new THREE.Mesh(new THREE.CapsuleGeometry(0.022, 0.035, 6, 16), M.matteBlack()); m.rotation.x = Math.PI / 2; m.scale.set(1, 1, 0.55); m.position.y = 0.012; m.castShadow = true; return m; }
export function pcTower(id = "pc") {
  const g = new THREE.Group(); g.userData.id = id;
  const b = rbox(0.22, 0.46, 0.44, 0.02, M.matteBlack()); b.position.y = 0.23; g.add(b);
  const strip = rbox(0.006, 0.36, 0.006, 0.002, M.signalLed(), 1); strip.position.set(0.06, 0.24, 0.222); strip.castShadow = false; g.add(strip);
  const glass = new THREE.Mesh(new THREE.PlaneGeometry(0.38, 0.38), M.glass()); glass.rotation.y = -Math.PI / 2; glass.position.set(-0.1115, 0.24, 0); g.add(glass);
  return g;
}
export function lamp(id = "lamp", warm = 0xffd6ae) {
  const g = new THREE.Group(); g.userData.id = id;
  const base = cyl(0.07, 0.08, 0.025, M.matteBlack()); base.position.y = 0.012; g.add(base);
  const j0 = new THREE.Vector3(0, 0.025, 0), j1 = new THREE.Vector3(0.1, 0.44, 0), j2 = new THREE.Vector3(0.34, 0.42, 0);
  g.add(rod(j0, j1, 0.008), rod(j1, j2, 0.007));
  const knuckle = new THREE.Mesh(new THREE.SphereGeometry(0.014, 16, 12), M.titanium()); knuckle.position.copy(j1); g.add(knuckle);
  const head = new THREE.Mesh(new THREE.CylinderGeometry(0.018, 0.055, 0.09, 32, 1, true), M.matteBlack()); head.position.set(0.355, 0.385, 0); head.rotation.z = 0.35; head.castShadow = true; g.add(head);
  const cap = new THREE.Mesh(new THREE.SphereGeometry(0.019, 16, 10, 0, Math.PI * 2, 0, Math.PI / 2), M.matteBlack()); cap.position.set(0.34, 0.428, 0); cap.rotation.z = 0.35; g.add(cap);
  const bulb = new THREE.Mesh(new THREE.SphereGeometry(0.022, 16, 12), new THREE.MeshBasicMaterial({ color: warm })); bulb.position.set(0.37, 0.345, 0); g.add(bulb);
  const light = new THREE.SpotLight(warm, 5, 2.4, 0.75, 0.8, 2); light.position.copy(bulb.position); light.target.position.set(0.55, -0.2, 0.05); g.add(light, light.target);
  g.userData.light = light; g.userData.bulb = bulb; g.userData.on = true; return g;
}
/** Cylinder spanning two points (for continuous arms and rods). */
export function rod(a: THREE.Vector3, b: THREE.Vector3, r: number, material: THREE.Material = M.titanium()) {
  const len = a.distanceTo(b); const m = cyl(r, r, len, material, 12);
  m.position.copy(a).add(b).multiplyScalar(0.5); m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), b.clone().sub(a).normalize()); return m;
}
export function setLamp(l: THREE.Group, on: boolean) { (l.userData.light as THREE.SpotLight).intensity = on ? 5 : 0; ((l.userData.bulb as THREE.Mesh).material as THREE.MeshBasicMaterial).color.set(on ? 0xffd6ae : 0x3a3a40); l.userData.on = on; }
export function chair(id = "chair") {
  const g = new THREE.Group(); g.userData.id = id;
  const seat = rbox(0.5, 0.07, 0.48, 0.03, M.fabric()); seat.position.y = 0.48; g.add(seat);
  const back = rbox(0.48, 0.58, 0.06, 0.03, M.fabric()); back.position.set(0, 0.82, -0.24); back.rotation.x = -0.12; g.add(back);
  const post = cyl(0.025, 0.025, 0.34, M.titanium(), 16); post.position.y = 0.28; g.add(post);
  for (let i = 0; i < 5; i++) { const a = (i / 5) * Math.PI * 2; const leg = rbox(0.3, 0.03, 0.045, 0.012, M.matteBlack()); leg.position.set(Math.cos(a) * 0.15, 0.07, Math.sin(a) * 0.15); leg.rotation.y = -a; g.add(leg);
    const wheel = new THREE.Mesh(new THREE.SphereGeometry(0.025, 12, 8), M.matteBlack()); wheel.position.set(Math.cos(a) * 0.29, 0.025, Math.sin(a) * 0.29); wheel.castShadow = true; g.add(wheel); }
  return g;
}
export function mug(id = "mug") {
  const g = new THREE.Group(); g.userData.id = id;
  const c = cyl(0.04, 0.036, 0.1, M.ceramic()); c.position.y = 0.05; g.add(c);
  const h = new THREE.Mesh(new THREE.TorusGeometry(0.026, 0.007, 10, 24, Math.PI), M.ceramic()); h.position.set(0.04, 0.05, 0); h.rotation.z = -Math.PI / 2; h.castShadow = true; g.add(h);
  return g;
}
export function books(n = 5, accentIndex = 2) {
  const g = new THREE.Group(); const tones = [0x2b2b30, 0x8f8f98, 0x3d3833, 0x1d1d21, 0xc9c6bf, 0x52525a];
  let x = 0;
  for (let i = 0; i < n; i++) { const w = 0.035 + (i % 3) * 0.01, h = 0.22 + ((i * 37) % 7) * 0.01; const b = rbox(w, h, 0.16, 0.004, i === accentIndex ? M.signal() : mat(`book${i}`, () => new THREE.MeshStandardMaterial({ color: tones[i % tones.length], roughness: 0.75 })), 1); b.position.set(x + w / 2, h / 2, 0); x += w + 0.004; g.add(b); }
  return g;
}
export function bookStackFlat(n = 3) { const g = new THREE.Group(); for (let i = 0; i < n; i++) { const b = rbox(0.24 - i * 0.02, 0.03, 0.17 - i * 0.01, 0.004, mat(`fb${i}`, () => new THREE.MeshStandardMaterial({ color: [0x2b2b30, 0xc9c6bf, 0x3d3833][i % 3], roughness: 0.8 })), 1); b.position.y = 0.015 + i * 0.03; b.rotation.y = (i - 1) * 0.12; g.add(b); } return g; }
export function notebook() { const g = new THREE.Group(); const c = rbox(0.3, 0.012, 0.21, 0.004, M.matteBlack(), 1); c.position.y = 0.006; const p = rbox(0.28, 0.004, 0.19, 0.002, M.paper(), 1); p.position.y = 0.014; g.add(c, p); return g; }
export function laptop() {
  const g = new THREE.Group(); const b = rbox(0.34, 0.016, 0.23, 0.006, M.titanium()); b.position.y = 0.008; g.add(b);
  const lid = new THREE.Group(); const l = rbox(0.34, 0.012, 0.23, 0.006, M.titanium()); const s = new THREE.Mesh(new THREE.PlaneGeometry(0.31, 0.2), new THREE.MeshBasicMaterial({ map: screenTexture("docs", "laptop"), toneMapped: false }));
  s.rotation.x = -Math.PI / 2; s.position.y = 0.0065; s.rotation.z = Math.PI; l.add(s); l.position.z = 0.115; lid.add(l); lid.position.set(0, 0.016, -0.115); lid.rotation.x = -1.9; g.add(lid); return g;
}
export function tablet(withPen = true) { const g = new THREE.Group(); const t = rbox(0.32, 0.01, 0.22, 0.012, M.matteBlack()); t.position.y = 0.005; g.add(t); const act = rbox(0.26, 0.002, 0.16, 0.001, M.graphite(), 1); act.position.y = 0.011; g.add(act);
  if (withPen) { const p = cyl(0.005, 0.005, 0.16, M.titanium(), 12); p.rotation.z = Math.PI / 2; p.rotation.y = 0.4; p.position.set(0.02, 0.018, 0.13); const tip = cyl(0, 0.005, 0.012, M.signal(), 12); tip.rotation.z = -Math.PI / 2; tip.position.set(0.094, 0, 0); p.add(tip); g.add(p); } return g; }
export function swatches() { const g = new THREE.Group(); [0x151517, 0x29292d, 0xa1a1aa, 0xf5f5f7, PAL.signal].forEach((c, i) => { const s = rbox(0.06, 0.004, 0.09, 0.003, mat(`sw${c}`, () => new THREE.MeshStandardMaterial({ color: c, roughness: 0.6 })), 1); s.position.set(i * 0.035, 0.002 + i * 0.0045, 0); s.rotation.y = i * 0.12; g.add(s); }); return g; }
export function sculpture() { const g = new THREE.Group(); const s = cyl(0.05, 0.06, 0.06, M.matteBlack()); s.position.y = 0.03; const ico = new THREE.Mesh(new THREE.IcosahedronGeometry(0.07, 0), mat("ico", () => new THREE.MeshStandardMaterial({ color: 0xd6d6dc, roughness: 0.35, metalness: 0.2, flatShading: true }))); ico.position.y = 0.13; ico.castShadow = true; g.add(s, ico); return g; }
export function controller() { const g = new THREE.Group(); const b = rbox(0.15, 0.03, 0.09, 0.02, M.matteBlack()); b.position.y = 0.02; g.add(b); for (const x of [-0.045, 0.045]) { const st = cyl(0.01, 0.01, 0.015, M.graphite(), 12); st.position.set(x, 0.04, 0); g.add(st); } const bt = cyl(0.006, 0.006, 0.01, M.signal(), 12); bt.position.set(0.04, 0.038, -0.025); g.add(bt); return g; }
export function headsetStand() { const g = new THREE.Group(); const base = cyl(0.06, 0.07, 0.015, M.matteBlack()); base.position.y = 0.008; const pole = cyl(0.008, 0.008, 0.26, M.titanium(), 12); pole.position.y = 0.14;
  const band = new THREE.Mesh(new THREE.TorusGeometry(0.085, 0.012, 12, 32, Math.PI), M.matteBlack()); band.position.y = 0.27; band.castShadow = true;
  const cups = [-0.085, 0.085].map((x) => { const c = rbox(0.035, 0.08, 0.07, 0.016, M.matteBlack()); c.position.set(x, 0.24, 0); return c; }); g.add(base, pole, band, ...cups); return g; }
export function speaker() { const g = new THREE.Group(); const b = rbox(0.12, 0.2, 0.13, 0.02, M.matteBlack()); b.position.y = 0.1; const w = cyl(0.035, 0.035, 0.005, M.graphite()); w.rotation.x = Math.PI / 2; w.position.set(0, 0.08, 0.066); g.add(b, w); return g; }
export function plant(scale = 1) { const g = new THREE.Group(); const pot = cyl(0.09, 0.07, 0.16, M.ceramic()); pot.position.y = 0.08; g.add(pot);
  const soil = cyl(0.082, 0.082, 0.01, mat("soil", () => new THREE.MeshStandardMaterial({ color: 0x1a1816, roughness: 1 }))); soil.position.y = 0.152; g.add(soil);
  for (let i = 0; i < 16; i++) { const len = 0.3 + ((i * 7) % 5) * 0.05; const l = new THREE.Mesh(new THREE.ConeGeometry(0.022, len, 4, 1), M.plant()); l.scale.z = 0.28; l.geometry.translate(0, len / 2, 0);
    const a = (i / 16) * Math.PI * 2 + (i % 2) * 0.2, tilt = 0.12 + (i % 4) * 0.09; l.position.set(Math.cos(a) * 0.025, 0.15, Math.sin(a) * 0.025); l.rotation.set(Math.sin(a) * tilt, -a, -Math.cos(a) * tilt, "YXZ"); l.castShadow = true; g.add(l); }
  g.scale.setScalar(scale); return g; }
export function frame(kind: ScreenKind = "logo", w = 0.5, h = 0.5) { const g = new THREE.Group(); const f = rbox(w + 0.04, h + 0.04, 0.03, 0.006, M.matteBlack()); g.add(f); const p = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshBasicMaterial({ map: screenTexture(kind, `frame-${kind}`, 512, 512), toneMapped: false })); p.position.z = 0.016; g.add(p); return g; }
export function shelf(w = 1.2) { const s = rbox(w, 0.03, 0.22, 0.008, M.wood()); return s; }
export function armchair() { const g = new THREE.Group(); const seat = rbox(0.8, 0.22, 0.7, 0.08, M.fabric()); seat.position.y = 0.3; const back = rbox(0.8, 0.5, 0.18, 0.08, M.fabric()); back.position.set(0, 0.6, -0.28);
  const arms = [-0.42, 0.42].map((x) => { const a = rbox(0.14, 0.34, 0.7, 0.06, M.fabric()); a.position.set(x, 0.38, 0); return a; });
  const legs = [[-0.35, -0.28], [0.35, -0.28], [-0.35, 0.28], [0.35, 0.28]].map(([x, z]) => { const l = cyl(0.015, 0.012, 0.2, M.titanium(), 10); l.position.set(x, 0.1, z); return l; }); g.add(seat, back, ...arms, ...legs); return g; }
export function sideTable() { const g = new THREE.Group(); const t = cyl(0.25, 0.25, 0.03, M.wood()); t.position.y = 0.5; const p = cyl(0.02, 0.02, 0.5, M.titanium(), 12); p.position.y = 0.25; const b = cyl(0.16, 0.16, 0.015, M.titanium()); b.position.y = 0.008; g.add(t, p, b); return g; }
export function curvedMonitor(id: string, kind: ScreenKind) {
  const g = new THREE.Group(); g.userData.id = id; const R = 1.6, arc = 0.5, h = 0.42;
  const body = new THREE.Mesh(new THREE.CylinderGeometry(R + 0.02, R + 0.02, h + 0.03, 48, 1, true, Math.PI - arc / 2, arc), mat("curvedBody", () => new THREE.MeshStandardMaterial({ color: 0x141416, roughness: 0.55, metalness: 0.2, side: THREE.DoubleSide }))); body.castShadow = true;
  const screen = new THREE.Mesh(new THREE.CylinderGeometry(R, R, h, 48, 1, true, Math.PI - arc / 2 + 0.01, arc - 0.02), new THREE.MeshBasicMaterial({ map: screenTexture(kind, id), toneMapped: false, side: THREE.BackSide }));
  const holder = new THREE.Group(); holder.add(body, screen); holder.position.set(0, 0.42, R - 0.06); g.add(holder);
  const neck = rbox(0.05, 0.3, 0.03, 0.01, M.titanium()); neck.position.set(0, 0.15, -0.05); const base = rbox(0.3, 0.014, 0.18, 0.007, M.titanium()); base.position.y = 0.007; g.add(neck, base); return g;
}

/** Merge the static meshes of a group by material into one mesh per material (fewer draw calls).
 *  Instanced meshes, unlit screen materials and anything under `keep` stay untouched. */
export function mergeStatic(group: THREE.Group, keep: THREE.Object3D[] = []) {
  group.updateMatrixWorld(true);
  const inv = new THREE.Matrix4().copy(group.matrixWorld).invert();
  const kept = new Set<THREE.Object3D>(); keep.forEach((k) => k.traverse((o) => kept.add(o)));
  const buckets = new Map<THREE.Material, THREE.BufferGeometry[]>(); const victims: THREE.Mesh[] = [];
  group.traverse((o) => {
    const m = o as THREE.Mesh;
    if (!m.isMesh || (m as unknown as THREE.InstancedMesh).isInstancedMesh || kept.has(m) || Array.isArray(m.material) || (m.material as THREE.Material).type === "MeshBasicMaterial" || (m.material as THREE.Material).transparent) return;
    let g = m.geometry.clone(); if (g.index) g = g.toNonIndexed();
    for (const k of Object.keys(g.attributes)) if (!["position", "normal", "uv"].includes(k)) g.deleteAttribute(k);
    if (!g.attributes.uv) return;
    g.applyMatrix4(new THREE.Matrix4().multiplyMatrices(inv, m.matrixWorld));
    const mat = m.material as THREE.Material; if (!buckets.has(mat)) buckets.set(mat, []); buckets.get(mat)!.push(g); victims.push(m);
  });
  victims.forEach((m) => { m.parent?.remove(m); m.geometry.dispose(); });
  buckets.forEach((gs, mat) => { const merged = mergeGeometries(gs, false); gs.forEach((g) => g.dispose()); if (!merged) return; const mesh = new THREE.Mesh(merged, mat); mesh.castShadow = true; mesh.receiveShadow = true; group.add(mesh); });
}

// ── lighting / environment ───────────────────────────────────────────────
export function stage(renderer: THREE.WebGLRenderer, opts: { keyIntensity?: number; envIntensity?: number; warm?: boolean } = {}) {
  const scene = new THREE.Scene();
  const pmrem = new THREE.PMREMGenerator(renderer);
  const envTex = pmrem.fromScene(new RoomEnvironment(), 0.04).texture; pmrem.dispose();
  scene.environment = envTex; scene.environmentIntensity = (opts.envIntensity ?? 0.45) * 1.7;
  const hemi = new THREE.HemisphereLight(0xf5f5f7, 0x18181a, 0.4); scene.add(hemi);
  const key = new THREE.DirectionalLight(opts.warm ? 0xfff1e6 : 0xffffff, (opts.keyIntensity ?? 2.2) * 1.45);
  key.position.set(-2.6, 6.2, 4.4); key.castShadow = true; key.shadow.mapSize.set(2048, 2048); key.shadow.radius = 6; key.shadow.bias = -0.0004; key.shadow.normalBias = 0.02;
  Object.assign(key.shadow.camera, { left: -5, right: 5, top: 5, bottom: -5, near: 1, far: 18 }); scene.add(key);
  const rim = new THREE.DirectionalLight(0xf1efe9, 0.45); rim.position.set(4, 3, 1.5); scene.add(rim);
  return { scene, envTex };
}
export function createRenderer(canvas: HTMLCanvasElement, opts: { preserve?: boolean } = {}) {
  const r = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "high-performance", preserveDrawingBuffer: !!opts.preserve });
  r.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  // Phase 01C/D (measured on a real GPU): with shader error checking on, three.js calls getProgramInfoLog after
  // every link, which forces synchronous shader compilation (~370 ms of a ~500 ms stall opening the AI office).
  // three.js recommends disabling it in production; `?glcheck` turns it back on for debugging.
  r.debug.checkShaderErrors = new URLSearchParams(location.search).has("glcheck");
  r.shadowMap.enabled = true; r.shadowMap.type = THREE.PCFSoftShadowMap;
  r.toneMapping = THREE.NeutralToneMapping; r.toneMappingExposure = 1.0; r.outputColorSpace = THREE.SRGBColorSpace;
  return r;
}
export function disposeAll(scene: THREE.Scene) {
  scene.traverse((o) => { const m = o as THREE.Mesh; m.geometry?.dispose?.(); });
  mats.forEach((m) => m.dispose()); mats.clear();
  screenCache.forEach((t) => t.dispose()); screenCache.clear(); blob?.dispose(); blob = null;
  scene.traverse((o) => { const m = (o as THREE.Mesh).material as THREE.Material | THREE.Material[] | undefined; if (m) (Array.isArray(m) ? m : [m]).forEach((x) => x.dispose()); });
}
export { at, THREE };
