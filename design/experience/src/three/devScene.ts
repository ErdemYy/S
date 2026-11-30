// Workspaces room scene — thin wrapper over the shared runtime (Phase 01B.1 API kept unchanged).
import { createRuntime, webglAvailable } from "./runtime";
import { setLamp, setScreen, type THREE, type ScreenKind } from "./kit";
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
export { webglAvailable };

export function createScene(host: HTMLElement, roomId: RoomId, opts: { reduced: () => boolean; label: string }): SceneApi {
  const def = buildRoom(roomId);
  const rt = createRuntime(host, { group: def.group, objects: def.objects, camera: def.camera, light: def.light }, { ...opts, name: `room:${roomId}` });
  const byId = new Map(def.objects.map((o) => [o.id, o]));
  return {
    room: def,
    select: rt.select, focus: rt.focus, reset: rt.reset, zoom: rt.zoom, onSelect: rt.onSelect, destroy: rt.destroy,
    setScreen(id, kind) { const o = byId.get(id); if (o) { setScreen(o.node as THREE.Group, kind); rt.invalidate(); } },
    toggleLamp(id) { const o = byId.get(id); if (!o) return false; const on = !o.node.userData.on; setLamp(o.node as THREE.Group, on); rt.invalidate(); return on; },
  };
}
