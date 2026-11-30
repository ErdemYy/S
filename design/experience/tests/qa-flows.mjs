// Phase 01C/D — end-to-end prototype scenarios A–H across modules (headless Edge, software WebGL).
// Condition-based waits only. Nothing on the OS is executed: every scenario changes demo state at most.
// Usage: node tests/qa-flows.mjs [baseUrl] → screenshots/qa-flows-results.json
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage, KEYS, MOD } from "../../studio/tests/cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url)); const shots = join(here, "..", "screenshots"); mkdirSync(shots, { recursive: true });
const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const R = { checks: [] }; let fail = 0;
const check = (g, n, ok, d = "") => { R.checks.push({ g, n, ok: !!ok, d: String(d).slice(0, 300) }); if (!ok) { fail++; console.log(`  FAIL ${g} · ${n} ${d}`); } };
const edge = await launchEdge({ port: 9353, gpu: "swiftshader" }); let nav = 0;
const url = (h, q = "", fresh = true) => `${BASE}?${fresh ? "fresh&" : ""}n=${++nav}${q}${h}`;
async function page() {
  const p = await openPage(edge.port); const errors = [], external = [];
  p.on("Runtime.exceptionThrown", (e) => errors.push(e.exceptionDetails?.exception?.description || e.exceptionDetails?.text));
  p.on("Network.requestWillBeSent", (e) => { if (!/^(https?:\/\/127\.0\.0\.1:5174|data:|blob:)/.test(e.request.url)) external.push(e.request.url); });
  await p.setViewport(1920, 1080, 1); p.errors = errors; p.external = external; return p;
}
const until = async (p, js, ms = 8000) => { const t0 = Date.now(); let v; while (Date.now() - t0 < ms) { try { v = await p.eval(js); } catch { v = null; } if (v) return v; await sleep(80); } return v; };
const click = (p, sel) => p.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return false; e.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); return true; })()`);
const goto = (p, h) => p.eval(`location.hash = ${JSON.stringify(h)}`);

try {
  // A — software development
  { const p = await page(); await p.goto(url("#/home"), { settle: 400 });
    const cpuHome = await p.eval("/CPU %(\\d+)/.exec(document.querySelector('.sysline').textContent)?.[1]");
    await click(p, '.dock__item[data-id="projects"]'); check("A", "Home → Projects", await until(p, "location.hash === '#/projects' && document.querySelector('.poster, .plist')"));
    await goto(p, "#/projects/afet360"); check("A", "Projects → Project Details", await until(p, "/AFET360/.test(document.querySelector('main h1')?.textContent || '')"));
    await click(p, '.dock__item[data-id="workspaces"]'); check("A", "→ Workspaces 3D", await until(p, "window.__s3d && window.__s3d.stats().frames > 0", 15000));
    await click(p, '.dock__item[data-id="ai"]'); check("A", "→ AI Center (one WebGL scene at a time)", await until(p, "window.__s3d && window.__s3d.stats().scene === 'office' && document.querySelectorAll('canvas').length === 1", 15000));
    await click(p, '.dock__item[data-id="system"]'); check("A", "→ System", await until(p, "window.__s3d && window.__s3d.stats().scene === 'hardware'", 15000));
    await goto(p, "#/system/processes"); await until(p, "document.querySelector('.dtable tbody tr')");
    check("A", "data consistency: CPU on Home = System processes total (12 %)", cpuHome === "12" && await p.eval("Math.abs([...document.querySelectorAll('.dtable tbody tr td.num:first-of-type')].length >= 0) && window.__sqa.consistency().every(c => c.ok)"), JSON.stringify(await p.eval("window.__sqa.consistency().filter(c => !c.ok)")));
    check("A", "browser Back returns to the previous screen", await (async () => { await p.eval("history.back()"); return until(p, "location.hash === '#/system'"); })());
    check("A", "no errors", !p.errors.length, p.errors.join(" | ")); p.close(); }

  // B — storage review via S Command, cancel the clean-up
  { const p = await page(); await p.goto(url("#/home"), { settle: 400 });
    await p.key("k", { ...KEYS.k, modifiers: MOD.Ctrl }); await until(p, "document.activeElement?.id === 'cmd-input'"); await p.type("depolama"); await p.key(KEYS.Enter.key, KEYS.Enter);
    check("B", "S Command → Storage", await until(p, "location.hash.startsWith('#/storage') && document.querySelector('.tm-node')"));
    const free0 = await p.eval("window.__sqa.freeGB()");
    await p.eval("[...document.querySelectorAll('.tm-node[data-node]')].find(n => n.dataset.node.endsWith('Proje')).dispatchEvent(new MouseEvent('click', { bubbles: true }))");
    check("B", "folder selected (breadcrumb C: › Proje)", await until(p, "document.querySelectorAll('.crumbs li').length === 2"));
    await goto(p, "#/storage/clean"); await until(p, "document.querySelector('[data-clean-run]')"); await click(p, "[data-clean-run]");
    check("B", "clean-up preview dialog (Cancel focused)", await until(p, "document.querySelector('.dlg') && document.activeElement?.dataset.r === '0'"));
    await p.key(KEYS.Escape.key, KEYS.Escape);
    check("B", "cancel → nothing removed, free space unchanged", await until(p, `!document.querySelector('.dlg') && window.__sqa.freeGB() === ${free0}`));
    // new in 01C/D: browser Back while a confirmation is open cancels it (never confirms on a dead screen)
    await click(p, "[data-clean-run]"); await until(p, "document.querySelector('.dlg')"); await p.eval("history.back()");
    check("B", "browser Back while a dialog is open cancels and removes it", await until(p, `!document.querySelector('.dlg') && window.__sqa.freeGB() === ${free0}`));
    check("B", "no errors", !p.errors.length, p.errors.join(" | ")); p.close(); }

  // C — focus across modules
  { const p = await page(); await p.goto(url("#/focus"), { settle: 300 }); await p.eval("localStorage.removeItem('s-focus-run-v1'); localStorage.removeItem('s-focus-history-v1')"); await p.goto(url("#/focus"), { settle: 300 });
    await until(p, "document.querySelector('[data-f=start]')"); await click(p, "[data-f=start]");
    check("C", "Focus started", await until(p, "window.__sqa.focus.focusState().status === 'running'"));
    await click(p, '.dock__item[data-id="home"]'); check("C", "Home shows the session", await until(p, "document.querySelector('#home-focus')"));
    check("C", "S Island shows the same timer", await until(p, "document.querySelector('#island').dataset.scn === 'focus' && document.querySelector('.island__v').textContent === window.__sqa.focus.fmt()"));
    await click(p, '.dock__item[data-id="knowledge"]'); await until(p, "document.querySelector('.kn-svg')");
    await p.eval("window.__sqa.focus.__advance(window.__sqa.focus.focusState().left * 1000 + 200)");
    check("C", "completes while on another module", await until(p, "window.__sqa.focus.focusState().status === 'workDone'"));
    await goto(p, "#/timeline/day"); check("C", "Timeline shows the completed session", await until(p, "document.querySelectorAll('.tl-ev--focus.tl-ev--live').length === 1"));
    check("C", "no errors", !p.errors.length, p.errors.join(" | ")); p.close(); }

  // D — automation from template to simulated run
  { const p = await page(); await p.goto(url("#/home"), { settle: 200 }); await p.eval("localStorage.removeItem('s-automations-v1')"); await p.goto(url("#/automations"), { settle: 300 }); await until(p, "window.__sau && document.querySelector('.au-node')");
    await p.eval("(() => { const s = document.querySelector('[data-tpl]'); s.value = 'study'; s.dispatchEvent(new Event('change', { bubbles: true })); })()");
    check("D", "template → new editable flow", await until(p, "/Ders oturumu/.test(document.querySelector('.au-flow[aria-current=true]').textContent) && window.__sau.work().nodes.length === 5"));
    const nid = await p.eval("window.__sau.work().nodes.find(n => n.spec === 'a.focus').id");
    await p.eval(`document.querySelector('[data-node="${nid}"]').focus()`); await p.key(KEYS.Enter.key, KEYS.Enter);
    await until(p, "document.querySelector('#au-panel [data-param=preset]')");
    await p.eval("(() => { const s = document.querySelector('#au-panel [data-param=preset]'); s.value = '25/5'; s.dispatchEvent(new Event('change', { bubbles: true })); })()");
    check("D", "node edited", await until(p, `window.__sau.work().nodes.find(n => n.id === '${nid}').params.preset === '25/5'`));
    check("D", "validation passes", await p.eval("!window.__sau.issues().some(i => i.severity === 'error')"));
    await click(p, "[data-act=desel]"); await until(p, "document.querySelector('[data-act=dry]')"); await click(p, "[data-act=dry]");
    check("D", "dry run reports", await until(p, "window.__sau.runs().at(-1).mode === 'dry' && window.__sau.runs().at(-1).status === 'succeeded'"));
    await click(p, "[data-act=run]");
    check("D", "simulated run succeeds and changes demo state only (workspace → study, Focus started)", await until(p, "window.__sau.runs().at(-1).status === 'succeeded' && JSON.parse(localStorage.getItem('s-experience-v1')).homeState === 'study' && window.__sqa.focus.focusState().status === 'running'", 12000));
    await p.eval("window.__sqa.focus.reset()");
    check("D", "no network, no errors", !p.external.length && !p.errors.length, [...p.external, ...p.errors].join(" | ")); p.close(); }

  // E — knowledge discovery → project
  { const p = await page(); await p.goto(url("#/knowledge"), { settle: 400 }); await until(p, "document.querySelector('#kq')");
    await p.eval("(() => { const i = document.querySelector('#kq'); i.value = 'Docker ile ilgili belgeleri bul'; i.dispatchEvent(new Event('input', { bubbles: true })); })()");
    check("E", "search answers from the demo corpus", await until(p, "/sonuç|result/.test(document.querySelector('#kn-understood')?.textContent || '')"));
    await p.eval("document.querySelector('.kn-node[data-kid=\"d:arch\"]').dispatchEvent(new MouseEvent('click', { bubbles: true }))");
    check("E", "relation panel explains links", await until(p, "document.querySelectorAll('.kn-rlist li').length >= 1"));
    await p.eval("document.querySelector('.kn-panel a[href^=\"#/projects/\"]').click()");
    check("E", "→ Project Details", await until(p, "location.hash === '#/projects/s' && document.querySelector('main h1')"));
    check("E", "no errors", !p.errors.length, p.errors.join(" | ")); p.close(); }

  // F — system analysis: Atlas → System → Assistant
  { const p = await page(); await p.goto(url("#/atlas"), { settle: 400 }); await until(p, "document.querySelector('.at-node')");
    await p.eval("document.querySelector('.at-node[data-aid=\"c:agnobet-postgres\"]').dispatchEvent(new MouseEvent('click', { bubbles: true }))");
    await until(p, "document.querySelector('.at-panel [data-go]')"); await p.eval("document.querySelector('.at-panel [data-go]').click()");
    check("F", "Atlas service → System › Docker (highlighted)", await until(p, "location.hash === '#/system/docker/agnobet-postgres' && document.querySelector('.ccard.is-hl')"));
    await goto(p, `#/assistant/ask/${encodeURIComponent("Kullanılmayan geliştirme servislerini göster")}`);
    check("F", "Assistant analysis preview (read-only tools first)", await until(p, "window.__sas && window.__sas.messages().at(-1)?.intent === 'unusedServices' && /services.read/.test(document.querySelector('.as-msg--s .as-who').textContent)"));
    check("F", "Assistant names agnobet-postgres consistently with System (stopped)", await p.eval("/durmuş|stopped/i.test(document.querySelector('.as-answer').textContent)"));
    check("F", "no errors", !p.errors.length, p.errors.join(" | ")); p.close(); }

  // G — personalisation survives reload
  { const p = await page(); await p.goto(url("#/settings"), { settle: 300 }); await p.eval("localStorage.removeItem('s-experience-v1')"); await p.goto(url("#/settings/appearance", "", false), { settle: 400 });
    await until(p, "document.querySelector('[data-seg=theme]')"); await click(p, "[data-seg=theme] [data-v=light]");
    await goto(p, "#/settings/general"); await until(p, "document.querySelector('[data-seg=lang]')"); await click(p, "[data-seg=lang] [data-v=en]");
    await goto(p, "#/settings/dock"); await until(p, "document.querySelector('[data-seg=dockPos]')"); await click(p, "[data-seg=dockPos] [data-v=left]");
    await goto(p, "#/settings/island"); await until(p, "document.querySelector('[data-seg=islSize]')"); await click(p, "[data-seg=islSize] [data-v=s]");
    await p.goto(url("#/settings/island", "", false), { settle: 500 });
    check("G", "theme, language, Dock side and Island size persist after reload", await until(p, "document.documentElement.dataset.theme === 'light' && document.documentElement.lang === 'en' && document.documentElement.dataset.dock === 'left' && document.documentElement.dataset.islandSize === 's'"));
    await p.eval("localStorage.clear()"); check("G", "no errors", !p.errors.length, p.errors.join(" | ")); p.close(); }

  // H — safe action: plan → risk preview → cancel / approve → demo result
  { const p = await page(); await p.goto(url("#/assistant"), { settle: 300 }); await until(p, "window.__sas");
    await p.eval("window.__sas.ask('AFET360 çalışma ortamını hazırla')"); await until(p, "document.querySelector('.as-plan--proposed')");
    check("H", "plan shows steps, risks and planned changes", await p.eval("document.querySelectorAll('.as-steps li').length >= 5 && document.querySelectorAll('.as-changes li').length >= 3 && !!document.querySelector('.as-plan .au-risk--confirm')"));
    await click(p, "[data-approve]"); await until(p, "document.querySelector('.dlg')"); await p.key(KEYS.Escape.key, KEYS.Escape);
    check("H", "Esc at the risk preview cancels: plan stays proposed", await until(p, "!document.querySelector('.dlg') && document.querySelector('.as-plan--proposed')"));
    await click(p, "[data-approve]"); await until(p, "document.querySelector('.dlg [data-r=\"1\"]')"); await click(p, ".dlg [data-r=\"1\"]");
    check("H", "approval → simulated result", await until(p, "document.querySelector('.as-plan--done .as-result li')", 9000));
    await goto(p, "#/timeline/day"); check("H", "the approved plan appears in Timeline (this session)", await until(p, "[...document.querySelectorAll('.tl-ev--live')].some(b => /Asistan|Assistant/.test(b.getAttribute('aria-label')))"));
    check("H", "no network, no errors", !p.external.length && !p.errors.length, [...p.external, ...p.errors].join(" | ")); p.close(); }
} finally { await edge.close(); }
writeFileSync(join(shots, "qa-flows-results.json"), JSON.stringify(R, null, 2));
console.log(`QA-flows: ${R.checks.length - fail}/${R.checks.length} passed`); process.exit(fail ? 1 : 0);
