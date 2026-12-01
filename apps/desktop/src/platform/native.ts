// Runtime detection. In the native app Tauri injects its IPC bridge before any page script runs; in a plain
// browser (Vite dev server used by the browser regression suites) it is absent and every adapter falls back
// to the prototype behaviour (localStorage), so the approved prototype QA keeps working unchanged.
export const isNative = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
