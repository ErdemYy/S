// Renders a single room still (one frame, no loop) for the static concept images.
import { THREE, createRenderer, stage } from "./three/kit";
import { buildRoom, ROOM_IDS, type RoomId } from "./three/rooms";

declare global { interface Window { __ready?: boolean; __error?: string } }
try {
  const q = new URLSearchParams(location.search);
  const id = (ROOM_IDS as string[]).includes(q.get("room") ?? "") ? (q.get("room") as RoomId) : "development";
  const canvas = document.getElementById("c") as HTMLCanvasElement;
  const renderer = createRenderer(canvas, { preserve: true });
  renderer.setPixelRatio(window.devicePixelRatio || 1);
  renderer.setClearColor(0x000000, 0);
  const def = buildRoom(id);
  const { scene } = stage(renderer, def.light);
  renderer.toneMappingExposure = def.light.exposure;
  scene.add(def.group);
  const w = window.innerWidth, h = window.innerHeight;
  renderer.setSize(w, h, false);
  const cam = new THREE.PerspectiveCamera(def.camera.fov * Math.max(1, 1.45 / (w / h)), w / h, 0.1, 40);
  cam.position.set(...def.camera.pos); cam.lookAt(new THREE.Vector3(...def.camera.target));
  renderer.render(scene, cam);
  window.__ready = true;
} catch (e) { window.__error = String(e); window.__ready = true; }
