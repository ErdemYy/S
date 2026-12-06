// Phase 14 — Control Center / Windows Control Engine static checks (node --test). Reads source files as text only.
// - tr / en parity of the Control Center dictionary
// - every `ctl.*` key the Rust engine (s-control + control shell) can emit is translated (results, reasons, warnings,
//   plan lines, plan titles per action kind, profile steps)
// - every literal key the Control Center renders exists; dynamic families exist for every enum value
// - the Island's new notice kinds and quick-control strings exist in both Island languages
// - nothing in the frontend sends a risk class: the Action type has no risk field and the screen never builds one
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const src = (p: string) => readFileSync(join(root, p), "utf8");
const keysOf = (file: string, name: string) => {
  const d = src(file); const a = d.indexOf(`const ${name}: Record<string, string> = {`); const b = d.indexOf("\n};", a);
  assert.ok(a >= 0 && b > a, `${file}:${name}`);
  return new Set([...d.slice(a, b).matchAll(/"([A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
};
const diff = (a: Set<string>, b: Set<string>) => [...a].filter((k) => !b.has(k));
const CTL = "apps/desktop/src/core/i18n-ctl-data.ts", ISL = "apps/desktop/src/island/i18n.ts";
const rustFiles = [
  ...readdirSync(join(root, "crates/s-control/src")).filter((f) => f.endsWith(".rs") && f !== "tests.rs").map((f) => `crates/s-control/src/${f}`),
  ...readdirSync(join(root, "crates/s-control/src/win")).map((f) => `crates/s-control/src/win/${f}`),
  "apps/desktop/src-tauri/src/control_cmd.rs",
];

test("Control Center dictionary has the same keys in tr and en", () => {
  const tr = keysOf(CTL, "TR"), en = keysOf(CTL, "EN");
  assert.ok(tr.size > 300, String(tr.size));
  assert.deepEqual(diff(tr, en), [], "tr-only");
  assert.deepEqual(diff(en, tr), [], "en-only");
});

test("every ctl.* key the Rust engine emits is translated", () => {
  const tr = keysOf(CTL, "TR");
  const emitted = new Set<string>();
  for (const f of rustFiles) for (const m of src(f).matchAll(/"((?:ctl|errors\.ctl)\.[A-Za-z]+(?:\.[A-Za-z]+)*)"/g)) emitted.add(m[1]);
  // Phase 14 Assistant rows / values from the control bridge
  for (const m of src("apps/desktop/src-tauri/src/control_assistant.rs").matchAll(/"(asl\.[a-z]+\.[A-Za-z]+)"/g)) emitted.add(m[1]);
  for (const p of ["internet", "local", "none", "unknown"]) emitted.add(`asl.net.${p}`);
  for (const p of ["lock", "sleep", "hibernate", "shutdown", "restart", "cancel"]) emitted.add(`asl.pw.${p}`);
  const asst = src("crates/s-assistant/src/tools.rs");
  const listOf = (name: string) => { const a = asst.indexOf(`pub const ${name}`); return [...asst.slice(a, asst.indexOf("];", a)).matchAll(/"([A-Za-z]+)"/g)].map((m) => m[1]); };
  for (const w of listOf("WIN_OPS")) emitted.add(`asl.wo.${w}`);
  for (const p of listOf("SETTINGS_PAGES")) emitted.add(`asl.sp.${p}`);
  for (const n of ["set_brightness", "set_app_volume", "arrange_window", "power_action", "set_radio", "open_windows_settings", "copy_to_clipboard", "take_screenshot"]) emitted.add(`asl.plan.${n}`);
  assert.ok(emitted.size > 100, String(emitted.size));
  // asl.* keys that already existed (Phase 11/13) live in the Assistant dictionary
  const aslSrc = src("apps/desktop/src/core/i18n-asl.ts");
  const asl = new Set([...aslSrc.matchAll(/"([A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
  assert.deepEqual(diff(emitted, tr).filter((k) => k !== "ctl.err.invalid" && !asl.has(k)), []);
  // plan titles are `ctl.plan.<kind>` for every action kind
  const kinds = [...src("crates/s-control/src/action.rs").matchAll(/=> "([a-zA-Z]+)",/g)].map((m) => m[1]);
  assert.ok(kinds.length >= 30, String(kinds.length));
  assert.deepEqual(kinds.filter((k) => !tr.has(`ctl.plan.${k}`)), []);
});

test("every key the Control Center renders exists, with dynamic families complete", () => {
  const tr = keysOf(CTL, "TR");
  const prodSrc = src("apps/desktop/src/core/i18n-prod.ts");
  const prod = new Set([...prodSrc.matchAll(/"([A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
  const used = new Set([...src("apps/desktop/src/screens/control-live.ts").matchAll(/\bt\("([a-zA-Z]+\.[A-Za-z0-9_.]+)"/g)].map((m) => m[1]));
  assert.deepEqual([...used].filter((k) => !tr.has(k) && !prod.has(k) && !k.startsWith("nav.")), []);
  const fam: Record<string, string[]> = {
    "ctl.v": ["quick", "audio", "display", "network", "devices", "power", "apps", "files", "capture", "profiles", "settings", "history"],
    "ctl.qc": ["volume", "mute", "brightness", "wifi", "bluetooth", "audioDevice", "battery", "powerPlan", "media", "screenshot", "focus", "assistant", "lock"],
    "ctl.sp": ["display", "nightLight", "sound", "bluetooth", "wifi", "networkStatus", "vpn", "battery", "power", "storage", "notifications", "apps", "defaultApps", "windowsUpdate", "accessibility", "personalization", "privacy", "location", "windowsSecurity", "snip"],
    "ctl.wo": ["focus", "minimize", "maximize", "restore", "snapLeft", "snapRight", "snapTop", "snapBottom", "center", "nextMonitor"],
    "ctl.pk2": ["development", "gaming", "study", "creative", "night", "meeting", "batterySaver", "custom"],
    "ctl.dk": ["headset", "speaker", "microphone", "keyboard", "mouse", "phone", "controller", "storage", "other"],
    "ctl.or": ["landscape", "portrait", "landscapeFlipped", "portraitFlipped"],
    "ctl.n.c": ["internet", "local", "none", "unknown"],
    "ctl.k": ["wifi", "ethernet", "cellular", "vpn", "other"],
    "ctl.pk": ["lock", "sleep", "hibernate", "shutdown", "restart"],
    "ctl.o": ["user", "assistant", "automation"],
    "ctl.p.mech": ["windowsTimer", "sCountdown"],
    "ctl.plan.risk": ["confirm", "highRisk"],
  };
  for (const [p, vs] of Object.entries(fam)) for (const v of vs) assert.ok(tr.has(`${p}.${v}`), `${p}.${v}`);
  assert.ok(prod.has("nav.control"), "dock label is in the always-loaded dictionary");
});

test("Island strings for the new live activities and quick controls exist in both languages", () => {
  const tr = keysOf(ISL, "TR"), en = keysOf(ISL, "EN");
  for (const k of ["isl.n.brightness", "isl.n.screenshot", "isl.n.powerPending", "isl.n.network", "isl.n.displayPending", "isl.n.controlDone", "nisl.ctl.brightness", "nisl.ctl.wifi", "nisl.ctl.bluetooth", "nisl.ctl.screenshot", "nisl.ctl.highRisk"]) {
    assert.ok(tr.has(k) && en.has(k), k);
  }
  // every notice kind the hub maps has its key
  const keys = [...src("apps/desktop/src-tauri/src/desktop_cmd.rs").matchAll(/K::[A-Za-z]+ => "(isl\.n\.[A-Za-z]+)"/g)].map((m) => m[1]);
  assert.deepEqual(keys.filter((k) => !tr.has(k)), []);
});

test("the frontend never decides risk: no risk field in actions, Confirm/HighRisk go through plan + execute", () => {
  const b = src("apps/desktop/src/ipc/bindings.ts");
  const a = b.indexOf("export type CtlAction = "); const e = b.indexOf("\n", a);
  const action = b.slice(a, e);
  assert.ok(a > 0 && !/risk/i.test(action), "CtlAction carries no risk");
  assert.ok(!/(command|exe|path|uri|url|args|script)\??:/.test(action), "no free command / path / URI fields");
  const screen = src("apps/desktop/src/screens/control-live.ts");
  for (const k of ["lock", "sleep", "hibernate", "shutdown", "restart", "wifiDisconnect", "launchApp", "closeWindow", "setDisplayMode", "setTopology", "renameItem", "newFolder"]) {
    assert.ok(!new RegExp(`direct\\(\\{ kind: "${k}"`).test(screen), `${k} is never sent as a direct action`);
  }
});
