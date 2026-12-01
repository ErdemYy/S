import { defineConfig } from "vite";

// S desktop frontend. Served only on 127.0.0.1 in development; production assets are bundled into S.exe and
// loaded through Tauri's asset protocol (no dev server, no CDN, no network). Tokens, fonts and brand marks are
// read from their single source of truth under ../../design.
export default defineConfig({
  base: "./",
  clearScreen: false,
  server: { host: "127.0.0.1", port: 1420, strictPort: true, fs: { strict: true, allow: [".", "../../design"] } },
  preview: { host: "127.0.0.1", port: 1420, strictPort: true },
  envPrefix: ["VITE_"],
  build: {
    outDir: "dist",
    target: "es2022",
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 700,
    sourcemap: false,
  },
});
