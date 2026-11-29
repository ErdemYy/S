// Brand Review Studio — visual QA + targeted tests (headless Edge via CDP, no dependencies).
// Prerequisite: the studio is being served (see design/studio/README.md).
// Usage: node design/studio/tests/qa.mjs [baseUrl]   (default http://127.0.0.1:5173/studio/)
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage, KEYS, MOD } from "./cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const shotsDir = join(here, "..", "screenshots");
mkdirSync(shotsDir, { recursive: true });
const BASE = process.argv[2] || "http://127.0.0.1:5173/studio/";

const CONFIGS = [
  { id: "1280x720", w: 1280, h: 720, dpr: 1, sections: ["cover", "logo", "color", "dock"] },
  { id: "1920x1080", w: 1920, h: 1080, dpr: 1, sections: ["cover", "logo", "ladder", "desktop", "color", "contrast", "type", "icons", "surfaces", "dock", "island", "motion"] },
  { id: "2560x1440", w: 2560, h: 1440, dpr: 1, sections: ["cover", "logo", "color", "type"] },
  { id: "1920x1080-scale150", w: 1280, h: 720, dpr: 1.5, sections: ["cover", "logo", "type"], note: "Windows %150 ölçek: 1920×1080 fiziksel = 1280×720 CSS px, DPR 1.5" },
  { id: "1920x1080-light", w: 1920, h: 1080, dpr: 1, query: "?theme=light", sections: ["cover", "logo", "color", "surfaces", "dock"] },
];
const SECTION_SEL = { ladder: "#ladder", contrast: "#contrast" };

const results = { base: BASE, startedAt: new Date().toISOString(), configs: [], interaction: {}, screenshots: [] };
let failures = 0;
const check = (bucket, name, ok, detail = "") => { bucket.push({ name, ok: !!ok, detail }); if (!ok) failures++; };

const edge = await launchEdge({ port: 9335 });
results.browser = edge.version.Browser;
try {
  for (const cfg of CONFIGS) {
    const page = await openPage(edge.port);
    const consoleErrors = []; const failedRequests = [];
    page.on("Runtime.exceptionThrown", (p) => consoleErrors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
    page.on("Runtime.consoleAPICalled", (p) => { if (p.type === "error") consoleErrors.push(p.args.map((a) => a.value ?? a.description).join(" ")); });
    page.on("Log.entryAdded", (p) => { if (p.entry.level === "error") consoleErrors.push(`${p.entry.source}: ${p.entry.text} ${p.entry.url || ""}`); });
    page.on("Network.loadingFailed", (p) => failedRequests.push(p.errorText));
    page.on("Network.responseReceived", (p) => { if (p.response.status >= 400) failedRequests.push(`${p.response.status} ${p.response.url}`); });

    await page.setViewport(cfg.w, cfg.h, cfg.dpr);
    await page.goto(BASE + (cfg.query || ""), { settle: 600 });
    for (let i = 0; i < 50 && !(await page.eval("window.__studio && window.__studio.ready")); i++) await new Promise((r) => setTimeout(r, 100));
    await page.eval("document.documentElement.style.scrollBehavior = 'auto'");

    const checks = [];
    const info = await page.eval(`(() => {
      const fonts = [...document.fonts].map(f => ({ family: f.family.replace(/"/g, ''), status: f.status }));
      const imgs = [...document.images];
      return {
        ready: !!(window.__studio && window.__studio.ready),
        studioErrors: window.__studio ? window.__studio.errors : ['no __studio'],
        contrastFailures: window.__studio ? window.__studio.contrastFailures : null,
        fonts,
        trCheck: document.fonts.check('16px "Inter"', 'ĞÜŞİÖÇğüşıöç') && document.fonts.check('40px "Space Grotesk"', 'İŞĞ') && document.fonts.check('12px "JetBrains Mono"', 'ğüş'),
        brokenImages: imgs.filter(i => i.complete && i.naturalWidth === 0).map(i => i.getAttribute('src')),
        imageCount: imgs.length,
        overflowX: document.documentElement.scrollWidth - document.documentElement.clientWidth,
        trCase: document.querySelector('#tr-case')?.textContent || '',
        theme: document.documentElement.dataset.theme || 'system',
        bodyBg: getComputedStyle(document.body).backgroundColor,
        pageHeight: document.documentElement.scrollHeight,
      };
    })()`);
    check(checks, "studio ready (JS boot completed)", info.ready, info.studioErrors.join("; "));
    check(checks, "no JS/console errors", consoleErrors.length === 0 && info.studioErrors.length === 0, [...consoleErrors, ...info.studioErrors].join(" | "));
    check(checks, "no failed network requests", failedRequests.length === 0, failedRequests.join(" | "));
    check(checks, "all images decoded", info.brokenImages.length === 0, `${info.imageCount} images; broken: ${info.brokenImages.join(", ")}`);
    const loaded = new Set(info.fonts.filter((f) => f.status === "loaded").map((f) => f.family));
    check(checks, "bundled fonts loaded (Inter, Space Grotesk, JetBrains Mono)", ["Inter", "Space Grotesk", "JetBrains Mono"].every((f) => loaded.has(f)), JSON.stringify(info.fonts));
    check(checks, "Turkish glyphs available in loaded fonts", info.trCheck);
    check(checks, "Turkish upper-casing (tr-TR) correct", info.trCase.includes("İSTANBUL ISLAK ILIK İZMİR"), info.trCase);
    check(checks, "no horizontal overflow", info.overflowX <= 0, `overflow ${info.overflowX}px`);
    check(checks, "contrast checks from tokens: 0 failures", info.contrastFailures === 0, `failures=${info.contrastFailures}`);
    if (cfg.query?.includes("light")) check(checks, "light theme applied (body = Pearl)", info.bodyBg === "rgb(245, 245, 247)", info.bodyBg);
    else check(checks, "dark theme default (body = Void)", info.bodyBg === "rgb(8, 8, 9)", info.bodyBg);

    for (const s of cfg.sections) {
      const sel = SECTION_SEL[s] || `#${s}`;
      await page.eval(`(() => { const el = document.querySelector(${JSON.stringify(sel)}); window.scrollTo(0, el.getBoundingClientRect().top + window.scrollY - ${s === "cover" ? 1e6 : 76}); })()`);
      await new Promise((r) => setTimeout(r, 350));
      const file = `${cfg.id}-${s}.png`;
      writeFileSync(join(shotsDir, file), await page.screenshot());
      results.screenshots.push(file);
    }
    results.configs.push({ ...cfg, checks, pageHeight: info.pageHeight });
    page.close();
  }

  // ── interaction tests (1920×1080, dark) ───────────────────────────────
  const page = await openPage(edge.port);
  await page.setViewport(1920, 1080, 1);
  await page.goto(BASE, { settle: 600 });
  for (let i = 0; i < 50 && !(await page.eval("window.__studio && window.__studio.ready")); i++) await new Promise((r) => setTimeout(r, 100));
  await page.eval("document.documentElement.style.scrollBehavior = 'auto'");
  const it = [];
  const active = () => page.eval(`(() => { const a = document.activeElement; const cs = getComputedStyle(a); return { tag: a.tagName, cls: a.className && a.className.baseVal === undefined ? a.className : '', text: (a.getAttribute('aria-label') || a.textContent || '').trim().slice(0, 40), outline: cs.outlineStyle + ' ' + cs.outlineWidth + ' ' + cs.outlineColor }; })()`);

  await page.key("Tab", KEYS.Tab);
  const first = await active();
  check(it, "first Tab focuses the skip link", first.cls === "skip", JSON.stringify(first));
  await page.key("Tab", KEYS.Tab);
  const second = await active();
  check(it, "focus ring visible on controls (2px solid Signal)", second.outline.startsWith("solid 2px") && second.outline.includes("255, 106, 61"), JSON.stringify(second));

  // theme switch via keyboard: focus the theme radiogroup and pick "Açık"
  await page.eval(`document.querySelector('[data-pref="theme"] button[data-value="dark"]').focus()`);
  await page.key("ArrowRight", KEYS.ArrowRight);
  const themeAfter = await page.eval(`[document.documentElement.dataset.theme, getComputedStyle(document.body).backgroundColor]`);
  check(it, "theme radiogroup switches to light via keyboard", themeAfter[0] === "light", JSON.stringify(themeAfter));
  await page.eval(`document.querySelector('[data-pref="theme"] button[data-value="dark"]').click()`);

  // dock roving focus
  await page.eval(`document.querySelector('.sdock__item[tabindex="0"]').focus()`);
  await page.key("ArrowRight", KEYS.ArrowRight); await page.key("ArrowRight", KEYS.ArrowRight);
  const dockFocus = await active();
  check(it, "dock: arrow keys move focus (roving tabindex)", dockFocus.text === "Çalışma alanları", JSON.stringify(dockFocus));
  await page.key("Enter", KEYS.Enter);
  const dockState = await page.eval(`[document.activeElement.getAttribute('aria-current'), document.querySelector('#dock-status').textContent]`);
  check(it, "dock: Enter activates room (aria-current + live status)", dockState[0] === "page" && dockState[1].includes("Çalışma alanları"), JSON.stringify(dockState));
  await page.eval(`document.querySelector('#dock').scrollIntoView()`);
  await new Promise((r) => setTimeout(r, 300));
  writeFileSync(join(shotsDir, "interaction-dock-focus.png"), await page.screenshot()); results.screenshots.push("interaction-dock-focus.png");

  // palette: Ctrl+K, filter, arrows, Esc, focus return
  await page.eval(`document.querySelector('#open-palette').focus()`);
  await page.key("k", { ...KEYS.k, modifiers: MOD.Ctrl });
  const open = await page.eval(`[window.__studio.paletteOpen, document.activeElement.id, document.querySelectorAll('.cpal__opt').length]`);
  check(it, "palette: Ctrl+K opens with input focused", open[0] === true && open[1] === "cpal-input" && open[2] > 0, JSON.stringify(open));
  await page.type("odak");
  const filtered = await page.eval(`[...document.querySelectorAll('.cpal__opt .t')].map(e => e.textContent)`);
  check(it, "palette: typing filters results (Turkish-aware)", filtered.length === 1 && filtered[0].includes("Odak"), JSON.stringify(filtered));
  await page.eval(`(() => { const i = document.querySelector('#cpal-input'); i.value = ''; i.dispatchEvent(new Event('input')); })()`);
  await page.key("ArrowDown", KEYS.ArrowDown); await page.key("ArrowDown", KEYS.ArrowDown);
  const sel = await page.eval(`document.querySelector('#cpal-input').getAttribute('aria-activedescendant')`);
  check(it, "palette: arrow keys move aria-activedescendant", sel === "opt-2", sel);
  await new Promise((r) => setTimeout(r, 300));
  writeFileSync(join(shotsDir, "interaction-palette.png"), await page.screenshot()); results.screenshots.push("interaction-palette.png");
  await page.key("Escape", KEYS.Escape);
  const closed = await page.eval(`[window.__studio.paletteOpen, document.activeElement.id]`);
  check(it, "palette: Esc closes and returns focus to opener", closed[0] === false && closed[1] === "open-palette", JSON.stringify(closed));

  // island
  await page.eval(`document.querySelector('#island-toggle').focus()`);
  await page.key("Enter", KEYS.Enter);
  await new Promise((r) => setTimeout(r, 450));
  const isl = await page.eval(`[document.querySelector('#island-toggle').getAttribute('aria-expanded'), document.querySelector('#island-body').hidden]`);
  check(it, "island: Enter expands (aria-expanded=true, body visible)", isl[0] === "true" && isl[1] === false, JSON.stringify(isl));
  await page.eval(`document.querySelector('#island').scrollIntoView()`);
  await new Promise((r) => setTimeout(r, 300));
  writeFileSync(join(shotsDir, "interaction-island-open.png"), await page.screenshot()); results.screenshots.push("interaction-island-open.png");

  // L3 focus layer
  await page.eval(`document.querySelector('#toggle-l3').click()`);
  await new Promise((r) => setTimeout(r, 300));
  const l3 = await page.eval(`[document.querySelector('#stage-l3').hidden, document.activeElement.textContent.trim()]`);
  check(it, "L3 dialog opens with focus on the safe action (İptal)", l3[0] === false && l3[1] === "İptal", JSON.stringify(l3));
  await page.key("Escape", KEYS.Escape);
  const l3c = await page.eval(`[document.querySelector('#stage-l3').hidden, document.activeElement.id]`);
  check(it, "L3 dialog: Esc closes and returns focus", l3c[0] === true && l3c[1] === "toggle-l3", JSON.stringify(l3c));

  // logo variant tabs really swap the artwork
  const variants = await page.eval(`(async () => {
    const card = document.querySelectorAll('.concept')[1];
    const out = [];
    for (const v of ['on-light', 'mono', 'signal', 'appicon', 'on-dark']) {
      card.querySelector('.seg button[data-value="' + v + '"]').click();
      const img = card.querySelector('.concept__stage img');
      await new Promise(r => { if (img.complete) r(); else img.onload = r; });
      out.push(img.getAttribute('src').endsWith('s-b-' + v + '.svg') && img.naturalWidth > 0);
    }
    return out;
  })()`, true);
  check(it, "logo variant tabs swap artwork (5/5 variants decode)", variants.every(Boolean), JSON.stringify(variants));

  // every motion demo plays and settles without errors
  const motionRun = await page.eval(`(async () => {
    const before = window.__studio.errors.length;
    const btns = [...document.querySelectorAll('#motion button')];
    btns.forEach(b => b.click());
    await new Promise(r => setTimeout(r, 2300));
    const finiteRunning = document.getAnimations().filter(a => a.playState === 'running').length;
    return { buttons: btns.length, newErrors: window.__studio.errors.length - before, stillRunning: finiteRunning, loadText: document.querySelector('#load-text').textContent };
  })()`, true);
  check(it, "motion demos: all play, settle, no errors", motionRun.buttons === 13 && motionRun.newErrors === 0 && motionRun.stillRunning === 0 && motionRun.loadText === "Tamamlandı", JSON.stringify(motionRun));

  // regression: [hidden] must win over component display rules
  const hiddenOk = await page.eval(`[...document.querySelectorAll('[hidden]')].every(e => getComputedStyle(e).display === 'none')`);
  check(it, "every [hidden] element is actually not rendered", hiddenOk);

  // continuous animation check: nothing running while idle
  await new Promise((r) => setTimeout(r, 1200));
  const running = await page.eval(`document.getAnimations().filter(a => a.playState === 'running' && a.effect && a.effect.getTiming().iterations === Infinity).length`);
  check(it, "no infinite animations running while idle", running === 0, `running=${running}`);
  results.interaction.motionFull = await page.eval(`getComputedStyle(document.documentElement).getPropertyValue('--s-motion-scale').trim()`);
  page.close();

  // reduced motion via OS media feature
  const rm = await openPage(edge.port);
  await rm.setViewport(1280, 720, 1);
  await rm.emulateMedia([{ name: "prefers-reduced-motion", value: "reduce" }]);
  await rm.goto(BASE, { settle: 600 });
  for (let i = 0; i < 50 && !(await rm.eval("window.__studio && window.__studio.ready")); i++) await new Promise((r) => setTimeout(r, 100));
  const scale = await rm.eval(`getComputedStyle(document.documentElement).getPropertyValue('--s-motion-scale').trim()`);
  check(it, "prefers-reduced-motion → --s-motion-scale = 0", scale === "0", `scale=${scale}`);
  const anim = await rm.eval(`(() => { document.querySelector('#open-palette').click(); const a = document.querySelector('#cpal').getAnimations()[0]; const t = a ? a.effect.getTiming() : null; const kf = a ? a.effect.getKeyframes() : []; document.querySelector('#palette-scrim').hidden = true; return { duration: t && t.duration, hasTransform: kf.some(k => k.transform) }; })()`);
  check(it, "reduced motion: palette uses ≤100 ms opacity-only animation", anim.duration <= 100 && !anim.hasTransform, JSON.stringify(anim));
  rm.close();
  results.interaction.checks = it;
} finally {
  await edge.close();
}

results.failures = failures;
results.finishedAt = new Date().toISOString();
writeFileSync(join(here, "qa-results.json"), JSON.stringify(results, null, 2) + "\n");
for (const c of results.configs) {
  console.log(`\n[${c.id}] ${c.w}×${c.h} @${c.dpr}${c.note ? " — " + c.note : ""}`);
  for (const k of c.checks) console.log(`  ${k.ok ? "PASS" : "FAIL"}  ${k.name}${k.ok ? "" : "  → " + k.detail}`);
}
console.log("\n[interaction]");
for (const k of results.interaction.checks || []) console.log(`  ${k.ok ? "PASS" : "FAIL"}  ${k.name}${k.ok ? "" : "  → " + k.detail}`);
console.log(`\nscreenshots: ${results.screenshots.length} → design/studio/screenshots/`);
console.log(`failures: ${failures}`);
process.exit(failures ? 1 : 0);
