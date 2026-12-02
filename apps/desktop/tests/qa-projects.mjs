// Phase 04 — Projects engine QA on the REAL release S.exe (Windows, WebView2). Synthetic fixture projects in a
// throw-away %TEMP%\s-test-* folder; S runs against an isolated s-test-* data directory. The native folder dialog is
// answered by the test-only S_TEST_PICK_FOLDER switch (honoured only in test mode, only for s-test-* temp folders).
// No tool is launched here (Explorer/IDE/CLI launches are on the manual QA list); launch refusals are tested.
import { mkdirSync, writeFileSync, readdirSync, statSync, rmSync, symlinkSync, mkdtempSync, existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase04"); mkdirSync(OUT, { recursive: true });
const PORT = 9245;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 60) : (e.code || "REJECTED"))`, true);
const until = async (p, expr, ms = 12000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr, true)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${JSON.stringify(h)}`);
const MARK = "pwnproj";

// ── fixture (synthetic; never the user's projects) ──
const FIX = mkdtempSync(join(tmpdir(), "s-test-projfix-"));
const OUTSIDE = mkdtempSync(join(tmpdir(), "s-test-projout-"));
const put = (rel, content = "") => { const p = join(FIX, rel); mkdirSync(join(p, ".."), { recursive: true }); writeFileSync(p, content); };
put("web-shop/package.json", JSON.stringify({ name: "web-shop", description: `<img src=x id=${MARK}a onerror="window.${MARK}=1"> Mağaza vitrini`, dependencies: { next: "15", react: "19" } }));
put("web-shop/pnpm-lock.yaml");
put("web-shop/node_modules/decoy/package.json", "{}");
put("shop-suite/frontend/package.json", JSON.stringify({ dependencies: { vue: "3" } }));
put("shop-suite/backend/requirements.txt", "fastapi==0.110\nuvicorn\n");
put("Ödev Çalışması/pyproject.toml", "[project]\ndependencies=[\"django>=5\"]\n");
put("Ödev Çalışması/README.md", `# Ödev\n\n<script>window.${MARK}=1</script>\n\nTürkçe açıklama: ğüşöçı İĞÜŞÖÇ <b id="${MARK}b">kalın</b>\n`);
put("game/Assets/Player.cs");
put("game/ProjectSettings/ProjectVersion.txt", "m_EditorVersion: 2022.3.21f1\n");
put("tool-rs/Cargo.toml", "[package]\nname='tool'\n");
put("tool-rs/target/debug/build/x/Cargo.toml", "");
put("notes/todo.txt", "not a project");
writeFileSync(join(OUTSIDE, "package.json"), "{}"); mkdirSync(join(OUTSIDE, "secret-proj"), { recursive: true }); writeFileSync(join(OUTSIDE, "secret-proj", "Cargo.toml"), "");
let junction = false; try { symlinkSync(OUTSIDE, join(FIX, "escape-link"), "junction"); junction = true; } catch { /* no junction support */ }
// a real Git repository with one commit, one modified, one untracked, one staged file
const GIT = ["C:\\Program Files\\Git\\cmd\\git.exe"].find((g) => existsSync(g));
const repo = join(FIX, "repo-app"); mkdirSync(repo, { recursive: true });
let gitOk = false;
if (GIT) {
  const g = (...a) => execFileSync(GIT, ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", ...a], { cwd: repo, stdio: "ignore" });
  try {
    g("init", "-q", "-b", "main"); writeFileSync(join(repo, "go.mod"), "module app\n"); writeFileSync(join(repo, "a.txt"), "1"); g("add", "."); g("commit", "-q", "-m", "ilk commit");
    writeFileSync(join(repo, "a.txt"), "2"); writeFileSync(join(repo, "new.txt"), "n"); writeFileSync(join(repo, "staged.txt"), "s"); g("add", "staged.txt");
    g("remote", "add", "origin", "https://user:FAKE-TEST-TOKEN@github.com/example-owner/example-repo.git");
    gitOk = true;
  } catch { gitOk = false; }
  try {
    const mk = (name) => { const d = join(FIX, name); mkdirSync(d, { recursive: true }); const g = (...a) => execFileSync(GIT, ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false", ...a], { cwd: d, stdio: "ignore" }); g("init", "-q", "-b", "main"); writeFileSync(join(d, "Cargo.toml"), "[package]\nname='x'\n"); g("add", "."); g("commit", "-q", "-m", "c"); return d; };
    mk("clean-repo");
    const h = mk("hostile-repo");
    writeFileSync(join(h, ".gitattributes"), "* filter=probe\n");
    writeFileSync(join(h, ".git", "config"), readFileSync(join(h, ".git", "config"), "utf8") + '[filter "probe"]\n\tclean = "touch FILTER_RAN && cat"\n');
    writeFileSync(join(h, "Cargo.toml"), "[package]\nname='y'\n");
  } catch { gitOk = false; }
}
/** content fingerprint of the fixture (relative path, size, mtime, sha) — proves S wrote nothing */
function snapshot(dir) {
  const out = []; const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isSymbolicLink()) { out.push(`L ${p}`); continue; } if (e.isDirectory()) walk(p); else { const s = statSync(p); out.push(`${p}|${s.size}|${s.mtimeMs}`); } } };
  walk(dir); return createHash("sha256").update(out.sort().join("\n")).digest("hex");
}
const FIX0 = snapshot(FIX);

let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: FIX } });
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

freshTestData();
try {
  let { pid, page } = await start();
  // ═════ first use: empty state, no demo projects ═════
  group = "first-use";
  await go(page, "#/projects"); await until(page, "!!document.querySelector('.pg--live')");
  check("live gallery (not the demo gallery) in the native app", await page.eval("!!document.querySelector('.pg--live') && !document.querySelector('.feature')"));
  check("first-use state with add actions; no fake projects", await page.eval("!!document.querySelector('.pfirst') && document.querySelectorAll('.poster').length === 0"));
  check("no scan at start-up (no roots, idle)", (await invoke(page, "projects_get_scan_status")).phase === "idle" && (await invoke(page, "projects_list_roots")).length === 0);

  // ═════ IPC negatives ═════
  group = "ipc";
  check("projects_get: malformed id rejected", (await invokeErr(page, "projects_get", { id: "../../Windows" })) === "INVALID_INPUT");
  check("projects_get: unknown id → NOT_FOUND", (await invokeErr(page, "projects_get", { id: "p0123456789abcdef" })) === "NOT_FOUND");
  check("projects_open: free-text tool rejected", (await invokeErr(page, "projects_open", { id: "p0123456789abcdef", tool: "C:\\Windows\\System32\\cmd.exe" })).startsWith("REJECTED"));
  check("projects_update: unknown field (path) rejected", (await invokeErr(page, "projects_update", { id: "p0123456789abcdef", patch: { path: "C:\\Windows" } })).startsWith("REJECTED"));
  check("projects_pick_root: unknown kind rejected", (await invokeErr(page, "projects_pick_root", { kind: "everything" })).startsWith("REJECTED"));
  check("projects_remove_root: id 0 rejected", (await invokeErr(page, "projects_remove_root", { id: 0 })) === "INVALID_INPUT");
  check("projects_open_web: control characters rejected", (await invokeErr(page, "projects_open_web", { id: "p0123456789abcdef", remote: "or\u0007igin" })) === "INVALID_INPUT");

  // ═════ discovery ═════
  group = "discovery";
  const t0 = Date.now();
  const root = await invoke(page, "projects_pick_root", { kind: "parent" });
  check("folder from the (test-answered) dialog registered as a parent root", root && root.kind === "parent" && root.available, root?.path ? "fixture root" : "none");
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_list_roots").then((r) => r.length > 0 && r[0].lastScan != null)`, 30000);
  await until(page, `window.__TAURI_INTERNALS__.invoke("projects_get_scan_status").then((s) => s.phase === "idle")`, 30000);
  const scanMs = Date.now() - t0;
  const list = await invoke(page, "projects_list");
  const names = list.map((p) => p.name).sort();
  const expected = ["Ödev Çalışması", "game", "repo-app", "shop-suite", "tool-rs", "web-shop", ...(gitOk ? ["clean-repo", "hostile-repo"] : [])].sort();
  check("expected projects found (monorepo once, notes/ not a project)", JSON.stringify(names) === JSON.stringify(expected), names.join(", "));
  check("nothing discovered through the junction (outside the root)", junction ? !names.includes("secret-proj") : true, junction ? "junction present" : "junction not created");
  const by = (n) => list.find((p) => p.name === n);
  const has = (n, ...ts) => ts.every((x) => by(n)?.techs.includes(x));
  check("Next.js + React + Node detected", has("web-shop", "nextJs", "react", "node"));
  check("monorepo: Vue frontend + FastAPI backend in one project", has("shop-suite", "vue", "fastApi", "python"));
  check("Unity detected", has("game", "unity"));
  check("Django detected (Turkish folder name intact)", has("Ödev Çalışması", "django", "python"));
  check("Rust detected; target/ not a project", has("tool-rs", "rust") && !names.includes("x"));
  check("Git repository detected", gitOk ? has("repo-app", "go", "git") : true, gitOk ? "" : "git not installed");
  const roots = await invoke(page, "projects_list_roots");
  const rep = roots[0]?.last;
  check("scan report recorded (reparse points skipped, not followed)", rep && rep.projects === expected.length && (!junction || rep.skippedReparse >= 1), JSON.stringify(rep));
  note(`discovery time (${expected.length} fixture projects, incl. one Git read per repository)`, `${scanMs} ms wall · ${rep?.ms} ms engine · ${rep?.dirsVisited} folders`);

  // ═════ Git intelligence ═════
  group = "git";
  if (gitOk) {
    const g = await invoke(page, "projects_get_git", { id: by("repo-app").id, force: true });
    check("branch / last commit read", g.branch === "main" && g.commitSubject === "ilk commit" && /^[0-9a-f]{12}$/.test(g.head ?? ""), `${g.branch} ${g.head}`);
    check("staged / unstaged / untracked counts", g.staged === 1 && g.unstaged === 1 && g.untracked === 1, `${g.staged}/${g.unstaged}/${g.untracked}`);
    check("no upstream → ahead/behind unknown (never guessed)", g.ahead == null && g.behind == null);
    const r = g.remotes[0] ?? {};
    check("remote credentials redacted", r.url && !r.url.includes("FAKE-TEST-TOKEN") && !r.url.includes("user:"), r.url);
    check("GitHub owner/repo + safe web URL", r.provider === "github" && r.webUrl === "https://github.com/example-owner/example-repo", r.webUrl);
    const g2 = await invoke(page, "projects_get_git", { id: by("web-shop").id, force: false });
    check("non-repository reported as such", g2.availability === "notRepository");
    // cached card-level state from the scan (one read per repository; no per-card query)
    check("cached Git state: modified with change count", by("repo-app").git?.state === "modified" && by("repo-app").git?.changes === 3, JSON.stringify(by("repo-app").git));
    check("cached Git state: clean", by("clean-repo").git?.state === "clean", JSON.stringify(by("clean-repo").git));
    check("non-repository has no Git state", by("web-shop").git === null);
    // ADR-0014 rev. 2: a repository-defined filter driver must never run through S
    check("hostile repository: S ran no repository-defined program (no marker file)", !existsSync(join(FIX, "hostile-repo", "FILTER_RAN")));
    check("hostile repository: Git metrics UNAVAILABLE with reason", by("hostile-repo").git?.state === "unavailable", JSON.stringify(by("hostile-repo").git));
    const hg = await invoke(page, "projects_get_git", { id: by("hostile-repo").id, force: true });
    check("hostile repository: restricted, counts and last commit unknown, branch from files", hg.availability === "restricted" && hg.restricted?.startsWith("filter.") && hg.staged == null && hg.commitSubject == null && hg.branch === "main", `${hg.availability} ${hg.restricted}`);
    check("hostile repository: still no marker after a forced details read", !existsSync(join(FIX, "hostile-repo", "FILTER_RAN")));
  } else note("git checks", "NOT_RUN — Git for Windows not installed");

  // ═════ UI: gallery + details, hostile text stays text ═════
  group = "ui";
  await go(page, "#/home"); await sleep(300); await go(page, "#/projects");
  await until(page, "document.querySelectorAll('.pg--live .poster').length >= 6");
  check(`gallery shows the ${expected.length} projects`, (await page.eval("document.querySelectorAll('.pg--live .shelf:last-of-type .poster').length")) === expected.length);
  check("hostile README / manifest text never becomes markup (gallery)", await page.eval(`!document.querySelector('[id^="${MARK}"]') && window.${MARK} === undefined`));
  writeFileSync(join(OUT, "gallery.png"), await page.screenshot());
  if (gitOk) {
    const badge = (id) => page.eval(`document.querySelector('.pg--live .shelf:last-of-type .poster[data-id="${id}"] .pgit')?.dataset.git ?? null`);
    check("gallery Git badges: modified / clean / unavailable / none", (await badge(by("repo-app").id)) === "modified" && (await badge(by("clean-repo").id)) === "clean" && (await badge(by("hostile-repo").id)) === "unavailable" && (await badge(by("web-shop").id)) === null);
    await page.eval(`document.querySelector('#pgit').value = "modified"; document.querySelector('#pgit').dispatchEvent(new Event("change", { bubbles: true }))`); await sleep(300);
    check("Git filter: modified", (await page.eval(`[...document.querySelectorAll('.pg--live .shelf:last-of-type .poster')].map((x) => x.dataset.id)`)).join() === by("repo-app").id);
    await page.eval(`document.querySelector('#pgit').value = ""; document.querySelector('#pgit').dispatchEvent(new Event("change", { bubbles: true }))`); await sleep(200);
    await go(page, `#/projects/${by("hostile-repo").id}/git`); await until(page, "!!document.querySelector('.mission--live .pwarn')");
    check("details: restricted repository explained (no counts shown as numbers)", await page.eval(`!!document.querySelector('.mission--live .pwarn') && /filter\./.test(document.querySelector('.mission--live .pwarn').textContent)`));
    await go(page, "#/projects"); await sleep(400);
  }
  const t1 = Date.now();
  await go(page, `#/projects/${by("Ödev Çalışması").id}`);
  await until(page, "!!document.querySelector('.mission--live #m-title')");
  const detailMs = Date.now() - t1;
  check("details open with title and tools row", await page.eval("document.querySelector('#m-title')?.textContent === 'Ödev Çalışması' && document.querySelectorAll('.ptools .btn').length >= 2"));
  check("README description shown as literal text", await page.eval(`(document.querySelector('.m-sub')?.textContent ?? '').includes('<b id="${MARK}b">kalın</b>') && (document.querySelector('.m-sub')?.textContent ?? '').includes('ğüşöçı İĞÜŞÖÇ')`));
  check("hostile text never becomes markup (details)", await page.eval(`!document.querySelector('[id^="${MARK}"]') && window.${MARK} === undefined`));
  note("Project Details open time", `${detailMs} ms`);
  for (const tab of ["git", "runtime", "notes", "activity"]) {
    await go(page, `#/projects/${by("repo-app").id}/${tab}`); await sleep(700);
    check(`details tab "${tab}" renders`, await page.eval(`document.querySelector('[role=tab][aria-selected=true]')?.id === 'tab-${tab}' && !!document.querySelector('#panel > *')`));
  }
  await go(page, `#/projects/${by("repo-app").id}/runtime`); await sleep(2500);
  const rt = await invoke(page, "projects_get_runtime", { id: by("repo-app").id });
  check("runtime: nothing attributed without evidence", rt.processes.length === 0 && rt.containers.length === 0 && ["noVerified", "unknown", "partial"].includes(rt.state), rt.state);
  writeFileSync(join(OUT, "details-runtime.png"), await page.screenshot());
  const RAW_KEY = String.raw`/\b(pl|pd|proj|launch|errors\.projects)\.[a-zA-Z]+(\.[a-zA-Z]+)?\b/`;
  for (const [h, name] of [["#/projects", "gallery"], [`#/projects/${by("repo-app").id}`, "details"], [`#/projects/${by("repo-app").id}/git`, "git"]]) {
    await go(page, h); await sleep(900);
    const raw = await page.eval(`(document.querySelector('#view')?.innerText.match(${RAW_KEY}) ?? [null])[0]`);
    check(`no untranslated i18n key visible (${name})`, raw === null, raw ?? "");
  }
  check("no vertical scrollbar on the details tab bar", await page.eval("(() => { const t = document.querySelector('.mission--live .tabs'); return !t || getComputedStyle(t).overflowY === 'hidden' || t.scrollHeight <= t.clientHeight; })()"));
  await page.eval("document.documentElement.dataset.theme = 'light'");
  await go(page, "#/projects"); await sleep(900); writeFileSync(join(OUT, "gallery-light.png"), await page.screenshot());
  await go(page, `#/projects/${by("game").id}`); await sleep(900); writeFileSync(join(OUT, "details-light.png"), await page.screenshot());
  await page.eval("delete document.documentElement.dataset.theme");

  // ═════ records: notes, flags, persistence ═════
  group = "records";
  const id = by("game").id;
  await invoke(page, "projects_update", { id, patch: { favorite: true, archived: null, hidden: null, category: "Oyun", notes: "Not: ğüşöçı\nikinci satır" } });
  check("too long notes rejected", (await invokeErr(page, "projects_update", { id, patch: { favorite: null, archived: null, hidden: null, category: null, notes: "x".repeat(4001) } })) === "INVALID_INPUT");
  check("control characters in category rejected", (await invokeErr(page, "projects_update", { id, patch: { favorite: null, archived: null, hidden: null, category: "a\u0007", notes: null } })) === "INVALID_INPUT");
  await invoke(page, "projects_set_opened", { id });
  await quit(); ({ pid, page } = await start());
  const d = await invoke(page, "projects_get", { id });
  check("user fields + S interaction survive restart", d.summary.favorite && d.summary.category === "Oyun" && d.notes === "Not: ğüşöçı\nikinci satır" && d.summary.lastInteraction > 0);
  check("no rescan at start-up (records reused)", (await invoke(page, "projects_get_scan_status")).phase === "idle");
  await go(page, "#/home"); await until(page, "!!document.querySelector('#home-projects .cont')");
  check("Home strip shows the real favourite project", await page.eval("[...document.querySelectorAll('#home-projects .cont b')].some((b) => b.textContent === 'game')"));
  if (gitOk) {
    await invoke(page, "projects_update", { id: by("repo-app").id, patch: { favorite: true, archived: null, hidden: null, category: null, notes: null } });
    await go(page, "#/focus"); await sleep(300); await go(page, "#/home"); await until(page, "!!document.querySelector('#home-projects .hgit')", 6000);
    check("Home strip Git indicator (modified, from cache)", await page.eval("!!document.querySelector('#home-projects .hgit--modified')"));
  }

  // ═════ Island: shared project context (prototype capsule; native Island is Phase 13) ═════
  await go(page, `#/projects/${by("game").id}`); await until(page, "!!document.querySelector('.mission--live #m-title')");
  await page.eval(`document.querySelector('.island__cap')?.click()`); await sleep(300);
  await page.eval(`document.querySelector('.island [data-scn="workspace"]')?.click()`); await sleep(400);
  check("Island workspace capsule shows the project last opened from S", await page.eval(`(document.querySelector('.island__cap')?.getAttribute('aria-label') ?? '').includes('game')`));
  await page.eval(`document.querySelector('.island [data-scn="idle"]')?.click()`); await page.eval(`document.querySelector('.island__cap')?.click()`); await sleep(200);

  // ═════ launcher refusals (no program is started) ═════
  group = "launch";
  const tools = await invoke(page, "projects_list_tools", { id: by("game").id });
  check("tool list = closed set; folder + terminal always available", tools.find((t) => t.id === "folder")?.available && tools.find((t) => t.id === "terminal")?.available, tools.map((t) => `${t.id}:${t.available ? "y" : "n"}`).join(" "));
  const unity = tools.find((t) => t.id === "unity");
  check("Unity tool reflects the project's editor version (not installed here → unavailable with reason)", unity && (unity.available || unity.reason === "launch.reason.noEditorVersion"), unity?.reason ?? "available");
  check("missing tool cannot be launched", tools.some((t) => !t.available) ? (await invokeErr(page, "projects_open", { id: by("game").id, tool: tools.find((t) => !t.available).id })) !== "ACCEPTED" : true);

  // ═════ performance (Projects screen idle) ═════
  group = "perf";
  await go(page, "#/projects"); await until(page, "document.querySelectorAll('.pg--live .poster').length >= 6"); await sleep(3000);
  const c0 = cpuTree(pid), w0 = Date.now(); await sleep(10000); const c1 = cpuTree(pid);
  const cpu = ((c1 - c0) / 1e7) / ((Date.now() - w0) / 1000) / CORES * 100;
  note("Projects screen idle (10 s)", `CPU ${cpu.toFixed(2)} % (tree, all cores) · private WS ${mbTree(pid)} MB (tree)`);
  check("Projects screen idle CPU below 1 %", cpu < 1, `${cpu.toFixed(2)} %`);

  // ═════ remove root: S records only ═════
  group = "remove";
  const n = await invoke(page, "projects_remove_root", { id: root.id });
  check("removing the root deletes S's records only", n === expected.length && (await invoke(page, "projects_list")).length === 0, `${n}`);
  check("fixture folders unchanged by scan, Git reads and removal (content fingerprint)", snapshot(FIX) === FIX0);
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
rmSync(FIX, { recursive: true, force: true }); rmSync(OUTSIDE, { recursive: true, force: true });
writeFileSync(join(OUT, "qa-projects.json"), JSON.stringify(R, null, 2));
const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
console.log(`QA-projects: ${pass}/${pass + fail} passed · ${R.filter((r) => r.ok === null).length} info`);
process.exit(fail ? 1 : 0);
