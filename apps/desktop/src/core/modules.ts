// Phase 21 — which modules are off. Rust decides and refuses their commands; here S only stops offering what cannot
// work (Dock, S Command, G-shortcuts, the screen itself). If the list cannot be read, everything stays visible.
import { listen } from "@tauri-apps/api/event";
import { commands } from "../ipc/bindings";
import { isNative } from "../platform/native";

let off = new Set<string>();
const subs = new Set<() => void>();
export const moduleOff = (id: string) => off.has(id);
export const onModules = (f: () => void) => { subs.add(f); };
export async function loadModules() {
  if (!isNative) return;
  const l = await commands.modulesList().catch(() => null);
  if (!l) return;
  const n = new Set(l.filter((m) => m.state === "disabled").map((m) => m.manifest.id));
  const same = n.size === off.size && [...n].every((x) => off.has(x));
  off = n;
  if (!same) subs.forEach((f) => f());
}
if (isNative) void listen("modules://changed", () => void loadModules()).catch(() => {});
