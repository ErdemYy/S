// Phase 08 — Knowledge Engine QA on the REAL release S.exe (+ s-knowledge-parse.exe beside it). Synthetic fixtures in
// throw-away %TEMP%\s-test-* folders only (never the user's documents); S runs against an isolated s-test-* data
// directory, and the user's data folder is fingerprinted before and after. Dialogs are answered by the test-only
// S_TEST_PICK_FOLDER / S_TEST_PICK_DOC switches. S never modifies or deletes a fixture: its fingerprint must not change.
import { mkdirSync, writeFileSync, readdirSync, readFileSync, rmSync, symlinkSync, mkdtempSync, lstatSync, existsSync, appendFileSync, statSync, utimesSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { createHash } from "node:crypto";
import { deflateRawSync, crc32 } from "node:zlib";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DATA, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase08"); mkdirSync(OUT, { recursive: true });
const PORT = 9248;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
// values embedded into evaluated code are JSON-encoded with <, >, / and line separators escaped
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 80) : (e.code || "REJECTED"))`, true);
const until = async (p, expr, ms = 15000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${lit(h)}`);
const MARK = "pwnkn";
const noInjected = (p) => p.eval(`!document.querySelector('[id^="${MARK}"]') && !window.${MARK} && ![...document.querySelectorAll("a[href]")].some((a) => /^(javascript|data|vbscript|file):/i.test(a.getAttribute("href")))`);
const idle = (p, ms = 120000) => until(p, `window.__TAURI_INTERNALS__.invoke("knowledge_get_status").then((s) => s.phase === "idle")`, ms);
const search = (p, text, extra = {}) => invoke(p, "knowledge_search", { query: { text, scope: "all", offset: 0, limit: 20, ...extra } });
const hits = async (p, text) => (await search(p, text)).total;

// ── synthetic documents ──
function zip(entries) { // minimal ZIP writer (deflate), enough for OOXML fixtures
  const locals = []; const central = []; let off = 0;
  for (const [name, data] of entries) {
    const raw = Buffer.from(data); const comp = deflateRawSync(raw); const nm = Buffer.from(name); const crc = crc32(raw);
    const lh = Buffer.alloc(30); lh.writeUInt32LE(0x04034b50, 0); lh.writeUInt16LE(20, 4); lh.writeUInt16LE(0x0800, 6); lh.writeUInt16LE(8, 8);
    lh.writeUInt32LE(crc, 14); lh.writeUInt32LE(comp.length, 18); lh.writeUInt32LE(raw.length, 22); lh.writeUInt16LE(nm.length, 26);
    const ch = Buffer.alloc(46); ch.writeUInt32LE(0x02014b50, 0); ch.writeUInt16LE(20, 4); ch.writeUInt16LE(20, 6); ch.writeUInt16LE(0x0800, 8); ch.writeUInt16LE(8, 10);
    ch.writeUInt32LE(crc, 16); ch.writeUInt32LE(comp.length, 20); ch.writeUInt32LE(raw.length, 24); ch.writeUInt16LE(nm.length, 28); ch.writeUInt32LE(off, 42);
    locals.push(lh, nm, comp); central.push(ch, nm); off += 30 + nm.length + comp.length;
  }
  const cd = Buffer.concat(central); const end = Buffer.alloc(22); end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(entries.length, 8); end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(cd.length, 12); end.writeUInt32LE(off, 16);
  return Buffer.concat([...locals, cd, end]);
}
const CT = `<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>`;
const docx = (body, extra = []) => zip([["[Content_Types].xml", CT], ["word/document.xml", `<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>${body}</w:t></w:r></w:p></w:body></w:document>`], ...extra]);
const pptx = (text) => zip([["[Content_Types].xml", CT], ["ppt/slides/slide1.xml", `<?xml version="1.0" encoding="UTF-8"?><p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>${text}</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>`]]);
const xlsx = (text) => zip([["[Content_Types].xml", CT], ["xl/workbook.xml", `<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets><sheet name="Bütçe" sheetId="1"/></sheets></workbook>`], ["xl/sharedStrings.xml", `<?xml version="1.0" encoding="UTF-8"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="1" uniqueCount="1"><si><t>${text}</t></si></sst>`], ["xl/worksheets/sheet1.xml", `<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c></row></sheetData></worksheet>`]]);
function pdf(text) { // one page, Helvetica, correct xref offsets; contains a (never executed) JavaScript action
  const objs = ["<< /Type /Catalog /Pages 2 0 R /OpenAction 5 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 6 0 R >>",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>", `<< /S /JavaScript /JS (app.alert\\(1\\)) >>`];
  const stream = `BT /F1 12 Tf 72 720 Td (${text}) Tj ET`;
  let out = "%PDF-1.4\n"; const offs = [];
  objs.forEach((o, i) => { offs.push(out.length); out += `${i + 1} 0 obj\n${o}\nendobj\n`; });
  offs.push(out.length); out += `6 0 obj\n<< /Length ${stream.length} >>\nstream\n${stream}\nendstream\nendobj\n`;
  const x = out.length; out += `xref\n0 7\n0000000000 65535 f \n${offs.map((o) => `${String(o).padStart(10, "0")} 00000 n \n`).join("")}trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n${x}\n%%EOF\n`;
  return Buffer.from(out, "latin1");
}
function bomb() { // one 24 MB entry of zeros: compression ratio far above the limit
  const raw = Buffer.alloc(24 * 1024 * 1024, 0x20); const pre = Buffer.from(`<w:document xmlns:w="x"><w:body><w:p><w:r><w:t>`);
  return zip([["[Content_Types].xml", CT], ["word/document.xml", Buffer.concat([pre, raw])]]);
}
function encrypted() { // OLE compound file carrying an "EncryptionInfo" stream name (UTF-16)
  const b = Buffer.alloc(4096); Buffer.from([0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]).copy(b); Buffer.from("EncryptionInfo", "utf16le").copy(b, 1200); return b;
}

// fixtures — a project root, a document folder, a single document, an outside folder (behind a junction)
const PROJ = mkdtempSync(join(tmpdir(), "s-test-knproj-"));
const FIX = mkdtempSync(join(tmpdir(), "s-test-knfix-"));
const SOLO = mkdtempSync(join(tmpdir(), "s-test-knsolo-"));
const OUTSIDE = mkdtempSync(join(tmpdir(), "s-test-knout-"));
const BIG = mkdtempSync(join(tmpdir(), "s-test-knbig-"));
const put = (base, rel, data) => { const p = join(base, rel); mkdirSync(join(p, ".."), { recursive: true }); writeFileSync(p, data); return p; };
// project: README + docs are the default grant; source code and dependencies are never content
put(PROJ, "kn-app/package.json", `{"name":"kn-app","version":"1.0.0"}`);
put(PROJ, "kn-app/README.md", "# kn-app\n\nzzreadmemarker proje açıklaması. Ayrıntılar: [mimari](docs/architecture.md)\n");
put(PROJ, "kn-app/docs/architecture.md", "# Mimari\n\nzzdocsmarker katmanlar.\n");
put(PROJ, "kn-app/docs/adr/0001-karar.md", "# ADR-0001 Karar\n\nzzadrmarker\n");
put(PROJ, "kn-app/misc/plan.md", "zzprojnotemarker (outside the docs grant)\n");
put(PROJ, "kn-app/src/index.ts", "// zzsrcmarker\nexport const x = 1;\n");
put(PROJ, "kn-app/node_modules/dep/README.md", "zzdepmarker\n");
// folder source: every supported format, Turkish text, hostile names/content, broken and hostile packages
put(FIX, "notlar/İstanbul çiçek.md", "# Çiçekli İstanbul notu\n\nŞehirde ılık bir gün: ÇİÇEK pazarı, ığdır, şişli. zzturkmarker\n\nBkz. [rapor](../rapor.docx)\n");
put(FIX, "readme.txt", "zztxtmarker plain text file\n");
put(FIX, "rapor.docx", docx("zzdocxmarker Word raporu", [["word/_rels/document.xml.rels", `<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="file:///C:/Windows/win.ini" TargetMode="External"/></Relationships>`], ["word/vbaProject.bin", "macro-bytes-never-run"]]));
put(FIX, "sunum.pptx", pptx("zzpptxmarker slayt metni"));
put(FIX, "tablo.xlsx", xlsx("zzxlsxmarker hücre"));
put(FIX, "makale.pdf", pdf("zzpdfmarker pdf text"));
put(FIX, "bozuk.docx", Buffer.from("PK\u0003\u0004 not really a zip zzbrokenmarker"));
put(FIX, "bomba.docx", bomb());
put(FIX, "kilitli.docx", encrypted()); // (a name with "şifre" would be refused by name first)
put(FIX, `xss' id='${MARK}a' onmouseover='window.${MARK}=1.md`, `# <img src=x id=${MARK}b onerror=window.${MARK}=1> zzxssmarker\n\n<script>window.${MARK}=1</script> [tık](javascript:window.${MARK}=1)\n`);
// marker split so repository secret scanners do not flag the synthetic fixture
const PK = ["PRIVATE", "KEY"].join(" ");
put(FIX, "anahtar.txt", `zzkeymarker\n-----BEGIN OPENSSH ${PK}-----\nAAAAB3NzaC1yc2EAAAADAQABAAABAQ\n-----END OPENSSH ${PK}-----\n`);
put(FIX, "credentials.txt", "zzcredmarker user=x\n");
put(FIX, ".env", "zzenvmarker=1\n");
put(FIX, "kod/main.rs", "// zzcodemarker\nfn main() {}\n");
put(FIX, "node_modules/x/readme.md", "zzdepmarker2\n");
put(FIX, ".git/notes.md", "zzgitmarker\n");
put(OUTSIDE, "disari.md", "zzoutsidemarker\n");
let junction = false; try { symlinkSync(OUTSIDE, join(FIX, "kacis"), "junction"); junction = true; } catch { /* */ }
const SOLOFILE = put(SOLO, "tek belge.md", "# Tek belge\n\nzzsolomarker\n");
// performance tree: 2,000 Markdown documents
const BIGN = 2000;
for (let i = 0; i < BIGN; i++) put(BIG, `d${i % 25}/belge-${i}.md`, `# Belge ${i}\n\n${"lorem ipsum dolor sit amet çalışma planı ".repeat(20)}zzbig${i % 50}x\n\n[sonraki](belge-${i + 1}.md)\n`);

// content hash + size + existence prove S wrote nothing; mtime too, except for the one file the test edits itself
const TEST_EDITED = new Set();
function snapshot(dir) { const out = []; const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); const s = lstatSync(p); if (s.isSymbolicLink()) { out.push(`L ${p}`); continue; } if (s.isDirectory()) { out.push(`D ${p}`); walk(p); } else out.push(`F ${p} ${s.size} ${TEST_EDITED.has(p) ? "-" : s.mtimeMs} ${createHash("sha256").update(readFileSync(p)).digest("hex")}`); } }; walk(dir); return createHash("sha256").update(out.sort().join("\n")).digest("hex"); }
TEST_EDITED.add(join(FIX, "readme.txt"));
const SNAP0 = { PROJ: snapshot(PROJ), FIX: snapshot(FIX), SOLO: snapshot(SOLO), OUTSIDE: snapshot(OUTSIDE) };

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
const mbTree = (root) => { const v = ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`); return Math.round(Number(v) / 1048576); };
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;
const helpers = () => Number(ps(`@(Get-Process -Name s-knowledge-parse -ErrorAction SilentlyContinue).Count`));
const fileHas = (path, needle) => existsSync(path) && readFileSync(path).includes(Buffer.from(needle));
const KX = join(TEST_DATA, "knowledge-index.db");

freshTestData();
try {
  // ═════════════ launch 1: a registered project is not a content grant ═════════════
  let { pid, page } = await start({ S_TEST_PICK_FOLDER: PROJ });
  group = "first use";
  check("no S data in the user's profile was touched so far", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  const ov0 = await invoke(page, "knowledge_get_overview");
  check("empty engine: no sources, no documents, nothing invented", ov0.available && ov0.sources.length === 0 && ov0.docs === 0 && ov0.notes === 0 && ov0.status.phase === "idle");
  check("no indexing at start-up (no helper process running)", helpers() === 0);
  check("index database lives in the isolated test data directory", existsSync(KX));

  group = "ipc validation";
  const bad = async (name, cmd, args, want = "INVALID_INPUT") => { const r = await invokeErr(page, cmd, args); check(name, want === "ANY" ? r !== "ACCEPTED" : r === want || r.startsWith(want), r); };
  await bad("add_source: forged token rejected", "knowledge_add_source", { token: "0".repeat(32) }, "ANY");
  await bad("add_source: a path instead of a token is rejected", "knowledge_add_source", { token: "C:\\Windows" }, "ANY");
  await bad("add_source: extra 'path' field rejected", "knowledge_add_source", { token: "abc", path: "C:\\" }, "ANY");
  await bad("search: unknown field (path) rejected", "knowledge_search", { query: { text: "x", scope: "all", offset: 0, limit: 5, path: "C:\\" } }, "ANY");
  await bad("search: 10 kB query rejected", "knowledge_search", { query: { text: "a".repeat(10000), scope: "all", offset: 0, limit: 5 } });
  await bad("search: limit 0 rejected", "knowledge_search", { query: { text: "x", scope: "all", offset: 0, limit: 0 } });
  await bad("search: unknown scope rejected", "knowledge_search", { query: { text: "x", scope: "everything", offset: 0, limit: 5 } }, "ANY");
  await bad("get_graph: maxNodes outside 20..600 rejected", "knowledge_get_graph", { projectId: null, maxNodes: 100000 });
  await bad("retrieve: k > 10 rejected", "knowledge_retrieve", { question: "x", projectId: null, k: 50 });
  await bad("open_document: id 0 rejected", "knowledge_open_document", { id: 0 });
  await bad("open_document: unknown id rejected", "knowledge_open_document", { id: 999999 }, "ANY");
  await bad("plan_project: malformed project id rejected", "knowledge_plan_project", { projectId: "../../etc", all: false });
  await bad("plan_project: unknown project rejected", "knowledge_plan_project", { projectId: "p0123456789abcdef", all: false }, "ANY");
  await bad("create_note: 200 kB title rejected", "knowledge_create_note", { input: { title: "t".repeat(200000), body: "", favorite: false, tags: [] } });
  await bad("set_doc_tags: control characters rejected", "knowledge_set_doc_tags", { id: 1, tags: ["a\u0007b"] });
  await bad("link: unknown target kind rejected", "knowledge_link", { noteId: 1, target: "file", targetId: 1 }, "ANY");

  group = "project grant";
  await invoke(page, "projects_pick_root", { kind: "parent" });
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_get_scan_status").then((s) => s.phase === "idle")`, 30000);
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_list").then((l) => l.some((p) => p.name === "kn-app"))`, 30000);
  const proj = (await invoke(page, "projects_list")).find((p) => p.name === "kn-app");
  check("fixture project registered", !!proj);
  const pk0 = await invoke(page, "knowledge_get_project", { projectId: proj.id });
  check("registered project has no knowledge source until the user grants one", pk0.sources.length === 0 && pk0.indexed === 0);
  check("project README is not searchable before the grant", (await hits(page, "zzreadmemarker")) === 0);
  const plan = await invoke(page, "knowledge_plan_project", { projectId: proj.id, all: false });
  check("project plan: README + docs only, metadata preview", plan.scope === "projectDocs" && plan.documents >= 3 && plan.token.length >= 32, `${plan.documents} documents`);
  const src = await invoke(page, "knowledge_add_source", { token: plan.token });
  check("grant confirmed with the plan token", src.kind === "project" && src.projectId === proj.id);
  check("plan token is single-use", (await invokeErr(page, "knowledge_add_source", { token: plan.token })) !== "ACCEPTED");
  await invoke(page, "knowledge_start_index", { sourceId: src.id }); await idle(page);
  check("README / docs / ADR searchable after the grant", (await hits(page, "zzreadmemarker")) === 1 && (await hits(page, "zzdocsmarker")) === 1 && (await hits(page, "zzadrmarker")) === 1);
  check("docs grant excludes other folders, source code and dependencies", (await hits(page, "zzprojnotemarker")) === 0 && (await hits(page, "zzsrcmarker")) === 0 && (await hits(page, "zzdepmarker")) === 0);
  const pk1 = await invoke(page, "knowledge_get_project", { projectId: proj.id });
  check("Project Knowledge lists ADRs and the README", pk1.adrs.length === 1 && pk1.indexed >= 3, `adrs ${pk1.adrs.length} · indexed ${pk1.indexed}`);
  const rel = await invoke(page, "knowledge_get_graph", { projectId: proj.id, maxNodes: 100 });
  check("graph: README → architecture reference (stated link only)", rel.edges.some((e) => e.rel === "references"), `${rel.nodes.length} nodes / ${rel.edges.length} edges`);
  const ret = await invoke(page, "knowledge_retrieve", { question: "zzdocsmarker katmanlar", projectId: proj.id, k: 3 });
  check("assistant retrieval adapter returns local passages with their document", ret.length >= 1 && ret[0].passage.includes("zzdocsmarker"));
  await go(page, `#/projects/${proj.id}`);
  check("Project Details shows the knowledge section", await until(page, `!!document.getElementById("pkn-h")`, 8000));
  await quit();

  // ═════════════ launch 2: folder source with every format and hostile content ═════════════
  ({ pid, page } = await start({ S_TEST_PICK_FOLDER: FIX, S_TEST_PICK_DOC: SOLOFILE }));
  group = "persistence";
  check("project grant and its index survive a restart", (await invoke(page, "knowledge_list_sources")).length === 1 && (await hits(page, "zzreadmemarker")) === 1);

  group = "folder grant";
  const fp = await invoke(page, "knowledge_pick_folder");
  check("plan is metadata only: secrets counted, dependency/.git folders excluded, junction not followed", fp && fp.sensitive >= 1 && fp.excludedDirs >= 2 && (!junction || fp.linksSkipped >= 1), fp ? `docs ${fp.documents} · sensitive ${fp.sensitive} · excluded dirs ${fp.excludedDirs} · links ${fp.linksSkipped}` : "no plan");
  check("nothing indexed by planning alone", (await hits(page, "zztxtmarker")) === 0);
  const fsrc = await invoke(page, "knowledge_add_source", { token: fp.token });
  const t0 = Date.now(); await invoke(page, "knowledge_start_index", { sourceId: fsrc.id }); await idle(page);
  note("fixture index time (14 files incl. 24 MB bomb)", `${Date.now() - t0} ms`);
  check("helper processes are gone after indexing", await (async () => { for (let i = 0; i < 20; i++) { if (helpers() === 0) return true; await sleep(100); } return false; })());

  group = "formats";
  for (const [m, f] of [["zzturkmarker", "Markdown"], ["zztxtmarker", "TXT"], ["zzdocxmarker", "DOCX"], ["zzpptxmarker", "PPTX"], ["zzxlsxmarker", "XLSX"], ["zzpdfmarker", "PDF"]]) check(`${f} text is searchable`, (await hits(page, m)) === 1);
  const docs = (await invoke(page, "knowledge_list_documents", { query: { sourceId: fsrc.id, sort: "name", offset: 0, limit: 100 } })).docs ?? [];
  const st = (n) => docs.find((d) => d.name === n)?.state;
  check("broken package → corrupt", st("bozuk.docx") === "corrupt", st("bozuk.docx"));
  check("zip bomb stopped by the ratio/size limit", ["tooLarge", "corrupt"].includes(st("bomba.docx")), st("bomba.docx"));
  check("encrypted OOXML → passwordProtected", st("kilitli.docx") === "passwordProtected", st("kilitli.docx"));
  check("broken / bomb text not stored", (await hits(page, "zzbrokenmarker")) === 0);

  group = "turkish";
  check("diacritic-insensitive: 'cicek' finds 'çiçek'", (await hits(page, "cicek")) >= 1);
  check("Turkish casing: 'ISTANBUL' and 'istanbul' both find 'İstanbul'", (await hits(page, "ISTANBUL")) >= 1 && (await hits(page, "istanbul")) >= 1);
  check("'ığdır' / 'igdir' / 'IĞDIR' are the same word", (await hits(page, "ığdır")) >= 1 && (await hits(page, "igdir")) >= 1 && (await hits(page, "IĞDIR")) >= 1);
  const qx = await search(page, `"zzturkmarker" OR * NEAR( ) -x ^`);
  check("FTS syntax in user input is treated as text (no error, no wildcard dump)", Array.isArray(qx.hits) && qx.total <= 1, `total ${qx.total}`);

  group = "secrets & scope";
  check("private key content (by content, not name) never indexed", (await hits(page, "zzkeymarker")) === 0 && st("anahtar.txt") === "sensitive", st("anahtar.txt"));
  check("credentials / .env files never indexed", (await hits(page, "zzcredmarker")) === 0 && (await hits(page, "zzenvmarker")) === 0);
  check("source code, node_modules and .git not indexed", (await hits(page, "zzcodemarker")) === 0 && (await hits(page, "zzdepmarker2")) === 0 && (await hits(page, "zzgitmarker")) === 0);
  check("nothing reached through the junction (outside the granted root)", (await hits(page, "zzoutsidemarker")) === 0, junction ? "junction present" : "junction not created");
  check("DOCX external relationship and macro part never followed / run", (await hits(page, "win.ini")) === 0 && (await hits(page, "macro")) === 0);
  check("secret text is absent from the index database files", !["zzkeymarker", "AAAAB3NzaC1yc2E", "zzcredmarker", "zzenvmarker"].some((m) => fileHas(KX, m) || fileHas(`${KX}-wal`, m)));

  group = "xss";
  await go(page, `#/knowledge/search/zzxssmarker`); await until(page, `!!document.querySelector(".kl-hit")`, 8000); await sleep(300);
  check("hostile title/snippet rendered as text in search", await noInjected(page) && await page.eval(`document.querySelector(".kl-hits")?.textContent.includes("<img")`));
  const xd = docs.find((d) => d.name.startsWith("xss"));
  await go(page, `#/knowledge/documents/${xd.id}`); await sleep(800);
  check("hostile document preview rendered as text", await noInjected(page));
  const hostile = (await invoke(page, "knowledge_create_note", { input: { title: `<img src=x id=${MARK}c onerror=window.${MARK}=1>`, body: `# Not\n<script>window.${MARK}=1</script>\n[a](javascript:window.${MARK}=1) [b](data:text/html,x) [ok](https://example.com)\n[[Hedef not]] zznotemarker`, favorite: false, tags: ["güvenlik"] } })).note;
  await invoke(page, "knowledge_create_note", { input: { title: "Hedef not", body: "zztargetmarker", favorite: true, tags: [] } });
  await go(page, `#/knowledge/notes/${hostile.id}`); await until(page, `!!document.querySelector(".kl-md")`, 8000); await sleep(300);
  check("note markdown: no HTML, no script, no dangerous links", await noInjected(page) && await page.eval(`document.querySelector(".kl-md")?.textContent.includes("<script>")`));
  await page.eval(`document.querySelector(".kl-wiki")?.click()`); await sleep(500);
  check("[[wiki link]] navigates inside S to the named note", await page.eval(`location.hash.startsWith("#/knowledge/notes/") && !location.hash.endsWith("/${hostile.id}")`), await page.eval("location.hash"));
  writeFileSync(join(OUT, "note.png"), await page.screenshot());

  group = "notes";
  check("note is searchable", (await hits(page, "zznotemarker")) === 1);
  const lk = await invoke(page, "knowledge_link", { noteId: hostile.id, target: "document", targetId: xd.id });
  check("note → document link stored", (await invoke(page, "knowledge_get_document", { id: xd.id })).notes.some((n) => n.id === hostile.id));
  await invoke(page, "knowledge_unlink", { linkId: lk });
  await invoke(page, "knowledge_set_favorite", { id: hostile.id, favorite: true });
  check("favorites filter", (await invoke(page, "knowledge_list_notes", { projectId: null, favorite: true, tag: null })).length === 2);
  check("tag filter (Turkish tag)", (await invoke(page, "knowledge_list_notes", { projectId: null, favorite: null, tag: "güvenlik" })).length === 1);
  await invoke(page, "knowledge_delete_note", { id: hostile.id });
  check("deleting a note removes it from search", (await hits(page, "zznotemarker")) === 0);
  await invoke(page, "knowledge_set_doc_tags", { id: xd.id, tags: ["deneme"] });
  check("document tags stored in S only", (await invoke(page, "knowledge_get_document", { id: xd.id })).doc.tags.includes("deneme"));

  group = "incremental";
  // the live status resets at idle; per-document indexedAt shows what a run actually re-read
  const stamps = async () => new Map(((await invoke(page, "knowledge_list_documents", { query: { sourceId: fsrc.id, sort: "name", offset: 0, limit: 100 } })).docs).map((d) => [d.name, d.indexedAt]));
  const m0 = await stamps(); await sleep(20);
  const tA = Date.now(); await invoke(page, "knowledge_start_index", { sourceId: fsrc.id }); await idle(page);
  const m1 = await stamps(); const re1 = [...m1].filter(([n, at]) => at !== m0.get(n)).map(([n]) => n);
  check("re-index without changes re-reads nothing", re1.length === 0 && m1.size === m0.size, `${re1.length} re-read · ${Date.now() - tA} ms`);
  const changed = join(FIX, "readme.txt"); const keep = statSync(changed); const orig = readFileSync(changed);
  appendFileSync(changed, "zzchangedmarker\n");
  await invoke(page, "knowledge_start_index", { sourceId: fsrc.id }); await idle(page);
  const m2 = await stamps(); const re2 = [...m2].filter(([n, at]) => at !== m1.get(n)).map(([n]) => n);
  check("a changed file is re-indexed alone", re2.length === 1 && re2[0] === "readme.txt" && (await hits(page, "zzchangedmarker")) === 1, re2.join(", "));
  writeFileSync(changed, orig); utimesSync(changed, keep.atime, keep.mtime); // the test restores its own edit (S never writes)
  await invoke(page, "knowledge_start_index", { sourceId: fsrc.id }); await idle(page);
  check("old text of a changed file leaves the index", (await hits(page, "zzchangedmarker")) === 0);

  group = "open";
  check("open_document (test mode: validated, not launched)", (await invokeErr(page, "knowledge_open_document", { id: docs.find((d) => d.name === "readme.txt").id })) === "ACCEPTED");
  check("a sensitive document cannot be opened through S", (await invokeErr(page, "knowledge_open_document", { id: docs.find((d) => d.name === "anahtar.txt")?.id ?? 999998 })) !== "ACCEPTED");

  group = "single file";
  const sp = await invoke(page, "knowledge_pick_file");
  check("file dialog → one-file plan", sp && sp.kind === "file" && sp.documents === 1);
  const ssrc = await invoke(page, "knowledge_add_source", { token: sp.token });
  await invoke(page, "knowledge_start_index", { sourceId: ssrc.id }); await idle(page);
  check("single document searchable", (await hits(page, "zzsolomarker")) === 1);

  group = "screens";
  for (const v of ["overview", "search", "documents", "graph", "notes", "sources"]) {
    await go(page, `#/knowledge/${v}`); await sleep(500);
    check(`Knowledge ${v} renders without error`, await page.eval(`!!document.querySelector(".know.kl .in-head") && !document.querySelector(".lstate--error")`));
  }
  await go(page, "#/knowledge/overview"); await sleep(400); writeFileSync(join(OUT, "overview.png"), await page.screenshot());
  await go(page, "#/home"); await sleep(600);
  check("Home knowledge line from S's records", await until(page, `!!document.querySelector("#home-kn a[href='#/knowledge/overview']")`, 6000));

  group = "remove";
  const before = await invoke(page, "knowledge_get_overview");
  const removed = await invoke(page, "knowledge_remove_source", { id: fsrc.id });
  check("removing a source deletes its documents from the index", removed >= 6 && (await hits(page, "zzdocxmarker")) === 0 && (await hits(page, "zzturkmarker")) === 0, `${removed} rows`);
  const after = await invoke(page, "knowledge_get_overview");
  check("other sources untouched", after.sources.length === before.sources.length - 1 && (await hits(page, "zzreadmemarker")) === 1);
  const left = await quit();
  check("S and helper processes exit", left.length === 0 && helpers() === 0);
  const leak = ["zzdocxmarker", "zzpptxmarker", "zzturkmarker", "zztxtmarker"].filter((m) => fileHas(KX, m) || fileHas(`${KX}-wal`, m));
  check("removed source text is not left in the index database files (secure_delete)", leak.length === 0, leak.join(", ") || "none found");

  // ═════════════ launch 3: performance, cancel, clear ═════════════
  ({ pid, page } = await start({ S_TEST_PICK_FOLDER: BIG }));
  group = "performance";
  const ram0 = mbTree(pid);
  const bp = await invoke(page, "knowledge_pick_folder");
  check(`plan counts ${BIGN} documents`, bp.documents === BIGN, bp.documents);
  const bsrc = await invoke(page, "knowledge_add_source", { token: bp.token });
  // cancel latency
  await invoke(page, "knowledge_start_index", { sourceId: bsrc.id }); await sleep(400);
  const tc = Date.now(); await invoke(page, "knowledge_cancel"); await idle(page, 10000); const cancelMs = Date.now() - tc;
  const partial = (await invoke(page, "knowledge_get_overview")).indexed;
  check("cancel stops indexing quickly", cancelMs < 1500, `${cancelMs} ms · ${partial} indexed before cancel`);
  // full index
  const cpu0 = cpuTree(pid); let peak = 0; const tI = Date.now();
  await invoke(page, "knowledge_start_index", { sourceId: bsrc.id });
  while (!(await page.eval(`window.__TAURI_INTERNALS__.invoke("knowledge_get_status").then((s) => s.phase === "idle")`, true))) { peak = Math.max(peak, mbTree(pid)); await sleep(300); if (Date.now() - tI > 300000) break; }
  const lastIdx = (await invoke(page, "knowledge_list_sources")).find((x) => x.id === bsrc.id)?.lastIndexed ?? Date.now();
  const idxMs = lastIdx - tI; // engine finish time (the RAM sampling below slows idle detection, not indexing)
  const cpuPct = ((cpuTree(pid) - cpu0) / 1e4 / (Date.now() - tI) / CORES) * 100;
  const ovB = await invoke(page, "knowledge_get_overview");
  check(`all ${BIGN} Markdown documents indexed`, ovB.indexed >= BIGN, `${ovB.indexed}`);
  note("index time (2,000 md, rest after cancel)", `${idxMs} ms · ${(BIGN / (idxMs / 1000)).toFixed(0)} docs/s`);
  note("process-tree RAM", `idle ${ram0} MB → peak ${peak} MB during indexing`);
  note("CPU during indexing", `${cpuPct.toFixed(1)} % of all ${CORES} logical processors`);
  note("index size", `${((ovB.indexBytes ?? 0) / 1048576).toFixed(1)} MB for ${((ovB.textBytes ?? 0) / 1048576).toFixed(1)} MB text`);
  const lat = [];
  for (let i = 0; i < 30; i++) { const r = await search(page, `zzbig${i % 50}x çalışma`); lat.push(r.tookMs ?? 0); }
  lat.sort((a, b) => a - b);
  check("search p95 under 50 ms (engine time)", lat[Math.floor(lat.length * 0.95)] < 50, `p50 ${lat[15].toFixed(1)} ms · p95 ${lat[Math.floor(lat.length * 0.95)].toFixed(1)} ms`);
  const tg = Date.now(); const g = await invoke(page, "knowledge_get_graph", { projectId: null, maxNodes: 600 }); const gMs = Date.now() - tg;
  check("graph capped at 600 nodes", g.nodes.length <= 600 && g.truncated === true, `${g.nodes.length} nodes / ${g.edges.length} edges · ${gMs} ms IPC`);
  const tl = Date.now(); await go(page, "#/knowledge/graph"); await until(page, `document.querySelectorAll(".kl-graph .kn-node").length > 100`, 15000); const layoutMs = Date.now() - tl;
  note("graph screen (600 nodes) until drawn", `${layoutMs} ms`);
  writeFileSync(join(OUT, "graph.png"), await page.screenshot());
  group = "clear";
  const cleared = await invoke(page, "knowledge_clear_index");
  const ovC = await invoke(page, "knowledge_get_overview");
  check("clear index: documents gone, grants and notes kept", cleared >= BIGN && ovC.indexed === 0 && ovC.sources.length === 3 && ovC.notes === 1, `${cleared} rows · notes ${ovC.notes}`);
  await quit();
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  await quit().catch(() => {});
  group = "isolation";
  check("fixtures unchanged — S modified or deleted no document", SNAP0.PROJ === snapshot(PROJ) && SNAP0.FIX === snapshot(FIX) && SNAP0.SOLO === snapshot(SOLO) && SNAP0.OUTSIDE === snapshot(OUTSIDE));
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  for (const d of [PROJ, FIX, SOLO, OUTSIDE, BIG]) try { rmSync(d, { recursive: true, force: true }); } catch { /* */ }
  cleanupTestData();
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-knowledge.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-knowledge: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
