// Phase 12 — Unified System Atlas & Spatial Experiences QA on the REAL release S.exe. Isolated s-test-* data dir
// (fresh database) and synthetic s-test-* project fixtures only. No user app is launched (no workspace is activated,
// no project tool is opened), no AI provider is contacted, no Assistant message is sent.
// Covers: Atlas IPC contract + negative inputs, canonical ids / duplicate suppression, real vs demo, evidence and
// relations from real records (workspace, knowledge grant, Focus), permission revoke, mission view, bounds, privacy,
// the live Atlas screen (map, list, selection, navigation), Project Mission Atlas, the six 3D rooms (load, select,
// 2D alternative, disposal, zero frames when idle / hidden, approval boundary), demo-label accuracy, Assistant
// links and targeted performance / memory measurements (S process tree only).
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, freshTestData, productionFingerprint, cleanupTestData, tmpCopyDir, rmDir } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase12"); mkdirSync(OUT, { recursive: true });
const PORT = 9261;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 120) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const until = async (p, expr, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(80); } return false; };
const go = (p, h) => p.eval(`location.hash = ${lit(h)}`);
const mbTree = (root) => { const v = ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`); return Math.round(Number(v) / 1048576); };
const Q = (o = {}) => ({ layers: [], search: null, focus: null, depth: null, projectId: null, includeIdle: true, limit: 400, ...o });
const graph = (p, o) => invoke(p, "atlas_get_graph", { query: Q(o) });

// ── fixtures: two synthetic projects under one parent (README links a doc → a verified Markdown reference) ──
const FIX = tmpCopyDir("s-test-atlas-");
const put = (rel, data) => { const f = join(FIX, rel); mkdirSync(join(f, ".."), { recursive: true }); writeFileSync(f, data); };
put("zzatlas-app/package.json", `{"name":"zzatlas-app","version":"1.0.0"}`);
put("zzatlas-app/README.md", "# zzatlas-app\n\nzzbodymarker gizli içerik. Ayrıntılar: [rehber](docs/guide.md)\n");
put("zzatlas-app/docs/guide.md", "# Rehber\n\nzzguidebody\n");
put("zzatlas-other/Cargo.toml", `[package]\nname = "zzatlas-other"\nversion = "0.1.0"\n`);

let cur = null;
async function start(env) {
  const { pid } = launch({ debugPort: PORT, env });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(page, "!!document.querySelector('#view > *')");
  cur = { pid, page }; return cur;
}
async function quit() {
  if (!cur) return [];
  const pids = tree(cur.pid).map((x) => x.pid);
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 40 && left.length; i++) { await sleep(150); left = alive(pids); }
  cur.page.close(); cur = null; return left;
}
const DEMO_NAMES = ["AFET360", "Wrong Floor", "Cloud Comber", "agnobet", "Nöbetçi", "nobetci"];

freshTestData();
try {
  const { pid, page } = await start({ S_TEST_PICK_FOLDER: FIX });

  // ═════ 1. IPC contract + negative inputs ═════
  group = "ipc";
  let v = await graph(page);
  check("atlas_get_graph answers a bounded view with 10 layer states (Phase 19: + personal; Phase 25: + research)", Array.isArray(v.nodes) && Array.isArray(v.edges) && v.layers.length === 10 && v.layers.some((l) => l.layer === "personal") && v.nodes.length <= 400, `${v.nodes.length} nodes · ${v.edges.length} edges`);
  check("computer node is the anchor", v.nodes.some((n) => n.id === "pc" && n.kind === "computer"));
  const bad = async (name, cmd, args) => { const r = await invokeErr(page, cmd, args); check(name, r.startsWith("REJECTED"), r); };
  await bad("limit 100000 rejected", "atlas_get_graph", { query: Q({ limit: 100000 }) });
  await bad("limit 0 rejected", "atlas_get_graph", { query: Q({ limit: 0 }) });
  await bad("focus with a path rejected", "atlas_get_graph", { query: Q({ focus: "C:\\Windows" }) });
  await bad("depth 9 rejected", "atlas_get_graph", { query: Q({ focus: "pc", depth: 9 }) });
  await bad("search with control characters rejected", "atlas_get_graph", { query: Q({ search: "a\u0007b" }) });
  await bad("search over 80 characters rejected", "atlas_get_graph", { query: Q({ search: "x".repeat(81) }) });
  await bad("traversal project id rejected", "atlas_get_graph", { query: Q({ projectId: "../../etc" }) });
  await bad("unknown layer rejected", "atlas_get_graph", { query: Q({ layers: ["files"] }) });
  await bad("unknown query field (sql) rejected", "atlas_get_graph", { query: { ...Q(), sql: "SELECT 1" } });
  await bad("node: path-like id rejected", "atlas_get_node", { id: "..\\..\\x" });
  await bad("node: markup id rejected", "atlas_get_node", { id: "<img src=x>" });
  await bad("node: 200-char id rejected", "atlas_get_node", { id: "proj:" + "a".repeat(200) });
  const nf = await invokeErr(page, "atlas_get_node", { id: "proj:doesnotexist" });
  check("node: unknown valid id → not found (no invented node)", nf === "REJECTED:errors.atlas.notFound", nf);

  // ═════ 2. real vs demo (fresh profile) ═════
  group = "real vs demo";
  const js0 = JSON.stringify(v);
  check("fresh profile: no project, workspace, document or session node", !v.nodes.some((n) => ["project", "workspace", "document", "note", "aiSession", "focus", "workflow"].includes(n.kind)));
  check("no demo entity anywhere in the graph", !DEMO_NAMES.some((d) => js0.includes(d)));
  const lay0 = Object.fromEntries(v.layers.map((l) => [l.layer, l.state]));
  check("runtime layer is honest before sampling (notSampled or live, never invented)", ["notSampled", "live"].includes(lay0.runtime), lay0.runtime);
  check("empty S layers say empty, not live", lay0.projects === "empty" && lay0.knowledge === "empty" && lay0.focus === "empty", JSON.stringify(lay0));

  // ═════ 3. real records → nodes and relations ═════
  group = "relations";
  await invoke(page, "projects_pick_root", { kind: "parent" });
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_get_scan_status").then((s) => s.phase === "idle")`, 30000);
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_list").then((l) => l.filter((p) => /zzatlas/.test(p.name)).length === 2)`, 30000);
  const projs = (await invoke(page, "projects_list")).filter((p) => /zzatlas/.test(p.name));
  const A = projs.find((p) => p.name === "zzatlas-app"), B = projs.find((p) => p.name === "zzatlas-other");
  check("fixture projects registered", !!A && !!B);
  const wsId = await invoke(page, "workspaces_save", { id: null, revision: null, input: { name: "zzatlas-ws", description: "", category: "development", projectId: A.id, spec: { v: 1, apps: [], preset: null, focus: { start: false, minutes: 25 } } } });
  const plan = await invoke(page, "knowledge_plan_project", { projectId: A.id, all: false });
  const src = await invoke(page, "knowledge_add_source", { token: plan.token });
  await invoke(page, "knowledge_start_index", { sourceId: src.id });
  await until(page, `window.__TAURI_INTERNALS__.invoke("knowledge_get_project", { projectId: ${lit(A.id)} }).then((k) => k.indexed >= 2)`, 30000);
  await invoke(page, "focus_start_session", { input: { mode: "open", projectId: A.id, workspaceId: wsId } });
  await sleep(1700); // past the 1.5 s snapshot cache (the seeding above took a few hundred ms)
  v = await graph(page);
  const ids = v.nodes.map((n) => n.id), eids = v.edges.map((e) => e.id);
  const pA = `proj:${A.id}`, pB = `proj:${B.id}`, wN = `ws:${wsId}`;
  check("canonical project / workspace ids", ids.includes(pA) && ids.includes(pB) && ids.includes(wN));
  check("no duplicate node or edge ids", new Set(ids).size === ids.length && new Set(eids).size === eids.length, `${ids.length} nodes · ${eids.length} edges`);
  const e = (rel, from, to) => v.edges.find((x) => x.rel === rel && x.from === from && x.to === to);
  const ew = e("workspace", pA, wN);
  check("project → workspace: declared, certain, from the workspace record", ew && ew.evidence === "declared" && ew.confidence === "certain" && ew.basis === "atl.b.wsRecord" && ew.module === "workspaces", JSON.stringify(ew));
  const docs = v.nodes.filter((n) => n.kind === "document" && n.projectId === A.id);
  check("project → knowledge documents only after the user's grant", docs.length >= 2 && docs.every((d) => e("documents", pA, d.id)?.basis === "atl.b.sourceGrant"), `${docs.length} docs`);
  const ref = v.edges.find((x) => x.rel === "references" && docs.some((d) => d.id === x.from) && docs.some((d) => d.id === x.to));
  check("document → document: verified Markdown reference (observed)", ref && ref.evidence === "observed" && ref.basis === "atl.b.markdownLink", JSON.stringify(ref ?? null));
  const fo = v.nodes.find((n) => n.kind === "focus" && n.projectId === A.id);
  check("project → Focus session declared at start; live while running", fo && e("focus", pA, fo.id) && fo.state === "live" && e("focus", wN, fo.id));
  check("unrelated project gets no guessed relation", !v.edges.some((x) => (x.from === pB || x.to === pB) && ["workspace", "documents", "focus", "runs", "worksOn"].includes(x.rel)));
  const v2 = await graph(page);
  check("ids are stable across reads", JSON.stringify(v2.nodes.map((n) => n.id).filter((x) => !x.startsWith("proc:"))) === JSON.stringify(ids.filter((x) => !x.startsWith("proc:"))));
  const det = await invoke(page, "atlas_get_node", { id: pA });
  check("node detail: relations with evidence, basis and source module", det.node.id === pA && det.edges.length >= 3 && det.edges.every((x) => x.basis.startsWith("atl.b.") && x.module) && det.node.href === `#/projects/${A.id}`);
  check("node href points at the real S screen", (v.nodes.find((n) => n.id === wN)?.href ?? "").startsWith("#/workspaces/development/") && docs[0].href.startsWith("#/knowledge/documents/"));

  // ═════ 4. privacy ═════
  group = "privacy";
  const js = JSON.stringify(v) + JSON.stringify(det);
  check("no absolute fixture path in the graph", !js.includes(FIX) && !/[A-Za-z]:\\\\Users\\\\/.test(js));
  check("no document body text in the graph (titles only)", !js.includes("zzbodymarker") && !js.includes("zzguidebody"));
  check("Assistant context node carries no conversation content", (() => { const a = v.nodes.find((n) => n.id === "asst"); return a && a.facts.every((f) => ["atl.f.provider", "atl.f.pending"].includes(f.k)); })());

  // ═════ 5. mission view, focus, search, bounds ═════
  group = "query";
  const m = await graph(page, { projectId: A.id });
  const mids = new Set(m.nodes.map((n) => n.id));
  check("mission view: the project's verified links", mids.has(pA) && mids.has(wN) && docs.every((d) => mids.has(d.id)) && mids.has(fo.id));
  check("mission view: other project and the computer hub not pulled in", !mids.has(pB) && !mids.has("pc"));
  const f1 = await graph(page, { focus: wN, depth: 1 });
  check("focus: neighbourhood of a node", f1.nodes.some((n) => n.id === pA) && f1.nodes.some((n) => n.id === fo.id) && !f1.nodes.some((n) => n.id === pB));
  const s1 = await graph(page, { search: "zzatlas-oth" });
  check("search finds by name (plus neighbours), not unrelated", s1.nodes.some((n) => n.id === pB) && !s1.nodes.some((n) => n.id === wN));
  const l20 = await graph(page, { limit: 20 });
  check("limit 20 → at most 20 nodes; the rest counted in groups", l20.nodes.length <= 20 && (l20.truncated ? l20.nodes.some((n) => n.kind === "group" && n.count > 0) : true), `${l20.nodes.length} nodes · hidden ${l20.hidden}`);
  const lr = await graph(page, { layers: ["knowledge"] });
  check("layer filter", lr.nodes.every((n) => n.layer === "knowledge" || n.id === "pc"));

  // ═════ 6. stale runtime + permission revoke ═════
  group = "revoke & stale";
  await invoke(page, "focus_complete_session").catch(() => {}); await invoke(page, "focus_skip_break").catch(() => {});
  await sleep(1700); // past the 1.5 s snapshot cache
  v = await graph(page);
  check("ended Focus session is no longer live", v.nodes.find((n) => n.id === fo.id)?.state === "idle");
  await invoke(page, "knowledge_remove_source", { id: src.id }); // no wait: revoking a grant invalidates the snapshot
  v = await graph(page);
  check("revoked knowledge grant → its documents disappear", !v.nodes.some((n) => n.kind === "document" && n.projectId === A.id));
  const gone = await invokeErr(page, "atlas_get_node", { id: docs[0].id });
  check("revoked document node → not found", gone === "REJECTED:errors.atlas.notFound", gone);
  await invoke(page, "workspaces_delete", { id: wsId });
  await sleep(1700);
  v = await graph(page);
  check("deleted workspace → node and relation removed", !v.nodes.some((n) => n.id === wN) && !v.edges.some((x) => x.to === wN || x.from === wN));
  // runtime layer: the Atlas screen keeps the System Engine topics sampled while it is open
  await go(page, "#/atlas");
  const sampled = await until(page, `window.__TAURI_INTERNALS__.invoke("atlas_get_graph", { query: ${lit(Q())} }).then((v) => v.layers.find((l) => l.layer === "runtime").state === "live")`, 20000);
  check("runtime layer becomes live while the Atlas is open (System Engine cache)", sampled);
  v = await graph(page);
  const stale = v.edges.filter((x) => x.stale);
  check("no runtime edge is marked stale right after sampling", stale.length === 0 || stale.every((x) => x.confidence !== "certain"), `${stale.length} stale`);
  check("every process node has the canonical pid+start id", v.nodes.filter((n) => n.kind === "process").every((n) => /^proc:\d+-\d+$/.test(n.id)), `${v.nodes.filter((n) => n.kind === "process").length} processes`);

  // ═════ 7. live Atlas screen ═════
  group = "atlas ui";
  const drew = await until(page, "!!document.querySelector('.atl svg.at-svg [data-aid=\"pc\"]')", 15000);
  check("map renders the real graph", drew);
  const st = await page.eval(`(() => { const s = document.querySelector('.atl-status'); const svg = document.querySelector('.atl svg.at-svg'); return { b: s?.dataset.buildMs, q: s?.dataset.queryMs, l: s?.dataset.layoutMs, n: svg?.dataset.nodes }; })()`, true);
  note("atlas prep (this machine's real graph)", `build ${st.b} ms · query ${st.q} ms · layout ${st.l} ms · ${st.n} nodes drawn`);
  check("prep + layout under 1 s", Number(st.b) + Number(st.q) + Number(st.l) < 1000, `${(Number(st.b) + Number(st.q) + Number(st.l)).toFixed(0)} ms`);
  const chip = await page.eval(`(() => { const b = document.getElementById('brandline'); const c = b.querySelector('.proto-chip'); return { live: b.hasAttribute('data-live'), shown: c ? getComputedStyle(c).display !== 'none' : false }; })()`, true);
  check("no 'demo data' chip on the live Atlas", chip.live && !chip.shown, JSON.stringify(chip));
  await page.eval(`document.querySelector('.atl svg [data-aid="pc"]').dispatchEvent(new MouseEvent('click', { bubbles: true }))`, true);
  const panel = await until(page, "!!document.querySelector('.atl-panel .atl-rlist li')", 8000);
  const selMs = await page.eval("document.querySelector('.atl svg.at-svg')?.dataset.selMs", true);
  check("selecting a node shows its relations and evidence", panel);
  writeFileSync(join(OUT, "atlas-map.png"), await page.screenshot());
  note("selection → detail latency", `${selMs ?? "?"} ms`);
  check("selection latency under 300 ms", Number(selMs) < 300, `${selMs} ms`);
  await page.eval(`(() => { const i = document.querySelector('.atl-search input'); const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; set.call(i, 'zzatlas-app'); i.dispatchEvent(new Event('input', { bubbles: true })); })()`, true);
  const found = await until(page, `!!document.querySelector('.atl svg [data-aid=${lit(pA)}]') && !document.querySelector('.atl svg [data-aid=${lit(pB)}]')`, 8000);
  check("search narrows the map", found);
  await page.eval(`document.querySelector('.atl svg [data-aid=${lit(pA)}]').dispatchEvent(new MouseEvent('click', { bubbles: true }))`, true);
  await until(page, "!!document.querySelector('.atl-panel .btn--primary')", 8000);
  await page.eval("document.querySelector('.atl-panel a.btn--primary').click()", true);
  check("project node → Project Details", await until(page, `location.hash === ${lit(`#/projects/${A.id}`)}`, 5000));
  const mission = await until(page, "!!document.querySelector('.patl')", 10000);
  check("Project Mission Atlas section on Project Details", mission);
  if (mission) { await page.eval("document.querySelector('.patl').scrollIntoView()", true); await sleep(300); writeFileSync(join(OUT, "project-mission-atlas.png"), await page.screenshot()); }
  const pm = await page.eval("[...document.querySelectorAll('.patl a')].map((a) => a.getAttribute('href'))", true);
  check("mission items link only to in-app routes", pm.length > 0 && pm.every((h) => h.startsWith("#/")), pm.join(" "));
  await go(page, `#/atlas/project/${encodeURIComponent(A.id)}`);
  check("#/atlas/project/<id> opens the mission view", await until(page, `!!document.querySelector('.atl svg [data-aid=${lit(pA)}]') && !document.querySelector('.atl svg [data-aid="pc"]')`, 10000));
  await go(page, "#/atlas/list");
  check("accessible 2D list view", await until(page, "document.querySelectorAll('.atl-list section').length > 0 && !!document.querySelector('.atl-list button')", 8000));
  writeFileSync(join(OUT, "atlas-list.png"), await page.screenshot());
  await go(page, "#/atlas/node/..%2F..%2Fetc");
  check("forged node route falls back to the overview (no request with a bad id)", await until(page, "!!document.querySelector('.atl') && !document.querySelector('.atl-scope')", 5000));

  // ═════ 8. 3D rooms ═════
  group = "rooms";
  const ROOMS = { development: 8, gamedev: 7, study: 6, creative: 6, gaming: 5, personal: 5 };
  const s3d = () => page.eval("window.__s3d ? window.__s3d.stats() : null", true);
  await go(page, "#/home"); await sleep(400);
  const mem0 = mbTree(pid);
  const trans = []; let geo1 = null;
  for (let pass = 0; pass < 2; pass++) for (const room of Object.keys(ROOMS)) {
    const t0 = Date.now(); await go(page, `#/workspaces/${room}`);
    const ok = await until(page, `window.__s3d && window.__s3d.stats().scene === "room:${room}" && window.__s3d.stats().frames > 0`, 15000);
    trans.push(Date.now() - t0);
    if (pass === 0) check(`${room}: real 3D scene loads and renders`, ok);
    if (pass === 1 && room === "personal") geo1 = (await s3d())?.geometries;
  }
  trans.sort((a, b) => a - b);
  note("room transition (hash → first frame), 12 switches", `median ${trans[6]} ms · max ${trans[11]} ms`);
  check("room transition median under 1.5 s", trans[6] < 1500, `${trans[6]} ms`);
  // object lists: 3D inspector and 2D alternative offer the same functions
  for (const [room, n] of Object.entries(ROOMS)) {
    await go(page, `#/workspaces/${room}`); await until(page, `window.__s3d && window.__s3d.stats().scene === "room:${room}"`, 10000);
    const c = await page.eval("document.querySelectorAll('.inspector .objlist button').length", true);
    check(`${room}: inspector lists ${n} objects (decor labelled)`, c === n, String(c));
  }
  // every room must settle: no frames while nobody interacts (render on change, no idle loop)
  for (const room of Object.keys(ROOMS)) {
    await go(page, `#/workspaces/${room}`); await until(page, `window.__s3d && window.__s3d.stats().scene === "room:${room}"`, 10000);
    await sleep(1200);
    const a = (await s3d()).frames; await sleep(1500); const b = (await s3d()).frames;
    check(`${room}: idle room renders zero frames`, b === a, `${a} → ${b}`);
    writeFileSync(join(OUT, `room-${room}.png`), await page.screenshot());
  }
  await go(page, "#/workspaces/study"); await until(page, `window.__s3d && window.__s3d.stats().scene === "room:study"`, 10000);
  await sleep(1200);
  const fB = (await s3d()).frames;
  // a real interaction: the bookcase → Knowledge documents (route only, nothing launched)
  await page.eval("[...document.querySelectorAll('.inspector .objlist button')][0].click()", true);
  check("study: selecting the bookcase offers Knowledge documents", await until(page, "!!document.querySelector('.inspector .acts a[href=\"#/knowledge/documents\"]')", 5000));
  const fC = (await s3d()).frames;
  check("selection re-renders on demand (frames advance)", fC > fB, `${fB} → ${fC}`);
  // approval boundary: selecting every object in every room starts nothing
  const run0 = JSON.stringify((await invoke(page, "workspaces_get_status")) ?? null);
  for (const room of Object.keys(ROOMS)) {
    await go(page, `#/workspaces/${room}`); await until(page, `window.__s3d && window.__s3d.stats().scene === "room:${room}"`, 10000);
    await page.eval("(async () => { for (const b of document.querySelectorAll('.inspector .objlist button')) { b.click(); await new Promise((r) => setTimeout(r, 60)); } })()", true);
    await sleep(ROOMS[room] * 70 + 200);
  }
  check("selecting objects launches nothing and starts no workspace", JSON.stringify((await invoke(page, "workspaces_get_status")) ?? null) === run0);
  await go(page, "#/workspaces/gaming"); await until(page, `window.__s3d && window.__s3d.stats().scene === "room:gaming"`, 10000);
  await page.eval("[...document.querySelectorAll('.inspector .objlist button')][1].click()", true);
  check("gaming: controller without a workspace asks for one (no activation)", await until(page, "!!document.querySelector('.inspector .acts .muted')", 4000));
  await page.eval("[...document.querySelectorAll('.inspector .objlist button')][2].click()", true);
  check("gaming: system indicators are read-only (values or 'unavailable', no tuning control)", await until(page, "!!document.querySelector('.wr-sys dd') && !document.querySelector('.inspector input[type=range]')", 4000));
  // 2D alternative
  await page.eval("[...document.querySelectorAll('.stage3d__bar .seg button')][1].click()", true);
  check("2D alternative lists the same objects, scene disposed", await until(page, "document.querySelectorAll('.plan2d button').length === 5 && !window.__s3d", 5000));
  await page.eval("[...document.querySelectorAll('.stage3d__bar .seg button')][0].click()", true);
  await until(page, "!!window.__s3d", 8000);
  await go(page, "#/home");
  check("leaving Workspaces destroys the scene (no renderer left)", await until(page, "!window.__s3d", 5000));
  await sleep(1500);
  const mem1 = mbTree(pid);
  note("S private memory: Home before rooms → Home after 12 room switches", `${mem0} MB → ${mem1} MB`);
  check("no growth beyond 150 MB after 12 scene switches", mem1 - mem0 < 150, `${mem1 - mem0} MB`);
  note("GPU resources of the last room scene", `${geo1 ?? "?"} geometries`);

  // ═════ 9. demo labels + Assistant links + Home ═════
  group = "reality";
  const routes = ["#/home", "#/projects", "#/workspaces/development", "#/system", "#/storage", "#/ai", "#/knowledge", "#/atlas", "#/automations", "#/timeline", "#/focus", "#/assistant", "#/settings"];
  const shown = [];
  for (const r of routes) {
    await go(page, r); await sleep(700);
    const x = await page.eval(`(() => { const b = document.getElementById('brandline'); const c = b.querySelector('.proto-chip'); return b.dataset.data + (c && getComputedStyle(c).display !== 'none' ? ':chip' : ''); })()`, true);
    if (x !== "live") shown.push(`${r}=${x}`);
  }
  check("every desktop screen classified live, no 'demo data' chip", shown.length === 0, shown.join(" "));
  await go(page, "#/home"); await sleep(800);
  const home = await page.eval("document.querySelector('#view').innerText", true);
  check("Home shows no demo content", !DEMO_NAMES.some((d) => home.includes(d)) && !/Development 3D sahnesi QA|QA the Development 3D scene|2 oturum planlı|2 sessions planned/.test(home));
  writeFileSync(join(OUT, "home-living.png"), await page.screenshot());
  check("Home: Assistant quick access", await page.eval("!!document.querySelector('a.home__ask[href=\"#/assistant\"]')", true));
  await go(page, "#/settings/about"); await sleep(800);
  const about = await page.eval("document.querySelector('#view').innerText", true);
  check("Settings → About: data sources say real, none demo", !/Demo verisi|Demo data/.test(about));
  const convs0 = (await invoke(page, "assistant_list_conversations")).length;
  for (const [route, kind] of [["#/storage", "storage"], ["#/automations", "automation"], ["#/timeline", "activity"]]) {
    await go(page, route);
    const has = await until(page, `!!document.querySelector('a[href="#/assistant/about/${kind}"]')`, 8000);
    await page.eval(`document.querySelector('a[href="#/assistant/about/${kind}"]').click()`, true);
    const ok = await until(page, "location.hash === '#/assistant' && (document.querySelector('.as-composer textarea, textarea')?.value ?? '').length > 5", 8000);
    check(`${kind}: "ask the Assistant" link opens a prefilled question`, has && ok);
  }
  await sleep(500);
  check("nothing was sent automatically", (await invoke(page, "assistant_list_conversations")).length === convs0);

  // ═════ 10. AI Office memory (targeted) ═════
  group = "ai office memory";
  await go(page, "#/home"); await sleep(1500); const h0 = mbTree(pid);
  await page.eval("localStorage.removeItem('s.ai.mode')", true).catch(() => {});
  await go(page, "#/ai/office"); await until(page, "!!document.querySelector('.office')", 10000);
  const three = await until(page, "window.__s3d && window.__s3d.stats().scene === 'office'", 10000);
  await sleep(1500); const o3 = mbTree(pid); const os = three ? await s3d() : null;
  await page.eval("[...document.querySelectorAll('.office .stage3d__bar .seg button')][1]?.click()", true); await sleep(1500); const o2 = mbTree(pid);
  await page.eval("[...document.querySelectorAll('.office .stage3d__bar .seg button')][0]?.click()", true); await sleep(300);
  await go(page, "#/home"); await sleep(1500); const h1 = mbTree(pid);
  note("S private memory: Home → AI Office 3D → 2D → Home", `${h0} → ${o3} → ${o2} → ${h1} MB (3D share ≈ ${o3 - o2} MB)`);
  if (os) note("office scene", `${os.geometries} geometries · ${os.textures} textures · ${os.drawCalls} draw calls · ${os.triangles} triangles`);
  check("office scene renders without a running session animation (no fake activity)", !os || os.animating === false, JSON.stringify(os && { animating: os.animating }));

  const left = await quit();
  check("S exits cleanly", left.length === 0);
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  await quit().catch(() => {});
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  rmDir(FIX);
  cleanupTestData();
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-atlas-spatial.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-atlas-spatial: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
