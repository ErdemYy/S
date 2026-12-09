// Phase 23 — S Vision: Studio rules, i18n completeness against Rust, and source-level boundaries (node --test; no app needed).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { TASKS, TASK_KIND, VIEWS, blocks, boxOf, cut, matches, pad, zoomStep } from "../../src/screens/vision/rules.ts";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const src = (p: string) => readFileSync(join(root, p), "utf8");
const dict = (file: string) => {
  const d = src(file);
  const block = (name: string) => { const a = d.indexOf(`${name}: Record<string, string> = {`); assert.ok(a >= 0, `${file} ${name}`); return new Map([...d.slice(a, d.indexOf("\n};", a)).matchAll(/"([A-Za-z0-9_.]+)": ("(?:[^"\\]|\\.)*")/g)].map((m) => [m[1], m[2]])); };
  return { TR: block("const TR"), EN: block("const EN") };
};
// Vision keys of other modules live in those modules' dictionaries (Assistant, Atlas, Windows Control)
const D = ["i18n-vis", "i18n-vis-core", "i18n-asl", "i18n-atl", "i18n-ctl-data"].map((f) => dict(`apps/desktop/src/core/${f}.ts`));
const TR = new Map(D.flatMap((d) => [...d.TR])); const EN = new Map(D.flatMap((d) => [...d.EN]));
const BIND = src("apps/desktop/src/ipc/bindings.ts").replace(/\/\*[^]*?\*\//g, "");
const union = (n: string) => [...BIND.match(new RegExp(`export type ${n} =([\\s\\S]*?);`))![1].matchAll(/"([A-Za-z]+)"/g)].map((m) => m[1]);
const rust = (dir: string) => readdirSync(join(root, dir), { recursive: true }).filter((f) => String(f).endsWith(".rs")).map((f) => src(`${dir}/${String(f).replace(/\\/g, "/")}`)).join("\n");

test("a rectangle is whole pixels inside the image and never tiny", () => {
  assert.deepEqual(boxOf({ x: 50.4, y: 10 }, { x: 10, y: 40.6 }, 100, 100), { x: 10, y: 10, w: 40, h: 31 });
  assert.deepEqual(boxOf({ x: -20, y: -5 }, { x: 500, y: 30 }, 100, 50), { x: 0, y: 0, w: 100, h: 30 });
  assert.equal(boxOf({ x: 5, y: 5 }, { x: 6, y: 50 }, 100, 100), null);
  assert.deepEqual(pad({ x: 1, y: 98, w: 10, h: 5 }, 100, 100), { x: 0, y: 95, w: 14, h: 5 });
});

test("zoom steps stay within their range and text search folds Turkish i", () => {
  assert.equal(zoomStep(1, 1), 1.5); assert.equal(zoomStep(0.33, -1), 0.25); assert.equal(zoomStep(4, 1), 4); assert.equal(zoomStep(0.1, -1), 0.1);
  assert.ok(matches("IĞDIR İstanbul", "iğdır") && matches("Iğdır", "iğdir") && matches("ŞİFRE", "şifre") && matches("error[E0308]", "e0308"));
  assert.ok(!matches("anything", "  ") && !matches("abc", "x"));
  assert.equal(cut("çğışüö", 4), "çğı…"); assert.equal(cut("ab", 4), "ab");
  assert.deepEqual(blocks([{ block: 0 }, { block: 0 }, { block: 1 }, { block: 0 }]).map((b) => b.length), [2, 1, 1]);
});

test("every request the Assistant can link to leads to an existing view", () => {
  const rs = src("crates/s-assistant/src/intent.rs");
  const fn = rs.slice(rs.indexOf("fn vision("), rs.indexOf("Intent::Vision { task }))"));
  const tasks = [...new Set([...fn.matchAll(/^\s*"([a-z]+)"$/gm)].map((m) => m[1]))];
  assert.ok(tasks.length >= 6, tasks.join());
  for (const k of tasks) assert.ok((VIEWS as readonly string[]).includes(TASKS[k]), k);
  for (const [k, a] of Object.entries(TASK_KIND)) { assert.ok(k in TASKS); assert.ok(union("VisAnalysis").includes(a), a); }
});

test("tr and en have the same keys and every enum the Studio names has a string", () => {
  assert.deepEqual([...TR.keys()].sort(), [...EN.keys()].sort());
  for (const [k, v] of TR) assert.ok(v.length > 2 && EN.get(k)!.length > 2, k);
  const need = [
    ...VIEWS.map((v) => `vis.v.${v}`), ...union("VisAnalysis").map((a) => `vis.a.${a}`), "vis.a.text", ...union("VisHintKind").map((h) => `vis.hint.${h}`),
    ...union("AsstVisualSupport").map((s) => `vis.sup.${s}`), ...union("AsstProviderId").map((p) => `vis.p.${p}`),
    ...["hand", "crop", "redact", "box", "highlight", "arrow", "text"].flatMap((x) => [`vis.tool.${x}`, `vis.toolHint.${x}`]),
    ...["ask", "code", "ui", "translate"].map((v) => `vis.${v}.d`), "atl.k.visual", "atl.m.vision", "atl.r.analysed", "atl.r.savedAs", "atl.r.drafted",
    ...union("ShortcutAction").filter((a) => a.startsWith("vision")).map((a) => `dk.a.${a}`),
  ];
  for (const k of need) assert.ok(TR.has(k), `missing ${k}`);
  const used = new Set(readdirSync(join(root, "apps/desktop/src/screens/vision")).flatMap((f) => [...src(`apps/desktop/src/screens/vision/${f}`).matchAll(/\bt\("([a-zA-Z0-9_.]+)"/g)].map((m) => m[1])));
  for (const k of used) assert.ok(TR.has(k), `missing ${k}`);
});

test("every error key Rust can send for S Vision has tr and en text", () => {
  const code = rust("crates/s-vision/src") + src("apps/desktop/src-tauri/src/vision_cmd.rs") + src("crates/s-assistant/src/visual.rs");
  const keys = new Set([...code.matchAll(/"(errors\.vision\.[A-Za-z]+)"/g)].map((m) => m[1]));
  assert.ok(keys.size >= 20, String(keys.size));
  for (const k of keys) assert.ok(TR.has(k) && EN.has(k), k);
  for (const k of ["ctl.r.secureDesktop", "ctl.r.protected", "ctl.r.minimized", "asl.l.vision", "asl.a.vision", "asl.err.noVision"]) assert.ok(TR.has(k) && EN.has(k), k);
  const isl = src("apps/desktop/src/island/i18n.ts");
  for (const p of union("VisPhase")) assert.equal(isl.split(`"nisl.vis.${p}"`).length, 3, p);
  for (const k of ["isl.n.visionDone", "isl.n.visionFailed", "nisl.k.vision"]) assert.equal(isl.split(`"${k}"`).length, 3, k);
});

test("the Island and remote devices cannot reach a picture, text or an approval", () => {
  const island = src("apps/desktop/src/island/main.ts");
  const calls = [...island.matchAll(/commands\.(vision[A-Za-z]+)/g)].map((m) => m[1]);
  assert.deepEqual([...new Set(calls)].sort(), ["visionCancel", "visionSelectRegion"]);
  for (const f of ["src/remote/main.tsx"]) assert.ok(!/vision/i.test(src(`apps/desktop/${f}`)), f);
  assert.ok(!/vision|capture_frame/.test(src("apps/desktop/src-tauri/src/remote_gw.rs").split("#[cfg(test)]")[0]));
});

test("the Studio never executes what an image says and sends only through a shown plan", () => {
  const studio = readdirSync(join(root, "apps/desktop/src/screens/vision")).map((f) => src(`apps/desktop/src/screens/vision/${f}`)).join("\n");
  for (const bad of ["terminalWrite", "terminalOpen", "developerExecute", "controlDirect", "controlExecute", "innerHTML", "dangerouslySetInnerHTML", "eval("]) assert.ok(!studio.includes(bad), bad);
  // the only send is the token of the plan the user is looking at
  assert.equal(studio.split("visionExecuteAnalysis(").length, 2);
  assert.match(studio, /visionExecuteAnalysis\(p\.request\.token\)/);
  // a model's answer is plain text in the page
  assert.match(studio, /className="vs-answer" data-answer>\{a\.text\}/);
});
