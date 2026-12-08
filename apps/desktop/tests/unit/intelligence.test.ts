// Phase 18 — Personal Intelligence i18n completeness and output-encoding guard (node --test; reads sources as text).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const src = (p: string) => readFileSync(join(root, p), "utf8");
const dict = src("apps/desktop/src/core/i18n-int.ts");
const block = (name: string) => {
  const a = dict.indexOf(`const ${name}: Record<string, string> = {`);
  const b = dict.indexOf("\n};", a);
  return new Map([...dict.slice(a, b).matchAll(/"([A-Za-z0-9_.]+)": ("(?:[^"\\]|\\.)*")/g)].map((m) => [m[1], JSON.parse(m[2]) as string]));
};
const TR = block("TR"), EN = block("EN");

test("tr and en have the same Personal Intelligence keys", () => {
  assert.ok(TR.size > 300, `${TR.size}`);
  assert.deepEqual([...TR.keys()].filter((k) => !EN.has(k)), []);
  assert.deepEqual([...EN.keys()].filter((k) => !TR.has(k)), []);
});

test("every int.* key the Rust engine and shell emit is translated", () => {
  const dir = join(root, "crates/s-intelligence/src");
  const files = readdirSync(dir).filter((f) => f.endsWith(".rs") && f !== "tests.rs").map((f) => join(dir, f));
  files.push(join(root, "apps/desktop/src-tauri/src/intel_cmd.rs"));
  const used = new Set<string>();
  for (const f of files) for (const m of readFileSync(f, "utf8").matchAll(/"(int\.[a-zA-Z]+\.[a-zA-Z]+)"/g)) used.add(m[1]);
  assert.ok(used.size > 50, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !TR.has(k)), []);
});

test("every literal int.* key the screens use exists", () => {
  const used = new Set<string>();
  for (const f of ["apps/desktop/src/screens/intelligence-live.ts", "apps/desktop/src/screens/home-intel.ts"]) for (const m of src(f).matchAll(/t\("(int\.[A-Za-z.]+)"/g)) used.add(m[1]);
  assert.ok(used.size > 100, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !TR.has(k)), []);
  // keys built from closed sets
  for (const c of ["preference", "projectDecision", "convention", "routine", "learningGoal", "fact", "assistantPreference", "technology", "milestone", "nextStep", "note"]) assert.ok(TR.has(`int.cat.${c}`), c);
  for (const h of ["created", "edited", "approved", "rejected", "enabled", "disabled", "pinned", "unpinned", "removed", "expired", "suggested"]) assert.ok(TR.has(`int.h.${h}`), h);
  for (const s of ["running", "awaitingApproval", "openItems", "idle", "noData"]) assert.ok(TR.has(`int.c.st.${s}`), s);
  for (const s of ["open", "due", "overdue", "done", "onTrack"]) assert.ok(TR.has(`int.g.st.${s}`), s);
  for (const k of ["profile", "userPreference", "projectMemory", "projectDecision"]) assert.ok(TR.has(`int.pr.k.${k}`), k);
  assert.ok(src("apps/desktop/src/core/i18n-prod.ts").includes('"nav.intelligence"'));
});

test("the dictionary has no HTML and memory text is always escaped", () => {
  for (const [k, v] of [...TR, ...EN]) assert.ok(!/[<>]/.test(v), k);
  const screen = src("apps/desktop/src/screens/intelligence-live.ts") + src("apps/desktop/src/screens/home-intel.ts");
  // user content reaches markup only through esc(): no raw interpolation of content / title / text / name fields
  for (const m of screen.matchAll(/\$\{([^}]*\.(?:content|title|text|projectName|label|name))\}/g)) assert.fail(`unescaped: ${m[1]}`);
});
