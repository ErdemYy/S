// Workspace rooms built from the shared miniature kit. Every room is a small, finished diorama on a
// plinth: same materials, same light rig, same scale — only the furniture and the story change.
// Development is the interactive room; the other five are rendered once into static concept images.
import {
  THREE, M, PAL, mat, at, rbox, cyl, room, rug, desk, monitor, curvedMonitor, keyboard, mouse, pcTower, lamp, chair, mug,
  books, bookStackFlat, notebook, laptop, tablet, swatches, sculpture, controller, headsetStand, speaker, plant, frame, shelf,
  armchair, sideTable, type ScreenKind,
} from "./kit";

export type RoomId = "development" | "gamedev" | "study" | "creative" | "gaming" | "personal";
export const ROOM_IDS: RoomId[] = ["development", "gamedev", "study", "creative", "gaming", "personal"];

export interface RoomObject { id: string; node: THREE.Object3D; screens?: ScreenKind[]; lamp?: boolean }
export interface RoomDef {
  id: RoomId;
  group: THREE.Group;
  objects: RoomObject[];
  camera: { pos: [number, number, number]; target: [number, number, number]; fov: number };
  light: { keyIntensity: number; envIntensity: number; warm: boolean; exposure: number };
}

const oak = () => mat("oak", () => new THREE.MeshStandardMaterial({ color: 0x8a7560, roughness: 0.62 }));
const deskMat = () => mat("deskMat", () => new THREE.MeshStandardMaterial({ color: 0x1b1b1e, roughness: 1 }));

/** Wall-mounted shelf with books and an object; returns the group positioned against the back wall. */
function wallShelf(x: number, y: number, z: number, w = 1.2, withSculpture = true, accent = 2) {
  const g = new THREE.Group();
  g.add(shelf(w));
  const b = books(7, accent); b.position.set(-w / 2 + 0.06, 0.015, 0); g.add(b);
  if (withSculpture) { const s = sculpture(); s.position.set(w / 2 - 0.16, 0.015, 0); s.scale.setScalar(0.9); g.add(s); }
  return at(g, x, y, z);
}
/** Light bar that sits on top of a monitor (titanium body, warm underside). */
function lightBar(w: number) {
  const g = new THREE.Group();
  const b = cyl(0.012, 0.012, w, M.titanium(), 16); b.rotation.z = Math.PI / 2; g.add(b);
  const glow = rbox(w * 0.92, 0.003, 0.01, 0.001, mat("barGlow", () => new THREE.MeshBasicMaterial({ color: 0xfff1e0 })), 1); glow.position.set(0, -0.012, 0.004); glow.castShadow = false; g.add(glow);
  return g;
}
function cableTray(w: number) { const t = rbox(w, 0.02, 0.08, 0.006, M.matteBlack(), 1); t.castShadow = false; return t; }

// ─────────────────────────────────────────────────────────────────────────
function development(): RoomDef {
  const g = new THREE.Group(); g.add(room());
  g.add(at(rug(2.8, 2.1, 0x222225), 0.3, 0.006, -0.8));

  const d = desk(2.5, 0.86, 0.74); at(d, 0.3, 0, -1.55); g.add(d);
  const top = 0.74;
  g.add(at(cableTray(1.6), 0.3, top - 0.12, -1.86));
  g.add(at(rbox(1.0, 0.004, 0.4, 0.002, deskMat(), 1), 0.32, top + 0.002, -1.32));

  const main = monitor("monitorMain", "code", 0.86, 0.48, 0.18); at(main, 0.28, top, -1.74); g.add(main);
  const bar = lightBar(0.5); bar.position.set(0, 0.18 + 0.48 + 0.07, 0.01); main.add(bar);
  const side = monitor("monitorSide", "docs", 0.34, 0.6, 0.12); at(side, -0.58, top, -1.66, 0.42); g.add(side);

  const kb = keyboard("keyboard", 0.44); at(kb, 0.26, top + 0.004, -1.3); g.add(kb);
  g.add(at(mouse(), 0.68, top + 0.004, -1.28));
  const nb = notebook(); at(nb, -0.5, top, -1.22, 0.22); g.add(nb);
  const pen = cyl(0.004, 0.004, 0.14, M.titanium(), 10); pen.rotation.set(0, 0, Math.PI / 2); pen.rotation.y = 0.6; at(pen, -0.42, top + 0.02, -1.2); g.add(pen);
  const m = mug("mug"); at(m, 0.98, top, -1.32); g.add(m);
  const hs = headsetStand(); at(hs, 1.28, top, -1.72, -0.3); g.add(hs);
  const lp = lamp("lamp"); at(lp, -1.12, top, -1.74, -0.25); g.add(lp);

  const pc = pcTower("pc"); at(pc, 1.92, 0, -1.6, -0.18); g.add(pc);
  const ch = chair("chair"); at(ch, 0.36, 0, -0.62, Math.PI + 0.18); g.add(ch);

  g.add(wallShelf(0.5, 1.62, -1.94, 1.3, true, 2));
  const fr = frame("logo", 0.42, 0.42); at(fr, -1.55, 1.48, -2.03); g.add(fr);
  const fr2 = frame("terminal", 0.3, 0.42); at(fr2, -2.0, 1.36, -2.03); g.add(fr2);
  const pl = plant(1.7); at(pl, -2.28, 0, -1.72); g.add(pl);
  const sp = speaker(); at(sp, 2.3, 0, -1.72, -0.4); sp.scale.setScalar(2.2); g.add(sp);

  return {
    id: "development", group: g,
    objects: [
      { id: "monitorMain", node: main, screens: ["code", "terminal", "docs"] },
      { id: "monitorSide", node: side, screens: ["docs", "terminal", "code"] },
      { id: "keyboard", node: kb },
      { id: "pc", node: pc },
      { id: "lamp", node: lp, lamp: true },
      { id: "mug", node: m },
      { id: "chair", node: ch },
    ],
    camera: { pos: [3.7, 2.55, 3.3], target: [0.1, 0.82, -1.15], fov: 34 },
    light: { keyIntensity: 2.2, envIntensity: 0.45, warm: false, exposure: 1 },
  };
}

function gamedev(): RoomDef {
  const g = new THREE.Group(); g.add(room());
  g.add(at(rug(3.0, 2.2, 0x1f1f22), 0.2, 0.006, -0.8));
  // L-shaped desk
  const d1 = desk(2.4, 0.86); at(d1, 0.5, 0, -1.55); g.add(d1);
  const d2 = desk(1.5, 0.76); at(d2, -1.6, 0, -1.2, Math.PI / 2); g.add(d2);
  const top = 0.74;
  const cm = curvedMonitor("gd-main", "viewport"); at(cm, 0.55, top, -1.78); g.add(cm);
  const nodes = monitor("gd-nodes", "nodes", 0.6, 0.34); at(nodes, -1.72, top, -1.2, Math.PI / 2); g.add(nodes);
  const kb = keyboard("gd-kb", 0.42); g.add(at(kb, 0.5, top + 0.004, -1.28));
  g.add(at(mouse(), 0.92, top + 0.004, -1.26));
  const pad = controller(); g.add(at(pad, -0.25, top, -1.3, 0.4));
  const tab = tablet(true); g.add(at(tab, -1.45, top, -0.95, Math.PI / 2 - 0.2));
  const sc = sculpture(); sc.scale.setScalar(1.3); g.add(at(sc, 1.45, top, -1.7));
  g.add(at(speaker(), -0.5, top, -1.75, 0.3), at(speaker(), 1.6, top, -1.6, -0.3));
  const chr = chair("gd-chair"); g.add(at(chr, 0.45, 0, -0.62, Math.PI - 0.1));
  // wall: game posters + figurine shelf
  g.add(at(frame("game", 0.62, 0.42), -0.55, 1.55, -2.03), at(frame("viewport", 0.42, 0.42), 0.35, 1.55, -2.03));
  const sh = new THREE.Group(); sh.add(shelf(0.9)); [-0.25, 0, 0.25].forEach((x, i) => { const f = sculpture(); f.scale.setScalar(0.55 + i * 0.12); f.position.set(x, 0.015, 0); sh.add(f); });
  g.add(at(sh, 1.45, 1.45, -1.94));
  g.add(at(plant(1.5), 2.3, 0, -1.75));
  return { id: "gamedev", group: g, objects: [
    { id: "engine", node: cm }, { id: "layout", node: nodes }, { id: "editor", node: kb }, { id: "modeling", node: tab },
    { id: "folder", node: sh }, { id: "activate", node: pad }, { id: "chair", node: chr },
  ], camera: { pos: [3.6, 2.6, 3.4], target: [0, 0.8, -1.1], fov: 34 }, light: { keyIntensity: 2.0, envIntensity: 0.42, warm: false, exposure: 1 } };
}

function study(): RoomDef {
  const g = new THREE.Group(); g.add(room());
  g.add(at(rug(2.6, 2.0, 0x2c2925), 0.2, 0.006, -0.85));
  const d = desk(2.0, 0.8, 0.74, M.wood()); at(d, 0.2, 0, -1.6); g.add(d);
  const top = 0.74;
  const lt = laptop(); at(lt, 0.15, top, -1.55); g.add(lt);
  const nb = notebook(); at(nb, 0.62, top, -1.4, -0.25); g.add(nb);
  g.add(at(bookStackFlat(3), -0.45, top, -1.62, 0.2));
  const mg = mug("st-mug"); g.add(at(mg, 0.85, top, -1.7));
  const lp = lamp("st-lamp", 0xffcf9a); g.add(at(lp, -0.75, top, -1.76, -0.1));
  const chr = chair("st-chair"); g.add(at(chr, 0.25, 0, -0.7, Math.PI + 0.1));
  // full bookcase wall (one selectable object: the Knowledge library)
  const shelves = new THREE.Group(); g.add(shelves);
  for (let r = 0; r < 4; r++) {
    const row = new THREE.Group(); row.add(shelf(1.8)); shelves.add(row);
    const b1 = books(9, r === 1 ? 3 : -1); b1.position.set(-0.85, 0.015, 0); row.add(b1);
    const b2 = books(6, -1); b2.position.set(0.25, 0.015, 0); row.add(b2);
    at(row, -1.72, 0.45 + r * 0.42, -1.94);
  }
  // reading corner
  const ac = armchair(); at(ac, -1.95, 0, -0.35, 0.75); g.add(ac);
  const st = sideTable(); at(st, -1.2, 0, 0.15); g.add(st);
  g.add(at(bookStackFlat(2), -1.2, 0.515, 0.15, 0.5));
  g.add(at(plant(1.4), 2.3, 0, -1.7));
  g.add(at(frame("docs", 0.5, 0.34), 1.5, 1.5, -2.03));
  return { id: "study", group: g, objects: [
    { id: "library", node: shelves }, { id: "notes", node: nb }, { id: "plan", node: lt }, { id: "focus", node: mg },
    { id: "lamp", node: lp, lamp: true }, { id: "armchair", node: ac },
  ], camera: { pos: [3.5, 2.5, 3.6], target: [-0.3, 0.8, -1.0], fov: 35 }, light: { keyIntensity: 1.7, envIntensity: 0.38, warm: true, exposure: 1.02 } };
}

function creative(): RoomDef {
  const g = new THREE.Group(); g.add(room());
  g.add(at(rug(3.0, 2.2, 0x2a2a2d), 0.3, 0.006, -0.85));
  const d = desk(2.6, 0.95, 0.74, oak()); at(d, 0.3, 0, -1.5); g.add(d);
  const top = 0.74;
  const mon = monitor("cr-main", "design", 0.9, 0.52, 0.18); at(mon, 0.15, top, -1.72); g.add(mon);
  const tab = tablet(true); g.add(at(tab, 0.25, top, -1.18, 0.05));
  const sw0 = swatches(); g.add(at(sw0, 0.95, top, -1.22, -0.3));
  g.add(at(sculpture(), -0.95, top, -1.7));
  const nb = notebook(); g.add(at(nb, -0.6, top, -1.22, 0.3));
  g.add(at(mug("cr-mug"), 1.15, top, -1.65));
  const lp = lamp("cr-lamp"); g.add(at(lp, 1.35, top, -1.85, Math.PI - 0.6));
  g.add(at(chair("cr-chair"), 0.3, 0, -0.62, Math.PI));
  // gallery wall
  const wall = new THREE.Group(); wall.add(at(frame("design", 0.56, 0.4), -1.3, 1.6, -2.03), at(frame("logo", 0.34, 0.34), -0.45, 1.66, -2.03), at(frame("game", 0.34, 0.48), 0.2, 1.6, -2.03)); g.add(wall);
  const sw = new THREE.Group(); sw.add(shelf(0.7)); const sc = sculpture(); sc.position.set(0, 0.015, 0); sw.add(sc); g.add(at(sw, 1.4, 1.5, -1.94));
  g.add(at(plant(1.9), -2.28, 0, -1.7), at(plant(1.1), 2.3, 0, -1.75));
  return { id: "creative", group: g, objects: [
    { id: "design", node: mon }, { id: "relations", node: wall }, { id: "references", node: nb }, { id: "layout", node: tab },
    { id: "lamp", node: lp, lamp: true }, { id: "swatches", node: sw0 },
  ], camera: { pos: [3.6, 2.55, 3.4], target: [0.1, 0.85, -1.15], fov: 34 }, light: { keyIntensity: 2.3, envIntensity: 0.5, warm: true, exposure: 1.03 } };
}

function gaming(): RoomDef {
  const g = new THREE.Group(); g.add(room());
  g.add(at(rug(2.8, 2.2, 0x18181b), 0.3, 0.006, -0.8));
  const d = desk(2.2, 0.8); at(d, 0.3, 0, -1.6); g.add(d);
  const top = 0.74;
  const cm = curvedMonitor("gm-main", "game"); at(cm, 0.3, top, -1.82); g.add(cm);
  const kb = keyboard("gm-kb", 0.4); g.add(at(kb, 0.22, top + 0.004, -1.33));
  g.add(at(mouse(), 0.62, top + 0.004, -1.3));
  const pad = controller(); g.add(at(pad, -0.35, top, -1.32, 0.3));
  const hs = headsetStand(); g.add(at(hs, 1.15, top, -1.75, -0.4));
  g.add(at(speaker(), -0.6, top, -1.8, 0.35));
  const pc = pcTower("gm-pc"); pc.scale.setScalar(1.35); g.add(at(pc, 1.85, 0, -1.6, -0.25));
  g.add(at(chair("gm-chair"), 0.35, 0, -0.62, Math.PI + 0.12));
  // controlled light: thin signal strip under the shelf, nothing else glows
  const strip = rbox(1.5, 0.008, 0.008, 0.002, M.signalLed(), 1); strip.castShadow = false; g.add(at(strip, 0.3, 1.39, -1.86));
  const sh = new THREE.Group(); sh.add(shelf(1.6)); const b = books(5, -1); b.position.set(-0.7, 0.015, 0); sh.add(b); [0.2, 0.45].forEach((x) => { const c = controller(); c.position.set(x, 0.015, 0); c.rotation.x = -0.25; sh.add(c); });
  g.add(at(sh, 0.3, 1.42, -1.94));
  g.add(at(frame("game", 0.72, 0.42), -1.75, 1.5, -2.03));
  g.add(at(plant(1.3), -2.28, 0, -1.7));
  return { id: "gaming", group: g, objects: [
    { id: "apps", node: cm }, { id: "activate", node: pad }, { id: "system", node: pc }, { id: "keyboard", node: kb }, { id: "headset", node: hs },
  ], camera: { pos: [3.5, 2.4, 3.4], target: [0.1, 0.85, -1.2], fov: 34 }, light: { keyIntensity: 1.25, envIntensity: 0.26, warm: false, exposure: 0.95 } };
}

function personal(): RoomDef {
  const g = new THREE.Group(); g.add(room());
  g.add(at(rug(3.2, 2.4, 0x2d2b28), -0.2, 0.006, -0.6));
  const ac = armchair(); at(ac, -0.7, 0, -1.2, 0.25); g.add(ac);
  const st = sideTable(); at(st, 0.25, 0, -1.25); g.add(st);
  const mg = mug("ps-mug"); const bs = bookStackFlat(2); g.add(at(mg, 0.32, 0.515, -1.2), at(bs, 0.15, 0.515, -1.32, 0.4));
  const lp = lamp("ps-lamp", 0xffcf9a); g.add(at(lp, 0.05, 0.515, -1.42, 0.4));
  // low sideboard with records + speaker
  const media = new THREE.Group(); g.add(media);
  const sb = rbox(1.6, 0.5, 0.42, 0.03, M.wood()); sb.position.set(1.6, 0.25, -1.82); media.add(sb);
  media.add(at(speaker(), 1.05, 0.5, -1.82), at(speaker(), 2.15, 0.5, -1.82));
  const rec = books(6, 4); rec.position.set(1.35, 0.5, -1.86); media.add(rec);
  g.add(at(frame("logo", 0.48, 0.48), 1.6, 1.4, -2.03));
  g.add(wallShelf(-1.4, 1.55, -1.94, 1.0, true, -1));
  g.add(at(plant(2.1), -2.28, 0, -1.7), at(plant(1.2), 2.3, 0, -1.2));
  const throwPillow = rbox(0.3, 0.12, 0.26, 0.05, mat("pillow", () => new THREE.MeshStandardMaterial({ color: 0xc9c6bf, roughness: 1 }))); throwPillow.rotation.set(-0.3, 0.3, 0.1); g.add(at(throwPillow, -0.62, 0.5, -1.25));
  return { id: "personal", group: g, objects: [
    { id: "apps", node: media }, { id: "notes", node: bs }, { id: "focus", node: mg }, { id: "activate", node: ac }, { id: "lamp", node: lp, lamp: true },
  ], camera: { pos: [3.3, 2.4, 3.6], target: [0, 0.65, -1.1], fov: 35 }, light: { keyIntensity: 1.8, envIntensity: 0.42, warm: true, exposure: 1.02 } };
}

const BUILDERS: Record<RoomId, () => RoomDef> = { development, gamedev, study, creative, gaming, personal };
/** One framing rule for all rooms: look at the plinth centre from each room's preferred direction. */
export function buildRoom(id: RoomId): RoomDef {
  // runtime guard: callers pass validated ids, but never call an inherited property (e.g. "constructor")
  if (!Object.hasOwn(BUILDERS, id)) throw new Error(`unknown room: ${String(id).slice(0, 32)}`);
  const d = BUILDERS[id]();
  const p = new THREE.Vector3(...d.camera.pos), t = new THREE.Vector3(...d.camera.target);
  const dir = p.sub(t).normalize(); dir.y += 0.12; dir.normalize();
  const target = new THREE.Vector3(0.1, 0.62, -0.72);
  const pos = target.clone().addScaledVector(dir, 9.1);
  d.camera = { pos: [pos.x, pos.y, pos.z], target: [target.x, target.y, target.z], fov: 30 };
  return d;
}
export { PAL };
