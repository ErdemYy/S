// System — Hardware Laboratory scene: a SAMPLE desktop build laid out on a studio turntable,
// modelled at real proportions (1 unit = 10 cm). Not a model of this computer.
// Industrial review-studio look: matte PCB, anodised aluminium, titanium, no RGB.
import { THREE, M, mat, rbox, cyl } from "./kit";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import type { SceneDef, SceneObject } from "./runtime";
import type { PartId } from "../data/world";

const alu = () => mat("hw-alu", () => new THREE.MeshStandardMaterial({ color: 0x2b2c30, roughness: 0.42, metalness: 0.75 }));
const plastic = () => mat("hw-plastic", () => new THREE.MeshStandardMaterial({ color: 0x18181b, roughness: 0.7, metalness: 0.05 }));
const copper = () => mat("hw-copper", () => new THREE.MeshStandardMaterial({ color: 0x9c7458, roughness: 0.38, metalness: 0.85 }));
const goldPin = () => mat("hw-gold", () => new THREE.MeshStandardMaterial({ color: 0xb89a5a, roughness: 0.35, metalness: 0.9 }));
const slotMat = () => mat("hw-slot", () => new THREE.MeshStandardMaterial({ color: 0x0f0f11, roughness: 0.8 }));
let pcbTex: THREE.CanvasTexture | null = null;

/** Procedural PCB: traces, pads, mounting holes and silkscreen — a real texture, not a flat colour. */
function pcbTexture() {
  if (pcbTex) return pcbTex;
  const W = 1220, H = 976; const c = document.createElement("canvas"); c.width = W; c.height = H; const g = c.getContext("2d")!;
  g.fillStyle = "#131517"; g.fillRect(0, 0, W, H);
  let seed = 7; const r = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  g.lineCap = "round";
  for (let i = 0; i < 260; i++) { // orthogonal / 45° traces
    g.strokeStyle = r() > 0.85 ? "#2a2f33" : "#1d2124"; g.lineWidth = r() > 0.8 ? 3 : 1.6;
    let x = r() * W, y = r() * H; g.beginPath(); g.moveTo(x, y);
    for (let k = 0; k < 4; k++) { const d = 20 + r() * 120; const dir = Math.floor(r() * 4); if (dir === 0) x += d; else if (dir === 1) y += d; else { x += d * 0.7; y += d * 0.7 * (dir === 2 ? 1 : -1); } g.lineTo(x, y); }
    g.stroke();
  }
  g.fillStyle = "#6f7378"; for (let i = 0; i < 520; i++) g.fillRect(r() * W, r() * H, 3, 3); // vias
  g.fillStyle = "#8b8f94"; for (let i = 0; i < 60; i++) { const x = r() * W, y = r() * H; g.fillRect(x, y, 10, 5); g.fillRect(x + 14, y, 10, 5); } // SMD pads
  g.strokeStyle = "#8b8f94"; g.lineWidth = 3; [[40, 40], [W - 40, 40], [40, H - 40], [W - 40, H - 40], [W * 0.55, H * 0.5]].forEach(([x, y]) => { g.beginPath(); g.arc(x, y, 14, 0, Math.PI * 2); g.stroke(); });
  g.fillStyle = "#c9ccd0"; g.font = "600 22px sans-serif"; g.fillText("S-LAB  ATX  REV 1.0  ·  SAMPLE", 70, H - 60);
  g.font = "500 15px sans-serif"; g.fillStyle = "#9da1a6";
  [["CPU_SOCKET", 300, 120], ["DIMM_A1", 690, 110], ["DIMM_A2", 735, 110], ["DIMM_B1", 780, 110], ["DIMM_B2", 825, 110], ["PCIE_X16_1", 180, 560], ["M2_1", 260, 470], ["ATX_24P", 1080, 400], ["CHIPSET", 820, 720]].forEach(([s, x, y]) => g.fillText(String(s), +x, +y));
  pcbTex = new THREE.CanvasTexture(c); pcbTex.colorSpace = THREE.SRGBColorSpace; pcbTex.anisotropy = 4; return pcbTex;
}

function fan(radius: number, depth = 0.25, blades = 9) {
  const g = new THREE.Group();
  const frame = new THREE.Mesh(new THREE.TorusGeometry(radius, 0.035, 10, 48), plastic()); frame.scale.z = depth / 0.07; frame.castShadow = true; g.add(frame);
  const hub = cyl(radius * 0.28, radius * 0.28, depth * 0.8, alu(), 24); hub.rotation.x = Math.PI / 2; g.add(hub);
  const bladeGeo = new RoundedBoxGeometry(radius * 0.72, 0.012, radius * 0.34, 1, 0.005);
  const inst = new THREE.InstancedMesh(bladeGeo, plastic(), blades); const m4 = new THREE.Matrix4(); const q = new THREE.Quaternion(); const e = new THREE.Euler();
  for (let i = 0; i < blades; i++) { const a = (i / blades) * Math.PI * 2; e.set(Math.PI / 2 + 0.35, 0, a); q.setFromEuler(e); m4.compose(new THREE.Vector3(Math.cos(a) * radius * 0.6, Math.sin(a) * radius * 0.6, 0), q, new THREE.Vector3(1, 1, 1)); inst.setMatrixAt(i, m4); }
  inst.castShadow = true; g.add(inst); return g;
}
function finStack(w: number, h: number, d: number, n: number, material: THREE.Material) {
  const inst = new THREE.InstancedMesh(new THREE.BoxGeometry(w, 0.008, d), material, n); const m4 = new THREE.Matrix4();
  for (let i = 0; i < n; i++) { m4.makeTranslation(0, (i / (n - 1)) * h, 0); inst.setMatrixAt(i, m4); }
  inst.castShadow = true; inst.receiveShadow = true; return inst;
}

export function buildHardware(labels: Record<PartId, string>): SceneDef {
  const root = new THREE.Group();
  // studio turntable
  const plinth = cyl(3.25, 3.3, 0.22, M.floor(), 96); plinth.position.y = -0.11; root.add(plinth);
  const rim = new THREE.Mesh(new THREE.TorusGeometry(3.26, 0.012, 8, 128), M.titanium()); rim.rotation.x = Math.PI / 2; root.add(rim);
  const objects: SceneObject[] = [];
  const add = (id: PartId, node: THREE.Object3D, explode?: [number, number, number]) => { node.userData.id = id; root.add(node); objects.push({ id, node, explode, label: labels[id] }); };

  // ── motherboard (ATX 30.5 × 24.4 cm) ──
  const board = new THREE.Group(); board.position.set(-0.55, 0.02, -0.15);
  const pcb = new THREE.Mesh(new THREE.BoxGeometry(3.05, 0.016, 2.44), [plastic(), plastic(), mat("pcb", () => new THREE.MeshStandardMaterial({ map: pcbTexture(), roughness: 0.62, metalness: 0.15 })), plastic(), plastic(), plastic()]);
  pcb.castShadow = true; pcb.receiveShadow = true; board.add(pcb);
  const vrmA = rbox(0.9, 0.22, 0.24, 0.03, alu()); vrmA.position.set(-0.55, 0.12, -0.98); board.add(vrmA);
  const vrmB = rbox(0.24, 0.22, 0.8, 0.03, alu()); vrmB.position.set(-1.27, 0.12, -0.45); board.add(vrmB);
  const chipset = rbox(0.55, 0.08, 0.55, 0.04, alu()); chipset.position.set(0.85, 0.05, 0.75); board.add(chipset);
  const plate = rbox(0.2, 0.004, 0.2, 0.01, M.titanium(), 1); plate.position.set(0.85, 0.092, 0.75); board.add(plate);
  const atx24 = rbox(0.12, 0.18, 0.55, 0.01, plastic()); atx24.position.set(1.42, 0.1, -0.35); board.add(atx24);
  // PCIe slots with armour
  [0.25, 0.9].forEach((z, i) => { const s = rbox(1.9, 0.11, 0.075, 0.01, i === 0 ? M.titanium() : slotMat()); s.position.set(-0.35, 0.06, z); board.add(s); });
  // capacitors (instanced)
  const caps = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.03, 0.03, 0.09, 14), alu(), 22); const m4 = new THREE.Matrix4();
  for (let i = 0; i < 22; i++) { m4.makeTranslation(-1.05 + (i % 11) * 0.08, 0.05, -0.72 + Math.floor(i / 11) * 0.09); caps.setMatrixAt(i, m4); } caps.castShadow = true; board.add(caps);
  // DIMM slots (4) — 2 occupied
  for (let i = 0; i < 4; i++) { const s = rbox(0.08, 0.09, 1.33, 0.01, slotMat()); s.position.set(0.55 + i * 0.15, 0.05, -0.35); board.add(s); }
  add("board", board);

  // ── I/O shield & rear ports ──
  const io = new THREE.Group(); io.position.set(-1.95, 0.02, -1.08);
  const shield = rbox(0.16, 0.45, 1.6, 0.02, M.titanium()); shield.position.y = 0.23; io.add(shield);
  const portMat = mat("hw-port", () => new THREE.MeshStandardMaterial({ color: 0x0a0a0b, roughness: 0.9 }));
  [[0.36, -0.55, 0.14, 0.05], [0.36, -0.35, 0.14, 0.05], [0.24, -0.55, 0.14, 0.05], [0.24, -0.35, 0.14, 0.05], [0.3, -0.05, 0.16, 0.13], [0.33, 0.25, 0.18, 0.07], [0.22, 0.25, 0.18, 0.07], [0.3, 0.55, 0.12, 0.12]]
    .forEach(([y, z, w, h]) => { const p = rbox(0.05, h, w, 0.008, portMat, 1); p.position.set(-0.07, y, z); io.add(p); });
  add("io", io, [-0.7, 0, 0]);

  // ── CPU (package under the cooler, visible in exploded view) ──
  const cpu = new THREE.Group(); cpu.position.set(-0.55 + -0.15, 0.03, -0.15 + -0.45);
  const ihs = rbox(0.45, 0.04, 0.45, 0.02, M.titanium()); ihs.position.y = 0.04; cpu.add(ihs);
  const sub = rbox(0.5, 0.02, 0.5, 0.01, mat("hw-substrate", () => new THREE.MeshStandardMaterial({ color: 0x2f4a35, roughness: 0.6 }))); sub.position.y = 0.01; cpu.add(sub);
  add("cpu", cpu, [0, 0.9, 0]);

  // ── tower cooler: fin stack, heatpipes, front fan ──
  const cooler = new THREE.Group(); cooler.position.copy(cpu.position);
  const base = rbox(0.5, 0.08, 0.5, 0.02, copper()); base.position.y = 0.1; cooler.add(base);
  for (let i = 0; i < 4; i++) { const hp = cyl(0.022, 0.022, 1.3, copper(), 12); hp.position.set(-0.18 + i * 0.12, 0.78, 0); cooler.add(hp); }
  const fins = finStack(1.2, 1.1, 0.6, 46, alu()); fins.position.set(0, 0.36, 0); cooler.add(fins);
  const top = rbox(1.22, 0.05, 0.62, 0.02, M.matteBlack()); top.position.set(0, 1.5, 0); cooler.add(top);
  const cf = fan(0.55, 0.22); cf.rotation.y = Math.PI / 2; cf.position.set(0.74, 0.92, 0); cooler.add(cf);
  add("cooler", cooler, [0, 2.0, 0]);

  // ── RAM: 2 × DIMM in A2 / B2 ──
  const ram = new THREE.Group(); ram.position.set(-0.55 + 0.7, 0.02, -0.15 - 0.35);
  [0, 0.3].forEach((x) => {
    const stick = new THREE.Group();
    const pcbR = rbox(0.03, 0.33, 1.33, 0.006, mat("hw-rampcb", () => new THREE.MeshStandardMaterial({ color: 0x1b2a20, roughness: 0.6 }))); pcbR.position.y = 0.2; stick.add(pcbR);
    [-0.025, 0.025].forEach((dx) => { const sp = rbox(0.018, 0.36, 1.3, 0.006, M.matteBlack()); sp.position.set(dx, 0.24, 0); stick.add(sp); });
    const edge = rbox(0.07, 0.03, 1.3, 0.01, M.titanium()); edge.position.y = 0.42; stick.add(edge);
    const pins = rbox(0.035, 0.03, 1.28, 0.004, goldPin(), 1); pins.position.y = 0.05; stick.add(pins);
    stick.position.x = x; ram.add(stick);
  });
  add("ram", ram, [0, 1.1, 0]);

  // ── M.2 SSD with heatsink cover ──
  const ssd = new THREE.Group(); ssd.position.set(-0.55 - 0.55, 0.03, -0.15 + 0.58);
  const ssdPcb = rbox(0.8, 0.012, 0.22, 0.004, mat("hw-ssdpcb", () => new THREE.MeshStandardMaterial({ color: 0x16211a, roughness: 0.6 })), 1); ssd.add(ssdPcb);
  const hs = rbox(0.82, 0.05, 0.24, 0.015, alu()); hs.position.y = 0.035; ssd.add(hs);
  const stripe = rbox(0.6, 0.002, 0.02, 0.001, M.signal(), 1); stripe.position.set(0, 0.061, 0); ssd.add(stripe); // the one Signal detail
  add("ssd", ssd, [0, 0.7, 0.35]);

  // ── GPU: 2.5-slot card standing in PCIe x16, fans facing the viewer ──
  const gpu = new THREE.Group(); gpu.position.set(-0.55 - 0.2, 0.02, -0.15 + 0.25 + 0.3);
  const shroud = rbox(3.0, 1.25, 0.5, 0.06, M.matteBlack()); shroud.position.set(0, 0.7, 0); gpu.add(shroud);
  const back = rbox(2.95, 1.18, 0.03, 0.02, M.titanium()); back.position.set(0, 0.7, -0.27); gpu.add(back);
  const fFins = finStack(2.7, 0.9, 0.36, 30, alu()); fFins.rotation.x = Math.PI / 2; fFins.position.set(0, 0.25, -0.2); gpu.add(fFins);
  [-0.95, 0, 0.95].forEach((x) => { const f = fan(0.42, 0.12, 11); f.position.set(x, 0.7, 0.26); gpu.add(f); });
  const bracket = rbox(0.04, 1.2, 0.55, 0.01, M.titanium()); bracket.position.set(-1.53, 0.7, 0); gpu.add(bracket);
  const finger = rbox(0.9, 0.08, 0.02, 0.005, goldPin(), 1); finger.position.set(-0.3, 0.04, -0.2); gpu.add(finger);
  const pwr = rbox(0.2, 0.06, 0.12, 0.01, plastic()); pwr.position.set(1.1, 1.35, -0.1); gpu.add(pwr);
  add("gpu", gpu, [0, 1.1, 1.2]);

  // ── PSU beside the board ──
  const psu = new THREE.Group(); psu.position.set(2.05, 0, 0.35); psu.rotation.y = -0.35;
  const psuBody = rbox(1.5, 0.86, 1.4, 0.05, alu()); psuBody.position.y = 0.43; psu.add(psuBody);
  const grille = fan(0.52, 0.04, 7); grille.rotation.x = -Math.PI / 2; grille.position.set(0, 0.87, 0); psu.add(grille);
  const modular = rbox(0.04, 0.5, 1.0, 0.01, plastic()); modular.position.set(-0.76, 0.43, 0); psu.add(modular);
  for (let i = 0; i < 6; i++) { const s = rbox(0.03, 0.08, 0.12, 0.005, portMat, 1); s.position.set(-0.78, 0.3 + (i % 2) * 0.2, -0.35 + Math.floor(i / 2) * 0.32); psu.add(s); }
  const tag = rbox(0.5, 0.004, 0.22, 0.003, M.titanium(), 1); tag.position.set(0.3, 0.862, 0.48); psu.add(tag);
  add("psu", psu, [0.9, 0, 0.3]);

  return {
    group: root, objects, halo: "box",
    camera: { pos: [5.6, 5.4, 6.8], target: [0, 0.55, 0.1], fov: 30 },
    light: { keyIntensity: 2.2, envIntensity: 0.6, warm: false, exposure: 1.02 },
    limits: { minDist: 1.6, maxDist: 15, minPolar: 0.15, maxPolar: 1.4, minAz: -1.4, maxAz: 1.9 },
    dispose: () => { pcbTex?.dispose(); pcbTex = null; },
  };
}
