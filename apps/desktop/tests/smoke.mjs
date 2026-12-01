// Phase 02A native start-up test (release S.exe): process → first screen → IPC → screenshot → clean exit.
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { launch, waitTitle, attach, tree, alive, sleep, mb, ROOT } from "./native.mjs";

const out = join(ROOT, "apps", "desktop", "tests", "out"); mkdirSync(out, { recursive: true });
const res = []; const check = (name, ok, info = "") => { res.push({ name, ok: !!ok, info }); console.log(`${ok ? "PASS" : "FAIL"}  ${name}${info ? ` — ${info}` : ""}`); };

const { pid } = launch({ debugPort: 9241 });
try {
  const w = await waitTitle(pid);
  check("window shows first screen", true, `${w.title} in ${Math.round(w.ms)} ms`);
  const page = await attach(9241);
  check("assets from bundled protocol (no dev server)", /^http:\/\/tauri\.localhost\//.test(page.url), page.url);
  const info = await page.eval(`window.__TAURI_INTERNALS__.invoke("app_get_info")`, true);
  check("IPC app_get_info", info.build === "release" && info.version === "0.2.0", `${info.build} ${info.version} · Tauri ${info.tauriVersion} · WebView2 ${info.webviewVersion}`);
  const neg = await page.eval(`window.__TAURI_INTERNALS__.invoke("state_set", { key: "api_key", value: "x" }).then(() => "accepted", (e) => e.code)`, true);
  check("IPC rejects invalid input", neg === "INVALID_INPUT", neg);
  const caps = await page.eval(`window.__TAURI_INTERNALS__.invoke("app_get_capabilities")`, true);
  check("SQLite persistence available", caps.persistence.state === "available", JSON.stringify(caps.persistence.value ?? caps.persistence));
  const net = await page.eval(`performance.getEntriesByType("resource").filter((e) => !/^http:\\/\\/(tauri|ipc)\\.localhost/.test(e.name)).map((e) => e.name)`);
  check("no external network requests", net.length === 0, net.join(", "));
  await sleep(800);
  writeFileSync(join(out, "smoke-home.png"), await page.screenshot());
  const procs = tree(pid);
  console.log(`process tree: ${procs.length} processes, private WS ${mb(procs.reduce((a, p) => a + p.priv, 0))} MB`);
  page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  await sleep(2500);
  const left = alive(procs.map((p) => p.pid));
  check("clean exit: no process left", left.length === 0, left.join(","));
  page.close();
} catch (e) { check("smoke run", false, e.message); try { process.kill(pid); } catch { /* gone */ } }
writeFileSync(join(out, "smoke.json"), JSON.stringify(res, null, 2));
console.log(`SMOKE: ${res.filter((r) => r.ok).length}/${res.length}`);
process.exit(res.every((r) => r.ok) ? 0 : 1);
