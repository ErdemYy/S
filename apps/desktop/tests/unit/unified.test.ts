// Phase 19 — Unified Experience: i18n completeness, typed deep links, output encoding and the "no token / no bulk
// approve" rules of the Center (node --test; reads sources as text, no app needed).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..", "..", "..", "..");
const src = (p: string) => readFileSync(join(root, p), "utf8");
const dictOf = (file: string) => {
  const d = src(file);
  const block = (name: string) => {
    const a = d.indexOf(`const ${name}: Record<string, string> = {`);
    const b = d.indexOf("\n};", a);
    return new Map([...d.slice(a, b).matchAll(/"([A-Za-z0-9_.]+)": ("(?:[^"\\]|\\.)*")/g)].map((m) => [m[1], JSON.parse(m[2]) as string]));
  };
  return { TR: block("TR"), EN: block("EN") };
};
const { TR, EN } = dictOf("apps/desktop/src/core/i18n-uni.ts");

test("tr and en have the same unified keys and no markup", () => {
  assert.ok(TR.size > 200, `${TR.size}`);
  assert.deepEqual([...TR.keys()].filter((k) => !EN.has(k)), []);
  assert.deepEqual([...EN.keys()].filter((k) => !TR.has(k)), []);
  for (const [k, v] of [...TR, ...EN]) assert.ok(!/[<>]/.test(v), k);
});

test("every uni.* key the Rust shell emits is translated", () => {
  const used = new Set<string>();
  for (const f of ["apps/desktop/src-tauri/src/unified_cmd.rs", "crates/s-intelligence/src/unified.rs"]) for (const m of src(f).matchAll(/"(uni\.[A-Za-z]+\.[A-Za-z.]+)"/g)) used.add(m[1]);
  assert.ok(used.size >= 15, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !TR.has(k)), []);
});

test("closed sets the Center builds keys from are complete", () => {
  for (const c of ["ai", "automation", "focus", "control", "knowledge", "storage", "project", "workspace", "voice", "approval", "personal", "system"]) assert.ok(TR.has(`uni.cat.${c}`), c);
  for (const id of ["memory", "knowledge", "appObservation", "timeline", "aiSharing", "aiResults", "microphone", "voiceTranscripts", "remote", "notifications", "audit"])
    for (const f of ["t", "c", "s", "p", "r"]) assert.ok(TR.has(`uni.pv.${id}.${f}`), `${id}.${f}`);
  for (const s of ["on", "off", "partial", "locked", "unavailable"]) assert.ok(TR.has(`uni.st.${s}`), s);
  for (const s of ["assistant", "aiTask", "automation", "control", "workspace", "modelDownload", "externalShare", "remote"]) assert.ok(TR.has(`uni.src.${s}`), s);
  for (const m of ["queued", "inline", "disabled"]) assert.ok(TR.has(`uni.ap.mode.${m}`), m);
  for (const p of ["dev", "review", "study", "daily", "gaming"]) assert.ok(TR.has(`uni.pl.${p}.t`) && TR.has(`uni.pl.${p}.d`), p);
  for (const b of ["focus", "workspace", "recent"]) assert.ok(TR.has(`uni.ctx.basis.${b}`), b);
  // Rust privacy ids and categories match the UI lists
  const rs = src("crates/s-intelligence/src/unified.rs");
  const arr = (name: string) => [...rs.slice(rs.indexOf(`pub const ${name}`), rs.indexOf("];", rs.indexOf(`pub const ${name}`))).matchAll(/"([a-zA-Z]+)"/g)].map((m) => m[1]);
  assert.equal(arr("PRIVACY").length, 11);
  for (const id of arr("PRIVACY")) assert.ok(TR.has(`uni.pv.${id}.t`), id);
  for (const c of arr("CATEGORIES")) assert.ok(TR.has(`uni.cat.${c}`), c);
});

test("every literal uni.* key the new surfaces use exists", () => {
  const files = ["apps/desktop/src/screens/center.ts", "apps/desktop/src/screens/home.ts", "apps/desktop/src/components/command.ts", "apps/desktop/src/components/voice-entry.ts",
    "apps/desktop/src/screens/projects-live/ProjectResume.tsx", "apps/desktop/src/screens/settings.ts", "apps/desktop/src/screens/ai-live/AiCenter.tsx"];
  const used = new Set<string>();
  for (const f of files) for (const m of src(f).matchAll(/t\("(uni\.[A-Za-z.]+)"/g)) used.add(m[1]);
  assert.ok(used.size > 60, `${used.size}`);
  assert.deepEqual([...used].filter((k) => !TR.has(k)), []);
});

test("Island and Dock strings for Phase 19 exist in both languages", () => {
  const isl = src("apps/desktop/src/island/i18n.ts");
  for (const k of ["nisl.pi.label", "nisl.pi.off", "nisl.pi.brief", "nisl.pi.resume", "nisl.pi.goals", "nisl.pi.suggestions", "nisl.pi.ai", "nisl.pi.note", "nisl.asst.new", "nisl.asst.continue",
    "dock.m.control", "dock.m.intelligence", "dock.m.knowledge", "dock.m.atlas", "dock.m.center"]) assert.equal(isl.split(`"${k}"`).length - 1, 2, k);
  const atl = dictOf("apps/desktop/src/core/i18n-atl.ts");
  for (const k of ["atl.l.personal", "atl.m.intelligence", "atl.k.profile", "atl.k.preference", "atl.k.memory", "atl.k.decision", "atl.k.goal", "atl.k.milestone",
    "atl.r.prefers", "atl.r.remembers", "atl.r.pursues", "atl.r.step", "atl.r.evidencedBy", "atl.reason.personalOff", "atl.reason.personalNoDb", "atl.f.milestones"]) {
    assert.ok(atl.TR.has(k) && atl.EN.has(k), k);
  }
  // every atl.* key the Atlas collector emits for the personal layer is translated
  for (const m of src("apps/desktop/src-tauri/src/atlas_cmd.rs").matchAll(/"(atl\.(?:b|f|reason)\.[A-Za-z]+)"/g)) assert.ok(atl.TR.has(m[1]), m[1]);
});

test("the Center never handles approval tokens, never approves in bulk and only links typed routes", () => {
  const c = src("apps/desktop/src/screens/center.ts");
  assert.ok(!/token/i.test(c.replace(/\/\/.*$/gm, "")), "no token in the Center");
  assert.ok(!/approveAll|bulk|Execute|execute\w*\(/.test(c.replace(/\/\/.*$/gm, "")), "no bulk / execute");
  assert.ok(c.includes("safeRoute(") && /\^#\\\/\[A-Za-z0-9\/_:-\]/.test(c), "links are typed routes");
  // engine-sent strings reach markup only through esc() / tk()
  for (const m of c.matchAll(/\$\{([^}]*\.(?:subject|target|title|name|label))\}/g)) assert.fail(`unescaped: ${m[1]}`);
  // the approvals DTO has no token field
  const rs = src("crates/s-intelligence/src/unified.rs");
  const ap = rs.slice(rs.indexOf("pub struct Approval {"), rs.indexOf("}", rs.indexOf("pub struct Approval {")));
  assert.ok(!/pub\s+\w*token\w*\s*:/i.test(ap), "no token field");
});

test("the Island personal tab shows counts only and the compact Island stays free of personal content", () => {
  const isl = src("apps/desktop/src/island/main.ts");
  const pp = isl.slice(isl.indexOf("function personalPanel"), isl.indexOf("\n}", isl.indexOf("function personalPanel")));
  assert.ok(!/content|memories|title/.test(pp.replace(/\/\*\*[\s\S]*?\*\//g, "")), "no memory text / goal titles");
  const cap = isl.slice(isl.indexOf("function capsule"), isl.indexOf("\n}", isl.indexOf("function capsule")));
  assert.ok(!/pers|personal/.test(cap), "compact capsule never reads the personal layer");
});

test("the in-app Dock and G-shortcuts know every desktop screen; shortcuts do not clash", async () => {
  const store = src("apps/desktop/src/core/store.ts");
  const ids = JSON.parse(store.match(/export const MODULE_IDS = (\[[^\]]*\])/)![1]) as string[];
  for (const m of ["control", "intelligence", "center"]) assert.ok(ids.includes(m), m);
  const go = store.match(/export const GO_DEFAULT: Record<string, string> = (\{[^}]*\})/)![1];
  const letters = [...go.matchAll(/: "(.)"/g)].map((m) => m[1]);
  assert.equal(new Set(letters).size, letters.length, `duplicate G-key: ${letters.join("")}`);
  assert.ok(!store.includes('"afet360"'), "no demo favourites by default");
});
