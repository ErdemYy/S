// Phase 21 — S Backup & module foundation QA on the REAL release S.exe. Isolated s-test-* data directory, synthetic
// notes / memories only, backups go to a synthetic %TEMP%\s-test-backup-* folder. The user's S database, backups,
// Recycle Bin and Credential Manager entries are never used; the production data folder is fingerprinted before / after.
// Restores run only against the isolated database. usage: node apps/desktop/tests/qa-backup.mjs
import { createHash, randomBytes } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { basename, join } from "node:path";
import { deflateRawSync, inflateRawSync } from "node:zlib";
import { launch, adoptRestarted, waitTitle, attach, tree, alive, sleep, ps, mb, ROOT, TEST_DATA, TEST_DB, freshTestData, productionFingerprint, cleanupTestData, tmpCopyDir, rmDir } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase21"); mkdirSync(OUT, { recursive: true });
const PORT = 9291;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info !== "" ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).catch((e) => { throw new Error(${lit(cmd)} + ": " + (e?.messageKey ?? e)); })`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 80) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const until = async (fn, ms = 15000, step = 80) => { const t = Date.now(); while (Date.now() - t < ms) { try { const v = await fn(); if (v) return v; } catch { /* busy */ } await sleep(step); } return false; };
const go = async (h) => { await page.eval(`location.hash = ${lit(h)}`); await sleep(350); };
const q = (sel) => page.eval(`document.querySelector(${lit(sel)})?.textContent ?? null`);
const click = (sel) => page.eval(`(() => { const e = document.querySelector(${lit(sel)}); if (!e || e.disabled) return false; e.focus(); e.click(); return true; })()`);
const sql = (f, write = false) => { const db = new DatabaseSync(TEST_DB, { readOnly: !write }); try { return f(db); } finally { db.close(); } };
const count = (t) => sql((d) => d.prepare(`SELECT count(*) n FROM ${t}`).get().n);
const sha = (b) => createHash("sha256").update(b).digest();
const CONTENT = "zzbkp-not-icerigi-4471", MEMO = "zzbkp-hafiza-kaydi-9915", SECRET = "zzbkp-gizli-jeton-0042", PW = "uzun-ve-deneme-parolasi";

const DIR = tmpCopyDir("s-test-backup-"); const IMP = tmpCopyDir("s-test-import-"); const PICK = join(IMP, "secilen.sbackup");
const files = () => readdirSync(DIR).filter((f) => f.endsWith(".sbackup"));
const state = () => JSON.parse(readFileSync(join(TEST_DATA, "backup", "state.json"), "utf8"));
const staging = () => { const d = join(TEST_DATA, "backup", "staging"); return existsSync(d) ? readdirSync(d) : []; };

freshTestData();
let pid = 0, page = null;
async function start(env = {}) {
  ({ pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: DIR, S_TEST_PICK_DOC: PICK, ...env } }));
  await waitTitle(pid, "S · ", 25000); page = await attach(PORT, 20000);
  await until(() => page.eval("!!document.querySelector('#view > *')"));
}
async function ended(pids) { let left = pids; for (let i = 0; i < 80 && left.length; i++) { await sleep(150); left = alive(pids); } return left; }
async function quit() {
  if (!pid) return; const pids = tree(pid).map((x) => x.pid);
  page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  await ended(pids); try { page.close(); } catch { /* */ } pid = 0; page = null;
}
/** only the test instance started above */
async function kill() { const pids = tree(pid).map((x) => x.pid); ps(`Stop-Process -Id ${pid} -Force -ErrorAction SilentlyContinue; exit 0`); try { page.close(); } catch { /* */ } await ended(pids); pid = 0; page = null; }
/** S restarts itself: follow the new process */
async function restarted(act) {
  const old = pid, pids = tree(pid).map((x) => x.pid); await act(); try { page.close(); } catch { /* */ }
  pid = await until(() => adoptRestarted(old), 30000, 250); if (!pid) throw new Error("S did not come back after the restart");
  await ended(pids); await waitTitle(pid, "S · ", 25000); page = await attach(PORT, 20000); await until(() => page.eval("!!document.querySelector('#view > *')"));
}
const status = () => invoke(page, "backup_get_status");
const list = () => invoke(page, "backup_list");
const hist = () => invoke(page, "backup_get_history");
const idle = (ms = 120000) => until(async () => !(await status()).op, ms);
const ALL = ["settings", "appearance", "dock", "island", "control", "projects", "workspaces", "automations", "focus", "timeline", "assistantPrefs", "chats", "aiTasks", "profile", "memory", "goals", "knowledgeSources", "notes", "research", "sessions"];
const req = (x = {}) => ({ categories: ALL, chats: null, notes: null, protection: "account", password: null, plainAck: false, ...x });
/** create and return [history row, new list item] */
async function make(x) { const before = new Set((await list()).map((i) => i.id)); await invoke(page, "backup_create", { request: req(x) }); await idle(); return [(await hist())[0], (await list()).find((i) => !before.has(i.id))]; }
const verify = async (id, password = null) => { await invoke(page, "backup_verify", { id, password }); await idle(); return [(await hist())[0], (await list()).find((i) => i.id === id)]; };
const prepare = async (id, password = null) => { await invoke(page, "backup_prepare_restore", { id, password }); await idle(); return [(await status()).plan, (await hist())[0]]; };

// ── plain archive helpers (format 1, docs/BACKUP_ARCHITECTURE.md) ──
function open(file) {
  const b = readFileSync(file); const hn = b.readUInt32LE(8); const header = JSON.parse(b.subarray(12, 12 + hn).toString());
  const body = b.subarray(12 + hn, b.length - 32); if (header.protection.kind !== "none" && header.protection.mode !== "none" && JSON.stringify(header.protection).length > 40) return { header, body };
  const mn = body.readUInt32LE(0); return { header, body, manifest: JSON.parse(body.subarray(4, 4 + mn).toString()), packed: body.subarray(4 + mn) };
}
function craft(a, { header = {}, manifest = {}, packed = a.packed, rawManifest = null } = {}) {
  const id = randomBytes(a.header.id.length / 2).toString("hex"); const h = Buffer.from(JSON.stringify({ ...a.header, id, ...header }));
  const m = rawManifest ?? Buffer.from(JSON.stringify({ ...a.manifest, id, ...manifest }));
  const u = (n) => { const x = Buffer.alloc(4); x.writeUInt32LE(n); return x; };
  const all = Buffer.concat([Buffer.from("SBACKUP1"), u(h.length), h, u(m.length), m, packed]); return Buffer.concat([all, sha(all)]);
}

try {
  await start();

  group = "defaults";
  let s = await status();
  check("fresh start: no folder, schedule off, nothing running, no backup claimed", s.target === null && !s.settings.schedule.enabled && s.nextDue === null && !s.op && s.lastBackupAt === null && s.backups === 0);
  check("without a folder nothing can be created", (await invokeErr(page, "backup_create", { request: req() })).endsWith("noTarget"));
  check("scheduling without a folder refused", (await invokeErr(page, "backup_set_settings", { settings: { ...s.settings, schedule: { ...s.settings.schedule, enabled: true } } })).startsWith("REJECTED"));
  await until(async () => (await q("[data-backup]")) !== null);
  check("Home says there is no backup yet", /Henüz yedek yok|No backup yet/.test(await q("[data-backup]") ?? ""), await q("[data-backup]"));

  // synthetic data
  const n1 = await invoke(page, "knowledge_create_note", { input: { title: "zz Birinci not", body: CONTENT, favorite: true, tags: [] } });
  await invoke(page, "knowledge_create_note", { input: { title: "zz İkinci not", body: "ikinci", favorite: false, tags: [] } });
  const noteId = sql((d) => d.prepare("SELECT id FROM knowledge_notes WHERE title = 'zz Birinci not'").get().id); void n1;
  const mem = await invokeErr(page, "intel_create_memory", { input: { category: "fact", content: MEMO, projectId: null, sourceRef: null, pinned: false, assistantUse: true, retention: "keep" }, sensitiveAck: false });
  note("synthetic memory", mem);
  await quit();
  sql((d) => d.prepare("INSERT OR REPLACE INTO app_meta(key, value, updated_at) VALUES ('zz.session_token', ?, 1)").run(SECRET), true);
  await start();

  group = "create through the screen";
  await go("#/backup/create"); await until(() => page.eval("document.querySelectorAll('.bkp-cats input').length === 20"));
  // Phase 25 added "research" (18 → 19), Phase 26 "sessions" (19 → 20)
  check("20 categories, all preselected, create disabled without a folder", await page.eval("document.querySelectorAll('.bkp-cats input:checked').length === 20 && document.querySelector('[data-a=create]').disabled"));
  await click("[data-a=target]"); await until(() => page.eval("!document.querySelector('[data-a=create]').disabled"));
  check("folder chosen in the native dialog (test answer), create enabled", (await status()).target?.toLowerCase().endsWith(basename(DIR).toLowerCase()));
  await page.eval("document.querySelector('[data-f=prot-password]').click()"); await sleep(150);
  await page.eval(`(() => { document.querySelector('#bkp-pw1').value = 'kisa'; document.querySelector('#bkp-pw2').value = 'kisa'; })()`); await click("[data-a=create]"); await sleep(200);
  check("short password refused with a text", /10/.test(await q(".bkp-cr-err") ?? "") && files().length === 0, await q(".bkp-cr-err"));
  await page.eval(`(() => { document.querySelector('#bkp-pw1').value = ${lit(PW)}; document.querySelector('#bkp-pw2').value = ${lit(PW + "x")}; })()`); await click("[data-a=create]"); await sleep(200);
  check("different passwords refused", files().length === 0);
  await page.eval("document.querySelector('[data-f=prot-none]').click()"); await sleep(150);
  check("unprotected personal data needs its own acknowledgement", await page.eval("document.querySelector('[data-a=create]').disabled && !!document.querySelector('[data-ack]')"));
  await page.eval("document.querySelector('[data-f=prot-account]').click()"); await sleep(150); await click("[data-a=create]");
  await until(() => page.eval("!!document.querySelector('.bkp-done')"), 30000);
  check("result and location shown after the engine verified the file", (await q(".bkp-done"))?.includes(files()[0] ?? "?"), await q(".bkp-done"));
  let items = await list(); const acc = items[0];
  check("one verified, account-protected backup with all categories", items.length === 1 && acc.integrity === "verified" && acc.protection === "account" && acc.categories.length === 20 && acc.own, JSON.stringify({ i: acc.integrity, p: acc.protection }));
  const raw = readFileSync(join(DIR, files()[0]));
  check("encrypted archive: no content, category, title or path readable", [CONTENT, MEMO, SECRET, "Birinci", "categories", "s-test", "data.db", "appVersion"].every((x) => !raw.includes(x)));

  group = "scope and secrets";
  const [, pl] = await make({ protection: "none", plainAck: true });
  const plain = open(pl.path); const data = inflateRawSync(plain.packed); const tmpDb = join(IMP, "data.db"); writeFileSync(tmpDb, data);
  const ex = new DatabaseSync(tmpDb, { readOnly: true }); const tabs = ex.prepare("SELECT name FROM sqlite_master WHERE type='table'").all().map((x) => x.name);
  check("manifest: format, id, app, schema, time, categories, size, hash", plain.manifest.format === 1 && plain.manifest.id === pl.id && plain.manifest.schemaVersion === 14 && !!plain.manifest.appVersion && plain.manifest.entries.length === 1 && plain.manifest.entries[0].size === data.length && plain.manifest.entries[0].sha256 === sha(data).toString("hex"));
  check("chosen data is in the copy; the copy passes SQLite's integrity check", data.includes(CONTENT) && ex.prepare("PRAGMA integrity_check").get().integrity_check === "ok");
  // the copy has S's full (empty) schema: what counts is which tables hold rows
  const filled = tabs.filter((t) => ex.prepare(`SELECT count(*) n FROM "${t}"`).get().n > 0); const meta = ex.prepare("SELECT key FROM app_meta").all().map((x) => x.key);
  ex.close(); rmSync(tmpDb);
  check("no session token; remote, voice, audit, provider, window and cache tables hold no row", !data.includes(SECRET) && !filled.some((t) => /remote|voice|audit|credential|secret|token|ai_provider|ai_sessions|ai_events|window_state|metric|storage_scan/i.test(t)), `filled: ${filled.join(", ")} · meta: ${meta.join(", ")}`);
  check("unprotected without acknowledgement refused", (await invokeErr(page, "backup_create", { request: req({ protection: "none" }) })).endsWith("plainAck"));
  const [, one] = await make({ categories: ["notes"], notes: [noteId], protection: "none", plainAck: true });
  const oneData = inflateRawSync(open(one.path).packed);
  check("only the chosen note is in a hand-picked backup", one.partial && oneData.includes(CONTENT) && !oneData.includes("İkinci not") && !oneData.includes(MEMO));
  for (const [n, r] of [["unknown category", { categories: ["zz"] }], ["duplicate category", { categories: ["notes", "notes"] }], ["no category", { categories: [] }], ["path in the request", { path: "C:\\x" }]]) check(`refused: ${n}`, (await invokeErr(page, "backup_create", { request: { ...req(), ...r } })).startsWith("REJECTED"));

  group = "password, integrity";
  const [, pw] = await make({ protection: "password", password: PW });
  check("password archive verified; the password is not in S's files", pw.integrity === "verified" && !readFileSync(join(TEST_DATA, "backup", "state.json")).includes(PW) && !readFileSync(TEST_DB).includes(PW));
  check("wrong password: clear reason, not 'damaged'", (await verify(pw.id, PW + "!"))[0].reason === "bkp.err.wrongPassword" && (await list()).find((i) => i.id === pw.id).integrity !== "damaged");
  check("right password verifies", (await verify(pw.id, PW))[1].integrity === "verified");
  check("restore without the password refused", (await prepare(pw.id))[1].reason === "bkp.err.needPassword");
  const good = readFileSync(pw.path); const broken = Buffer.from(good); broken[broken.length >> 1] ^= 1; writeFileSync(pw.path, broken);
  const bad = await verify(pw.id, PW);
  check("one flipped bit is found", bad[0].state === "failed" && bad[1].integrity === "damaged", bad[0].reason);
  check("a damaged backup cannot be prepared", (await prepare(pw.id, PW))[0] === null);
  // tampering with a corrected checksum is still found by the encryption
  const t = Buffer.from(broken); sha(t.subarray(0, t.length - 32)).copy(t, t.length - 32); writeFileSync(pw.path, t);
  check("tampered content with a recomputed checksum is found", (await verify(pw.id, PW))[0].state === "failed");
  writeFileSync(pw.path, good); check("original bytes verify again", (await verify(pw.id, PW))[1].integrity === "verified");

  group = "hostile archives";
  const tryFile = async (buf) => { writeFileSync(PICK, buf); const a = await invokeErr(page, "backup_add_file"); if (a !== "ACCEPTED") return a.split(".").pop(); const id = await invoke(page, "backup_add_file"); const [p, h] = await prepare(id); const tok = await invoke(page, "backup_plan_remove", { id }); await invoke(page, "backup_execute_remove", { token: tok.token }); return p ? "PREPARED" : h.reason.split(".").pop(); };
  const E = plain.manifest.entries[0];
  const before = readdirSync(TEST_DATA).sort().join();
  for (const [n, want, buf] of [
    ["not a backup", "notABackup", Buffer.from("PK\u0003\u0004 something else entirely, long enough")],
    ["future format", "newerFormat", craft(plain, { header: { format: 2 } })],
    ["truncated file", "damaged", craft(plain).subarray(0, 4000)],
    ["path traversal name", "unsafe", craft(plain, { manifest: { entries: [{ ...E, name: "..\\..\\evil.db" }] } })],
    ["absolute path name", "unsafe", craft(plain, { manifest: { entries: [{ ...E, name: "C:\\Windows\\evil.db" }] } })],
    ["duplicate entries", "unsafe", craft(plain, { manifest: { entries: [E, E] } })],
    ["declared size beyond the limit", "unsafe", craft(plain, { manifest: { entries: [{ ...E, size: 2 ** 42 }] } })],
    ["bomb ratio", "unsafe", craft(plain, { manifest: { entries: [{ ...E, size: 3 * 2 ** 30 }] }, packed: deflateRawSync(Buffer.alloc(1 << 20)) })],
    ["more data than declared", "unsafe|damaged", craft(plain, { packed: deflateRawSync(Buffer.alloc(data.length + 5_000_000)) })],
    ["malformed manifest", "damaged|unsafe", craft(plain, { rawManifest: Buffer.from("{\"format\":1,") })],
    ["unknown manifest field", "damaged|unsafe", craft(plain, { manifest: { run: "evil.exe" } })],
    ["newer schema", "newerSchema|damaged", craft(plain, { manifest: { schemaVersion: 99 } })],
    ["not a database inside", "damaged", (() => { const j = randomBytes(9000); return craft(plain, { manifest: { entries: [{ ...E, size: j.length, sha256: sha(j).toString("hex") }] }, packed: deflateRawSync(j) }); })()],
  ]) { const g = await tryFile(buf); check(`refused: ${n}`, want.split("|").includes(g), g); }
  check("nothing written outside S's staging; staging empty", readdirSync(TEST_DATA).sort().join() === before && staging().length === 0 && readdirSync(IMP).join() === basename(PICK));
  check("the file added by the user is still there after 'remove'", existsSync(PICK));

  group = "disk full, cancel";
  writeFileSync(join(DIR, ".s-test-full"), ""); const f0 = files().length;
  await invoke(page, "backup_create", { request: req() }); await idle();
  check("not enough space: failed, nothing left in the folder or staging", (await hist())[0].reason === "bkp.err.diskFull" && files().length === f0 && staging().length === 0 && !readdirSync(DIR).some((f) => f.endsWith(".partial")));
  rmSync(join(DIR, ".s-test-full"));
  await go("#/home"); await until(async () => /başarısız|failed/.test(await q("[data-backup]") ?? "")); check("Home shows the failure", /başarısız|failed/.test(await q("[data-backup]") ?? ""), await q("[data-backup]"));

  group = "restore";
  const n0 = count("knowledge_notes");
  await invoke(page, "knowledge_create_note", { input: { title: "zz Sonradan eklenen", body: "yeni", favorite: false, tags: [] } });
  await invoke(page, "modules_set_enabled", { id: "storage", enabled: true });
  let [plan] = await prepare(acc.id);
  check("preview: differences per category, nothing changed", plan?.diffs.length === 20 && plan.liveOk && count("knowledge_notes") === n0 + 1, JSON.stringify(plan?.diffs.find((d) => d.category === "notes")));
  check("wrong or invented token refused", (await invokeErr(page, "backup_execute_restore", { token: "0".repeat(plan.token.length), categories: ["notes"] })).startsWith("REJECTED"));
  check("restart without a confirmed restore refused", (await invokeErr(page, "backup_execute_restart", { retry: false })).startsWith("REJECTED"));
  await invoke(page, "backup_discard_restore"); check("discarded: plan and staging gone", (await status()).plan === null && staging().length === 0);
  // the Assistant opens the screen and does nothing
  const h0 = (await hist()).length;
  await invoke(page, "assistant_send", { input: { conversationId: null, text: "Yedeğimi geri yükle", lang: "tr", ephemeral: false, context: { projectId: null, documents: [], kinds: [] } } });
  await until(async () => (await invoke(page, "assistant_get_status")).running === 0); check("\"Yedeğimi geri yükle\" starts nothing", (await hist()).length === h0 && !(await status()).plan && !(await status()).pending);
  const conv = (await invoke(page, "assistant_list_conversations"))[0]; const reply = [...(await invoke(page, "assistant_get_conversation", { id: conv.id })).messages].reverse().find((m) => m.role === "assistant");
  check("the answer points to S Backup › Restore and holds no path", JSON.stringify(reply).includes("#/backup/restore") && !JSON.stringify(reply).includes("s-test"));
  // through the screen: change a setting, restore only the configuration + notes
  await sql((d) => d.prepare("DELETE FROM knowledge_notes WHERE title = 'zz Birinci not'").run(), true);
  await go("#/backup/restore"); await until(() => page.eval("!!document.querySelector('.bkp-choose')"));
  await click(`.bkp-choose [data-id="${acc.id}"] [data-a=prepare]`); await until(() => page.eval("!!document.querySelector('.bkp-tw')"), 30000);
  check("difference table in the screen", await page.eval("document.querySelectorAll('.bkp-tw tbody tr').length === 20"));
  await page.eval("document.querySelectorAll('.bkp-tw input:checked').forEach((x) => { if (x.value !== 'notes') document.querySelector('[data-f=re-' + x.value + ']').click(); })"); await sleep(200);
  await click("[data-a=confirm]"); await sleep(300);
  check("confirmation dialog, focus on Cancel", await page.eval("document.querySelector('.dlg[role=alertdialog]') !== null && document.activeElement.dataset.r === '0'"));
  await page.key("Escape", { keyCode: 27 }); check("Escape confirms nothing", !(await status()).pending && (await status()).plan !== null);
  await click("[data-a=confirm]"); await sleep(300); await click(".dlg [data-r='1']"); await until(() => page.eval("!!document.querySelector('.bkp-pending')"), 30000);
  s = await status();
  check("armed, not applied: the live data is unchanged until the restart", s.pending?.state === "planned" && s.pending.categories.join() === "notes" && count("knowledge_notes") === n0);
  check("a safety backup was made first", (await list()).some((i) => i.kind === "preRestore" && i.integrity === "verified" && i.id === s.pending.safetyId));
  check("another operation is refused while a restore waits", (await invokeErr(page, "backup_create", { request: req() })).endsWith("pending"));
  await restarted(() => page.eval("document.querySelector('[data-a=restart]').click()"));
  s = await status(); const titles = sql((d) => d.prepare("SELECT title FROM knowledge_notes ORDER BY title").all().map((x) => x.title));
  check("applied at the restart: the deleted note is back, the newer note stays (merge)", !s.pending && titles.includes("zz Birinci not") && titles.includes("zz Sonradan eklenen"), titles.join(" | "));
  check("history says completed; database intact", (await hist())[0].kind === "restore" && (await hist())[0].state === "completed" && sql((d) => d.prepare("PRAGMA integrity_check").get().integrity_check) === "ok");
  check("restored notes are searchable (index rebuilt on this computer)", await until(async () => { const r = JSON.stringify(await invoke(page, "knowledge_list_notes", { projectId: null, favorite: null, tag: null })); return r.includes("Birinci"); }));

  group = "interrupted restore";
  [plan] = await prepare(acc.id); await invoke(page, "backup_execute_restore", { token: plan.token, categories: ["notes"] }); await idle(); await until(async () => (await status()).pending);
  await kill();
  // what a crash in the middle of applying leaves behind: the journal says "running", the database has no marker of it
  const op = join(TEST_DATA, "backup", "op.json"); const j = JSON.parse(readFileSync(op, "utf8")); writeFileSync(op, JSON.stringify({ ...j, state: "running" }));
  const c1 = count("knowledge_notes");
  await start(); s = await status();
  check("recognised, not repeated, data as before", s.pending?.state === "recoveryRequired" && count("knowledge_notes") === c1);
  await until(async () => /karar|decision/.test(await q("[data-backup]") ?? "")); check("Home asks for a decision", /karar|decision/.test(await q("[data-backup]") ?? ""));
  await go("#/backup/restore"); await until(() => page.eval("!!document.querySelector('[data-a=retry]')")); check("the screen offers retry and discard", await page.eval("!!document.querySelector('[data-a=retry]') && !!document.querySelector('[data-a=discard]')"));
  await click("[data-a=discard]"); await until(async () => !(await status()).pending); check("discard keeps the current data", count("knowledge_notes") === c1 && !existsSync(op));

  group = "schedule, retention";
  const st0 = (await status()).settings; const at = new Date(Date.now() + 75_000);
  await invoke(page, "backup_set_settings", { settings: { ...st0, keep: 1, timeline: true, schedule: { ...st0.schedule, enabled: true, every: "daily", hour: at.getHours(), minute: at.getMinutes() } } });
  for (const badS of [{ keep: 0 }, { schedule: { ...st0.schedule, hour: 24 } }, { categories: [] }]) check(`bad setting refused: ${Object.keys(badS)[0]}`, (await invokeErr(page, "backup_set_settings", { settings: { ...st0, ...badS } })).startsWith("REJECTED"));
  const sched1 = await until(async () => (await list()).find((i) => i.kind === "scheduled"), 100_000, 500); await idle();
  check("the scheduled backup ran on time: verified, Windows account", sched1?.integrity === "verified" && sched1.protection === "account", sched1 ? new Date(sched1.createdAt).toISOString() : "none");
  check("next run is tomorrow", (await status()).nextDue - Date.now() > 20 * 3600_000);
  check("Timeline has the time only (opted in)", await until(() => sql((d) => d.prepare("SELECT kind, subject FROM activity_events WHERE source = 'backup' OR kind LIKE 'backup%'").all()).some((e) => e.subject === "S Backup"), 5000), JSON.stringify(sql((d) => d.prepare("SELECT kind, source, subject FROM activity_events").all())));
  // retention: a second scheduled run with keep = 1 removes only the older scheduled backup
  const others = files().filter((f) => f !== basename(sched1.path)); writeFileSync(join(DIR, "kullanici-dosyasi.sbackup"), "user file"); writeFileSync(join(DIR, "notlarim.txt"), "x");
  const at2 = new Date(Date.now() + 75_000); await invoke(page, "backup_set_settings", { settings: { ...(await status()).settings, schedule: { ...st0.schedule, enabled: true, every: "daily", hour: at2.getHours(), minute: at2.getMinutes() } } });
  const sched2 = await until(async () => (await list()).find((i) => i.kind === "scheduled" && i.id !== sched1.id), 100_000, 500); await idle(); await sleep(500);
  check("keep = 1: the older scheduled backup is gone, the new one stays", !!sched2 && !existsSync(sched1.path) && existsSync(sched2.path));
  check("manual backups and the user's own files are untouched", others.every((f) => existsSync(join(DIR, f))) && existsSync(join(DIR, "kullanici-dosyasi.sbackup")) && existsSync(join(DIR, "notlarim.txt")));
  await quit();
  const sj = join(TEST_DATA, "backup", "state.json"); const due = Date.now() - 50 * 3600_000; writeFileSync(sj, JSON.stringify({ ...state(), nextDue: due }));
  const nBefore = files().length; await start(); await until(async () => (await status()).missed > 0);
  s = await status(); check("times that passed while S was closed are shown as missed, no backup is claimed", s.missed >= 2 && files().length === nBefore && (await hist())[0].state === "missed", `${s.missed} missed`);
  const acts = (await invoke(page, "unified_list_activity", { category: null, days: 7, limit: 200 })).items.filter((i) => i.event.startsWith("uni.ev.backup."));
  check("Activity Center: created, failed, missed, restored and recovery results; no path or name", ["created", "failed", "missed", "restored", "recovery"].every((k) => acts.some((i) => i.event === `uni.ev.backup.${k}`)) && acts.every((i) => i.subject === "" && /^#\/backup\/[a-z]+$/.test(i.href)), [...new Set(acts.map((i) => i.event.slice(14)))].join(","));
  await invoke(page, "backup_set_settings", { settings: { ...s.settings, schedule: { ...s.settings.schedule, enabled: false } } }); check("turned off: no next run", (await status()).nextDue === null);

  group = "modules";
  const mods = await invoke(page, "modules_list"); const M = (id) => mods.find((m) => m.manifest.id === id);
  // expectation updated in Phase 24: Phase 23 added "vision" and Phase 24 "browser" (the S Browser gateway); both are
  // real built-in modules now, so the "no future module" list no longer names them. Phase 25 adds "research" (S Web
  // Intelligence) and the "research" backup category (schema v13).
  check("25 built-in modules (Phase 22: +developer, +terminal; Phase 23: +vision; Phase 24: +browser; Phase 25: +research; Phase 26: +sessions), no future module listed", mods.length === 25 && ["developer", "terminal", "vision", "browser", "research", "sessions"].every((x) => mods.some((m) => m.manifest.id === x)) && !mods.some((m) => /avatar|life|plugin/.test(m.manifest.id)), mods.length);
  check("core has no switch, Remote is locked", !M("projects").canToggle && M("remote").state === "disabled" && M("remote").why === "locked" && (await invokeErr(page, "modules_set_enabled", { id: "projects", enabled: false })).endsWith("noSwitch") && (await invokeErr(page, "modules_set_enabled", { id: "remote", enabled: true })).endsWith("noSwitch"));
  check("unknown module refused", (await invokeErr(page, "modules_set_enabled", { id: "../x", enabled: true })).startsWith("REJECTED"));
  for (const [id, cmd, args] of [["storage", "storage_get_overview", {}], ["intelligence", "intel_get_overview", {}], ["voice", "voice_get_status", {}], ["atlas", "atlas_get_graph", { query: {} }]]) {
    await invoke(page, "modules_set_enabled", { id, enabled: false });
    const off = await invokeErr(page, cmd, args); await go(`#/${id === "voice" ? "settings/voice" : id}`); await sleep(400);
    const text = await page.eval("document.querySelector('#view').textContent");
    const dock = id === "voice" ? false : await page.eval(`!!document.querySelector('.dock__item[data-id="${id}"]')`);
    await invoke(page, "modules_set_enabled", { id, enabled: true }); const on = await invokeErr(page, cmd, args);
    check(`${id}: off = commands refused, screen says so, not in the Dock; on = works again`, off.endsWith("module.off") && /kapal|kapatt|turned/.test(text) && !dock && on === "ACCEPTED", `${off} / ${on}`);
  }
  await invoke(page, "modules_set_enabled", { id: "atlas", enabled: false }); await quit(); await start();
  check("the choice survives a restart", (await invokeErr(page, "atlas_get_graph", { query: {} })).endsWith("module.off")); await invoke(page, "modules_set_enabled", { id: "atlas", enabled: true });

  group = "remote stays fail-closed";
  const rs = await invoke(page, "remote_get_status"); const net = ps(`(@(Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object { $_.OwningProcess -eq ${pid} }) | Measure-Object).Count`);
  check("locked, no listener, pairing refused", rs.locked === true && rs.server !== "running" && net === "0" && (await invokeErr(page, "remote_start_pairing")).startsWith("REJECTED"), `${rs.server}, ${net} listening`);
  check("the Island and Dock windows cannot call backup or module commands", await (async () => { try { const i = await attach(PORT, 4000, "island"); const a = await invokeErr(i, "backup_get_status"), b = await invokeErr(i, "modules_set_enabled", { id: "atlas", enabled: false }); i.close(); return a.startsWith("REJECTED") && b.startsWith("REJECTED"); } catch (e) { return `no island: ${e.message}` && false; } })());

  group = "screens";
  const errs = []; page.on("Runtime.exceptionThrown", (e) => errs.push(e.exceptionDetails?.exception?.description?.slice(0, 120) ?? "?"));
  const doc = await invoke(page, "settings_get"); void doc;
  for (const lang of ["tr", "en"]) for (const theme of ["light", "dark"]) {
    await page.eval(`(() => { document.documentElement.dataset.theme = ${lit(theme)}; })()`);
    if (lang === "en") { await go("#/settings/general"); await page.eval(`document.querySelector('[data-seg="lang"] [data-v="en"]')?.click()`); await sleep(200); await page.eval(`document.documentElement.dataset.theme = ${lit(theme)}`); }
    for (const v of ["overview", "create", "library", "restore", "schedule", "history", "settings", "modules"]) {
      await go(v === "modules" ? "#/settings/modules" : `#/backup/${v}`); await until(() => page.eval("document.querySelector('.bkp, #mod-set')?.getAttribute('aria-busy') !== 'true'")); await sleep(150);
      const r = await page.eval(`(() => { const x = document.querySelector('.bkp, #mod-set'); const t = x?.textContent ?? ''; return { raw: /\\b(bkp|bkc|mod|errors)\\.[a-zA-Z]/.test(t), len: t.length, over: document.documentElement.scrollWidth - innerWidth, noname: [...(x?.querySelectorAll('button, input, select, a') ?? [])].filter((e) => !(e.getAttribute('aria-label') || e.textContent.trim() || e.closest('label'))).length }; })()`);
      if (r.raw || r.len < 60 || r.over > 1 || r.noname) check(`${v} ${lang} ${theme}`, false, JSON.stringify(r));
      writeFileSync(join(OUT, `${v}-${lang}-${theme}.png`), await page.screenshot());
    }
    check(`all 8 views ${lang} / ${theme}: no raw key, no overflow, every control named`, !R.some((x) => x.group === group && x.ok === false && x.name.endsWith(`${lang} ${theme}`)));
  }
  check("no script error", errs.length === 0, errs.join(" | "));

  group = "performance";
  const sTree = () => { const l = tree(pid); const p = l.find((x) => x.name === "S.exe"); return { s: mb(p.priv), all: mb(l.reduce((a, x) => a + x.priv, 0)), cpu: l.reduce((a, x) => a + x.cpu100ns, 0) / 1e7 }; };
  await go("#/home"); await sleep(6000); const a0 = sTree(); await sleep(20_000); const a1 = sTree();
  note("idle Home, schedule off, 20 s", `S.exe ${a1.s} MB, tree ${a1.all} MB, CPU ${(((a1.cpu - a0.cpu) / 20) * 100).toFixed(2)} % of one core (${cpus().length} threads)`);
  const small = Date.now(); await make({}); note("small backup (create + full verification)", `${Date.now() - small} ms`);
  await quit();
  // large synthetic data: ~150 MB of notes, half of it incompressible
  sql((d) => { d.exec("BEGIN"); const i = d.prepare("INSERT INTO knowledge_notes(title, body, favorite, created_at, updated_at) VALUES (?, ?, 0, ?, 1)"); for (let k = 0; k < 1000; k++) i.run(`zz büyük ${k}`, randomBytes(37_500).toString("hex") + "tekrar ".repeat(10_500), 1_000_000 + k); d.exec("COMMIT"); }, true);
  await start(); await sleep(5000);
  async function measured(name, f) {
    const b = sTree(); let peak = b.s, stop = false; const t0 = Date.now();
    const w = (async () => { while (!stop) { peak = Math.max(peak, Number(ps(`[math]::Round((Get-Process -Id ${pid}).PrivateMemorySize64 / 1MB, 1)`).replace(",", "."))); await sleep(150); } })();
    const ui = []; const u = (async () => { while (!stop) { const x = performance.now(); await page.eval("new Promise((r) => requestAnimationFrame(() => r(1)))", true); ui.push(performance.now() - x); await sleep(100); } })();
    const r = await f(); const ms = Date.now() - t0; stop = true; await Promise.all([w, u]); const e = sTree(); await sleep(2500); const z = sTree();
    note(name, `${ms} ms, S.exe ${b.s} → peak ${peak} (private bytes) → ${z.s} MB after, CPU ${(e.cpu - b.cpu).toFixed(1)} s, slowest UI answer ${Math.round(Math.max(0, ...ui))} ms`);
    return r;
  }
  const [, big] = await measured("large backup, ~150 MB data", () => make({})); check("large backup verified", big?.integrity === "verified", `${mb(big?.size ?? 0)} MB file`);
  await measured("verification of the large backup", () => verify(big.id));
  const [bp] = await measured("restore preparation of the large backup", () => prepare(big.id)); check("large restore prepared (nothing applied)", !!bp && count("knowledge_notes") > 1000, JSON.stringify(bp?.diffs.find((d) => d.category === "notes"))); await invoke(page, "backup_discard_restore");
  const fb = files().length; await invoke(page, "backup_create", { request: req() }); await until(async () => (await status()).op?.phase === "writing", 20000, 20); const tc = Date.now(); await invoke(page, "backup_cancel"); await idle();
  check("cancel while writing: stops fast, nothing left", (await hist())[0].state === "cancelled" && files().length === fb && staging().length === 0 && !readdirSync(DIR).some((f) => f.endsWith(".partial")), `${Date.now() - tc} ms`);
  await invoke(page, "backup_create", { request: req() }); await until(async () => (await status()).op?.phase === "writing", 20000, 20); await kill();
  const left = readdirSync(DIR).filter((f) => f.endsWith(".partial")).length; await start();
  check("S killed while writing: next start records it and removes only its own partial file", (await hist())[0].state === "interrupted" && !readdirSync(DIR).some((f) => f.endsWith(".partial")) && staging().length === 0 && files().length === fb, `${left} partial file(s) found`);

  group = "removal";
  const rmI = (await list()).find((i) => i.id === one.id); const rp = await invoke(page, "backup_plan_remove", { id: rmI.id });
  check("removal needs the planned token and works once", rp.deletesFile && (await invokeErr(page, "backup_execute_remove", { token: rp.token })) === "ACCEPTED" && !existsSync(rmI.path) && (await invokeErr(page, "backup_execute_remove", { token: rp.token })).startsWith("REJECTED"));
  copyFileSync(acc.path, join(IMP, "x.sbackup")); rmSync(acc.path); check("a missing file is shown as missing", (await list()).find((i) => i.id === acc.id).missing);
  await quit();
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 4).join(" | "));
} finally {
  await quit().catch(() => {}); if (pid) await kill().catch(() => {});
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  cleanupTestData(); rmDir(DIR); rmDir(IMP);
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-backup.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-backup: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
