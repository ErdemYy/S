// Phase 20A functional walkthrough: every native screen of the real S.exe (isolated s-test-* database) in TR/EN,
// dark/light and three widths. Looks for uncaught errors, untranslated text, horizontal overflow, controls without an
// accessible name, duplicate ids and broken forced-colors rendering. It cannot judge beauty or hear Narrator.
// usage: node apps/desktop/tests/qa-walkthrough.mjs [--shots]
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, ROOT, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const SCREENS = {
  home: [""], projects: [""], workspaces: ["development", "gamedev", "study", "creative", "gaming", "personal"],
  system: ["hardware", "processes", "services", "network", "ports", "docker", "wsl"],
  storage: ["map", "rings", "tree", "files", "projects", "history", "clean"],
  ai: ["office", "tasks", "review", "teams", "sessions", "activity", "providers", "privacy"],
  knowledge: ["overview", "search", "documents", "graph", "notes", "sources"], atlas: [""],
  automations: ["editor", "list", "runs"], timeline: [""], focus: [""], assistant: [""],
  control: ["quick", "audio", "display", "network", "devices", "power", "apps", "files", "capture", "profiles", "settings", "history"],
  intelligence: ["overview", "memory", "briefing", "continuity", "analytics", "suggestions", "goals", "profile", "privacy"],
  center: ["activity", "approvals", "privacy", "plans"],
  settings: ["general", "appearance", "dock", "island", "keyboard", "voice", "remote", "performance", "system", "privacy", "providers", "about"],
};
const ROUTES = Object.entries(SCREENS).flatMap(([s, v]) => v.map((x) => (x ? `${s}/${x}` : s)));
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "walkthrough"); mkdirSync(OUT, { recursive: true });
const PORT = 9281, PROD0 = productionFingerprint(), SHOTS = process.argv.includes("--shots");
const R = [];
const check = (name, bad) => { const ok = bad.length === 0; R.push({ name, ok, bad }); console.log(`${ok ? "PASS" : "FAIL"}  ${name}${ok ? "" : ` — ${bad.length}`}`); for (const b of bad.slice(0, 40)) console.log(`        ${b}`); };

// runs in the page: layout facts of the current screen
const PROBE = `(() => {
  const vis = (e) => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 1 && r.height > 1 && s.visibility !== "hidden" && s.display !== "none" && +s.opacity > 0.05; };
  const label = (e) => (e.tagName.toLowerCase() + (e.id ? "#" + e.id : "") + (typeof e.className === "string" && e.className ? "." + e.className.trim().split(/\\s+/).slice(0, 2).join(".") : ""));
  const scrollable = (e) => { for (let p = e.parentElement; p; p = p.parentElement) { const o = getComputedStyle(p).overflowX; if (o === "auto" || o === "scroll" || o === "hidden" || o === "clip") return p; } return null; };
  const W = document.documentElement.clientWidth, out = [];
  for (const e of document.querySelectorAll("button,a[href],input,select,textarea,[role=button],[role=tab]")) {
    if (!vis(e)) continue; const r = e.getBoundingClientRect();
    if (r.right > W + 1 && r.left < W + 400) { const p = scrollable(e); const o = p && getComputedStyle(p).overflowX; if (!p || o === "hidden" || o === "clip") out.push(label(e)); }
  }
  const ids = {}; for (const e of document.querySelectorAll("[id]")) ids[e.id] = (ids[e.id] || 0) + 1;
  const texts = []; const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (w.nextNode()) { const n = w.currentNode, p = n.parentElement, s = n.data.trim(); if (s && p && !p.closest("script,style,[lang=tr]") && vis(p)) texts.push(s); }
  return { w: W, sw: document.documentElement.scrollWidth, out: [...new Set(out)].slice(0, 5), dup: Object.keys(ids).filter((k) => ids[k] > 1).slice(0, 5),
    texts, empty: !document.querySelector("#view > *") || document.querySelector("#view").innerText.trim().length < 10, hash: location.hash, title: document.title, missing: window.__sqa ? window.__sqa.missing() : ["no __sqa"] };
})()`;
// names that come from Windows itself (services, processes, adapters, devices) follow the Windows language, not S's
const FROM_WINDOWS = new Set(["system/processes", "system/services", "system/network", "system/hardware", "atlas", "control/network", "control/devices", "control/audio", "control/display"]);
const NAMED = new Set(["button", "link", "textbox", "searchbox", "checkbox", "switch", "combobox", "slider", "tab", "radio", "menuitem", "spinbutton", "listbox"]);

let pid = 0, page;
try {
  freshTestData();
  ({ pid } = launch({ debugPort: PORT })); await waitTitle(pid, "S · ", 20000); page = await attach(PORT); await sleep(800);
  const errors = []; let at = "start";
  page.on("Runtime.exceptionThrown", (e) => errors.push(`${at}: ${(e.exceptionDetails.exception?.description ?? e.exceptionDetails.text).split("\n")[0].slice(0, 160)}`));
  page.on("Log.entryAdded", (e) => { if (e.entry.level === "error") errors.push(`${at}: ${e.entry.text.slice(0, 160)}`); });
  page.on("Runtime.consoleAPICalled", (e) => { if (e.type === "error") errors.push(`${at}: console ${e.args.map((a) => a.value ?? a.description ?? "").join(" ").slice(0, 160)}`); });
  await page.send("Accessibility.enable");
  const base = (await page.eval("location.origin + location.pathname"));
  const load = async (q) => { await page.eval(`location.href = ${JSON.stringify(`${base}?${q}#/home`)}`).catch(() => {}); for (let i = 0; i < 100; i++) { await sleep(100); if (await page.eval("!!document.querySelector('#view > *') && location.search !== ''").catch(() => false)) break; } await sleep(500); };
  const visit = async (r) => { await page.eval(`location.hash = ${JSON.stringify(`#/${r}`)}`); for (let i = 0; i < 60; i++) { await sleep(100); if (await page.eval("!!document.querySelector('#view > *') && !document.querySelector('#view [aria-busy=true]')").catch(() => false)) break; } await sleep(350); return page.eval(PROBE); };
  const size = (w, h) => page.send("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: 1, mobile: false });
  const shot = async (n) => { if (SHOTS) writeFileSync(join(OUT, `${n}.png`), await page.screenshot()); };

  // the detectors must see a planted defect before their silence means anything
  await size(1024, 640); await load("theme=dark&lang=en&motion=reduced");
  await page.eval(`document.querySelector("#view").insertAdjacentHTML("beforeend", '<div id="qa-x"></div><div id="qa-x"></div><button id="qa-b" style="position:fixed;left:1000px;top:90px;width:90px;height:20px"></button><p id="qa-t">Kaydedilmemiş</p>')`);
  { const m = await page.eval(PROBE), ax = (await page.send("Accessibility.getFullAXTree")).nodes.some((n) => !n.ignored && n.role?.value === "button" && !(n.name?.value ?? "").trim());
    check("self-test: planted defects are detected", [m.dup.includes("qa-x") ? "" : "duplicate id", m.out.some((x) => x.includes("qa-b")) ? "" : "cut-off control", m.texts.some((x) => /[ğışİĞŞ]/.test(x)) ? "" : "Turkish text", ax ? "" : "unnamed button"].filter(Boolean)); }

  const blank = [], miss = new Set(), over = [], cut = [], dup = [], turkish = [], dev = new Set(), covered = [], unnamed = new Set();
  for (const [lang, theme, w, h] of [["tr", "dark", 1440, 900], ["en", "light", 1440, 900], ["en", "dark", 1024, 640], ["tr", "light", 1024, 640], ["tr", "dark", 960, 540]]) {
    const cfg = `${lang}-${theme}-${w}`;
    await size(w, h); await load(`theme=${theme}&lang=${lang}&motion=reduced`);
    for (const r of ROUTES) {
      at = `${cfg} ${r}`;
      const m = await visit(r);
      if (m.empty) blank.push(at);
      for (const k of m.missing) miss.add(`${lang}: ${k}`);
      if (m.sw > m.w + 1) over.push(`${at}: ${m.sw} > ${m.w}`);
      if (m.out.length) cut.push(`${at}: ${m.out.join(", ")}`);
      if (m.dup.length) dup.push(`${at}: ${m.dup.join(", ")}`);
      if (lang === "en" && !FROM_WINDOWS.has(r)) { const t = m.texts.filter((x) => /[ğışİĞŞ]/.test(x) && !x.includes("Turkish characters (ı/i")); if (t.length) turkish.push(`${at}: ${[...new Set(t)].slice(0, 4).join(" | ").slice(0, 160)}`); }
      for (const x of m.texts) if (/(Phase|Faz) \d|prototi?[yp]|demo|demo veri|sonraki faz|bu fazda|later phase|(PERF|VOI|REM|ADR|KN|PI|UNI|ORC|WC)-\d/i.test(x)) dev.add(`${r}: ${x.slice(0, 140)}`);
      if (r === "assistant") { const c = await page.eval(`(() => { const a = document.querySelector(".as-compose")?.getBoundingClientRect(), d = document.querySelector(".dock")?.getBoundingClientRect(); return a && d ? [a.bottom, d.top, a.top] : null; })()`); if (!c || c[0] > c[1] || c[2] < 0) covered.push(`${at}: ${JSON.stringify(c)}`); }
      if (r === "system/hardware") { const n = await page.eval(`(() => { const b = [...document.querySelectorAll(".s3d-label")].filter((e) => e.style.visibility !== "hidden").map((e) => e.getBoundingClientRect()); let k = 0; for (let i = 0; i < b.length; i++) for (let j = i + 1; j < b.length; j++) if (b[i].left < b[j].right - 1 && b[j].left < b[i].right - 1 && b[i].top < b[j].bottom - 1 && b[j].top < b[i].bottom - 1) k++; return k; })()`); if (n) covered.push(`${at}: ${n} overlapping labels`); }
      if (w === 1440) {
        const { nodes } = await page.send("Accessibility.getFullAXTree");
        for (const n of nodes) if (!n.ignored && NAMED.has(n.role?.value) && !(n.name?.value ?? "").trim()) {
          const html = n.backendDOMNodeId ? (await page.send("DOM.getOuterHTML", { backendNodeId: n.backendDOMNodeId }).catch(() => ({ outerHTML: "?" }))).outerHTML.slice(0, 110) : "?";
          unnamed.add(`${r}: ${n.role.value} ${html}`);
        }
      }
      await shot(`${cfg}-${r.replace("/", "-")}`);
    }
  }
  check(`all ${ROUTES.length} views render content in 5 configurations`, blank);
  check("no missing translation key", [...miss]);
  check("no Turkish text on the English interface (empty database)", turkish);
  check("no development wording (phases, prototype, demo, item codes) on real screens", [...dev]);
  check("the Assistant input stays above the Dock; hardware labels do not cover each other", covered);
  check("no page-level horizontal overflow (1440, 1024, 960 = 1920 at 200 %)", over);
  check("no control cut off outside the window", cut);
  check("no duplicate ids", dup);
  check("every control has an accessible name", [...unnamed]);

  // forced colours and colour-blindness simulations: pages keep rendering; pictures for the human eye
  await size(1440, 900); await load("theme=dark&lang=tr&motion=reduced");
  await page.send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
  const forced = [];
  for (const r of ["home", "system/hardware", "storage/map", "ai/office", "automations/editor", "timeline", "atlas", "settings/appearance"]) {
    at = `forced ${r}`; const m = await visit(r); if (m.empty) forced.push(r);
    writeFileSync(join(OUT, `forced-${r.replace("/", "-")}.png`), await page.screenshot());
  }
  check("forced colours (Windows contrast themes): key screens render", forced);
  await page.send("Emulation.setEmulatedMedia", { features: [] });
  for (const type of ["deuteranopia", "protanopia", "achromatopsia"]) {
    await page.send("Emulation.setEmulatedVisionDeficiency", { type });
    for (const r of ["system/hardware", "ai/office", "timeline", "automations/editor"]) { at = `${type} ${r}`; await visit(r); writeFileSync(join(OUT, `${type}-${r.replace("/", "-")}.png`), await page.screenshot()); }
  }
  await page.send("Emulation.setEmulatedVisionDeficiency", { type: "none" });
  check("no uncaught error or console error anywhere", [...new Set(errors)]);
} catch (e) { check("suite ran to completion", [e.stack?.split("\n").slice(0, 3).join(" | ") ?? String(e)]); } finally {
  if (pid) { const pids = tree(pid).map((x) => x.pid); page?.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {}); let left = pids; for (let i = 0; i < 60 && left.length; i++) { await sleep(150); left = alive(pids); } check("S exits cleanly", left.map(String)); page?.close(); }
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0) ? [] : ["changed"]);
  cleanupTestData();
  const fail = R.filter((r) => !r.ok).length;
  writeFileSync(join(OUT, "qa-walkthrough.json"), JSON.stringify({ at: new Date().toISOString(), results: R }, null, 2));
  console.log(`\nqa-walkthrough: ${R.length - fail}/${R.length} PASS`); process.exit(fail ? 1 : 0);
}
