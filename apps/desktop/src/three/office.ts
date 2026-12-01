// AI Center — Intelligence Office: one coherent office floor (1 unit = 1 m) with eight departments
// around a glass meeting room. Shared kit (desk, monitor, chair parts), minimal mannequins whose pose
// follows the DEMO task state; only Working (typing) and Reviewing (head sweep) animate, fps-capped.
import { THREE, M, KIT, mat, rbox, cyl, monitor, tablet, swatches, books, bookStackFlat, notebook, laptop, plant, mergeStatic, type ScreenKind } from "./kit";
import type { SceneDef, SceneObject } from "./runtime";
import { DEPTS, sessions, type Dept, type TaskState, type Session } from "../data/world";

const glass = () => mat("of-glass", () => new THREE.MeshStandardMaterial({ color: 0xd8dde2, roughness: 0.05, metalness: 0, transparent: true, opacity: 0.13, depthWrite: false }));
const skin = () => mat("of-skin", () => new THREE.MeshStandardMaterial({ color: 0xd9d6d0, roughness: 0.55 }));
const suit = () => mat("of-suit", () => new THREE.MeshStandardMaterial({ color: 0x3a3a40, roughness: 0.8 }));
const ghost = () => mat("of-ghost", () => new THREE.MeshStandardMaterial({ color: 0xa1a1aa, roughness: 0.6, transparent: true, opacity: 0.28, depthWrite: false }));
const deskTop = () => mat("of-desk", () => new THREE.MeshStandardMaterial({ color: 0xbfb6aa, roughness: 0.55 })); // light oak: reads well from above
const zoneMat = (d: Dept) => mat(`of-zone-${d}`, () => new THREE.MeshStandardMaterial({ color: 0x2c2c30, roughness: 0.95 }));
const STATE_COLOR: Record<TaskState, number> = { working: 0xff6a3d, reviewing: 0x8fb3ff, waiting: 0xf2b640, blocked: 0xff5a72, completed: 0x3dd68c, idle: 0x6e6e77, unknown: 0x6e6e77, unavailable: 0x36363b };

// zone layout: back row and front row of four; meeting room in the middle
const ZW = 2.9, ZD = 2.35;
const ZONES: Record<Dept, { x: number; z: number }> = {
  design: { x: -4.5, z: -2.6 }, frontend: { x: -1.5, z: -2.6 }, backend: { x: 1.5, z: -2.6 }, infra: { x: 4.5, z: -2.6 },
  qa: { x: -4.5, z: 2.0 }, research: { x: -1.5, z: 2.0 }, docs: { x: 1.5, z: 2.0 }, planning: { x: 4.5, z: 2.0 },
};
const SCREEN: Record<Dept, [ScreenKind, ScreenKind?]> = { design: ["design"], frontend: ["browser", "code"], backend: ["code", "terminal"], infra: ["terminal", "terminal"], qa: ["terminal", "docs"], research: ["docs"], docs: ["docs"], planning: ["nodes"] };

function signTexture(text: string) {
  const c = document.createElement("canvas"); c.width = 512; c.height = 128; const g = c.getContext("2d")!;
  g.fillStyle = "#121214"; g.fillRect(0, 0, 512, 128); g.fillStyle = "#f5f5f7"; g.font = "600 52px sans-serif"; g.textBaseline = "middle"; g.fillText(text, 28, 66);
  g.fillStyle = "#a1a1aa"; g.fillRect(28, 104, 60, 4);
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; return t;
}

interface Mannequin { root: THREE.Group; head: THREE.Mesh; armL: THREE.Group; armR: THREE.Group; torso: THREE.Mesh; parts: THREE.Mesh[] }
function mannequin(): Mannequin {
  const root = new THREE.Group();
  const torso = new THREE.Mesh(new THREE.CapsuleGeometry(0.15, 0.3, 6, 14), suit()); torso.position.y = 0.8; torso.castShadow = true; root.add(torso);
  const head = new THREE.Mesh(new THREE.SphereGeometry(0.105, 20, 14), skin()); head.position.y = 1.15; head.castShadow = true; root.add(head);
  const arm = (side: number) => { const pivot = new THREE.Group(); pivot.position.set(side * 0.17, 0.95, 0); const a = new THREE.Mesh(new THREE.CapsuleGeometry(0.042, 0.28, 4, 10), suit()); a.position.y = -0.17; a.castShadow = true; pivot.add(a); root.add(pivot); return pivot; };
  const armL = arm(-1), armR = arm(1);
  const legs = new THREE.Mesh(new THREE.CapsuleGeometry(0.07, 0.34, 4, 10), suit()); legs.rotation.x = Math.PI / 2; legs.position.set(0, 0.52, 0.2); legs.scale.x = 2.2; root.add(legs);
  const parts = [torso, head, legs, armL.children[0] as THREE.Mesh, armR.children[0] as THREE.Mesh];
  return { root, head, armL, armR, torso, parts };
}
function pose(m: Mannequin, s: TaskState) {
  m.torso.rotation.x = s === "idle" || s === "completed" ? -0.18 : s === "blocked" ? 0.12 : 0;
  m.head.rotation.set(s === "blocked" ? 0.45 : 0, 0, 0); m.head.position.z = s === "blocked" ? 0.04 : 0;
  const forward = s === "working" || s === "reviewing" || s === "waiting";
  m.armL.rotation.set(forward ? -1.15 : -0.15, 0, 0.08); m.armR.rotation.set(forward ? -1.15 : -0.15, 0, -0.08);
  const mt = s === "unknown" || s === "unavailable" ? ghost() : null;
  m.parts.forEach((p, i) => (p.material = mt ?? (i === 1 ? skin() : suit())));
}
function officeChair() {
  const g = new THREE.Group();
  const seat = rbox(0.46, 0.06, 0.44, 0.03, M.fabric()); seat.position.y = 0.46; g.add(seat);
  const back = rbox(0.44, 0.5, 0.05, 0.03, M.fabric()); back.position.set(0, 0.76, 0.22); g.add(back);
  const post = cyl(0.022, 0.022, 0.38, M.titanium(), 10); post.position.y = 0.24; g.add(post);
  const base = cyl(0.26, 0.26, 0.02, M.matteBlack(), 20); base.position.y = 0.02; g.add(base);
  return g;
}
function deskUnit(w = 1.4, d = 0.7) {
  const g = new THREE.Group();
  const top = rbox(w, 0.035, d, 0.012, deskTop()); top.position.y = 0.73; g.add(top);
  [-1, 1].forEach((s) => { const leg = rbox(0.04, 0.72, d - 0.08, 0.01, M.titanium()); leg.position.set(s * (w / 2 - 0.06), 0.36, 0); g.add(leg); });
  const modesty = rbox(w - 0.2, 0.3, 0.02, 0.008, M.graphite()); modesty.position.set(0, 0.5, -d / 2 + 0.06); g.add(modesty);
  return g;
}
function rack() {
  const g = new THREE.Group(); const b = rbox(0.5, 1.05, 0.55, 0.02, M.matteBlack()); b.position.y = 0.525; g.add(b);
  for (let i = 0; i < 5; i++) { const u = rbox(0.44, 0.012, 0.01, 0.002, i === 2 ? M.signalLed() : M.titanium(), 1); u.position.set(0, 0.2 + i * 0.17, 0.28); u.castShadow = false; g.add(u); }
  return g;
}
function deviceStand() {
  const g = new THREE.Group(); const base = rbox(0.34, 0.02, 0.14, 0.01, M.titanium()); g.add(base);
  [-0.09, 0.09].forEach((x, i) => { const ph = rbox(0.075, 0.15, 0.008, 0.01, M.matteBlack()); ph.position.set(x, 0.09, 0); ph.rotation.x = -0.25; const scr = new THREE.Mesh(new THREE.PlaneGeometry(0.065, 0.135), mat(`of-ph${i}`, () => new THREE.MeshBasicMaterial({ color: i ? 0x2b57cc : 0x1f1f24, toneMapped: false }))); scr.position.z = 0.005; ph.add(scr); g.add(ph); });
  return g;
}

export interface StationRef { id: string; dept: Dept; session?: Session; man: Mannequin; light: THREE.Mesh; group: THREE.Group }
export interface OfficeBuild { def: SceneDef; stations: StationRef[]; setFilter(match: (s: StationRef) => boolean): void }

export function buildOffice(deptLabels: Record<Dept, string>): OfficeBuild {
  const prevSeg = KIT.seg; KIT.seg = 1; // office floor: low-detail rounded boxes (reads the same at this distance)
  const root = new THREE.Group(); const objects: SceneObject[] = []; const stations: StationRef[] = [];
  // floor plinth + two walls (same diorama language as Workspaces)
  const plinth = rbox(12.6, 0.24, 8.8, 0.08, M.floor(), 4); plinth.position.y = -0.12; root.add(plinth);
  const wallB = rbox(12.6, 2.6, 0.12, 0.03, M.wall()); wallB.position.set(0, 1.3, -4.34); root.add(wallB);
  const wallL = rbox(0.12, 2.6, 8.8, 0.03, M.wall()); wallL.position.set(-6.24, 1.3, 0); root.add(wallL);
  // corridor runner
  const runner = rbox(12, 0.008, 1.25, 0.004, mat("of-runner", () => new THREE.MeshStandardMaterial({ color: 0x1f1f22, roughness: 1 })), 1); runner.position.set(0.1, 0.004, -0.35); root.add(runner);

  // meeting room (glass box) in the centre
  const meet = new THREE.Group(); meet.position.set(0, 0, -0.3);
  const table = cyl(0.75, 0.75, 0.04, deskTop(), 40); table.position.y = 0.73; meet.add(table);
  const ped = cyl(0.08, 0.2, 0.7, M.titanium(), 16); ped.position.y = 0.36; meet.add(ped);
  for (let i = 0; i < 6; i++) { const a = (i / 6) * Math.PI * 2; const c = officeChair(); c.position.set(Math.cos(a) * 1.05, 0, Math.sin(a) * 1.05); c.rotation.y = -a - Math.PI / 2; meet.add(c); }
  const scr = monitor("meet-screen", "logo", 1.1, 0.62, 0.9); scr.position.set(0, 0, -1.2); meet.add(scr);
  [[-1.45, 0, 2.9, true], [1.45, 0, 2.9, true], [0, -1.45, 2.9, false]].forEach(([x, z, len, side]) => {
    const p = new THREE.Mesh(new THREE.BoxGeometry(side ? 0.02 : (len as number), 1.4, side ? (len as number) : 0.02), glass()); p.position.set(x as number, 0.7, z as number); meet.add(p);
    const rail = rbox(side ? 0.03 : (len as number), 0.03, side ? (len as number) : 0.03, 0.01, M.titanium(), 1); rail.position.set(x as number, 1.41, z as number); meet.add(rail);
  });
  mergeStatic(meet); root.add(meet); meet.userData.id = "meeting"; objects.push({ id: "meeting", node: meet });

  // departments
  for (const d of DEPTS) {
    const z0 = ZONES[d]; const back = z0.z < 0;
    const zone = new THREE.Group(); zone.position.set(z0.x, 0, z0.z); zone.userData.id = `dept:${d}`;
    const plate = rbox(ZW - 0.08, 0.012, ZD - 0.08, 0.02, zoneMat(d), 1); plate.position.y = 0.006; zone.add(plate);
    // glass partitions: side walls of each zone + corridor-facing low wall
    const face = back ? ZD / 2 : -ZD / 2;
    const side = new THREE.Mesh(new THREE.BoxGeometry(0.02, 1.25, ZD - 0.1), glass()); side.position.set(ZW / 2, 0.63, 0); zone.add(side);
    const front = new THREE.Mesh(new THREE.BoxGeometry(ZW - 1.1, 0.95, 0.02), glass()); front.position.set(-0.5, 0.48, face); zone.add(front);
    const mull = rbox(0.03, 1.25, 0.03, 0.01, M.titanium(), 1); mull.position.set(ZW / 2, 0.63, face); zone.add(mull);
    // department sign (canvas texture, the label also exists as text in the DOM list)
    const sign = new THREE.Mesh(new THREE.PlaneGeometry(0.9, 0.225), new THREE.MeshBasicMaterial({ map: signTexture(deptLabels[d]), toneMapped: false }));
    sign.position.set(-ZW / 2 + 0.6, 1.05, face + (back ? 0.012 : -0.012)); if (!back) sign.rotation.y = Math.PI; zone.add(sign);
    mergeStatic(zone); root.add(zone); objects.push({ id: `dept:${d}`, node: zone, label: deptLabels[d] });

    // two stations per department, facing the wall side
    for (let i = 0; i < 2; i++) {
      const sid = `${d}-${i + 1}`; const ses = sessions.find((s) => s.station === sid);
      const st = new THREE.Group(); st.userData.id = `st:${sid}`;
      const lx = z0.x - 0.62 + i * 1.3, lz = z0.z + (back ? -0.4 : 0.4);
      st.position.set(lx, 0.012, lz); if (!back) st.rotation.y = Math.PI;
      const desk = deskUnit(); desk.position.z = -0.2; st.add(desk);
      const kinds = SCREEN[d];
      if (kinds[1]) { const m1 = monitor(`${sid}-a`, kinds[0], 0.5, 0.29, 0.12, `of-${kinds[0]}`); m1.position.set(-0.27, 0.75, -0.42); m1.rotation.y = 0.18; st.add(m1); const m2 = monitor(`${sid}-b`, kinds[1], 0.5, 0.29, 0.12, `of-${kinds[1]}`); m2.position.set(0.27, 0.75, -0.42); m2.rotation.y = -0.18; st.add(m2); }
      else { const big = d === "design"; const m1 = monitor(`${sid}-a`, kinds[0], big ? 0.72 : 0.56, big ? 0.41 : 0.32, 0.12, `of-${kinds[0]}`); m1.position.set(0, 0.75, -0.42); st.add(m1); }
      const kb = rbox(0.36, 0.018, 0.12, 0.006, M.matteBlack()); kb.position.set(0, 0.76, -0.15); st.add(kb); // flat keyboard: no per-key geometry at office scale
      // department-specific kit (distinct stations for Design, Backend and QA at minimum)
      if (d === "design") { const tb = tablet(true); tb.position.set(0.45, 0.75, -0.12); tb.rotation.y = -0.3; st.add(tb); const sw = swatches(); sw.position.set(-0.55, 0.75, -0.2); st.add(sw); }
      if (d === "backend" || d === "infra") { const r = rack(); r.position.set(i === 0 ? -0.95 : 0.95, 0, -0.25); st.add(r); }
      if (d === "qa") { const ds = deviceStand(); ds.position.set(0.5, 0.75, -0.3); st.add(ds); }
      if (d === "research") { const b = books(5, -1); b.position.set(-0.62, 0.75, -0.42); st.add(b); const bs = bookStackFlat(2); bs.position.set(0.5, 0.75, -0.2); st.add(bs); }
      if (d === "docs") { const nb = notebook(); nb.position.set(0.45, 0.75, -0.15); nb.rotation.y = 0.3; st.add(nb); }
      if (d === "frontend") { const lt = laptop(); lt.position.set(0.5, 0.75, -0.25); lt.rotation.y = -0.4; lt.scale.setScalar(0.8); st.add(lt); }
      if (d === "planning" && i === 0) { const wb = rbox(1.2, 0.8, 0.03, 0.01, M.paper()); wb.position.set(0.65, 1.3, -0.62); st.add(wb); }
      const ch = officeChair(); ch.position.set(0, 0, 0.32); ch.rotation.y = Math.PI; st.add(ch);
      const man = mannequin(); man.root.position.set(0, 0, 0.28); man.root.rotation.y = Math.PI; st.add(man.root);
      const state: TaskState = ses?.state ?? "idle";
      if (!ses) man.root.visible = false; else pose(man, state);
      const light = new THREE.Mesh(new THREE.CylinderGeometry(0.035, 0.035, 0.012, 20), new THREE.MeshBasicMaterial({ color: STATE_COLOR[state], toneMapped: false })); light.position.set(-0.6, 0.755, -0.05); light.visible = !!ses; st.add(light);
      mergeStatic(st, [man.root, light]); // ~40 meshes → one per material
      root.add(st); objects.push({ id: `st:${sid}`, node: st });
      stations.push({ id: sid, dept: d, session: ses, man, light, group: st });
    }
  }
  // plants as quiet anchors
  [[-5.8, -3.9, 1.6], [5.9, -3.9, 1.4], [5.9, 3.9, 1.5]].forEach(([x, z, s]) => { const p = plant(s); p.position.set(x, 0, z); root.add(p); });

  KIT.seg = prevSeg;
  // ── low-cost state animation (12 fps cap in runtime; only working + reviewing move) ──
  const animated = () => stations.filter((s) => s.man.root.visible && s.group.visible && (s.session?.state === "working" || s.session?.state === "reviewing") && !s.man.parts[0].userData.dim);
  const tick = (t: number) => {
    const list = animated(); if (!list.length) return false;
    for (const s of list) {
      const ph = t * 6 + s.id.length;
      if (s.session!.state === "working") { s.man.armL.rotation.x = -1.15 + Math.sin(ph) * 0.07; s.man.armR.rotation.x = -1.15 + Math.sin(ph + 1.7) * 0.07; s.man.head.rotation.x = Math.sin(t * 1.3) * 0.04; }
      else s.man.head.rotation.y = Math.sin(t * 0.8 + s.id.length) * 0.35;
    }
    return true;
  };
  const setFilter = (match: (s: StationRef) => boolean) => {
    for (const s of stations) {
      const okm = match(s); s.man.parts[0].userData.dim = !okm;
      if (s.session) { if (!okm) s.man.parts.forEach((p) => (p.material = ghost())); else pose(s.man, s.session.state); s.light.visible = okm; }
    }
  };
  return {
    stations, setFilter,
    def: {
      group: root, objects, tick, tickFps: 12,
      camera: { pos: [6.6, 8.2, 9.4], target: [0.6, 0.1, 0.2], fov: 34 },
      light: { keyIntensity: 2.0, envIntensity: 0.55, warm: true, exposure: 1.02 },
      limits: { minDist: 2.2, maxDist: 24, minPolar: 0.2, maxPolar: 1.25, minAz: -0.9, maxAz: 1.5 },
    },
  };
}
