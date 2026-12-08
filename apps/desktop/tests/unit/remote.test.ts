// Phase 17 — S Remote static checks (node --test). Reads source files as text only.
// - tr / en parity of the phone client and Settings › Remote Access dictionaries; every literal key used exists
// - every error key the remote engine / IPC shell can emit is translated
// - the phone client never writes credentials to storage, never renders raw HTML, and its service worker never
//   caches the API
// - the phone client is a separate entry that does not pull the main app, Tauri or IPC bindings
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

const PHONE = "apps/desktop/src/remote/i18n.ts", DESK = "apps/desktop/src/core/i18n-remote.ts";
const MAIN = "apps/desktop/src/remote/main.tsx", API = "apps/desktop/src/remote/api.ts", SET = "apps/desktop/src/screens/settings-remote.ts";

test("phone and desktop remote dictionaries have the same keys in tr and en", () => {
  for (const f of [PHONE, DESK]) {
    const tr = keysOf(f, "TR"), en = keysOf(f, "EN");
    assert.ok(tr.size > 60, `${f}: ${tr.size}`);
    assert.deepEqual(diff(tr, en), [], `${f}: tr-only`);
    assert.deepEqual(diff(en, tr), [], `${f}: en-only`);
  }
});

test("every literal key the phone client and the settings panel use exists", () => {
  const phone = keysOf(PHONE, "TR");
  const used = [...src(MAIN).matchAll(/t\("([a-zA-Z]+\.[A-Za-z0-9_.]+)"/g)].map((m) => m[1]);
  assert.ok(used.length > 50);
  assert.deepEqual(used.filter((k) => !phone.has(k)), [], "phone");
  for (const s of ["systemRead", "aiRead", "projectRead", "focusRead", "notificationsRead", "media", "appLaunch", "workspace", "assistant", "aiPlan", "aiExecute", "automation", "focusControl", "windowsControl", "knowledge", "power"]) {
    assert.ok(phone.has(`scope.${s}`), s);
  }
  for (const k of ["aiRun", "appLaunch", "workspace", "automationRun", "assistantPlan", "assistantSend"]) assert.ok(phone.has(`appr.k.${k}`), k);
  // notification keys the shell forwards (remote_gw.rs)
  for (const m of src("apps/desktop/src-tauri/src/remote_gw.rs").matchAll(/"(rmt\.n\.[A-Za-z]+)"/g)) assert.ok(phone.has(m[1]), m[1]);
  const desk = keysOf(DESK, "TR");
  const usedD = [...src(SET).matchAll(/"(rmt\.[A-Za-z0-9_.]+)"/g)].map((m) => m[1]);
  assert.deepEqual(usedD.filter((k) => !desk.has(k)), [], "settings");
  for (const st of ["off", "starting", "running", "failed"]) assert.ok(desk.has(`rmt.st.${st}`), st);
});

test("every remote error key the backend can emit is translated on the desktop", () => {
  const desk = keysOf(DESK, "TR");
  for (const f of ["crates/s-remote/src/core.rs", "apps/desktop/src-tauri/src/remote_cmd.rs"]) {
    for (const m of src(f).matchAll(/"(rmt\.err\.[A-Za-z]+)"/g)) assert.ok(desk.has(m[1]), `${f}: ${m[1]}`);
  }
});

test("the phone client keeps no credential in script-readable storage and renders no raw HTML", () => {
  for (const f of [MAIN, API]) {
    const s = src(f);
    assert.ok(!s.includes("dangerouslySetInnerHTML"), f);
    assert.ok(!/innerHTML/.test(s), f);
    assert.ok(!/document\.cookie/.test(s), f);
    assert.ok(!/sessionStorage/.test(s), f);
    // localStorage only for the four non-sensitive preferences
    for (const m of s.matchAll(/localStorage\.setItem\(([^,]+),/g)) assert.equal(m[1].trim(), "k", f);
  }
  const prefs = [...src(MAIN).matchAll(/const PREF_[A-Z]+ = "([^"]+)"/g)].map((m) => m[1]);
  assert.deepEqual(prefs.sort(), ["s-remote-lang", "s-remote-speak", "s-remote-theme", "s-remote-voice"]);
  // the pairing fragment is removed from the address bar before anything else runs
  assert.ok(/history\.replaceState\(null, "", "\/"\)/.test(src(MAIN)));
  // every API call sends the anti-CSRF header; POSTs an idempotency key
  assert.ok(src(API).includes('"X-S-Remote": "1"') && src(API).includes('"Idempotency-Key"'));
});

test("the service worker never caches the API or the event stream", () => {
  const sw = src("apps/desktop/public/remote-sw.js");
  assert.ok(/url\.pathname\.startsWith\("\/api\/"\)\) return;/.test(sw), "API is network-only");
  assert.ok(!/push|sync|notificationclick/i.test(sw.replace(/No push, no background sync\./, "")), "no push / background sync");
});

test("the phone client is a separate entry without Tauri, IPC bindings or the main bundle", () => {
  for (const f of [MAIN, API, PHONE]) {
    const s = src(f);
    assert.ok(!s.includes("@tauri-apps"), f);
    assert.ok(!s.includes("ipc/bindings"), f);
    assert.ok(!/from "\.\.\/(screens|core|components|platform)\//.test(s), f);
  }
  assert.ok(src("apps/desktop/vite.config.ts").includes('remote: fileURLToPath(new URL("./remote.html"'));
  assert.ok(src("apps/desktop/remote.html").includes("data-s-remote"), "marker the shell checks before serving");
});

test("every notification and task type a phone can receive has a text", () => {
  const phone = keysOf(PHONE, "TR");
  const rust = src("crates/s-remote/src/core.rs") + src("apps/desktop/src-tauri/src/remote_gw.rs");
  const notes = new Set([...rust.matchAll(/"(rmt\.n\.[A-Za-z]+)"/g)].map((m) => m[1]));
  assert.ok(notes.size >= 10, `${notes.size}`);
  assert.deepEqual(diff(notes, phone), []);
  const types = /const TASK_TYPES = \[(.*?)\]/.exec(src(MAIN))![1].match(/\w+/g)!;
  assert.deepEqual(types.filter((x) => !phone.has(`ai.type.${x}`)), []);
});
