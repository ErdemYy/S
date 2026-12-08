import { defineConfig, type Plugin } from "vite";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { version: string };

/** Tauri freezes `Object.prototype` (`freezePrototype`, kept on). xterm.js 6.0.0 assigns `toString` to one plain object
 *  while loading, which then throws and leaves the terminal window empty. The same property is defined instead. Another
 *  xterm build fails here, not silently in the product. */
const xtermFrozen: Plugin = {
  name: "s-xterm-frozen-prototype",
  enforce: "pre",
  transform(code, id) {
    if (!/@xterm[\\/]xterm[\\/]lib[\\/]xterm\.mjs$/.test(id.split("?")[0])) return null;
    const hits = code.match(/\b[\w$]+\.toString=[\w$]+;/g) ?? [];
    if (hits.length !== 1) this.error(`xterm.js changed: ${hits.length} toString assignments, expected 1`);
    const [, o, f] = /^([\w$]+)\.toString=([\w$]+);$/.exec(hits[0])!;
    return { code: code.replace(hits[0], () => `Object.defineProperty(${o},"toString",{value:${f},configurable:true,writable:true});`), map: null };
  },
};

// S desktop frontend. Served only on 127.0.0.1 in development; production assets are bundled into S.exe and
// loaded through Tauri's asset protocol (no dev server, no CDN, no network). Tokens, fonts and brand marks are
// read from their single source of truth under ../../design.
export default defineConfig({
  base: "./",
  clearScreen: false,
  plugins: [xtermFrozen],
  optimizeDeps: { exclude: ["@xterm/xterm"] },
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
        // Phase 22: S Terminal has its own window; xterm.js is loaded nowhere else
        terminal: fileURLToPath(new URL("./terminal.html", import.meta.url)),
        // Phase 17: the S Remote phone client (served only by S's loopback remote listener, never by the WebView)
        remote: fileURLToPath(new URL("./remote.html", import.meta.url)),
      },
    },
  },
});
