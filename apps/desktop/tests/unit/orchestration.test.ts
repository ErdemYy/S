// Phase 15 — AI Task Studio i18n completeness and render safety (node --test). Every `orch.*` key the Rust engine or
// the IPC shell can emit must exist in both languages; tr / en have the same keys. Reads source files as text only.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const dict = readFileSync(join(root, "apps/desktop/src/core/i18n-orch.ts"), "utf8");
const split = dict.indexOf("}, {");
const keys = (s: string) => new Set([...s.matchAll(/"([A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
const TR = keys(dict.slice(0, split)), EN = keys(dict.slice(split));

function rustFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? rustFiles(join(dir, e.name)) : e.name.endsWith(".rs") && e.name !== "tests.rs" ? [join(dir, e.name)] : []));
}

test("tr and en have the same AI Task Studio keys", () => {
  assert.ok(TR.size > 250, `${TR.size}`);
  assert.deepEqual([...TR].filter((k) => !EN.has(k)), []);
  assert.deepEqual([...EN].filter((k) => !TR.has(k)), []);
});

test("every orch.* key the backend emits is translated", () => {
  const files = [...rustFiles(join(root, "crates/s-orchestrator/src")), join(root, "apps/desktop/src-tauri/src/orchestrator_cmd.rs")];
  const used = new Set<string>();
  for (const f of files) for (const m of readFileSync(f, "utf8").matchAll(/"(orch\.[A-Za-z0-9_.]+)"/g)) if (!m[1].endsWith(".") && m[1] !== "orch.timeline") used.add(m[1]);
  // keys built with format!(): error categories and invalid fields
  const model = readFileSync(join(root, "crates/s-orchestrator/src/model.rs"), "utf8");
  const cats = model.slice(model.indexOf("pub enum ErrorCategory"), model.indexOf("impl ErrorCategory"));
  for (const m of cats.matchAll(/^\s{4}([A-Z][A-Za-z]+),/gm)) used.add(`orch.err.${m[1][0].toLowerCase()}${m[1].slice(1)}`);
  const engine = readFileSync(join(root, "crates/s-orchestrator/src/engine.rs"), "utf8");
  for (const m of engine.matchAll(/Invalid\("([a-zA-Z]+)"/g)) used.add(`orch.e.invalid.${m[1]}`);
  used.add("orch.pv.tool"); // built with format!("orch.pv.tool:{name}")
  assert.ok(used.size > 80, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !TR.has(k)).sort(), []);
});

test("the task screens render untrusted text as React text only", () => {
  for (const f of ["src/screens/ai-live/Tasks.tsx", "src/ai/tasks.ts"]) {
    const src = readFileSync(join(root, "apps/desktop", f), "utf8");
    assert.doesNotMatch(src, /dangerouslySetInnerHTML|innerHTML/);
  }
  assert.doesNotMatch(dict, /<\/?(script|img|a|iframe|b|i)\b/i);
});
