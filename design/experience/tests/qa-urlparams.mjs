// Phase 03S — targeted QA for the prototype's URL parameters (src/core/store.ts): only listed values are applied,
// unsupported / hostile values are ignored, navigation keeps working. Headless Edge via CDP. Prerequisite: dev server on :5174.
// Usage: node tests/qa-urlparams.mjs [baseUrl]
import { launchEdge, openPage } from "../../studio/tests/cdp.mjs";

const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const R = []; let fail = 0;
const check = (name, ok, info = "") => { R.push({ name, ok: !!ok }); if (!ok) fail++; console.log(`${ok ? "PASS" : "FAIL"}  ${name}${info ? ` — ${info}` : ""}`); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const MARK = "pwnurl";

const edge = await launchEdge({ port: 9352 });
try {
  const p = await openPage(edge.port);
  await p.setViewport(1440, 900, 1);
  const open = async (qs, hash = "#/home") => { await p.goto(`${BASE}?fresh&${qs}${hash}`, { settle: 1200 }); };
  const st = () => p.eval(`({ theme: document.documentElement.dataset.theme ?? "system", motion: document.documentElement.dataset.motion ?? "system", dock: document.documentElement.dataset.dock, lang: document.documentElement.lang, nav: document.querySelector('.dock__item[aria-current="page"]')?.dataset.id ?? null, injected: !!document.querySelector('[id^="${MARK}"]') || window.${MARK} !== undefined })`);

  // valid values
  await open("theme=light&lang=en&motion=reduced&dock=left");
  let s = await st();
  check("valid theme=light applied", s.theme === "light", s.theme);
  check("valid lang=en applied", s.lang === "en", s.lang);
  check("valid motion=reduced applied", s.motion === "reduced", s.motion);
  check("valid dock=left applied", s.dock === "left", s.dock);
  check("English UI text rendered", await p.eval(`/Home|Projects|Workspaces/.test(document.querySelector('.dock')?.innerHTML + document.body.innerText)`));
  await open("theme=dark&lang=tr");
  s = await st();
  check("valid theme=dark + lang=tr applied", s.theme === "dark" && s.lang === "tr", `${s.theme}/${s.lang}`);
  check("Turkish UI text rendered", await p.eval(`/Çalışma|Proje/.test(document.body.innerText)`));

  // unsupported values → defaults (fresh state: system theme/motion, tr, bottom dock)
  for (const qs of ["theme=purple", "theme=LIGHT", "theme=", "lang=de", "lang=EN", "motion=fast", "dock=right", "home=evil", "theme=light%00", "lang=en&lang=xx"]) {
    await open(qs);
    s = await st();
    const ok = qs === "lang=en&lang=xx"
      ? s.lang === "en" // URLSearchParams.get returns the first value; the second is never read
      : s.theme === "system" && s.motion === "system" && s.lang === "tr" && s.dock === "bottom";
    check(`unsupported "${qs}" ignored (defaults kept)`, ok, JSON.stringify(s));
  }

  // hostile values: never reflected into markup or attributes
  for (const qs of [
    `theme=${encodeURIComponent(`"><img src=x id=${MARK}a onerror="window.${MARK}=1">`)}`,
    `lang=${encodeURIComponent(`en" id="${MARK}b`)}`,
    `dock=${encodeURIComponent(`left"><svg id=${MARK}c onload=window.${MARK}=1>`)}`,
    `home=${encodeURIComponent(`<b id=${MARK}d>`)}`,
    `motion=${encodeURIComponent("javascript:alert(1)")}`,
  ]) {
    await open(qs); await sleep(300);
    s = await st();
    check(`hostile ${qs.split("=")[0]} value not reflected / no injected element`, !s.injected && s.theme === "system" && s.lang === "tr" && s.dock === "bottom", JSON.stringify(s));
    check(`hostile ${qs.split("=")[0]} value absent from attributes`, !(await p.eval(`document.documentElement.outerHTML.includes("${MARK}")`)));
  }

  // navigation still works with and without parameters
  await open("theme=light&lang=en", "#/automations");
  check("navigation with valid params → Automations", await p.eval(`!!document.querySelector('.au')`));
  await p.eval(`location.hash = "#/focus"`); await sleep(800);
  check("in-app navigation after params → Focus", await p.eval(`!!document.querySelector('.fo')`));
  await open("theme=bogus&lang=bogus", "#/settings");
  check("navigation with invalid params → Settings", await p.eval(`!!document.querySelector('.se')`));
  s = await st();
  check("no injected element after navigation", !s.injected);
} finally { await edge.close(); }
console.log(`QA-urlparams: ${R.length - fail}/${R.length} passed`);
process.exit(fail ? 1 : 0);
