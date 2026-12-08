// Phase 21 — S Backup and modules: i18n completeness against Rust, output encoding, password and token handling
// (node --test; reads sources as text, no app needed).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const src = (p: string) => readFileSync(join(root, p), "utf8");
const dictOf = (file: string) => {
  const d = src(file);
  const block = (name: string) => { const a = d.indexOf(`const ${name}: Record<string, string> = {`); const b = d.indexOf("\n};", a); return new Map([...d.slice(a, b).matchAll(/"([A-Za-z0-9_.]+)": ("(?:[^"\\]|\\.)*")/g)].map((m) => [m[1], JSON.parse(m[2]) as string])); };
  return { TR: block("TR"), EN: block("EN") };
};
const A = dictOf("apps/desktop/src/core/i18n-bkp.ts"); const C = dictOf("apps/desktop/src/core/i18n-bkp-core.ts");
const TR = new Map([...A.TR, ...C.TR]); const EN = new Map([...A.EN, ...C.EN]);
const BIND = src("apps/desktop/src/ipc/bindings.ts").replace(/\/\*[^]*?\*\//g, "");
const union = (name: string) => [...BIND.match(new RegExp(`export type ${name} =([\\s\\S]*?);`))![1].replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/"([A-Za-z]+)"/g)].map((m) => m[1]);

test("tr and en have the same backup / module keys, the same parameters and no markup", () => {
  assert.ok(TR.size > 200, `${TR.size}`);
  assert.deepEqual([...TR.keys()].filter((k) => !EN.has(k)), []);
  assert.deepEqual([...EN.keys()].filter((k) => !TR.has(k)), []);
  const params = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join();
  for (const [k, v] of TR) { assert.equal(params(v), params(EN.get(k)!), k); assert.ok(!/[<>]/.test(v + EN.get(k)), k); }
});

test("every value Rust can send has a text", () => {
  const need: [string, string][] = [["bkp.cat.", "BackupCategory"], ["bkp.st.", "BackupOpState"], ["bkp.op.", "BackupOpKind"], ["bkp.ph.", "BackupPhase"], ["bkp.k.", "BackupKind"], ["bkp.p.", "BackupProtection"], ["bkp.i.", "BackupIntegrity"], ["bkp.c.", "BackupCompat"], ["bkp.re.s.", "BackupStrategy"],
    ["mod.s.", "ModuleState"], ["mod.w.", "ModuleWhy"], ["mod.r.", "ModuleRisk"], ["mod.sc.", "ModuleScope"], ["mod.co.", "ModuleConsent"], ["mod.", "ModulePolicy"]];
  for (const [pre, type] of need) { const v = union(type); assert.ok(v.length > 1, type); assert.deepEqual(v.filter((x) => !TR.has(pre + x)), [], type); }
  const used = new Set<string>();
  for (const f of ["crates/s-backup/src/lib.rs", "crates/s-backup/src/engine.rs", "crates/s-backup/src/model.rs", "apps/desktop/src-tauri/src/backup_cmd.rs", "apps/desktop/src-tauri/src/modules_cmd.rs"])
    for (const m of src(f).matchAll(/"((?:bkp\.err|errors\.module|mod\.n)\.[A-Za-z]+)"/g)) used.add(m[1]);
  assert.ok(used.size >= 30, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !TR.has(k)), []);
});

test("every literal key the new screens use exists", () => {
  const used = new Set<string>();
  for (const f of ["screens/backup.ts", "screens/settings-modules.ts", "screens/home.ts", "main.ts", "screens/settings.ts"]) for (const m of src(`apps/desktop/src/${f}`).matchAll(/"((?:bkp|bkc|mod)\.[A-Za-z0-9.]+[A-Za-z0-9])"/g)) used.add(m[1]);
  assert.ok(used.size > 100, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !TR.has(k)), []);
});

test("Island notices carry no path and exist in both languages", () => {
  const isl = src("apps/desktop/src/island/i18n.ts");
  for (const k of ["isl.n.backupDone", "isl.n.backupFailed", "isl.n.backupAttention"]) { assert.equal(isl.split(`"${k}"`).length - 1, 2, k); for (const m of isl.matchAll(new RegExp(`"${k}": "([^"]*)"`, "g"))) assert.ok(!/[{}\\]/.test(m[1]), k); }
});

test("the Backup screen stores no password or token and confirms before it restores or removes", () => {
  const s = src("apps/desktop/src/screens/backup.ts");
  assert.ok(!/localStorage|sessionStorage|indexedDB|store\.set/.test(s));
  for (const [cmd, n] of [["backupExecuteRestore(", 1], ["backupExecuteRemove(", 1]] as const) assert.equal(s.split(cmd).length - 1, n, cmd);
  const c = s.slice(s.indexOf('case "confirm"'), s.indexOf('case "discard"'));
  assert.ok(c.indexOf("confirmDialog(") > 0 && c.indexOf("confirmDialog(") < c.indexOf("backupExecuteRestore("));
  for (const m of s.matchAll(/\$\{([^{}]*\.(?:path|title|target|appVersion)(?: \?\? [^{}]*)?)\}/g)) assert.ok(/(?:^|, )esc\([^()]*\.(?:path|title|target|appVersion)/.test(m[1]), `unescaped: ${m[1]}`);
});

test("the Assistant has no restore or create call", () => {
  const eng = src("crates/s-assistant/src/engine.rs") + src("crates/s-assistant/src/tools.rs");
  assert.ok(!/ToolCall::\w*(?:Restore|CreateBackup|RunBackup)/.test(eng));
});
