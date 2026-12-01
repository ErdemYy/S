// Entry point. In the native app the stored settings and local state are fetched from Rust *before* any
// screen module loads (they read their state synchronously at import time). In a browser this is a no-op.
import { isNative } from "./platform/native";

async function boot() {
  if (isNative) {
    const { commands } = await import("./ipc/bindings");
    const { initNativeKv } = await import("./platform/kv");
    try {
      const [settings, entries] = await Promise.all([commands.settingsGet(), commands.stateGetAll().catch(() => [])]);
      initNativeKv(settings, entries);
    } catch {
      // settings could not be read: the app still opens with defaults instead of a blank window
      console.warn("[S] settings unavailable at start; defaults in use");
    }
  }
  await import("./main");
}
void boot();
