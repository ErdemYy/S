// Phase 26 — Session Studio: i18n completeness against Rust and source-level boundaries (node --test; no app needed).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const src = (p: string) => readFileSync(join(root, p), "utf8");
const FILES = ["i18n-ses", "i18n-ses-core", "i18n-workspaces", "i18n-asl", "i18n-atl"];
const block = (f: string, name: string) => { const d = src(`apps/desktop/src/core/${f}.ts`); const a = d.indexOf(`const ${name}`); return new Map([...d.slice(a, d.indexOf("\n};", a)).matchAll(/"([A-Za-z0-9_.]+)": ("(?:[^"\\]|\\.)*")/g)].map((m) => [m[1], m[2]])); };
const TR = new Map(FILES.flatMap((f) => [...block(f, "TR")])); const EN = new Map(FILES.flatMap((f) => [...block(f, "EN")]));
const BIND = src("apps/desktop/src/ipc/bindings.ts").replace(/\/\*[^]*?\*\//g, "");
const union = (n: string) => [...BIND.match(new RegExp(`export type ${n} =([\\s\\S]*?);`))![1].matchAll(/"([A-Za-z]+)"/g)].map((m) => m[1]);
const dir = "apps/desktop/src/screens/session";
const UI = readdirSync(join(root, dir)).map((f) => src(`${dir}/${f}`)).join("\n");
const RUST = ["apps/desktop/src-tauri/src/session_cmd.rs", ...readdirSync(join(root, "crates/s-session/src")).filter((f) => f !== "tests.rs").map((f) => `crates/s-session/src/${f}`)].map(src).join("\n");

test("every Session Studio key exists in Turkish and English with the same placeholders", () => {
  const need = new Set<string>();
  for (const m of `${UI}\n${RUST}`.matchAll(/["'`](sesc?\.[a-z]+(?:\.[A-Za-z]+)*)["'`]/g)) need.add(m[1]);
  for (const [p, n] of [["k", "SesKind"], ["i", "SesIcon"], ["col", "SesColor"], ["c", "SesCategory"], ["ch", "SesChange"], ["rs", "SesRunState"], ["ss", "SesStepState"], ["a", "SesAction"], ["rd", "SesReady"]]) for (const v of union(n)) if (!(p === "rd" && v === "ready")) need.add(`ses.${p}.${v}`);
  for (const m of RUST.matchAll(/Detail::new\(\s*"([A-Za-z]+)"/g)) need.add(`ses.dt.${m[1]}`);
  for (const m of src("crates/s-session/src/compare.rs").matchAll(/&mut o,\s*"([A-Za-z]+)"/g)) need.add(`ses.w.${m[1]}`);
  for (const c of ["apps", "browser", "terminals", "services", "ai", "knowledge", "research", "focus"]) need.add(`ses.pv.${c}`);
  for (const x of ["development", "aiCoding", "research", "design", "focus", "general"]) { need.add(`ses.t.${x}`); need.add(`ses.t.${x}.d`); }
  assert.ok(need.size > 120, String(need.size));
  for (const k of need) { assert.ok(TR.has(k), `tr ${k}`); assert.ok(EN.has(k), `en ${k}`); }
  for (const f of ["i18n-ses", "i18n-ses-core"]) { const a = block(f, "TR"); const b = block(f, "EN"); assert.deepEqual([...a.keys()].sort(), [...b.keys()].sort()); for (const [k, v] of a) assert.deepEqual((v.match(/\{\w\}/g) ?? []).sort(), (b.get(k)!.match(/\{\w\}/g) ?? []).sort(), k); }
});

test("nothing but an approved plan starts anything; other surfaces only link", () => {
  for (const f of ["apps/desktop/src/screens/home.ts", "apps/desktop/src/components/command.ts", "apps/desktop/src/screens/projects-live/ProjectSessions.tsx", "apps/desktop/src/core/session.ts"])
    assert.ok(!/sessionRestore|sessionRunStep|sessionPrepareRestore/.test(src(f)), f);
  assert.ok(!/setInterval/.test(UI), "nothing polls");
  // the shell never writes into a terminal, continues an AI task, searches or starts Focus for a session
  const code = RUST.replace(/\/\/.*$/gm, "");
  for (const bad of ["terminal_write", ".sessions.write(", "orch.execute", "orch.recreate", "orch.plan(", "start_focus", "engine.run(", "docker_execute", "run_approved", "Command::new"]) assert.ok(!code.includes(bad), bad);
  assert.equal(code.split("run_execute(").length - 1, 1, "one place starts a service, with its own token");
  // the island and remote surfaces cannot reach it
  assert.ok(!/session_(restore|run_step|save|get)/.test(src("apps/desktop/src-tauri/capabilities/island.json") + src("apps/desktop/src-tauri/src/remote_gw.rs")));
});
