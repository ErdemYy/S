// Phase 13 — S Island / desktop integration static checks (node --test). Reads source files as text only.
// - tr / en parity of the Island and Settings › S Island dictionaries
// - every literal key the Island / Dock / settings panel renders exists
// - every desktop / launcher error key the backend can emit is translated in the main window
// - the Island and Dock pages are separate entries that do not pull the main app bundle
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const src = (p: string) => readFileSync(join(root, p), "utf8");
const keysOf = (file: string, name: string) => {
  const d = src(file); const a = d.indexOf(`const ${name}: Record<string, string> = {`); const b = d.indexOf("\n};", a);
  assert.ok(a >= 0 && b > a, `${file}:${name}`);
  return new Set([...d.slice(a, b).matchAll(/"([A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
};
const diff = (a: Set<string>, b: Set<string>) => [...a].filter((k) => !b.has(k));

const VOI = "apps/desktop/src/core/i18n-voice-data.ts";
const ISL = "apps/desktop/src/island/i18n.ts", DESK = "apps/desktop/src/core/i18n-desk.ts", ASL = "apps/desktop/src/core/i18n-asl.ts";

test("Island and desktop settings dictionaries have the same keys in tr and en", () => {
  for (const f of [ISL, DESK]) {
    const tr = keysOf(f, "TR"), en = keysOf(f, "EN");
    assert.ok(tr.size > 50, `${f}: ${tr.size}`);
    assert.deepEqual(diff(tr, en), [], `${f}: tr-only`);
    assert.deepEqual(diff(en, tr), [], `${f}: en-only`);
  }
});

test("Phase 16: voice dictionary has the same keys in tr and en; every voice key the UI renders exists", () => {
  const tr = keysOf(VOI, "VOICE_TR"), en = keysOf(VOI, "VOICE_EN");
  assert.deepEqual(diff(tr, en), [], "tr-only"); assert.deepEqual(diff(en, tr), [], "en-only");
  for (const f of ["apps/desktop/src/screens/settings-voice.ts", "apps/desktop/src/screens/assistant-live/Voice.tsx", "apps/desktop/src/island/main.ts"]) {
    const used = [...src(f).matchAll(/"(voi\.[A-Za-z0-9_.]+)"/g)].map((m) => m[1]);
    assert.deepEqual(used.filter((k) => !tr.has(k)), [], f);
  }
  // dynamic families: every state / origin the service can report
  for (const s of ["disabled", "ready", "waitingForWakeWord", "listening", "processingSpeech", "transcriptReview", "thinking", "awaitingApproval", "speaking", "completed", "cancelled", "error"]) assert.ok(tr.has(`voi.st.${s}`), s);
  for (const o of ["button", "shortcut", "wakeWord", "conversation", "test"]) assert.ok(tr.has(`voi.o.${o}`), o);
});

test("every literal key the Island, Dock and settings panel render exists", () => {
  // the Island merges the voice dictionary (Phase 16, data only)
  const isl = new Set([...keysOf(ISL, "TR"), ...keysOf(VOI, "VOICE_TR")]), desk = keysOf(DESK, "TR");
  const used = (file: string) => new Set([...src(file).matchAll(/\bt\("([a-zA-Z]+\.[A-Za-z0-9_.]+)"/g)].map((m) => m[1]));
  assert.deepEqual(diff(used("apps/desktop/src/island/main.ts"), isl), []);
  assert.deepEqual(diff(used("apps/desktop/src/island/dock.ts"), isl), []);
  // settings panel: its own dk.* keys (+ a few shared settings keys from i18n-se)
  assert.deepEqual([...used("apps/desktop/src/screens/settings-desktop.ts")].filter((k) => k.startsWith("dk.") && !desk.has(k)), []);
  // dynamic families the Island builds (`nisl.k.${kind}`, `nisl.ai.${state}`, `nisl.media.${status}`)
  for (const k of ["approval", "alert", "focus", "automation", "ai", "media", "voice"]) assert.ok(isl.has(`nisl.k.${k}`), k);
  for (const s of ["working", "waitingForUser"]) // the Island shows only live AI sessions (desktop_cmd)
  assert.ok(isl.has(`nisl.ai.${s}`), s);
  for (const s of ["playing", "paused", "stopped"]) assert.ok(isl.has(`nisl.media.${s}`), s);
  for (const m of ["home", "projects", "workspaces", "system", "ai", "assistant", "focus", "settings"]) assert.ok(isl.has(`dock.m.${m}`), m);
});

test("every desktop / launcher key the backend emits is translated in the main window", () => {
  const tr = keysOf(ASL, "TR"), en = keysOf(ASL, "EN");
  const rust = ["apps/desktop/src-tauri/src/desktop_cmd.rs", "crates/s-workspaces/src/launcher.rs"].map(src).join("\n");
  const used = new Set([...rust.matchAll(/"((?:errors\.desk|desk\.err|launch\.r)\.[A-Za-z0-9_]+)"/g)].map((m) => m[1]));
  // launcher refusals are built as `launch.r.<camelCase>`
  for (const m of src("crates/s-workspaces/src/launcher.rs").matchAll(/"launch\.r\.\{\}"|Refusal::(\w+) => "(\w+)"/g)) if (m[2]) used.add(`launch.r.${m[2]}`);
  assert.ok(used.size >= 6, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !tr.has(k) || !en.has(k)), []);
});

test("error keys the Island maps are the ones s-desk really emits", () => {
  const emitted = new Set([...src("crates/s-desk/src/model.rs").matchAll(/"(desk\.err\.[a-zA-Z]+)"/g)].map((m) => m[1]));
  const mapped = [...src("apps/desktop/src/island/main.ts").matchAll(/"(desk\.err\.[a-zA-Z]+)"/g)].map((m) => m[1]);
  assert.ok(mapped.length >= 2);
  assert.deepEqual(mapped.filter((k) => !emitted.has(k)), []);
});

test("Island and Dock are separate lightweight pages; no free-form HTML in dictionaries", () => {
  const vite = src("apps/desktop/vite.config.ts");
  for (const p of ["index.html", "island.html", "dock.html"]) assert.match(vite, new RegExp(p.replace(".", "\\.")));
  for (const f of ["apps/desktop/src/island/main.ts", "apps/desktop/src/island/dock.ts"]) {
    const s = src(f);
    assert.doesNotMatch(s, /from "three"|screens\/|components\/(island|dock|command|ui)"/, f);
    assert.doesNotMatch(s, /localStorage|indexedDB|fetch\(/, f); // no storage of media / audio data, no network
  }
  for (const f of [ISL, DESK]) assert.doesNotMatch(src(f), /<\/?(script|img|a|iframe)\b/i, f);
});

test("the visualizer draws only real frames (no timer-driven animation)", () => {
  const viz = src("apps/desktop/src/island/viz.ts");
  assert.doesNotMatch(viz, /setInterval|Math\.random/);
  assert.match(viz, /f\.silent/);
  const pal = src("apps/desktop/src/island/palette.ts");
  assert.match(pal, /data:/); // artwork tint only from local data: URLs
  assert.doesNotMatch(pal, /https?:\/\//);
});
