// Phase 12 — Atlas i18n completeness + shared layout engine (node --test). Every enum value the Atlas contract can
// carry and every `atl.*` key the Rust side emits must exist in both languages; the layout must be deterministic and
// stay inside the stage. Reads source files as text, imports only the pure layout module.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { forceLayout } from "../../src/components/forceLayout.ts";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const dict = readFileSync(join(root, "apps/desktop/src/core/i18n-atl.ts"), "utf8");
const block = (name: string) => {
  const a = dict.indexOf(`const ${name}: Record<string, string> = {`);
  const b = dict.indexOf("\n};", a);
  return new Set([...dict.slice(a, b).matchAll(/"((?:atl|errors\.atlas)\.[A-Za-z0-9_.]+)":/g)].map((m) => m[1]));
};
const TR = block("TR"), EN = block("EN");
const bindings = readFileSync(join(root, "apps/desktop/src/ipc/bindings.ts"), "utf8");
const union = (name: string) => {
  const m = bindings.match(new RegExp(`export type ${name} =([^;]+);`));
  assert.ok(m, name);
  return [...m[1].matchAll(/"([A-Za-z]+)"/g)].map((x) => x[1]);
};

test("tr and en have the same Atlas keys", () => {
  assert.ok(TR.size > 150, `${TR.size}`);
  assert.deepEqual([...TR].filter((k) => !EN.has(k)), []);
  assert.deepEqual([...EN].filter((k) => !TR.has(k)), []);
});

test("every Atlas enum value has a label", () => {
  const need: string[] = [];
  for (const v of union("AtlasNodeKind")) need.push(`atl.k.${v}`);
  for (const v of union("AtlasLayer")) need.push(`atl.l.${v}`);
  for (const v of union("AtlasRel")) need.push(`atl.r.${v}`);
  for (const v of union("AtlasEvidence")) need.push(`atl.e.${v}`);
  for (const v of union("AtlasConfidence")) need.push(`atl.c.${v}`);
  for (const v of union("AtlasNodeState")) need.push(`atl.s.${v}`);
  for (const v of union("AtlasModule")) need.push(`atl.m.${v}`);
  for (const v of union("AtlasLayerState")) need.push(`atl.ls.${v}`);
  assert.ok(need.length > 60, `${need.length}`);
  assert.deepEqual(need.filter((k) => !TR.has(k)), []);
});

test("every key the backend emits is translated", () => {
  const files = [...readdirSync(join(root, "crates/s-atlas/src")).filter((f) => f.endsWith(".rs") && f !== "tests.rs").map((f) => join(root, "crates/s-atlas/src", f)), join(root, "apps/desktop/src-tauri/src/atlas_cmd.rs")];
  const used = new Set<string>();
  for (const f of files) for (const m of readFileSync(f, "utf8").matchAll(/"((?:atl|errors\.atlas)\.[A-Za-z0-9_.]+)"/g)) used.add(m[1]);
  assert.ok(used.size > 40, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !TR.has(k)).sort(), []);
});

test("the dictionary has no HTML (strings are rendered as text)", () => {
  assert.ok(!/<[a-z/]/i.test(dict.replace(/Record<string, string>/g, "")));
});

test("the shared layout is deterministic and stays inside the stage", () => {
  const ids = Array.from({ length: 300 }, (_, i) => `n${i}`);
  const links = ids.slice(1).map((id, i) => [ids[Math.floor(i / 7)], id] as const);
  const o = { w: 1600, h: 900, pad: [80, 420, 60, 70] as [number, number, number, number], anchor: (i: number) => ({ x: (i % 8) * 200, y: 450 }) };
  const t0 = performance.now();
  const a = forceLayout(ids, links, o);
  const ms = performance.now() - t0;
  const b = forceLayout(ids, links, o);
  assert.equal(a.size, 300);
  for (const id of ids) {
    const p = a.get(id)!; assert.deepEqual(p, b.get(id));
    assert.ok(p.x >= 80 - 1e-6 && p.x <= 1600 - 420 + 1e-6 && p.y >= 60 - 1e-6 && p.y <= 900 - 70 + 1e-6, `${id} ${p.x},${p.y}`);
  }
  assert.ok(ms < 1500, `layout ${ms.toFixed(0)} ms`);
  assert.equal(forceLayout([], [], o).size, 0);
  // unknown ids in links are ignored, not invented
  assert.equal(forceLayout(["a"], [["a", "zz"]], o).size, 1);
});

test("the Atlas layout keeps its centre node fixed and its sectors meaningful (no re-stretch)", () => {
  const ids = ["pc", ...Array.from({ length: 120 }, (_, i) => `n${i}`)];
  const links = ids.slice(1).map((id) => ["pc", id] as const);
  const sector = (i: number) => (i % 2 ? { x: 300, y: 450 } : { x: 1300, y: 450 });
  const p = forceLayout(ids, links, { w: 1600, h: 900, pad: [60, 60, 70, 50], fit: false, gravity: [0.05, 0.05], anchor: (i) => (i === 0 ? { x: 800, y: 450 } : sector(i)), fixed: (i) => i === 0 });
  assert.deepEqual(p.get("pc"), { x: 800, y: 450 });
  for (const [id, q] of p) assert.ok(q.x >= 60 && q.x <= 1540 && q.y >= 70 && q.y <= 850, `${id} ${q.x},${q.y}`);
  // nodes pulled to the left sector end up left of the centre on average, and vice versa
  const avg = (odd: boolean) => { const xs = ids.slice(1).filter((_, i) => ((i + 1) % 2 === 1) === odd).map((id) => p.get(id)!.x); return xs.reduce((a, b) => a + b, 0) / xs.length; };
  assert.ok(avg(true) < 800 && avg(false) > 800, `${avg(true)} / ${avg(false)}`);
});
