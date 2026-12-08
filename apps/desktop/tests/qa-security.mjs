// Phase 03S — security QA on the REAL release S.exe (Windows, WebView2), isolated s-test-* data directory.
// Synthetic hostile data is written through the app's own validated IPC (state_set) into the TEST database only;
// the user's S folder is never opened (fingerprinted before/after). Checks: stored markup is rendered as text,
// no injected element appears, hostile data triggers no native command, the release CSP is enforced, and the
// native navigation guard keeps the window on the bundled frontend.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ROOT, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase03s"); mkdirSync(OUT, { recursive: true });
const PORT = 9244;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`, true);
const lit = (v) => JSON.stringify(v);
const until = async (p, expr, ms = 10000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${JSON.stringify(h)}`);

let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(page, "!!document.querySelector('#view > *')");
  cur = { pid, page };
  return cur;
}
async function quit() {
  if (!cur) return [];
  const pids = tree(cur.pid).map((x) => x.pid);
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 40 && left.length; i++) { await sleep(150); left = alive(pids); }
  cur.page.close(); cur = null; return left;
}

// every element id/attribute a successful injection would create
const MARK = "pwn03s";
const noInjected = (p) => p.eval(`!document.querySelector('[id^="${MARK}"]') && window.${MARK} === undefined`);

freshTestData();
try {
  // ═════ 1. stored hostile data → text, never markup ═════
  group = "stored-data";
  // Phase 09+: the native Automation Studio is the live engine (the prototype's s-automations-v1 store is not shown in
  // the desktop app). Hostile strings go through the engine's own validated IPC; ids are engine-generated.
  let { page } = await start();
  const POL = { cooldownS: 60, timeoutS: 900 };
  const draft = (name, nodes, edges, description = "qa") => ({ id: null, baseVersion: null, name, description, enabled: false, graph: { nodes, edges }, policy: POL });
  const rej = (d) => page.eval(`window.__TAURI_INTERNALS__.invoke("automation_save", { draft: ${lit(d)} }).then(() => "ACCEPTED", () => "REJECTED")`, true);
  const T = { id: "n1", x: 40, y: 40, spec: { type: "manual" } }, A = { id: "n2", x: 320, y: 40, spec: { type: "notify", text: `<i id=${MARK}f>hi</i>` } };
  // the engine caps names at 60 characters; the markup still has to come back as visible text
  const LIVE_NAME = `<img src=x id=${MARK}a onerror=1> Şirket İşleri ğüşöçı İĞÜŞÖÇ`;
  const hostileDraft = draft(LIVE_NAME, [T, A], [{ id: "e1", from: "n1", to: "n2", port: "next" }], `"><b id=${MARK}d>bold</b>`);
  const saved = await page.eval(`window.__TAURI_INTERNALS__.invoke("automation_save", ${lit({ draft: hostileDraft })}).catch((e) => ({ error: e.messageKey || String(e), detail: e.detail || e.field || null }))`, true);
  if (saved.error) throw new Error(`automation_save refused: ${saved.error} ${saved.detail ?? ""}`);
  const wid = saved.workflow.id;
  check("synthetic hostile workflow saved through the engine's validated IPC (isolated test DB)", /^wf[0-9a-f]{16}$/.test(wid), wid);
  check("unsafe node id rejected by the engine", (await rej(draft("x", [{ ...T, id: `n1"><svg id=${MARK}c>` }, A], [{ id: "e1", from: `n1"><svg id=${MARK}c>`, to: "n2", port: "next" }]))) === "REJECTED");
  check("unsafe edge id rejected by the engine", (await rej(draft("x", [T, A], [{ id: `e"><i id=${MARK}g>`, from: "n1", to: "n2", port: "next" }]))) === "REJECTED");
  // record every IPC command issued while hostile data is rendered
  await page.eval(`(() => { const i = window.__TAURI_INTERNALS__; const orig = i.invoke.bind(i); window.__cmds = []; i.invoke = (c, a, o) => { window.__cmds.push(c); return orig(c, a, o); }; })()`);
  for (const view of ["editor", "list", "runs"]) {
    await go(page, `#/automations/${view}/${wid}`);
    await until(page, "!!document.querySelector('.au')");
    await sleep(500);
    check(`automations/${view}: no injected element or handler`, await noInjected(page));
  }
  await go(page, `#/automations/editor/${wid}`); await until(page, `!!document.querySelector('.au-flow[data-flow="${wid}"]')`); await sleep(300);
  const shown = await page.eval(`document.querySelector('.au-flow[data-flow="${wid}"] b')?.textContent ?? ""`);
  check("hostile name shown literally as text (markup characters visible)", shown.includes(`<img src=x id=${MARK}a`), shown.slice(0, 80));
  check("Turkish characters intact", shown.includes("Şirket İşleri ğüşöçı İĞÜŞÖÇ"));
  check("edge rendered with the engine's id only", await page.eval(`document.querySelectorAll('[data-edge]').length === 1 && !!document.querySelector('[data-edge="e1"]')`));
  // select the node whose parameter holds markup, open its panel
  await page.eval(`document.querySelector('.au-node[data-node="n2"]')?.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }))`);
  await page.eval(`document.querySelector('[data-pick="n2"]')?.click()`); await sleep(300);
  check("node parameter with markup stays text in the panel", await noInjected(page));
  await page.eval(`document.querySelector('[data-act="dry"]')?.click()`); await sleep(1500);
  check("dry run over hostile data injects nothing", await noInjected(page));
  const cmds = await page.eval("window.__cmds");
  const DANGEROUS = ["app_quit", "app_close_main", "state_clear", "settings_reset", "settings_set", "system_clear_history"];
  check("hostile data triggered no destructive/privileged native command", !cmds.some((c) => DANGEROUS.includes(c)), [...new Set(cmds)].join(", ") || "none");
  writeFileSync(join(OUT, "automations-hostile.png"), await page.screenshot());

  // ═════ 2. DOM state values read back from <select> are allow-listed ═════
  group = "dom-values";
  // Phase 06: native #/storage is the live File Universe (no demo-state selector); hostile file names on it are covered by qa-storage.mjs
  // Phase 07: native #/ai is the live AI Center (no demo-state selector); hostile provider strings on it are covered by qa-ai.mjs
  // Phase 08: native #/knowledge is the live screen — it has no demo load-state switch to forge (its hostile-content
  // rendering is covered by qa-knowledge.mjs); the demo switch is still checked where it exists.
  await go(page, "#/knowledge"); await until(page, "!!document.querySelector('.know.kl')", 6000);
  check("#/knowledge (live): no demo load-state switch to forge", await page.eval(`!!document.querySelector(".know.kl") && !document.querySelector("[data-demo-state]")`));
  // Phase 10: native #/timeline is the live Timeline (no demo load-state switch); hostile subjects on it are rendered
  // as React text — a hostile Focus plan title is checked here end to end through the engine's IPC.
  await go(page, "#/timeline/day"); await until(page, "!!document.querySelector('.tl[data-live]')", 8000);
  check("#/timeline (live): no demo load-state switch to forge", await page.eval(`!!document.querySelector(".tl[data-live]") && !document.querySelector("[data-demo-state]")`));
  const dk = (() => { const d = new Date(); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; })();
  await invoke(page, "focus_save_plan", { input: { day: dk, title: `<img src=x id=${MARK}h onerror="window.${MARK}=1"> Ş`, plannedMin: 25, mode: "pomodoro" } });
  await go(page, "#/focus"); await until(page, "!!document.querySelector('#fo-studio .fs-list .fs-t')", 8000);
  check("#/focus (live): hostile plan title shown literally, nothing injected", (await page.eval(`document.querySelector('#fo-studio .fs-t')?.textContent ?? ""`)).includes(`<img src=x id=${MARK}h`) && (await noInjected(page)));

  // ═════ 2b. URL parameters (same-origin reload with a query) are allow-listed ═════
  group = "url-params";
  // Home shows the hostile Focus plan title saved above (marker "h") as plain text; the URL markers (u, v) may appear nowhere
  for (const qs of [`lang=${encodeURIComponent(`en" id="${MARK}u`)}`, `theme=${encodeURIComponent(`"><img id=${MARK}v src=x>`)}`, "dock=right", "motion=fast"]) {
    await page.eval(`location.replace(location.origin + "/index.html?${qs}#/home")`).catch(() => {});
    await sleep(1200); await until(page, "!!document.querySelector('#view > *')");
    const r = await page.eval(`({ lang: document.documentElement.lang, theme: document.documentElement.dataset.theme ?? "system", dock: document.documentElement.dataset.dock, motion: document.documentElement.dataset.motion ?? "system", injected: !!document.querySelector('[id^="${MARK}"]') || window.${MARK} !== undefined || ["${MARK}u", "${MARK}v"].some((m) => document.documentElement.outerHTML.includes(m)) || [...document.querySelectorAll("*")].some((e) => [...e.attributes].some((x) => (x.name + x.value).includes("${MARK}"))) })`);
    check(`unsupported/hostile ?${qs.split("=")[0]} ignored, nothing injected`, !r.injected && ["tr", "en"].includes(r.lang) && ["system", "dark", "light"].includes(r.theme) && ["bottom", "left"].includes(r.dock) && ["system", "full", "reduced"].includes(r.motion), JSON.stringify(r));
  }
  await page.eval(`location.replace(location.origin + "/index.html?lang=en#/home")`).catch(() => {}); await sleep(1200); await until(page, "!!document.querySelector('#view > *')");
  check("valid ?lang=en applied", (await page.eval("document.documentElement.lang")) === "en");
  await page.eval(`location.replace(location.origin + "/index.html#/home")`).catch(() => {}); await sleep(1200); await until(page, "!!document.querySelector('#view > *')");

  // ═════ 3. release CSP is enforced ═════
  group = "csp";
  const csp = await page.eval(`(async () => {
    const v = []; document.addEventListener("securitypolicyviolation", (e) => v.push(e.violatedDirective));
    const d = document.createElement("div"); d.innerHTML = '<img src="data:," onerror="window.${MARK}csp=1">'; document.body.append(d);
    const s = document.createElement("script"); s.textContent = "window.${MARK}inline=1"; document.body.append(s);
    await new Promise((r) => setTimeout(r, 400)); d.remove(); s.remove();
    return { handler: window.${MARK}csp === undefined, inline: window.${MARK}inline === undefined, violations: v };
  })()`, true);
  check("inline event handler blocked", csp.handler, JSON.stringify(csp.violations));
  check("inline <script> blocked", csp.inline);
  // Runtime.evaluate defaults to allowUnsafeEvalBlockedByCSP=true (DevTools bypass); turn it off so the page's CSP applies
  const strictEval = async (expr) => { const r = await page.send("Runtime.evaluate", { expression: `(() => { try { ${expr}; return "ran"; } catch (e) { return e.name; } })()`, returnByValue: true, allowUnsafeEvalBlockedByCSP: false }); return r.result?.value; };
  const ev = await strictEval(`(0, eval)("1")`), fn = await strictEval(`new Function("return 1")()`);
  check("eval() blocked by CSP (no unsafe-eval)", ev === "EvalError", ev);
  check("new Function() blocked by CSP", fn === "EvalError", fn);
  // connect-src allows only the IPC channel: fetch() to any web origin (or even the app origin) is refused
  const net = await page.eval(`Promise.all(["https://example.com/", location.origin + "/index.html"].map((u) => fetch(u).then(() => "allowed", () => "blocked")))`, true);
  check("connect-src: fetch() outside the IPC channel blocked", net.every((x) => x === "blocked"), net.join(","));

  // ═════ 4. native navigation guard ═════
  group = "navigation";
  const origin0 = await page.eval("location.origin");
  await page.eval(`(() => { const a = document.createElement("a"); a.href = "https://example.com/"; document.body.append(a); a.click(); a.remove(); })()`);
  await sleep(1200);
  check("link to an external origin does not navigate the main window", (await page.eval("location.origin")) === origin0, origin0);
  await page.eval(`location.href = "file:///C:/Windows/win.ini"`).catch(() => {}); await sleep(800);
  check("file: navigation refused", (await page.eval("location.origin")) === origin0);
  const popup = await page.eval(`(() => { const w = window.open("https://example.com/", "_blank"); return w === null ? "null" : "window"; })()`);
  await sleep(800);
  check("window.open creates no window", popup === "null", popup);
  check("app still responsive after refused navigation", await page.eval("!!document.querySelector('#view > *')"));

  // ═════ 5. normal data still renders ═════
  group = "regression";
  await go(page, "#/system"); const sys = await until(page, "!!document.querySelector('#view .sys, #view [data-metric]')", 12000);
  check("System screen renders live data", sys);
  await go(page, "#/automations/editor"); await until(page, "!!document.querySelector('.au-flow')");
  check("automation list renders", await page.eval("document.querySelectorAll('.au-flow').length >= 1"));

  const left = await quit();
  check("quit ends every S process", left.length === 0, `${left.length} left`);
} catch (e) {
  check("run completed without exception", false, String(e?.stack ?? e).slice(0, 400));
  await quit().catch(() => {});
}
group = "isolation";
const PROD1 = productionFingerprint();
check("user's production S folder unchanged (SHA-256 of every file)", JSON.stringify(PROD0) === JSON.stringify(PROD1), Object.keys(PROD0).join(","));
cleanupTestData();
writeFileSync(join(OUT, "qa-security.json"), JSON.stringify(R, null, 2));
const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
console.log(`QA-security: ${pass}/${pass + fail} passed`);
process.exit(fail ? 1 : 0);
