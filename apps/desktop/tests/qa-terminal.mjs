// Phase 22 — S Terminal QA on the REAL release S.exe with real ConPTY shells. Isolated s-test-* data directory and one
// synthetic project in %TEMP%\s-test-term-*. Commands are typed only into cmd.exe (it keeps no history file) and only
// start the harmless Node fixture below; PowerShell and Git Bash are opened and closed without typing, so the user's
// shell history is not touched. The Windows clipboard is neither read nor written (paste uses a synthetic event).
// Only processes this run started are ended. usage: node apps/desktop/tests/qa-terminal.mjs
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ps, mb, ROOT, TEST_DATA, freshTestData, productionFingerprint, cleanupTestData, tmpCopyDir, rmDir } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase22"); mkdirSync(OUT, { recursive: true });
const PORT = 9301;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info !== "" ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).catch((e) => { throw new Error(${lit(cmd)} + ": " + (e?.messageKey ?? e)); })`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => "REJECTED:" + (typeof e === "string" ? e.slice(0, 90) : e.messageKey || e.code || ""))`, true);
const until = async (fn, ms = 15000, step = 80) => { const t = Date.now(); while (Date.now() - t < ms) { try { const v = await fn(); if (v) return v; } catch { /* busy */ } await sleep(step); } return false; };
const MARK = "zzterm-gizli-4417";

// ── synthetic project with a harmless interactive program ──
const FIX = tmpCopyDir("s-test-term-"); const PROJ = join(FIX, "zz-terminal"); mkdirSync(PROJ);
writeFileSync(join(PROJ, "package.json"), JSON.stringify({ name: "zz-terminal", version: "1.0.0", private: true }));
writeFileSync(join(PROJ, "fix.cjs"), `
const { spawn } = require("node:child_process"); const fs = require("node:fs"); const m = process.argv[2]; const w = (s) => process.stdout.write(s);
if (m === "look") { w("\\x1b[31mKIRMIZI\\x1b[0m \\x1b[1;32mYESIL\\x1b[0m\\r\\n"); w("ğüşiöçİıĞÜŞÖÇ 漢字 €\\r\\n"); w("AAAAA\\x1b[5D\\x1b[2CXX\\r\\n"); w("tty=" + process.stdout.isTTY + " cols=" + process.stdout.columns + "\\r\\n"); }
if (m === "ask") { const r = require("node:readline").createInterface({ input: process.stdin, output: process.stdout }); r.question("ad? ", (a) => { w("merhaba:" + a + ":" + a.length + "\\r\\n"); r.close(); process.exit(7); }); }
if (m === "size") { w("boyut " + process.stdout.columns + "x" + process.stdout.rows + "\\r\\n"); let z = process.stdout.columns; setInterval(() => { process.stdout._refreshSize(); if (process.stdout.columns !== z) { z = process.stdout.columns; w("yeni " + z + "x" + process.stdout.rows + "\\r\\n"); } }, 200); }
if (m === "loop") { w("dongu\\r\\n"); setInterval(() => {}, 1000); }
if (m === "evil") { w("\\x1b]52;c;" + Buffer.from("${MARK}").toString("base64") + "\\x07"); w("\\x1b]0;SAHTE BASLIK\\x07"); w("\\x1b]8;;https://example.invalid/\\x07BAGLANTI\\x1b]8;;\\x07"); w("\\x1b[6n\\x1b[c"); w("\\r\\nevil-bitti\\r\\n"); }
if (m === "flood") { const l = "0123456789".repeat(10) + "\\r\\n"; const b = l.repeat(1000); let n = 0; const go = () => { if (n++ < 300) process.stdout.write(b, go); else w("flood-bitti\\r\\n"); }; go(); }
if (m === "tick") { let n = 0; setInterval(() => { fs.writeFileSync("tick.txt", String(++n)); w("tik " + n + "\\r\\n"); }, 250); }
if (m === "child") { const c = spawn(process.execPath, ["-e", "setInterval(()=>{},1000)"], { detached: true, stdio: "ignore", windowsHide: true }); c.unref(); fs.writeFileSync("child.txt", String(c.pid)); w("cocuk-basladi\\r\\n"); process.exit(0); }
`);

freshTestData();
let pid = 0, page = null, term = null;
async function start() {
  ({ pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: FIX } }));
  await waitTitle(pid, "S · ", 25000); page = await attach(PORT, 20000);
  await until(() => page.eval("!!document.querySelector('#view > *')"));
}
async function ended(pids, n = 80) { let left = pids; for (let i = 0; i < n && left.length; i++) { await sleep(150); left = alive(pids); } return left; }
const shut = () => { for (const p of [page, term]) try { p?.close(); } catch { /* */ } page = term = null; };
async function quit() {
  if (!pid) return []; const pids = tree(pid).map((x) => x.pid);
  page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  const left = await ended(pids); shut(); if (!left.length) pid = 0; return left;
}
async function kill() { if (!pid) return []; const pids = tree(pid).map((x) => x.pid); ps(`Stop-Process -Id ${pid} -Force -ErrorAction SilentlyContinue; exit 0`); const left = await ended(pids); shut(); pid = 0; return left; }
const list = () => invoke(page, "terminal_list");
const one = async (id) => (await list()).find((s) => s.id === id);
const open = (shell, projectId = null) => invoke(page, "terminal_open", { request: { shell, projectId, distro: null, venv: null }, cols: 100, rows: 30 });
/** what the terminal window draws in a pane */
const screen = (i = 0) => term.eval(`[...document.querySelectorAll(".tw-pane")][${i}]?.querySelector(".xterm-rows")?.innerText.replace(/\\u00a0/g, " ") ?? ""`);
const shows = (s, ms = 12000, i = 0) => until(async () => { const x = await screen(i); return (s instanceof RegExp ? s.exec(x) : x.includes(s)) || false; }, ms, 60);
const focusPane = (i = 0) => term.eval(`document.querySelectorAll(".tw-pane")[${i}]?.querySelector("textarea")?.focus()`);
const enter = () => term.key("Enter", { keyCode: 13, text: "\r" });
/** real input events of the terminal window, like a keyboard */
const type = async (s, i = 0) => { await focusPane(i); await term.send("Input.insertText", { text: s }); await sleep(60); await enter(); };
const ctrl = (k, shift = false) => term.key(k, { code: `Key${k.toUpperCase()}`, modifiers: 2 + (shift ? 8 : 0), keyCode: k.toUpperCase().charCodeAt(0) });
const tclick = (sel) => term.eval(`(() => { const e = document.querySelector(${lit(sel)}); if (!e) return false; e.click(); return true; })()`);
const paste = (text) => term.eval(`(() => { const d = new DataTransfer(); d.setData("text/plain", ${lit(text)}); const a = document.querySelector(".tw-pane textarea"); a.focus(); a.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true, cancelable: true })); })()`);
const clipSeq = () => ps(`Add-Type -Name C -Namespace Q -MemberDefinition '[DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();'; [Q.C]::GetClipboardSequenceNumber()`);
/** S's own processes (S.exe + WebView2) and what the user runs inside terminals, counted separately */
const mem = () => { const t = tree(pid); const own = t.filter((x) => /^(S|msedgewebview2)\.exe$/i.test(x.name)); const sum = (l) => mb(l.reduce((a, x) => a + x.priv, 0)); return { s: mb(t.find((x) => x.pid === pid)?.priv ?? 0), own: sum(own), user: sum(t.filter((x) => !own.includes(x))), cpu: own.reduce((a, x) => a + x.cpu100ns, 0) / 1e7, n: own.length }; };
const idleCpu = async (s = 15) => { const a = mem(); await sleep(s * 1000); const b = mem(); return { ...b, pct: ((b.cpu - a.cpu) / s) * 100 }; };

try {
  await start();
  group = "closed";
  check("no terminal, no terminal window and no shell process after start", (await list()).length === 0 && !tree(pid).some((x) => /cmd|powershell|conhost|OpenConsole/i.test(x.name)) && !(await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).some((x) => x.url.includes("terminal.html")));
  await sleep(5000); const base = await idleCpu(); note("S without terminals, 15 s", `S.exe ${base.s} MB, S tree ${base.own} MB, CPU ${base.pct.toFixed(2)} % of one core`);
  await invoke(page, "projects_pick_root", { kind: "parent" });
  const proj = await until(async () => (await invoke(page, "projects_list")).find((p) => p.name === "zz-terminal")); check("synthetic project registered", !!proj);

  group = "shells";
  const sh = await invoke(page, "terminal_list_shells"); const av = Object.fromEntries(sh.shells.map((s) => [s.shell, s.available]));
  check("every shell is listed with its real state", ["powerShell", "pwsh", "cmd", "gitBash", "wsl"].every((k) => k in av) && sh.shells.every((s) => s.available || s.reason), JSON.stringify(av));
  for (const k of ["pwsh", "wsl"]) if (!av[k]) check(`${k} is not installed here: opening it is refused, nothing else starts`, (await invokeErr(page, "terminal_open", { request: { shell: k, projectId: null, distro: null, venv: null }, cols: 80, rows: 24 })).startsWith("REJECTED:dev."));

  group = "start";
  const t0 = Date.now(); const a = await open("cmd", proj.id); term = await attach(PORT, 20000, "terminal");
  check("cmd opens in the project folder", await shows(/zz-terminal>/), `${Date.now() - t0} ms until the prompt was drawn (window included)`);
  check("session facts: shell, project, running, start time", a.shell === "cmd" && a.projectId === proj.id && a.state === "running" && a.startedAt > 0, JSON.stringify(a).slice(0, 200));
  await type('%SystemRoot%\\System32\\whoami.exe /groups | findstr /c:"S-1-16-" && echo seviye-bitti'); await shows(/S-1-16-\d+[\s\S]*seviye-bitti/); const lvl = /S-1-16-(\d{4,5})(?=\s|[A-ZM])/.exec((await screen()).replace(/\n/g, ""))?.[1];
  check("the shell runs with medium integrity (normal user rights, not elevated)", lvl === "8192", lvl);

  group = "boundary";
  const attachErr = await invokeErr(page, "terminal_attach", { id: a.id });
  check("the main window cannot attach, read, write or resize", attachErr.startsWith("REJECTED") && (await invokeErr(page, "terminal_write", { id: a.id, lease: "x", data: "echo no\r" })).startsWith("REJECTED") && (await invokeErr(page, "terminal_read", { id: a.id, lease: "x" })).startsWith("REJECTED") && (await invokeErr(page, "terminal_resize", { id: a.id, lease: "x", cols: 50, rows: 20 })).startsWith("REJECTED"), attachErr);
  const isl = await attach(PORT, 4000, "island").catch(() => null);
  if (isl) { check("the Island window cannot list, open or write", (await invokeErr(isl, "terminal_list")).startsWith("REJECTED") && (await invokeErr(isl, "terminal_open", { request: { shell: "cmd", projectId: null, distro: null, venv: null }, cols: 80, rows: 24 })).startsWith("REJECTED") && (await invokeErr(isl, "terminal_write", { id: a.id, lease: "x", data: "x" })).startsWith("REJECTED")); isl.close(); } else note("Island window", "not open in this run");
  check("inside the terminal window a guessed or old lease is refused", (await invokeErr(term, "terminal_write", { id: a.id, lease: "0".repeat(32), data: "echo no\r" })) === "REJECTED:term.err.lease" && (await invokeErr(term, "terminal_write", { id: "yok", lease: "0", data: "x" })).startsWith("REJECTED"));
  check("a request cannot carry a command, program or folder", (await invokeErr(page, "terminal_open", { request: { shell: "cmd", projectId: proj.id, distro: null, venv: null, command: "calc" }, cols: 80, rows: 24 })).startsWith("REJECTED") && (await invokeErr(page, "terminal_open", { request: { shell: "calc.exe", projectId: null, distro: null, venv: null }, cols: 80, rows: 24 })).startsWith("REJECTED") && (await list()).length === 1);
  check("the terminal window has no access to other commands", (await invokeErr(term, "projects_list")).startsWith("REJECTED") && (await invokeErr(term, "developer_list_runs", { project: null })).startsWith("REJECTED") && (await invokeErr(term, "assistant_send", { input: {} })).startsWith("REJECTED"));
  check("nothing of this reached the shell", !/echo no/.test(await screen()));

  group = "interactive";
  await type("node fix.cjs look");
  check("a program sees a real terminal", !!(await shows(/tty=true cols=\d+/)), (await shows(/tty=\S+ cols=\d+/))?.[0]);
  const sc = await screen();
  check("Turkish, CJK and symbols are drawn correctly", sc.includes("ğüşiöçİıĞÜŞÖÇ 漢字 €"));
  check("cursor movement is applied", sc.includes("AAXXA"));
  const col = await term.eval(`(() => { const f = (s) => { const e = [...document.querySelectorAll(".xterm-rows span")].find((x) => x.textContent.includes(s)); return e ? getComputedStyle(e).color : ""; }; return [f("KIRMIZI"), f("YESIL")]; })()`);
  check("ANSI colours are drawn", col[0] && col[1] && col[0] !== col[1], col.join(" / "));
  await type("node fix.cjs ask"); await shows("ad? "); await type("Şükrü İğne");
  check("typed Turkish text reaches the program unchanged", !!(await shows("merhaba:Şükrü İğne:10")));
  await type("echo kod=%errorlevel%"); check("exit code of the program is visible to the shell", !!(await shows("kod=7")));
  await type("node fix.cjs loop"); await shows("dongu");
  const prog = await until(async () => (await one(a.id)).programs.some((p) => /node/i.test(p)) && one(a.id)); check("the running program is reported", !!prog, prog?.programs?.join());
  await focusPane(); await ctrl("c"); check("Ctrl+C ends the program, not the shell", !!(await until(async () => !(await one(a.id)).programs.some((p) => /node/i.test(p)))) && (await one(a.id)).state === "running");

  group = "size";
  await type("node fix.cjs size"); const s1 = await shows(/boyut (\d+)x(\d+)/);
  await ctrl("d", true); await until(() => term.eval("!!document.querySelector('dialog[open] form[data-open]')"));
  await term.eval(`(() => { const d = document.querySelector("dialog[open]"); d.querySelector("[name=shell]").value = "cmd"; d.querySelector("form").requestSubmit(); })()`);
  check("split view shows two live terminals", !!(await until(() => term.eval("document.querySelectorAll('.tw-pane .xterm').length === 2"))) && (await list()).length === 2);
  const s2 = await until(async () => { const m = [...(await screen(0)).matchAll(/yeni (\d+)x(\d+)/g)]; return m.length > 0 && m.at(-1); });
  check("the program is told the new size", s2 && Number(s2[1]) < Number(s1[1]), `${s1?.[0]} → ${s2?.[0]}`);
  await focusPane(0); await ctrl("c"); await sleep(400);
  const b = (await list()).find((s) => s.id !== a.id);
  await type("echo ikinci-bolme", 1); check("input goes to the focused pane only", !!(await shows("ikinci-bolme", 8000, 1)) && !(await screen(0)).includes("ikinci-bolme"));
  await ctrl("d", true); check("closing the split keeps both sessions, one renderer", !!(await until(() => term.eval("document.querySelectorAll('.tw-pane .xterm').length === 1"))) && (await list()).filter((s) => s.state === "running").length === 2);

  group = "untrusted output";
  await tclick(`[data-tab="${a.id}"]`); await sleep(400); const c0 = clipSeq(); await type("node fix.cjs evil"); await shows("evil-bitti"); await sleep(500);
  check("a program cannot write the Windows clipboard (OSC 52)", clipSeq() === c0);
  check("a program cannot rename the tab or the window", (await one(a.id)).title !== "SAHTE BASLIK" && !(await term.eval("document.title + document.querySelector('.tw-tabs').textContent")).includes("SAHTE"));
  check("links of a program are text, nothing opens", (await screen()).includes("BAGLANTI") && (await term.eval("location.pathname")).includes("terminal.html"));

  group = "paste";
  await paste("echo tek-satir\u001b[201~\u0003"); await sleep(300); const p1 = await screen();
  check("one line is inserted without running; control characters are removed", p1.includes("echo tek-satir[201~") && !(await term.eval("!!document.querySelector('dialog[open]')")));
  await term.key("Escape", { keyCode: 27 }); await sleep(200);
  await paste("echo coklu-1\r\necho coklu-2\r\n"); await until(() => term.eval("!!document.querySelector('dialog[open]')"));
  check("several lines are shown first and nothing is typed yet", (await term.eval("document.querySelector('dialog[open]')?.textContent ?? ''")).includes("echo coklu-2") && !(await screen()).includes("coklu-1"));
  await term.eval(`document.querySelector("dialog[open] button[value='']").click()`); await sleep(300); check("cancelling pastes nothing", !(await screen()).includes("coklu-1"));
  await paste("echo coklu-1\r\necho coklu-2\r\n"); await until(() => term.eval("!!document.querySelector('dialog[open]')")); await term.eval(`document.querySelector("dialog[open] .tw-pri").click()`);
  check("confirming pastes both lines", !!(await shows(/coklu-2\s+coklu-2|echo coklu-2[\s\S]*coklu-2/)));

  group = "studio";
  await ctrl("f", true); await term.eval(`(() => { const i = document.querySelector(".tw-find input"); i.value = "coklu-2"; i.form.requestSubmit(); })()`); await sleep(300);
  check("search finds text", (await term.eval("document.querySelector('.tw-find [role=status]').textContent")) === ""); await term.eval(`(() => { const i = document.querySelector(".tw-find input"); i.value = "olmayan-metin-9"; i.form.requestSubmit(); })()`); await sleep(200);
  check("search reports no match", (await term.eval("document.querySelector('.tw-find [role=status]').textContent")).length > 0); await tclick("[data-a=findClose]");
  await invoke(term, "terminal_rename", { id: a.id, title: "Deneme <b>" }); check("rename is shown as plain text", !!(await until(() => term.eval(`document.querySelector('[data-tab="${a.id}"]').textContent.includes("Deneme <b>")`))));
  const st0 = await invoke(term, "terminal_get_settings"); await invoke(term, "terminal_set_settings", { settings: { ...st0, fontSize: 18, colors: "light", scrollback: 300 } });
  check("font size and colours apply to the open terminal", !!(await until(() => term.eval("document.documentElement.dataset.theme === 'light'"))) && !!(await until(() => term.eval("parseFloat(getComputedStyle(document.querySelector('.xterm-rows')).fontSize) === 18"))));
  writeFileSync(join(OUT, "terminal-light.png"), await term.screenshot());
  await invoke(term, "terminal_set_settings", { settings: { ...st0, fontSize: 13, colors: "dark", scrollback: 5000 } }); await sleep(500); writeFileSync(join(OUT, "terminal-dark.png"), await term.screenshot());
  await focusPane(); await ctrl("p", true); check("command palette lists actions and sessions", (await until(() => term.eval("document.querySelectorAll('.tw-pal [role=option]').length"))) > 10);
  await term.eval("document.querySelector('.tw-pal').close()"); await sleep(200);

  group = "share";
  await focusPane(); await type(`echo ${MARK}`); await shows(MARK);
  check("sharing is limited and belongs to the terminal window", (await invokeErr(term, "terminal_share", { text: "x".repeat(4001) })).startsWith("REJECTED") && (await invokeErr(page, "terminal_share", { text: "x" })).startsWith("REJECTED") && (await invokeErr(term, "terminal_take_share")).startsWith("REJECTED"));
  await invoke(term, "terminal_share", { text: "secilen-metin-33" });
  check("shared text only fills the Assistant box; nothing is sent", !!(await until(() => page.eval("[...document.querySelectorAll('textarea')].some((x) => x.value.includes('secilen-metin-33'))"))) && (await page.eval("!document.querySelector('.asl-msg, [data-msg]')")));
  check("the shared text is handed over once", !(await invoke(page, "terminal_take_share")));

  group = "background";
  await page.eval("location.hash = '#/home'"); await tclick(`[data-tab="${b.id}"]`); await sleep(300);
  // b was opened without a project: it has no fixture, so a goes to the background with a program
  await tclick(`[data-tab="${a.id}"]`); await sleep(300); await type("node fix.cjs tick"); await shows("tik 2");
  await tclick(`[data-tab="${b.id}"]`); await sleep(500); const n1 = Number(readFileSync(join(PROJ, "tick.txt"), "utf8")); await sleep(1500);
  check("a hidden tab keeps running without a renderer", Number(readFileSync(join(PROJ, "tick.txt"), "utf8")) > n1 && (await term.eval("document.querySelectorAll('.xterm').length")) === 1 && !(await one(a.id)).attached);
  await invoke(term, "terminal_close_window", { end: false }).catch(() => {}); term.close(); term = null;
  const winGone = await until(async () => !(await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).some((x) => x.url.includes("terminal.html")));
  const n2 = Number(readFileSync(join(PROJ, "tick.txt"), "utf8")); await sleep(1200);
  check("closing the window with 'keep running' removes the renderer, programs continue", winGone && Number(readFileSync(join(PROJ, "tick.txt"), "utf8")) > n2 && (await list()).length === 2);
  await page.eval("location.hash = '#/developer/terminal'"); check("the hub shows sessions that run in the background", !!(await until(() => page.eval(`document.querySelector('[data-term="${a.id}"]')?.textContent.match(/arka planda|background/)?.[0]`))));
  await invoke(page, "terminal_show", { id: a.id }); term = await attach(PORT, 20000, "terminal");
  check("showing it again replays the recent output", !!(await shows(/tik \d+/))); await focusPane(); await ctrl("c"); await sleep(500);

  group = "output limits";
  const m0 = mem(); const f0 = Date.now(); await type("node fix.cjs flood"); const ui = []; let done = false;
  const w = (async () => { while (!done) { const x = performance.now(); await term.eval("new Promise((r) => requestAnimationFrame(() => r(1)))", true); ui.push(performance.now() - x); await sleep(60); } })();
  const fl = await shows("flood-bitti", 120000); done = true; await w; const ms = Date.now() - f0; await sleep(4000); const m1 = mem();
  check("30 MB of output arrives to the end and the window stays responsive", !!fl && Math.max(...ui) < 1500, `${ms} ms, slowest frame ${Math.round(Math.max(...ui))} ms`);
  check("memory of S stays bounded", m1.s - m0.s < 30, `S.exe ${m0.s} → ${m1.s} MB, S tree ${m0.own} → ${m1.own} MB`);

  group = "performance";
  const i1 = await idleCpu(); note("terminal window, 2 idle sessions, 15 s", `S.exe ${i1.s} MB, S tree ${i1.own} MB (without terminals ${base.own}), user programs ${i1.user} MB, CPU ${i1.pct.toFixed(2)} % of one core`);
  const extra = []; for (let i = 0; i < 3; i++) extra.push(await open("cmd", proj.id)); await sleep(2000); const i2 = await idleCpu(); note("5 idle sessions, 15 s", `S.exe ${i2.s} MB, S tree ${i2.own} MB, user programs ${i2.user} MB, CPU ${i2.pct.toFixed(2)} % of one core`);
  for (const e of extra) await invoke(page, "terminal_close", { id: e.id });

  group = "other shells";
  for (const k of ["powerShell", "gitBash"]) if (av[k]) { const s = await open(k, proj.id); const ok = await shows(k === "gitBash" ? /\$\s*$/m : /PS .*zz-terminal>/, 25000); check(`${k} starts in the project folder and draws its prompt`, !!ok); const r = await invoke(page, "terminal_close", { id: s.id }); check(`${k} closes on request, without force`, r.ended && !r.forceToken); }

  group = "closing";
  await tclick(`[data-tab="${a.id}"]`); await sleep(300); await type("node fix.cjs loop"); await shows("dongu"); await until(async () => (await one(a.id)).programs.length);
  await ctrl("w", true); check("closing with an active program asks first and names it", !!(await until(() => term.eval("/node/i.test(document.querySelector('dialog[open]')?.textContent ?? '')"))));
  await term.eval(`document.querySelector("dialog[open] button[value='']").click()`); await sleep(200); check("cancelling keeps it running", (await one(a.id)).programs.some((p) => /node/i.test(p))); await focusPane(); await ctrl("c"); await sleep(400);
  await type("node fix.cjs child"); await shows("cocuk-basladi"); const kid = Number(readFileSync(join(PROJ, "child.txt"), "utf8")); check("a detached child belongs to the session", alive([kid]).length === 1);
  const r1 = await invoke(page, "terminal_close", { id: a.id });
  check("a child that survives the normal close needs separate approval", !r1.ended && /^[0-9a-f]{32,}$/.test(r1.forceToken ?? "") && alive([kid]).length === 1, JSON.stringify(r1).slice(0, 80));
  check("the force token works once and only as issued", (await invokeErr(page, "terminal_execute_kill", { token: "0".repeat(32) })).startsWith("REJECTED") && (await invokeErr(page, "terminal_execute_kill", { token: r1.forceToken })) === "ACCEPTED" && (await invokeErr(page, "terminal_execute_kill", { token: r1.forceToken })).startsWith("REJECTED"));
  check("no orphan is left", (await ended([kid], 20)).length === 0);
  const e = await open("cmd", proj.id); await until(() => term.eval(`!!document.querySelector('.tw-pane[data-id="${e.id}"] .xterm')`)); await shows(/zz-terminal>/); await type("exit 5"); const ex = await until(async () => { const s = await one(e.id); return s?.state === "exited" && s; }); check("the shell's own exit code is kept", ex?.exitCode === 5, ex?.exitCode);

  group = "module";
  check("the module cannot be switched off while a terminal runs", (await invokeErr(page, "modules_set_enabled", { id: "terminal", enabled: false })) === "REJECTED:errors.module.busy");
  for (const s of await list()) await invoke(page, "terminal_close", { id: s.id }).catch(() => {});
  await until(async () => !(await list()).some((s) => s.state !== "exited")); const off = await invokeErr(page, "modules_set_enabled", { id: "terminal", enabled: false });
  check("switched off: window gone, opening refused", off === "ACCEPTED" && (await invokeErr(page, "terminal_open", { request: { shell: "cmd", projectId: null, distro: null, venv: null }, cols: 80, rows: 24 })) === "REJECTED:errors.module.off" && !!(await until(async () => !(await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).some((x) => x.url.includes("terminal.html")))), off);
  term = null; check("switched on again: works without a restart", (await invokeErr(page, "modules_set_enabled", { id: "terminal", enabled: true })) === "ACCEPTED" && (await open("cmd", proj.id)).state === "running");
  await sleep(1000); const z0 = await list(); for (const s of z0) await invoke(page, "terminal_close", { id: s.id }).catch(() => {});
  term = await attach(PORT, 8000, "terminal").catch(() => null); if (term) { await invoke(term, "terminal_close_window", { end: true }).catch(() => {}); term.close(); term = null; }
  await sleep(8000); const z = await idleCpu(); note("after all terminals closed, 15 s", `S.exe ${z.s} MB, S tree ${z.own} MB (before the first terminal ${base.own}), CPU ${z.pct.toFixed(2)} % of one core, user programs ${z.user} MB`); check("no shell process is left after closing", z.user === 0, `${z.user} MB`);

  group = "quit";
  await invoke(page, "terminal_set_settings", { settings: { ...st0, askOnQuit: false } }); const q1 = await open("cmd", proj.id); term = await attach(PORT, 20000, "terminal"); await shows(/zz-terminal>/); await type("node fix.cjs tick"); await shows("tik 1"); check("a program runs when S quits", (await one(q1.id)).state === "running");
  const l1 = await quit(); check("quitting S (user chose not to be asked) ends its terminals, no orphan", l1.length === 0, `${l1.length} left`);
  await start(); await invoke(page, "terminal_set_settings", { settings: { ...st0, askOnQuit: false } }); await open("cmd", proj.id); term = await attach(PORT, 20000, "terminal"); await shows(/zz-terminal>/); await type("node fix.cjs child"); await shows("cocuk-basladi"); const kidQ = Number(readFileSync(join(PROJ, "child.txt"), "utf8"));
  const lq = await quit(); check("quitting S also ends a background program without a window", lq.length === 0 && (await ended([kidQ], 20)).length === 0);
  await start(); await open("cmd", proj.id); term = await attach(PORT, 20000, "terminal"); await shows(/zz-terminal>/); await type("node fix.cjs tick"); await shows("tik 1"); const tr = tree(pid).map((x) => x.pid);
  await kill(); check("S killed: the shell and its console program end with the pseudoconsole", (await ended(tr, 40)).length === 0);

  group = "privacy";
  const hit = []; const walk = (d) => { for (const n of readdirSync(d)) { const p = join(d, n); if (n === "EBWebView") continue; if (statSync(p).isDirectory()) walk(p); else if (readFileSync(p).includes(MARK) || readFileSync(p).includes(Buffer.from(MARK, "utf16le"))) hit.push(n); } }; walk(TEST_DATA);
  check("nothing typed or printed is in S's database, logs or settings", hit.length === 0, hit.join());
  const wv = []; const walk2 = (d) => { for (const n of readdirSync(d)) { const p = join(d, n); try { if (statSync(p).isDirectory()) walk2(p); else if (readFileSync(p).includes(MARK)) wv.push(n); } catch { /* locked */ } } }; if (existsSync(join(TEST_DATA, "EBWebView"))) walk2(join(TEST_DATA, "EBWebView"));
  check("nor in the WebView2 profile", wv.length === 0, wv.join());
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 4).join(" | "));
} finally {
  await kill().catch(() => {});
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  cleanupTestData(); rmDir(FIX);
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-terminal.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-terminal: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
