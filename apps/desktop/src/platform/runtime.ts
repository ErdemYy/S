// Native runtime facts for the UI (Settings › About / Privacy). Filled once by the native shell; in a browser
// it stays null and the screens show their prototype text.
import type { AppInfo, RuntimeCapabilities } from "../ipc/bindings";

export const runtime: { info: AppInfo | null; caps: RuntimeCapabilities | null } = { info: null, caps: null };
