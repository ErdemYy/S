// Phase 22 — Developer Hub and S Terminal: paste rules, pane rules, profile form rules, i18n completeness against Rust,
// and the source-level boundary around terminal input (node --test; no app needed).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { chunks, cleanPaste, needsConfirm, place, prune } from "../../src/terminal/safe.ts";
import { argLines, envLines, portList, presets } from "../../src/screens/developer/rules.ts";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const src = (p: string) => readFileSync(join(root, p), "utf8");
const walk = (d: string): string[] => readdirSync(join(root, d)).flatMap((n) => (statSync(join(root, d, n)).isDirectory() ? walk(`${d}/${n}`) : [`${d}/${n}`]));
const dict = (file: string, tr = "const TR", en = "const EN") => {
  const d = src(file);
  const block = (name: string) => { const a = d.indexOf(`${name}: Record<string, string> = {`); assert.ok(a >= 0, `${file} ${name}`); return new Map([...d.slice(a, d.indexOf("\n};", a)).matchAll(/"([A-Za-z0-9_.]+)": ("(?:[^"\\]|\\.)*")/g)].map((m) => [m[1], JSON.parse(m[2]) as string])); };
  return { TR: block(tr), EN: block(en) };
};
const D = [dict("apps/desktop/src/core/i18n-dev.ts"), dict("apps/desktop/src/core/i18n-dev-core.ts"), dict("apps/desktop/src/core/i18n-dev-data.ts", "const DEV_ERR_TR", "const DEV_ERR_EN")];
const W = dict("apps/desktop/src/terminal/i18n.ts");
const TR = new Map(D.flatMap((d) => [...d.TR])); const EN = new Map(D.flatMap((d) => [...d.EN]));
const BIND = src("apps/desktop/src/ipc/bindings.ts").replace(/\/\*[^]*?\*\//g, "");
const union = (n: string) => [...BIND.match(new RegExp(`export type ${n} =([\\s\\S]*?);`))![1].matchAll(/"([A-Za-z]+)"/g)].map((m) => m[1]);

test("pasted text loses escape sequences, control characters and direction changes", () => {
  assert.equal(cleanPaste("a\r\nb\rc\td"), "a\nb\nc\td");
  assert.equal(cleanPaste("x\u001b[201~rm\u0003\u009b1m\u0000"), "x[201~rm1m");
  assert.equal(cleanPaste("ğüşİı 漢 👍 \u202eabc\u2066"), "ğüşİı 漢 👍 abc");
  assert.ok(needsConfirm("a\nb") && needsConfirm("a\n") && !needsConfirm("a b"));
});
test("writes are cut without splitting a character", () => {
  const s = "a👍".repeat(50);
  for (const n of [2, 3, 7, 64]) { const c = chunks(s, n); assert.equal(c.join(""), s); for (const x of c) { assert.ok(x.length <= n); assert.ok(!/[\ud800-\udbff]$/.test(x)); } }
  assert.deepEqual(chunks(""), []);
});
test("a session is shown in one pane only and a closed one leaves its pane", () => {
  assert.deepEqual(place({ ids: ["a", "b"], active: 0 }, "b"), { ids: ["a", "b"], active: 1 });
  assert.deepEqual(place({ ids: ["a", "b"], active: 1 }, "c"), { ids: ["a", "c"], active: 1 });
  assert.deepEqual(prune({ ids: ["a", "b"], active: 1 }, ["b", "c"]), { ids: ["b"], active: 0 });
  assert.deepEqual(prune({ ids: ["a"], active: 0 }, []), { ids: [null], active: 0 });
});
test("the profile form passes arguments as they are and refuses what is not a variable or port", () => {
  assert.deepEqual(argLines("run\r\n a b \n\n&& x"), ["run", " a b ", "&& x"]);
  assert.deepEqual(envLines("A=1\nB=x=y"), [{ name: "A", value: "1" }, { name: "B", value: "x=y" }]);
  assert.equal(envLines("=1"), null); assert.equal(envLines("A"), null);
  assert.deepEqual(portList("5173, 8000 5173"), [5173, 8000]); for (const p of ["0", "70000", "x", "1.5"]) assert.equal(portList(p), null, p);
});
test("suggestions never turn a script name into an option", () => {
  const e = { technologies: [], managers: ["pnpm"], testFrameworks: [], manifests: [{ path: "a/Cargo.toml", kind: "Cargo.toml", unreadable: false }, { path: "Cargo.toml", kind: "Cargo.toml", unreadable: false }], requirements: [], venvs: [], envFiles: [], truncated: false, dependencyCount: 0,
    scripts: [{ manifest: "package.json", dir: "", name: "--prefix=x", text: "y" }, { manifest: "package.json", dir: "", name: "test", text: "vitest run" }, { manifest: "package.json", dir: "", name: "dev", text: "vite" }] } as unknown as Parameters<typeof presets>[0];
  const p = presets(e);
  assert.ok(!p.some((x) => x.args.some((a) => a.startsWith("--prefix"))));
  assert.deepEqual(p.find((x) => x.name === "test"), { name: "test", kind: "test", tool: "pnpm", args: ["run", "test"], dir: "", venv: null, env: [], ports: [], parser: "vitest", timeoutSecs: 1800 });
  assert.equal(p.find((x) => x.name === "dev")!.timeoutSecs, 0); assert.equal(p.find((x) => x.tool === "cargo")!.dir, "");
});

test("tr and en have the same keys and parameters, without markup", () => {
  for (const d of [...D, W]) {
    assert.deepEqual([...d.TR.keys()].filter((k) => !d.EN.has(k)), []); assert.deepEqual([...d.EN.keys()].filter((k) => !d.TR.has(k)), []);
    const params = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join();
    for (const [k, v] of d.TR) { assert.equal(params(v), params(d.EN.get(k)!), k); assert.ok(k === "dev.run.f.argsD" || !/[<>]/.test(v + d.EN.get(k)), k); }
  }
});
test("every value and message Rust can send has a text", () => {
  for (const [pre, type] of [["dev.rs.", "DevRunState"], ["dev.k.", "DevRunKind"], ["dev.p.", "DevParser"], ["dev.tl.", "DevToolState"], ["dev.sh.", "ShellKind"], ["dev.dp.k.", "DevDepKind"], ["dev.dk.", "DockerAction"], ["dev.ts.by.", "DevOrigin"]]) {
    const v = union(type); assert.ok(v.length > 1, type); assert.deepEqual(v.filter((x) => !TR.has(pre + x)), [], type);
  }
  // plain strings in the contract: read from the Rust tables
  const ops = [...src("crates/s-developer/src/gitc.rs").matchAll(/\("[A-Za-z_-]+", "([a-zA-Z]+)"\)/g)].map((m) => m[1]); assert.ok(ops.includes("cherryPick")); assert.deepEqual(ops.filter((x) => !TR.has(`dev.git.op.${x}`)), []);
  const caps = src("crates/s-developer/src/tools.rs").match(/what S can do with it: (.*)/)![1].match(/[a-z]+(?=`)/g)!; assert.equal(caps.length, 5); assert.deepEqual(caps.filter((x) => !TR.has(`dev.cap.${x}`)), []);
  const used = new Set<string>();
  for (const f of [...walk("crates/s-developer/src"), ...walk("crates/s-terminal/src"), ...["terminal_cmd", "developer_cmd", "dev_assistant"].map((x) => `apps/desktop/src-tauri/src/${x}.rs`)]) for (const m of src(f).matchAll(/"((?:dev\.(?:err|gitw|runw|sh)|term\.err)\.[A-Za-z]+)"/g)) used.add(m[1]);
  assert.ok(used.size >= 50, `${used.size}`); assert.deepEqual([...used].filter((k) => !TR.has(k)), []);
});
test("every literal key the new surfaces use exists", () => {
  const miss: string[] = [];
  for (const f of [...walk("apps/desktop/src/screens/developer"), "apps/desktop/src/screens/projects-live/ProjectDeveloper.tsx", "apps/desktop/src/screens/home.ts", "apps/desktop/src/components/command.ts", "apps/desktop/src/screens/ai-live/Views.tsx"])
    for (const m of src(f).matchAll(/"((?:dev|dvc)\.[A-Za-z0-9.]+[A-Za-z0-9])"/g)) if (!TR.has(m[1])) miss.push(`${f}: ${m[1]}`);
  for (const m of src("apps/desktop/src/terminal/main.ts").matchAll(/"(tw\.[A-Za-z0-9.]+)"/g)) if (!W.TR.has(m[1])) miss.push(m[1]);
  assert.deepEqual(miss, []);
  const isl = src("apps/desktop/src/island/i18n.ts"); for (const k of ["isl.n.devDone", "isl.n.devFailed", "isl.n.devStopped", "asl.plan.open_terminal", "asl.plan.run_dev_profile"]) assert.equal(isl.split(`"${k}"`).length - 1, 2, k);
});

test("only the terminal window can type, read the screen or hold a lease", () => {
  const own = /\bterminal(?:Write|Read|Attach|Detach|Resize|Boot|CloseWindow|Share)\b/;
  const files = walk("apps/desktop/src").filter((f) => /\.tsx?$/.test(f) && !f.endsWith("ipc/bindings.ts") && !f.includes("/src/terminal/"));
  assert.deepEqual(files.filter((f) => own.test(src(f))), []);
  const caps = walk("apps/desktop/src-tauri/capabilities").map((f) => [f, JSON.parse(src(f)) as { windows: string[]; permissions: unknown[] }] as const);
  for (const [f, c] of caps) if (JSON.stringify(c.permissions).includes("terminal-write")) assert.deepEqual(c.windows, ["terminal"], f);
  assert.ok(caps.some(([, c]) => JSON.stringify(c.permissions).includes("terminal-write")));
});
test("the terminal page opens no link, ignores clipboard requests and keeps nothing", () => {
  const m = src("apps/desktop/src/terminal/main.ts");
  assert.ok(m.includes("registerOscHandler(52, () => true)")); assert.ok(!/addon-(clipboard|web-links)/.test(m)); assert.ok(!/localStorage|sessionStorage|indexedDB|console\.|clipboard\.read/.test(m));
  assert.ok(!/dangerouslySetInnerHTML/.test(walk("apps/desktop/src/screens/developer").map(src).join("")));
});
