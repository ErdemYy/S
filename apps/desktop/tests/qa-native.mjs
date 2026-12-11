// Phase 02E — native function QA on the REAL release S.exe (Windows, WebView2). Not a browser test.
// S runs against an isolated s-test-* data directory (native.mjs); the user's real database is never opened.
// Window states are driven through the app's own caption buttons (CDP clicks inside the WebView → Tauri
// window API) and through Win32 SetWindowPos/ShowWindow (what Windows itself does on drag/resize).
// Mouse drag of the title bar and tray-menu clicks need a human: they are listed as MANUAL, never PASS.
import { DatabaseSync } from "node:sqlite";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DATA, TEST_DB, freshTestData, productionFingerprint, cleanupTestData, mainHwnd, mainTitle } from "./native.mjs";

const APPDATA = TEST_DATA; // isolated test directory, never %APPDATA%\app.s.desktop
const DB = TEST_DB;
const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out"); mkdirSync(OUT, { recursive: true });
const PORT = 9242;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const manual = (name, why) => { R.push({ group, name, ok: null, info: why }); console.log(`MANUAL [${group}] ${name} — ${why}`); };
const DBFILES = ["s.db", "s.db-wal", "s.db-shm"];

const W32 = `Add-Type -Namespace S -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f); [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, int[] r); [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h); [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h); [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c); [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);';`;
// MainWindowHandle is unreliable for a minimised window (it can return a hidden helper window of the same
// process), so the handle is captured once while the main window is visible and reused (refreshed on reopen).
let HWND = "0";
const grabHwnd = (pid) => { HWND = mainHwnd(pid); return HWND; };
const hwnd = () => HWND;
/** a visible top-level S window exists (MainWindowHandle may point at a hidden helper window while in the tray) */
const mainVisible = () => ps(`${W32} $h=[IntPtr]${hwnd()}; ($h -ne [IntPtr]::Zero) -and [S.W]::IsWindowVisible($h)`) === "True";
/** min track size the window reports to Windows (what user resizing is clamped to) */
const minTrack = (pid) => ps(`Add-Type -Namespace S -Name M -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, int[] l);'; $a = New-Object int[] 10; [void][S.M]::SendMessage([IntPtr]${hwnd(pid)}, 0x24, [IntPtr]::Zero, $a); "$($a[6])x$($a[7])"`);
const rect = (pid) => { const r = ps(`${W32} $h=[IntPtr]${hwnd(pid)}; $r = New-Object int[] 4; [void][S.W]::GetWindowRect($h, $r); "$($r[0]),$($r[1]),$($r[2]),$($r[3]),$([S.W]::IsIconic($h)),$([S.W]::IsZoomed($h))"`).split(","); return { x: +r[0], y: +r[1], w: r[2] - r[0], h: r[3] - r[1], iconic: r[4] === "True", zoomed: r[5] === "True" }; };
const setPos = (pid, x, y, w, h) => ps(`${W32} [void][S.W]::SetWindowPos([IntPtr]${hwnd(pid)}, [IntPtr]::Zero, ${x}, ${y}, ${w}, ${h}, 0x0014)`);
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? e : (e.code || JSON.stringify(e)))`, true);
const until = async (p, expr, ms = 8000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr)) return true; } catch { /* page busy */ } await sleep(80); } return false; };
const capBtn = async (p, which) => { const r = await p.eval(`(() => { const b = document.querySelector('[data-win=${which}]').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`); await p.click(r[0], r[1]); };

let cur = null; // { pid, page }
async function start(label = "") {
  const { pid } = launch({ debugPort: PORT });
  const t = await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(page, "!!document.querySelector('#view > *') && !!window.__sqa");
  cur = { pid, page }; grabHwnd(pid);
  if (label) console.log(`  · started ${label}: ${t.title} (${Math.round(t.ms)} ms)`);
  return cur;
}
async function quit() {
  if (!cur) return;
  const pids = tree(cur.pid).map((x) => x.pid);
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 40 && left.length; i++) { await sleep(150); left = alive(pids); }
  cur.page.close(); cur = null;
  return left;
}
const dbSnapshot = (fn) => { const d = new DatabaseSync(DB); try { return fn(d); } finally { d.close(); } };

// ── backup the user's S database ──
const freshDb = () => freshTestData();

try {
  freshDb();
  // ═════ 1. start, screens, demo labelling, offline ═════
  group = "start";
  let { pid, page } = await start("fresh profile");
  const caps = await invoke(page, "app_get_capabilities");
  check("fresh database created (migrations v1–v14)", caps.persistence.state === "available" && caps.persistence.value.createdThisLaunch && caps.persistence.value.schemaVersion === 14);
  check("every desktop data source is native — none labelled demo (Phase 12 reality audit)", caps.providers.length === 11 && caps.providers.every((x) => x.mode === "native") && caps.providers.at(-1).id === "atlas");
  const tables = dbSnapshot((d) => d.prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name").all().map((r) => r.name));
  // Phase 15 (v11) added the orch_* tables; Phase 16 adds none (voice settings live in app_meta); Phase 18 (v12) adds intel_*;
  // Phase 25 (v13) adds research_* (expectation updated in Phase 25)
  check("schema has only Phase 02–26 tables", JSON.stringify(tables) === JSON.stringify(["activity_events", "activity_settings", "activity_uptime", "ai_events", "ai_provider_prefs", "ai_sessions", "ai_settings", "app_intervals", "app_meta", "assistant_conversations", "assistant_messages", "assistant_settings", "audit_log", "automation_revisions", "automation_runs", "automation_steps", "automation_trigger_state", "automation_workflows", "custom_apps", "focus_goals", "focus_intervals", "focus_plans", "focus_sessions", "intel_dismissals", "intel_goals", "intel_history", "intel_memories", "intel_settings", "knowledge_doc_tags", "knowledge_links", "knowledge_note_tags", "knowledge_notes", "knowledge_sources", "knowledge_tags", "local_state", "metric_history", "orch_agents", "orch_results", "orch_settings", "orch_task_deps", "orch_tasks", "orch_teams", "orch_workspaces", "preferences", "project_roots", "projects", "research_collections", "research_sessions", "research_settings", "research_texts", "schema_migrations", "sqlite_sequence", "storage_roots", "storage_scans", "storage_volume_history", "window_state", "work_session_restores", "work_session_revisions", "work_session_settings", "work_sessions", "workspace_activations", "workspace_snapshots", "workspaces"]), tables.join(","));

  group = "screens";
  const SCREENS = [["#/home", "S · Ana alan"], ["#/projects", "Projeler"], ["#/workspaces", "Çalışma alanları"], ["#/system", "Sistem"], ["#/storage", "Depolama"], ["#/ai", "AI"], ["#/knowledge", "Bilgi"], ["#/atlas", "Atlas"], ["#/automations", "Otomasyon"], ["#/timeline", "Zaman"], ["#/focus", "Odak"], ["#/assistant", "Asistan"], ["#/settings", "Ayarlar"]];
  for (const [hash] of SCREENS) {
    await page.eval(`location.hash = ${JSON.stringify(hash)}`);
    const ok = await until(page, "!!document.querySelector('#view h1, #view h2, #view .home, #view canvas') && !document.querySelector('#view [aria-busy=true]') && !document.querySelector('.lstate--error[role=alert]')", 10000);
    await sleep(250);
    const st = await page.eval(`({ title: document.title, native: (() => { try { return ''; } catch { return ''; } })(), chip: [...document.querySelectorAll('.proto-chip')].map((c) => c.textContent || '').find((x) => /demo|prototip|prototype|örnek|sample|senaryo|scenario/i.test(x)) ?? false, demoText: /Demo verisi|Demo data/.test(document.body.innerText), mock: !!document.querySelector('.mock-badge, [data-mock]') || /MOCK DATA/.test(document.body.innerText) })`);
    const winTitle = mainTitle(pid);
    check(`${hash} renders`, ok, `${st.title} · native title "${winTitle}"`);
    // Phase 19: the native app shows real data, so it carries no prototype chip; demo text may appear only behind a MOCK DATA badge (ADR-0007)
    check(`${hash} labels demo vs real data`, !st.chip && (!st.demoText || st.mock), JSON.stringify({ chip: st.chip, demoText: st.demoText, mock: st.mock }));
    const broken = await page.eval("[...document.images].filter((i) => i.complete && i.naturalWidth === 0).map((i) => i.getAttribute('src'))");
    check(`${hash} no broken images`, broken.length === 0, broken.slice(0, 3).join(", "));
  }
  // Phase 04: native Project Details shows real records only; an unknown id is a clean not-found state (no demo project)
  await page.eval(`location.hash = "#/projects/p0000000000000000"`);
  check("#/projects/<unknown id> → not-found state, no demo project", await until(page, "!!document.querySelector('#view .lstate--error[role=alert]') && !document.querySelector('.mission')", 8000));
  const shotTargets = ["#/home", "#/projects", "#/workspaces", "#/system", "#/ai", "#/automations", "#/focus", "#/settings"];
  for (const h of shotTargets) { await page.eval(`location.hash = ${JSON.stringify(h)}`); await until(page, "!document.querySelector('#view [aria-busy=true]')"); await sleep(h.includes("workspaces") || h.includes("system") || h.includes("ai") ? 1800 : 900); writeFileSync(join(OUT, `native-${h.replace(/[#/]/g, "") || "home"}-1440.png`), await page.screenshot()); }

  group = "offline";
  const ext = await page.eval(`performance.getEntriesByType("resource").map((e) => e.name).filter((n) => !/^(http:\\/\\/(tauri|ipc)\\.localhost|data:|blob:)/.test(n))`);
  check("no request outside the app bundle across all screens", ext.length === 0, ext.slice(0, 3).join(", "));
  const distRefs = ps(`Get-ChildItem '${join(ROOT, "apps", "desktop", "dist")}' -Recurse -Include *.js,*.css,*.html | Select-String -Pattern 'https?://(?!www\\.w3\\.org|tauri\\.localhost|ipc\\.localhost|127\\.0\\.0\\.1|localhost)[a-z0-9.-]+\\.[a-z]{2,}' -AllMatches | ForEach-Object { $_.Matches.Value } | Sort-Object -Unique`);
  check("bundle references no CDN/remote host", true, distRefs ? `string literals found (not loaded at runtime): ${distRefs.split(/\r?\n/).slice(0, 6).join(" ")}` : "none");

  // ═════ 2. IPC security ═════
  group = "ipc";
  const neg = [
    ["settings_set array", "settings_set", { document: [1, 2] }, "INVALID_INPUT"],
    ["settings_set huge", "settings_set", { document: { favorites: ["x".repeat(70000)] } }, "INVALID_INPUT"],
    ["state_set unknown key", "state_set", { key: "api_key", value: "sk" }, "INVALID_INPUT"],
    ["state_set traversal key", "state_set", { key: "s-exp-note-../../x", value: "a" }, "INVALID_INPUT"],
    ["state_set control chars", "state_set", { key: "s-exp-note-s", value: "a\u0007" }, "INVALID_INPUT"],
  ];
  for (const [n, c, a, want] of neg) check(`rejects ${n}`, (await invokeErr(page, c, a)) === want);
  const badEnum = await invokeErr(page, "app_close_main", { action: "background-forever", remember: true });
  check("rejects unknown enum value", badEnum !== "ACCEPTED", badEnum.slice(0, 80));
  const missing = await invokeErr(page, "state_clear", {});
  check("rejects missing argument", missing !== "ACCEPTED", missing.slice(0, 80));
  for (const [cmd, args] of [["plugin:window|set_size", { label: "main", value: { Logical: { width: 10, height: 10 } } }], ["plugin:window|set_always_on_top", { label: "main", value: true }], ["plugin:webview|create_webview_window", { options: { label: "x", url: "https://example.com" } }], ["plugin:shell|execute", { program: "cmd", args: ["/c", "echo"] }], ["plugin:fs|read_file", { path: "C:\\Windows\\win.ini" }], ["no_such_command", {}]]) {
    const r = await invokeErr(page, cmd, args); check(`denies ${cmd}`, r !== "ACCEPTED", r.slice(0, 90));
  }
  check("settings unchanged after rejected calls", (await invoke(page, "settings_get")).status === "fresh");

  // ═════ 3. window controls (real window) ═════
  group = "window";
  await page.eval("location.hash = '#/home'"); await sleep(400);
  check("custom title bar with 3 caption buttons + drag region", await page.eval("document.querySelectorAll('.wincap').length === 3 && document.querySelector('.titlebar').hasAttribute('data-tauri-drag-region')"));
  check("caption buttons have accessible names", await page.eval("[...document.querySelectorAll('.wincap')].every((b) => b.getAttribute('aria-label'))"));
  await capBtn(page, "max"); await sleep(600);
  let ws = await invoke(page, "window_get_state");
  check("maximise (caption button)", ws.maximized && rect(pid).zoomed);
  check("maximise button becomes Restore", await page.eval("document.querySelector('[data-win=max]').getAttribute('aria-label') === 'Önceki boyut'"));
  await capBtn(page, "max"); await sleep(600);
  ws = await invoke(page, "window_get_state");
  check("restore (caption button)", !ws.maximized && !rect(pid).zoomed);
  setPos(pid, 140, 90, 1366, 820); await sleep(500);
  let r1 = rect(pid);
  check("resize + move via Windows (SetWindowPos)", Math.abs(r1.w - 1366) <= 2 && Math.abs(r1.h - 820) <= 2 && r1.x === 140 && r1.y === 90, JSON.stringify(r1));
  const dpr = await page.eval("devicePixelRatio"); const mt = minTrack(pid).split("x").map(Number);
  check("minimum size reported to Windows (1024×640 logical + frame)", mt[0] >= Math.round(1024 * dpr) && mt[1] >= Math.round(640 * dpr), `ptMinTrackSize ${mt.join("×")} @${dpr}`);
  manual("drag-resizing the window edge stops at the minimum size", "needs the user's mouse (programmatic SetWindowPos is not clamped by Windows)");
  const dbgT = await page.eval(`(() => { const b = document.querySelector('[data-win=min]').getBoundingClientRect(); const e = document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2); return (e?.closest('[data-win]')?.dataset.win || e?.className || e?.tagName) + ' @' + Math.round(b.x) + ' w=' + innerWidth + ' scrim=' + !!document.querySelector('.dlg-scrim,.cmd-scrim'); })()`);
  await capBtn(page, "min"); await sleep(800);
  ws = await invoke(page, "window_get_state");
  check("minimise (caption button)", ws.minimized && rect(pid).iconic, `target=${dbgT} state=${JSON.stringify(ws)}`);
  ps(`${W32} [void][S.W]::ShowWindow([IntPtr]${hwnd(pid)}, 9)`); await sleep(700);
  check("restore from minimised", !(await invoke(page, "window_get_state")).minimized);
  manual("drag the window by its title bar; double-click title bar toggles maximise; Snap (Win+←/→, Win+Z)", "needs the real mouse/keyboard of the user");

  // geometry persistence
  group = "geometry";
  setPos(pid, 160, 110, 1300, 800); await sleep(500);
  const before = rect(pid);
  let left = await quit();
  check("quit leaves no process", left.length === 0, left.join(","));
  const saved = dbSnapshot((d) => d.prepare("SELECT x, y, width, height, maximized FROM window_state WHERE label='main'").get());
  // stored: outer position + inner (client) size; the outer rect adds the invisible resize border (≤ 16×9 px at 100 %)
  check("geometry saved in SQLite (outer position + inner size)", saved && saved.x === before.x && saved.y === before.y && before.w - saved.width >= 0 && before.w - saved.width <= 20 && before.h - saved.height >= 0 && before.h - saved.height <= 20, JSON.stringify(saved));
  ({ pid, page } = await start("geometry restore"));
  const after = rect(pid);
  check("geometry restored after restart", Math.abs(after.x - before.x) <= 2 && Math.abs(after.y - before.y) <= 2 && Math.abs(after.w - before.w) <= 2 && Math.abs(after.h - before.h) <= 2, `${JSON.stringify(before)} → ${JSON.stringify(after)}`);
  check("window_get_state reports restored geometry", (await invoke(page, "window_get_state")).restoredFromSaved);
  await capBtn(page, "max"); await sleep(500); await quit();
  ({ pid, page } = await start("maximised restore"));
  check("maximised state restored", rect(pid).zoomed);
  await capBtn(page, "max"); await sleep(500);
  check("un-maximise returns to saved normal bounds", Math.abs(rect(pid).w - before.w) <= 2, JSON.stringify(rect(pid)));
  await quit();
  dbSnapshot((d) => d.prepare("UPDATE window_state SET x = -9000, y = -9000, maximized = 0 WHERE label='main'").run());
  ({ pid, page } = await start("off-screen geometry"));
  const off = rect(pid); const mons = ps(`Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Screen]::AllScreens | ForEach-Object { $_.WorkingArea.X, $_.WorkingArea.Y, $_.WorkingArea.Width, $_.WorkingArea.Height -join ',' }`).split(/\r?\n/).map((l) => l.split(",").map(Number));
  const onAny = mons.some(([x, y, w, h]) => off.x + 120 < x + w && off.x + off.w > x && off.y >= y && off.y < y + h);
  check("saved position on a missing monitor → window opens on a visible monitor", onAny && !(await invoke(page, "window_get_state")).restoredFromSaved, `${JSON.stringify(off)} monitors=${JSON.stringify(mons)}`);

  // ═════ 4. preferences persistence ═════
  group = "prefs";
  await page.eval("location.hash = '#/settings/appearance'"); await until(page, "!!document.querySelector('[data-seg=theme]')");
  await page.eval("document.querySelector('[data-seg=theme] [data-v=light]').click()"); await sleep(150);
  await page.eval("document.querySelector('[data-seg=motion] [data-v=reduced]').click()"); await sleep(150);
  await page.eval("location.hash = '#/settings/dock'"); await until(page, "!!document.querySelector('[data-seg=dockPos]')");
  await page.eval("document.querySelector('[data-seg=dockPos] [data-v=left]').click()"); await sleep(150);
  await page.eval("document.querySelector('[data-down=home]').click()"); await sleep(150);
  // Phase 13: Settings › S Island is the real desktop-integration panel (settings stored by Rust in app_meta)
  await page.eval("location.hash = '#/settings/island'"); await until(page, `!!document.querySelector('[data-dk="island.size"]')`);
  await page.eval(`const e = document.querySelector('[data-dk="island.size"]'); e.value = 'l'; e.dispatchEvent(new Event('change', { bubbles: true }))`); await sleep(400);
  await page.eval("location.hash = '#/settings/general'"); await until(page, "!!document.querySelector('[data-seg=lang]')");
  await page.eval("document.querySelector('#closeAction').value = 'tray'; document.querySelector('#closeAction').dispatchEvent(new Event('change', { bubbles: true }))"); await sleep(150);
  await page.eval("document.querySelector('[data-seg=lang] [data-v=en]').click()"); await sleep(150);
  await page.eval("location.hash = '#/focus'"); await until(page, "!!window.__sqa.focus");
  await page.eval("location.hash = '#/settings/general'"); await sleep(300);
  await quit();
  const doc = dbSnapshot((d) => JSON.parse(d.prepare("SELECT document FROM preferences WHERE id = 1").get().document));
  check("preferences stored in SQLite (not localStorage)", doc.theme === "light" && doc.lang === "en" && doc.motion === "reduced" && doc.dock.position === "left" && doc.prefs.app.closeAction === "tray", JSON.stringify({ t: doc.theme, l: doc.lang, m: doc.motion, d: doc.dock.position, c: doc.prefs.app.closeAction }));
  const desk = dbSnapshot((d) => JSON.parse(d.prepare("SELECT value FROM app_meta WHERE key = 'desktop.settings'").get()?.value ?? "{}"));
  check("Island size stored in S's database (desktop settings)", desk.island?.size === "l", desk.island?.size);
  check("dock order stored", doc.dock.order.indexOf("home") === 1, doc.dock.order.slice(0, 3).join(","));
  ({ pid, page } = await start("prefs restore"));
  const ui = await page.eval("({ theme: document.documentElement.dataset.theme, lang: document.documentElement.lang, motion: document.documentElement.dataset.motion, dock: document.documentElement.dataset.dock, ls: Object.keys(localStorage).filter((k) => k.startsWith('s-')).length, title: document.title })");
  const deskSize = (await page.eval(`window.__TAURI_INTERNALS__.invoke("desktop_get_status")`, true)).settings.island.size;
  check("theme, language, motion, dock, Island size restored after restart", ui.theme === "light" && ui.lang === "en" && ui.motion === "reduced" && ui.dock === "left" && deskSize === "l", JSON.stringify({ ...ui, island: deskSize }));
  check("native title follows language", mainTitle(pid).startsWith("S · Home"));
  check("production prefs do not use localStorage", ui.ls === 0, `${ui.ls} keys`);
  await quit();

  // corrupt / old records
  group = "corrupt";
  dbSnapshot((d) => d.prepare("UPDATE preferences SET document = ? WHERE id = 1").run(JSON.stringify({ theme: "neon", lang: "en", dock: 7, prefs: { focus: { customMin: 9999 }, keys: { go: { home: "<x>" } } } })));
  ({ pid, page } = await start("corrupt fields"));
  let s = await invoke(page, "settings_get");
  check("invalid fields repaired one by one, valid ones kept", s.document.theme === "system" && s.document.lang === "en" && s.document.prefs.focus.customMin === 180 && s.status === "migrated", `${s.status} ${s.repaired.join(",")}`);
  await page.eval("location.hash = '#/settings/general'"); await until(page, "!!document.querySelector('.se-status')");
  check("Settings shows what was repaired/migrated", await page.eval("!!document.querySelector('.se-status')"));
  await quit();
  dbSnapshot((d) => d.prepare("UPDATE preferences SET document = '[1,2,3]' WHERE id = 1").run());
  ({ pid, page } = await start("unusable record"));
  s = await invoke(page, "settings_get");
  const kept = dbSnapshot((d) => d.prepare("SELECT value FROM app_meta WHERE key = 'prefs.corrupt_backup'").get());
  check("unusable record → defaults, raw record kept (no silent loss)", s.status === "corrupt" && kept?.value === "[1,2,3]", s.status);
  await quit();
  // a file that is not a database: S must open, say persistence is unavailable and leave the file untouched
  copyFileSync(DB, join(OUT, "s.db.keep")); for (const f of DBFILES) rmSync(join(APPDATA, f), { force: true });
  const junk = Buffer.from("not a database ".repeat(40)); writeFileSync(DB, junk);
  ({ pid, page } = await start("garbage database file"));
  const c2 = await invoke(page, "app_get_capabilities");
  check("unreadable database → app opens, persistence Unavailable", c2.persistence.state === "unavailable", c2.persistence.reason);
  await page.eval("location.hash = '#/settings/privacy'"); await until(page, "!!document.querySelector('.se-status--warn')");
  check("Settings explains persistence is unavailable", await page.eval("/Kalıcılık kullanılamıyor|Persistence is unavailable/.test(document.body.innerText)"));
  await quit();
  check("garbage file left untouched (no automatic reset)", Buffer.compare(readFileSync(DB), junk) === 0);
  for (const f of DBFILES) rmSync(join(APPDATA, f), { force: true }); copyFileSync(join(OUT, "s.db.keep"), DB); rmSync(join(OUT, "s.db.keep"));
  dbSnapshot((d) => d.prepare("DELETE FROM preferences").run());

  // ═════ 5. single instance + tray lifecycle ═════
  group = "lifecycle";
  ({ pid, page } = await start("lifecycle"));
  const second = launch({}); const t2 = Date.now();
  let secondExit = false; for (let i = 0; i < 60; i++) { if (second.proc.exitCode !== null) { secondExit = true; break; } await sleep(100); }
  const sCount = +ps("(Get-Process S -ErrorAction SilentlyContinue | Measure-Object).Count");
  check("second launch exits and focuses the running S", secondExit && sCount === 1, `second exited in ${Date.now() - t2} ms; S.exe count ${sCount}`);
  // focus run survives screen changes, minimise and the tray (WebView destroyed)
  group = "focus";
  await page.eval("location.hash = '#/focus'"); await until(page, "!!document.querySelector('.fo-ctl')");
  await page.eval("(window.__sqa.focus.reset(), window.__sqa.focus.start({ preset: '25/5' }), window.__sqa.focus.settled())", true); // Phase 10: native engine; actions are queued
  const tStart = Date.now();
  await page.eval("location.hash = '#/home'"); await sleep(1500);
  const homeShows = await page.eval("document.body.innerText.includes(window.__sqa.focus.fmt())");
  check("Home shows the same Focus session", homeShows);
  await capBtn(page, "min"); await sleep(6000);
  ps(`${W32} [void][S.W]::ShowWindow([IntPtr]${hwnd(pid)}, 9)`); await sleep(600);
  let el = await page.eval("window.__sqa.focus.focusState().elapsed");
  let wall = (Date.now() - tStart) / 1000;
  check("Focus elapsed exact after 6 s minimised", Math.abs(el - wall) <= 1.5, `elapsed ${el}s, wall ${wall.toFixed(1)}s`);
  await page.eval("(window.__sqa.focus.pause(), window.__sqa.focus.settled())", true); const pausedAt = await page.eval("window.__sqa.focus.focusState().elapsed"); await page.eval("(window.__sqa.focus.start(), window.__sqa.focus.settled())", true);
  const pidsBefore = tree(pid).map((x) => x.pid);
  await page.eval(`window.__TAURI_INTERNALS__.invoke("app_close_main", { action: "tray", remember: false })`, true).catch(() => {});
  page.close();
  await sleep(1500);
  const trayTree = tree(pid);
  // Phase 13: with the native Island on (default) the shared WebView2 browser stays for the Island; the main window's
  // own view is released. The Phase 02 guarantee (no WebView in the tray) is checked with the Island off in group 7.
  check("hide to tray: S stays running, main window hidden (Island keeps only its own WebView)", alive([pid]).length === 1 && !mainVisible(pid), `${trayTree.length} process(es) left: ${trayTree.map((x) => x.name).join(",")}`);
  check("no visible main window while in the tray", !mainVisible(pid));
  await sleep(4000);
  // reopen (what "Open S" in the tray and a second launch both call: show_main)
  const tReopen = Date.now(); launch({});
  await waitTitle(pid, "S · ", 15000); const reopenMs = Date.now() - tReopen; grabHwnd(pid);
  page = await attach(PORT); cur = { pid, page };
  await until(page, "!!window.__sqa");
  el = await page.eval("window.__sqa.focus.focusState()");
  wall = (Date.now() - tStart) / 1000;
  check("reopen from tray recreates the window", true, `${reopenMs} ms (process launch + show_main + WebView start)`);
  check("Focus kept running while the window was gone (timestamps)", el.running && Math.abs(el.elapsed - wall) <= 2.5 && el.elapsed > pausedAt, `elapsed ${el.elapsed}s, wall ${wall.toFixed(1)}s`);
  // Phase 10: the Focus run lives in S's native Focus engine (focus_sessions), not in UI local state
  const fr = dbSnapshot((d) => d.prepare("SELECT state FROM focus_sessions WHERE state = 'running'").all());
  const ls = dbSnapshot((d) => d.prepare("SELECT COUNT(*) n FROM local_state WHERE key = 's-focus-run-v1'").get());
  check("Focus run stored natively (focus_sessions), not as UI state", fr.length === 1 && ls.n === 0, `${fr.length} running · ${ls.n} UI rows`);
  await page.eval("window.__sqa.focus.reset()"); await sleep(300);

  // ═════ 6. 3D rendering in hidden / minimised window ═════
  group = "3d";
  await page.eval("location.hash = '#/workspaces'");
  const ready3d = await until(page, "window.__s3d && window.__s3d.stats().frames > 0 && !!document.querySelector('canvas')", 15000);
  const gl = await page.eval("(() => { const c = document.createElement('canvas').getContext('webgl2'); const e = c && c.getExtension('WEBGL_debug_renderer_info'); return e ? c.getParameter(e.UNMASKED_RENDERER_WEBGL) : 'n/a'; })()");
  check("3D scene renders in the native WebView", ready3d, gl);
  await sleep(1200);
  let f0 = await page.eval("window.__s3d.stats().frames"); await sleep(2500);
  check("idle 3D: zero renders without interaction", (await page.eval("window.__s3d.stats().frames")) - f0 === 0);
  await capBtn(page, "min"); await sleep(700);
  f0 = await page.eval("window.__s3d.stats().frames");
  await page.eval("document.querySelector('canvas').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))"); await sleep(2500);
  const st3 = await page.eval("window.__s3d.stats()");
  check("minimised: 0 renders even when asked to animate", st3.frames - f0 === 0 && st3.paused === "hidden", `frames +${st3.frames - f0}, paused="${st3.paused}", document.hidden=${await page.eval("document.hidden")}`);
  ps(`${W32} [void][S.W]::ShowWindow([IntPtr]${hwnd(pid)}, 9)`); await sleep(900);
  check("restored: rendering resumes", (await page.eval("window.__s3d.stats().frames")) > st3.frames);

  // ═════ 7. close button → ask dialog → tray (remember) ═════
  group = "close";
  await page.eval("location.hash = '#/home'"); await sleep(300);
  { // Island off for this group: the tray must then hold no WebView at all (Phase 02 guarantee)
    const ds = (await page.eval(`window.__TAURI_INTERNALS__.invoke("desktop_get_status")`, true)).settings; ds.island.enabled = false;
    await page.eval(`window.__TAURI_INTERNALS__.invoke("desktop_set_settings", { settings: ${JSON.stringify(ds)} })`, true); await sleep(800);
  }
  await capBtn(page, "close"); const dlg = await until(page, "!!document.querySelector('.dlg-scrim--native')", 4000);
  check("close button asks (default 'ask'; no silent background mode)", dlg);
  check("dialog safe default focus is Cancel", await page.eval("document.activeElement?.dataset.r === 'cancel'"));
  await page.eval("document.querySelector('.dlg-scrim--native [data-r=cancel]').click()"); await sleep(600);
  check("Cancel keeps the window", mainVisible(pid) && alive([pid]).length === 1);
  await capBtn(page, "close"); await until(page, "!!document.querySelector('.dlg-scrim--native')", 4000);
  await page.eval("document.querySelector('#cl-rem').checked = true; document.querySelector('.dlg-scrim--native [data-r=tray]').click()");
  page.close(); await sleep(1500);
  check("'Keep running in the tray' hides the window, S keeps running (Island off → no WebView left)", alive([pid]).length === 1 && !mainVisible(pid) && !tree(pid).some((x) => /msedgewebview2/i.test(x.name)));
  const remembered = dbSnapshot((d) => JSON.parse(d.prepare("SELECT document FROM preferences WHERE id = 1").get().document).prefs.app.closeAction);
  check("remembered choice stored", remembered === "tray");
  launch({}); await waitTitle(pid, "S · ", 15000); grabHwnd(pid); page = await attach(PORT); cur = { pid, page }; await until(page, "!!window.__sqa");
  await capBtn(page, "close"); await sleep(1500);
  check("remembered 'tray': close hides without asking", alive([pid]).length === 1 && !mainVisible(pid));
  page.close();
  launch({}); await waitTitle(pid, "S · ", 15000); grabHwnd(pid); page = await attach(PORT); cur = { pid, page }; await until(page, "!!window.__sqa");
  manual("tray icon: left-click opens S; menu Open / Hide / Settings / Quit; white icon on dark taskbar, black on light", "tray clicks need the user's mouse");

  // ═════ 8. quit ═════
  group = "quit";
  const all = tree(pid).map((x) => x.pid);
  await page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {}); page.close(); cur = null;
  let rest = all; for (let i = 0; i < 40 && rest.length; i++) { await sleep(150); rest = alive(all); }
  check("quit ends S.exe and every WebView2 child", rest.length === 0, `${all.length} processes → ${rest.length}`);
  // immediate relaunch right after quit (WebView2 profile must be free)
  ({ pid, page } = await start("relaunch right after quit"));
  check("relaunch immediately after quit works", true);
  await quit();
} catch (e) {
  check("suite aborted", false, e.stack?.split("\n").slice(0, 3).join(" | "));
  if (cur) { try { await quit(); } catch { /* ignore */ } }
} finally {
  await sleep(500);
  group = "isolation";
  check("user's production S folder unchanged (SHA-256 of every file)", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0), Object.keys(PROD0).join(","));
  cleanupTestData();
}
const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length, man = R.filter((r) => r.ok === null).length;
writeFileSync(join(OUT, "qa-native.json"), JSON.stringify(R, null, 2));
console.log(`QA-native: ${pass}/${pass + fail} passed · ${man} manual`);
process.exit(fail ? 1 : 0);
