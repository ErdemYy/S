import { defineConfig } from "vite";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { version: string };

// S desktop frontend. Served only on 127.0.0.1 in development; production assets are bundled into S.exe and
// loaded through Tauri's asset protocol (no dev server, no CDN, no network). Tokens, fonts and brand marks are
// read from their single source of truth under ../../design.
export default defineConfig({
  base: "./",
  clearScreen: false,
  server: { host: "127.0.0.1", port: 1420, strictPort: true, fs: { strict: true, allow: [".", "../../design"] } },
  preview: { host: "127.0.0.1", port: 1420, strictPort: true },
  envPrefix: ["VITE_"],
  // single version source: package.json (kept equal to the Cargo workspace version by scripts/check-version.mjs)
  define: { __S_VERSION__: JSON.stringify(pkg.version) },
  build: {
    outDir: "dist",
    target: "es2022",
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 700,
    sourcemap: false,
    // Phase 13: the native Island and the optional Dock are separate, lightweight pages (no three.js, no main bundle)
    rollupOptions: {
      input: {
        main: fileURLToPath(new URL("./index.html", import.meta.url)),
        island: fileURLToPath(new URL("./island.html", import.meta.url)),
        dock: fileURLToPath(new URL("./dock.html", import.meta.url)),
        // Phase 17: the S Remote phone client (served only by S's loopback remote listener, never by the WebView)
        remote: fileURLToPath(new URL("./remote.html", import.meta.url)),
      },
    },
  },
});
