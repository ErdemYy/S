import { defineConfig } from "vite";

// Isolated prototype. Serves only on localhost; reads shared tokens/fonts/brand from ../
export default defineConfig({
  base: "./",
  server: { host: "127.0.0.1", port: 5174, strictPort: true, fs: { allow: [".."] } },
  preview: { host: "127.0.0.1", port: 5174, strictPort: true },
  build: {
    outDir: "dist",
    target: "es2022",
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 700,
    rollupOptions: { input: { main: "index.html", concepts: "concepts.html" } },
  },
});
