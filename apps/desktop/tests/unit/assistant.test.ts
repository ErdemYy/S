// Phase 11 — Assistant i18n completeness (node --test). Every `asl.*` key the Rust engine or the IPC shell can emit
// must exist in both languages, and tr / en must have the same key set. Reads source files as text only.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const dict = readFileSync(join(root, "apps/desktop/src/core/i18n-asl.ts"), "utf8");
const block = (name: string) => {
  const a = dict.indexOf(`const ${name}: Record<string, string> = {`);
  const b = dict.indexOf("\n};", a);
  return new Set([...dict.slice(a, b).matchAll(/"(asl\.[A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
};
const TR = block("TR"), EN = block("EN");

function rustFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? rustFiles(join(dir, e.name)) : e.name.endsWith(".rs") && e.name !== "tests.rs" ? [join(dir, e.name)] : []));
}

test("tr and en have the same Assistant keys", () => {
  assert.ok(TR.size > 250, `${TR.size}`);
  assert.deepEqual([...TR].filter((k) => !EN.has(k)), []);
  assert.deepEqual([...EN].filter((k) => !TR.has(k)), []);
});

test("every key the backend emits is translated", () => {
  const files = [...rustFiles(join(root, "crates/s-assistant/src")), join(root, "apps/desktop/src-tauri/src/assistant_cmd.rs")];
  const used = new Set<string>();
  for (const f of files) for (const m of readFileSync(f, "utf8").matchAll(/"(asl\.[A-Za-z0-9_.]+)"/g)) if (!m[1].endsWith(".")) used.add(m[1]);
  // keys built with format!(): plan titles per action tool, screen links, entity questions
  const tools = readFileSync(join(root, "crates/s-assistant/src/tools.rs"), "utf8");
  for (const m of tools.matchAll(/name: "((?:open|prepare|start|pause|resume|stop)_[a-z_]+)"/g)) used.add(`asl.plan.${m[1]}`);
  for (const m of tools.matchAll(/\("([a-z]+)", Screen::/g)) used.add(`asl.l.${m[1]}`);
  for (const e of ["project", "workspace", "workflow"]) used.add(`asl.a.need.${e}`);
  for (const f of [join(root, "apps/desktop/src-tauri/src/control_assistant.rs"), join(root, "apps/desktop/src-tauri/src/orch_assistant.rs"), join(root, "apps/desktop/src-tauri/src/intel_assistant.rs")]) for (const m of readFileSync(f, "utf8").matchAll(/"(asl\.[A-Za-z0-9_.]+)"/g)) if (!m[1].endsWith(".")) used.add(m[1]);
  // Phase 18: keys built from closed sets (continuity status, plan step kind, memory category)
  for (const k of ["running", "awaitingApproval", "openItems", "idle", "noData"]) used.add(`asl.cont.${k}`);
  for (const k of ["next", "review", "approve", "milestone", "goal"]) used.add(`asl.step.${k}`);
  const pers = readFileSync(join(root, "crates/s-assistant/src/intent/personal.rs"), "utf8");
  const cats = pers.slice(pers.indexOf("MEMORY_CATEGORIES"), pers.indexOf("];", pers.indexOf("MEMORY_CATEGORIES")));
  for (const m of cats.matchAll(/"([a-zA-Z]+)"/g)) used.add(`asl.cat.${m[1]}`);
  for (const e of ["memory", "content"]) used.add(`asl.a.need.${e}`);
  assert.ok(used.size > 120, `${used.size}`);
  // Phase 14 Windows-control strings live in the shared control dictionary (registered with the Assistant screen)
  const ctl = readFileSync(join(root, "apps/desktop/src/core/i18n-ctl-data.ts"), "utf8");
  const CTL = new Set([...ctl.slice(0, ctl.indexOf("const EN")).matchAll(/"([A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
  used.add("asl.a.need.app");
  // Phase 15 AI-task strings: shared Assistant / Island data file (tr and en must match)
  const orch = readFileSync(join(root, "apps/desktop/src/core/i18n-orch-asl.ts"), "utf8");
  const part = (a: string, b: string) => new Set([...orch.slice(orch.indexOf(a), b ? orch.indexOf(b) : undefined).matchAll(/"([A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
  const OTR = part("export const ORCH_ASL_TR", "export const ORCH_ASL_EN"), OEN = part("export const ORCH_ASL_EN", "");
  assert.deepEqual([...OTR].filter((k) => !OEN.has(k)), []);
  assert.deepEqual([...OEN].filter((k) => !OTR.has(k)), []);
  for (const m of tools.matchAll(/name: "((?:draft|cancel)_ai_task)"/g)) used.add(`asl.plan.${m[1]}`);
  used.add("asl.a.need.provider");
  assert.deepEqual([...used].filter((k) => !TR.has(k) && !CTL.has(k) && !OTR.has(k)).sort(), []);
});

test("the dictionary has no HTML (strings are rendered as text)", () => {
  assert.doesNotMatch(dict, /<\/?(script|img|a|iframe|b|i)\b/i);
});
