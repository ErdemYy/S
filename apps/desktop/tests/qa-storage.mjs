// Phase 06 — Storage Intelligence QA on the REAL release S.exe (Windows, WebView2). Synthetic fixture trees in
// throw-away %TEMP%\s-test-* folders; S runs against an isolated s-test-* data directory (never the user's DB, whose
// folder is fingerprinted before and after). The folder dialog is answered by the test-only S_TEST_PICK_FOLDER switch.
// Nothing is deleted by S: cleanup is a verified dry run, and the fixture's content fingerprint must not change.
import { mkdirSync, writeFileSync, readdirSync, rmSync, symlinkSync, linkSync, mkdtempSync, lstatSync, utimesSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DB, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

// the shared harness (native.mjs) stops every suite when another S instance is running
const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase06"); mkdirSync(OUT, { recursive: true });
const PORT = 9246;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 60) : (e.code || "REJECTED"))`, true);
const until = async (p, expr, ms = 12000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${JSON.stringify(h)}`);
const MARK = "pwnst";

// ── fixture: a small, fully known tree (never the user's files) ──
const FIX = mkdtempSync(join(tmpdir(), "s-test-stfix-"));
const OUTSIDE = mkdtempSync(join(tmpdir(), "s-test-stout-"));
const put = (rel, bytes = 0, fill = 0x61) => { const p = join(FIX, rel); mkdirSync(join(p, ".."), { recursive: true }); writeFileSync(p, Buffer.alloc(bytes, fill)); return p; };
put("web/package.json", 120); put("web/src/index.ts", 4000); put("web/node_modules/lib/index.js", 300_000); put("web/node_modules/lib/package.json", 200);
put("web/dist/app.js", 150_000);
put("tool/Cargo.toml", 80); put("tool/src/main.rs", 2000); put("tool/target/CACHEDIR.TAG", 177); put("tool/target/debug/tool.exe", 1_200_000);
put("game/Assets/Player.cs", 3000); put("game/ProjectSettings/ProjectVersion.txt", 40); put("game/Library/ArtifactDB", 900_000);
put("media/clip.mp4", 4_000_000); put("media/Türkçe ğüşİ notlar.txt", 1234);
// hostile names (allowed by NTFS): must stay text everywhere
put(`media/x' id='${MARK}a' onmouseover='window.${MARK}=1.txt`, 10);
put(`media/{{constructor.constructor('window.${MARK}=1')()}}.txt`, 10);
put(`media/&lt;img src=x id=${MARK}b onerror=window.${MARK}=1&gt;.txt`, 10);
const hlA = put("links/data.bin", 500_000); let hardlink = false; try { linkSync(hlA, join(FIX, "links", "data-link.bin")); hardlink = true; } catch { /* */ }
writeFileSync(join(OUTSIDE, "outside-secret.bin"), Buffer.alloc(2_000_000, 1));
let junction = false; try { symlinkSync(OUTSIDE, join(FIX, "escape-link"), "junction"); junction = true; } catch { /* */ }
// make the artefacts old enough not to be "recently changed"
const old = new Date(Date.now() - 10 * 864e5);
for (const d of ["web/node_modules", "web/node_modules/lib", "tool/target", "tool/target/debug", "game/Library"]) utimesSync(join(FIX, d), old, old);

/** expected logical size and file count, symlinks/junctions not followed */
function expected(dir) { let bytes = 0, files = 0; const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); const s = lstatSync(p); if (s.isSymbolicLink()) continue; if (s.isDirectory()) walk(p); else { bytes += s.size; files++; } } }; walk(dir); return { bytes, files }; }
function snapshot(dir) { const out = []; const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); const s = lstatSync(p); if (s.isSymbolicLink()) { out.push(`L ${p}`); continue; } if (s.isDirectory()) { out.push(`D ${p}`); walk(p); } else out.push(`F ${p} ${s.size} ${s.mtimeMs}`); } }; walk(dir); return createHash("sha256").update(out.sort().join("\n")).digest("hex"); }
const EXP = expected(FIX);
const FIX0 = snapshot(FIX); const OUT0 = snapshot(OUTSIDE);

// a larger synthetic tree for performance and cancel latency
const BIG = mkdtempSync(join(tmpdir(), "s-test-stbig-"));
for (let i = 0; i < 400; i++) { const d = join(BIG, `d${i % 20}`, `sub${i}`); mkdirSync(d, { recursive: true }); for (let j = 0; j < 60; j++) writeFileSync(join(d, `f${j}.dat`), Buffer.alloc(64 + j)); }
const BIGN = 400 * 60;

let cur = null;
async function start(pick) {
  const { pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: pick } });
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
const noInjected = (p) => p.eval(`!document.querySelector('[id^="${MARK}"]') && !window.${MARK}`);
const idle = (p, ms = 60000) => until(p, `window.__TAURI_INTERNALS__.invoke("storage_get_status").then((s) => s.phase === "idle")`, ms);

freshTestData();
try {
  let { pid, page } = await start(FIX);
  // ═════ first use: nothing scanned, nothing invented ═════
  group = "first-use";
  await go(page, "#/storage"); await until(page, "!!document.querySelector('.stor.sl')");
  check("live File Universe (not the demo tree) in the native app", await page.eval("!!document.querySelector('.stor.sl') && !document.querySelector('[data-demo-state]')"));
  const ov0 = await invoke(page, "storage_get_overview");
  check("no roots and no scan at start-up", ov0.roots.length === 0 && ov0.scan.phase === "idle");
  check("empty state offers 'add folder'; no fake tree", await page.eval("!!document.querySelector('.lstate--empty') && !document.querySelector('.tmap')"));
  check("cleanup capability is dry run (no permanent delete, Recycle Bin only)", ov0.cleanup.mode === "dryRun" && ov0.cleanup.permanentDelete === false && ov0.cleanup.recycleBinOnly === true);
  check("volumes come from the OS (no invented values)", ov0.volumes.every((v) => v.total == null || v.total > 0), ov0.volumes.map((v) => `${v.root}:${v.kind}`).join(" "));

  // ═════ IPC negatives ═════
  group = "ipc";
  check("storage_get_view: scan id 0 rejected", (await invokeErr(page, "storage_get_view", { scanId: 0, node: 0, depth: 1 })) === "INVALID_INPUT");
  check("storage_get_view: depth 9 rejected", (await invokeErr(page, "storage_get_view", { scanId: 1, node: 0, depth: 9 })) === "INVALID_INPUT");
  check("storage_get_view: unknown scan → not loaded", ["UNAVAILABLE", "NOT_FOUND"].includes(await invokeErr(page, "storage_get_view", { scanId: 999, node: 0, depth: 1 })));
  check("storage_add_volume: a folder path is not a volume", (await invokeErr(page, "storage_add_volume", { volume: "C:\\Windows" })) === "INVALID_INPUT");
  check("storage_add_volume: UNC share rejected", (await invokeErr(page, "storage_add_volume", { volume: "\\\\server\\share" })) === "INVALID_INPUT");
  check("storage_add_project: malformed id rejected", (await invokeErr(page, "storage_add_project", { projectId: "../../Windows" })) === "INVALID_INPUT");
  check("storage_add_project: unknown project → NOT_FOUND", (await invokeErr(page, "storage_add_project", { projectId: "p0123456789abcdef" })) === "NOT_FOUND");
  const q = { node: 0, search: null, ext: null, minSize: null, olderThanDays: null, folders: false, sort: "size", offset: 0, limit: 10 };
  check("storage_list_files: smuggled path field rejected", (await invokeErr(page, "storage_list_files", { scanId: 1, query: { ...q, path: "C:\\Windows" } })).startsWith("REJECTED"));
  check("storage_list_files: page size 500 rejected", (await invokeErr(page, "storage_list_files", { scanId: 1, query: { ...q, limit: 500 } })) === "INVALID_INPUT");
  check("storage_list_files: extension with a dot/path rejected", (await invokeErr(page, "storage_list_files", { scanId: 1, query: { ...q, ext: "../x" } })) === "INVALID_INPUT");
  check("storage_plan_cleanup: empty selection rejected", (await invokeErr(page, "storage_plan_cleanup", { scanId: 1, nodes: [] })) === "INVALID_INPUT");
  check("storage_execute_cleanup: malformed token rejected", (await invokeErr(page, "storage_execute_cleanup", { token: "../../x" })) === "CONFIRMATION_INVALID");
  check("storage_execute_cleanup: well-formed unknown token rejected", (await invokeErr(page, "storage_execute_cleanup", { token: "0123456789abcdef0123456789abcdef" })) === "CONFIRMATION_INVALID");
  check("storage_remove_root / compare: id 0 rejected", (await invokeErr(page, "storage_remove_root", { id: 0 })) === "INVALID_INPUT" && (await invokeErr(page, "storage_compare", { rootId: 0 })) === "INVALID_INPUT");
  check("storage_reveal: unknown scan refused", (await invokeErr(page, "storage_reveal", { scanId: 999, node: 0 })) !== "ACCEPTED");
  check("storage_start_scan: unknown root → NOT_FOUND", (await invokeErr(page, "storage_start_scan", { rootId: 4242 })) === "NOT_FOUND");
  check("storage_volume_history: path instead of volume rejected", (await invokeErr(page, "storage_volume_history", { volume: "C:\\Users" })) === "INVALID_INPUT");

  // ═════ scope first, then a user-started scan ═════
  group = "scan";
  await page.eval(`[...document.querySelectorAll('.sl-actions button')].find((b) => /Klasör ekle|Add folder/.test(b.textContent)).click()`);
  check("picked folder shows the scope dialog before anything is scanned", await until(page, "!!document.querySelector('#sls-t')", 8000) && (await invoke(page, "storage_get_status")).phase === "idle" && (await invoke(page, "storage_get_overview")).roots[0]?.last == null);
  check("scope dialog states metadata-only, links not followed, no admin", await page.eval("(() => { const t = document.querySelector('.dlg').innerText; return /içerik|contents/.test(t) && /junction/.test(t) && /Yönetici|administrator/.test(t); })()"));
  const t0 = Date.now();
  await page.eval(`[...document.querySelectorAll('.dlg .btn--primary')].pop().click()`);
  await idle(page); await until(page, `window.__TAURI_INTERNALS__.invoke("storage_get_overview").then((o) => o.roots[0]?.last?.explorable)`, 20000);
  note("fixture scan (wall, incl. UI)", `${Date.now() - t0} ms`);
  const ov = await invoke(page, "storage_get_overview"); const root = ov.roots[0]; const last = root.last;
  check("logical total equals the fixture (junction target excluded)", last.sizes.logical === EXP.bytes && last.counts.files === EXP.files, `${last.sizes.logical} vs ${EXP.bytes} · ${last.counts.files} vs ${EXP.files} files`);
  check("junction counted as a link, never followed", junction ? last.counts.reparse >= 1 : true, junction ? `${last.counts.reparse}` : "junction not created");
  check("allocated size measured from the directory index", last.measure.allocated === "dirIndex" && last.sizes.allocated > 0, `${last.sizes.allocated}`);
  check("hard link counted once for allocated space", hardlink ? last.counts.hardlinks >= 1 && last.measure.hardlinks === "withinScan" : true, `${last.counts.hardlinks} · ${last.measure.hardlinks}`);
  check("scan state complete", last.state === "available", last.state);

  // ═════ explorer views ═════
  group = "explorer";
  const v = await invoke(page, "storage_get_view", { scanId: last.scanId, node: 0, depth: 3 });
  const sum = (n) => n.children.reduce((a, c) => a + (c.sizes.logical ?? 0), 0);
  const consistent = (n) => !n.children.length || (sum(n) === n.sizes.logical && n.children.every(consistent));
  check("every folder's children add up to the folder (treemap = sunburst totals)", consistent(v.node));
  await go(page, "#/storage/map"); await until(page, "document.querySelectorAll('.tmap .tm-node').length > 2");
  check("treemap drawn from real nodes", await page.eval("document.querySelectorAll('.tmap .tm-node').length"), await page.eval("document.querySelectorAll('.tmap .tm-node').length"));
  const firstBtn = await page.eval("(() => { const b = document.querySelector('.tmap .tm-node[role=button]'); if (!b) return null; b.focus(); b.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); return b.dataset.node; })()");
  check("keyboard: Enter on a folder tile zooms in", firstBtn != null && await until(page, `location.hash === "#/storage/map/${firstBtn}" && !!document.querySelector('.crumbs [aria-current=location]')`, 6000), `node ${firstBtn}`);
  await until(page, "document.querySelectorAll('.crumbs li').length >= 2", 6000);
  await page.eval("document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Backspace', bubbles: true }))");
  check("keyboard: Backspace goes up one level", await until(page, `location.hash === "#/storage/map"`, 4000));
  await go(page, "#/storage/rings"); check("sunburst drawn", await until(page, "document.querySelectorAll('.sun .sb-arc').length > 2"));
  await go(page, "#/storage/tree"); check("folder tree drawn", await until(page, "document.querySelectorAll('.ftree .ftree__row').length > 2"));
  const tr = await invoke(page, "storage_list_files", { scanId: last.scanId, query: { ...q, search: "türkçe", limit: 20 } });
  check("search is case-insensitive and keeps Turkish names intact", tr.rows.some((r) => r.name === "Türkçe ğüşİ notlar.txt"), tr.rows.map((r) => r.name).join(","));
  const p1 = await invoke(page, "storage_list_files", { scanId: last.scanId, query: { ...q, limit: 3 } });
  const p2 = await invoke(page, "storage_list_files", { scanId: last.scanId, query: { ...q, limit: 3, offset: 3 } });
  check("paging: sorted by size, pages do not overlap", p1.rows[0].name === "clip.mp4" && p1.rows.every((r) => !p2.rows.some((x) => x.id === r.id)) && p1.total === p2.total, `${p1.total} rows`);
  const mp4 = await invoke(page, "storage_list_files", { scanId: last.scanId, query: { ...q, ext: "mp4" } });
  check("extension filter", mp4.rows.length === 1 && mp4.rows[0].ext === "mp4");
  await go(page, "#/storage/files"); check("file list rendered", await until(page, "document.querySelectorAll('.dtable tbody tr').length > 3"));
  check("reveal (test mode: validated, Explorer not opened)", (await invoke(page, "storage_reveal", { scanId: last.scanId, node: p1.rows[0].id })) === null);
  check("hostile file names stay text on map, rings, tree and file list", await noInjected(page) && await page.eval(`document.body.innerText.includes("id='${MARK}a'")`));
  writeFileSync(join(OUT, "storage-files.png"), await page.screenshot());

  // ═════ developer intelligence ═════
  group = "classify";
  const c = await invoke(page, "storage_list_candidates", { scanId: last.scanId });
  const art = (k) => c.find((x) => x.artifact === k);
  check("node_modules recognised (package.json evidence), caution", art("nodeModules")?.risk === "caution", JSON.stringify(art("nodeModules")?.reasons));
  check("Rust target recognised (Cargo.toml + CACHEDIR.TAG)", !!art("rustTarget"));
  check("Unity Library recognised (Assets + ProjectSettings)", !!art("unityLibrary"));
  check("dist is high risk (may be a deliverable)", art("nodeDist")?.risk === "high");
  check("source folders and media are never candidates", !c.some((x) => /(^|\\)(src|Assets|ProjectSettings|media)$/.test(x.relPath)));
  check("every candidate carries a reason", c.every((x) => x.reasons.length > 0 && x.reasons.every((r) => /^st\.(r|rb|why)\./.test(r))));
  await go(page, "#/storage/clean"); await until(page, "document.querySelectorAll('.clean__item').length > 0");
  check("cleanup view states preview mode; high-risk items cannot be selected", await page.eval("!!document.querySelector('.sl-mode') && [...document.querySelectorAll('.clean__item')].some((li) => li.querySelector('input').disabled)"));

  // ═════ cleanup: plan → token → dry run; nothing changes on disk ═════
  group = "cleanup";
  const nm = art("nodeModules"), tg = art("rustTarget");
  const plan = await invoke(page, "storage_plan_cleanup", { scanId: last.scanId, nodes: [nm.id, tg.id] });
  check("plan verified both items and issued a single-use token", plan.token && plan.items.filter((i) => i.status === "ok").length === 2 && plan.mode === "dryRun", plan.items.map((i) => i.status).join(","));
  check("plan notes: dry run + Recycle Bin space note", plan.notes.includes("st.note.dryRun") && plan.notes.includes("st.note.recycleSpace"));
  const res = await invoke(page, "storage_execute_cleanup", { token: plan.token });
  check("execute: dry run — verified, nothing moved", res.mode === "dryRun" && res.moved === 0 && res.verified === 2, JSON.stringify({ v: res.verified, m: res.moved }));
  check("token cannot be reused", (await invokeErr(page, "storage_execute_cleanup", { token: plan.token })) === "CONFIRMATION_INVALID");
  const high = await invoke(page, "storage_plan_cleanup", { scanId: last.scanId, nodes: [art("nodeDist").id] });
  check("high-risk item is refused by the backend, no token", !high.token && high.items[0].status === "highRisk");
  const notCand = await invoke(page, "storage_plan_cleanup", { scanId: last.scanId, nodes: [0] });
  check("the root / a non-candidate folder is refused, no token", !notCand.token && notCand.items[0].status !== "ok", notCand.items[0].status);
  check("fixture unchanged after plan + execute (content fingerprint)", snapshot(FIX) === FIX0);
  writeFileSync(join(FIX, "web", "node_modules", "lib", "late.js"), "x");
  const ch = await invoke(page, "storage_plan_cleanup", { scanId: last.scanId, nodes: [nm.id] });
  check("item changed after the scan is detected; no token", !ch.token && ch.items[0].status === "changed", ch.items[0].status);
  rmSync(join(FIX, "web", "node_modules", "lib", "late.js"));
  utimesSync(join(FIX, "web", "node_modules", "lib"), old, old);

  // ═════ history, comparison, persistence content ═════
  group = "history";
  await invoke(page, "storage_start_scan", { rootId: root.id }); await idle(page);
  await until(page, `window.__TAURI_INTERNALS__.invoke("storage_get_history", { rootId: ${root.id} }).then((h) => h.length >= 2)`, 10000);
  const hist = await invoke(page, "storage_get_history", { rootId: root.id });
  check("second scan recorded in history", hist.length >= 2, `${hist.length}`);
  const cmp = await invoke(page, "storage_compare", { rootId: root.id });
  check("last two scans compared", cmp && cmp.before.scanId !== cmp.after.scanId);
  await go(page, "#/storage/history"); check("history view rendered", await until(page, "document.querySelectorAll('.sl-cmp .dtable tbody tr').length > 0"));
  const db = new DatabaseSync(TEST_DB, { readOnly: true });
  let audits = [], sums = [];
  try { audits = db.prepare("SELECT kind, subject, detail FROM audit_log WHERE kind LIKE 'storage.%'").all(); sums = db.prepare("SELECT summary FROM storage_scans").all().map((r) => r.summary); } finally { db.close(); }
  const tmpName = FIX.split(/[\\/]/).pop();
  check("audit log records storage actions without paths", audits.length >= 3 && audits.every((a) => !JSON.stringify(a).includes(tmpName) && !/[A-Z]:\\/.test(JSON.stringify(a))), `${audits.length} entries`);
  check("stored summaries hold no absolute paths and no per-file index", sums.every((s) => !/[A-Za-z]:\\\\/.test(s) && !s.includes("clip.mp4")), `${sums.length} summaries · ${Math.max(...sums.map((s) => s.length))} B max`);
  const cleared = await invoke(page, "storage_clear_history");
  check("clear history removes S's summaries (root kept, files untouched)", cleared >= 2 && (await invoke(page, "storage_get_history", { rootId: null })).length === 0 && (await invoke(page, "storage_get_overview")).roots.length === 1);

  // ═════ performance and cancel on a larger synthetic tree ═════
  group = "perf";
  const removed = await invoke(page, "storage_remove_root", { id: root.id });
  check("removing a root deletes S's records only", (await invoke(page, "storage_get_overview")).roots.length === 0, `${removed}`);
  check("fixture and outside folder unchanged by scans, plans and removal", snapshot(FIX) === FIX0 && snapshot(OUTSIDE) === OUT0);
  await quit();
  ({ pid, page } = await start(BIG));
  await go(page, "#/storage"); await until(page, "!!document.querySelector('.stor.sl')");
  const big = await invoke(page, "storage_pick_root");
  const s0 = Date.now(); await invoke(page, "storage_start_scan", { rootId: big.id });
  let peak = 0; const tick = setInterval(() => { try { peak = Math.max(peak, mbTree(pid)); } catch { /* */ } }, 400);
  await idle(page, 120000); clearInterval(tick);
  const bigLast = (await invoke(page, "storage_get_overview")).roots[0].last;
  note(`scan of ${BIGN.toLocaleString()} files / ${(400 + 20).toLocaleString()} folders`, `${Date.now() - s0} ms wall · ${bigLast.counts.files} files · peak private WS ${peak} MB (tree)`);
  check("large synthetic tree complete and exact", bigLast.state === "available" && bigLast.counts.files === BIGN);
  await invoke(page, "storage_start_scan", { rootId: big.id }); await sleep(60);
  const k0 = Date.now(); await invoke(page, "storage_cancel"); await idle(page, 10000); const cancelMs = Date.now() - k0;
  check("cancel stops the scan quickly", cancelMs < 1000, `${cancelMs} ms`);
  await go(page, "#/storage/map"); await until(page, "document.querySelectorAll('.tmap .tm-node').length > 0", 8000); await sleep(3000);
  const c0 = cpuTree(pid), w0 = Date.now(); await sleep(10000); const c1 = cpuTree(pid);
  const cpu = ((c1 - c0) / 1e7) / ((Date.now() - w0) / 1000) / CORES * 100;
  note("Storage screen idle (10 s)", `CPU ${cpu.toFixed(2)} % (tree, all cores) · private WS ${mbTree(pid)} MB (tree)`);
  check("Storage screen idle CPU below 1 %", cpu < 1, `${cpu.toFixed(2)} %`);
  writeFileSync(join(OUT, "storage-map.png"), await page.screenshot());
  const left = await quit();
  check("quit ends every S process", left.length === 0, `${left.length} left`);
} catch (e) {
  check("run completed without exception", false, String(e?.stack ?? e).slice(0, 400));
  await quit().catch(() => {});
}
group = "isolation";
check("user's production S folder unchanged (SHA-256 of every file)", JSON.stringify(PROD0) === JSON.stringify(productionFingerprint()), Object.keys(PROD0).join(","));
cleanupTestData();
try { rmSync(join(FIX, "escape-link")); } catch { /* */ }
for (const d of [FIX, OUTSIDE, BIG]) rmSync(d, { recursive: true, force: true });
writeFileSync(join(OUT, "qa-storage.json"), JSON.stringify(R, null, 2));
const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
console.log(`QA-storage: ${pass}/${pass + fail} passed · ${R.filter((r) => r.ok === null).length} info`);
process.exit(fail ? 1 : 0);
