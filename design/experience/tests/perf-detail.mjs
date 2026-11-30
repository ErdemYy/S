// Phase 01C/D — targeted follow-up measurements (real GPU): idle CPU per process type after settling, idle
// renders after damping has finished, and a CPU profile of the System → AI office transition.
// Usage: node tests/perf-detail.mjs → screenshots/perf-detail.json
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launchEdge, openPage } from "../../studio/tests/cdp.mjs";
const here = dirname(fileURLToPath(import.meta.url));
const BASE = process.argv[2] || "http://127.0.0.1:5174/";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const edge = await launchEdge({ port: 9352, gpu: "hardware" });
const bws = new WebSocket(edge.version.webSocketDebuggerUrl); await new Promise((r) => (bws.onopen = r));
let bid = 0; const pend = new Map(); bws.onmessage = (e) => { const m = JSON.parse(e.data); if (pend.has(m.id)) { pend.get(m.id)(m.result); pend.delete(m.id); } };
const bsend = (method, params = {}) => new Promise((r) => { const id = ++bid; pend.set(id, r); bws.send(JSON.stringify({ id, method, params })); });
const byType = async () => { const l = (await bsend("SystemInfo.getProcessInfo")).processInfo; const m = {}; for (const p of l) m[p.type] = (m[p.type] ?? 0) + p.cpuTime; return m; };
async function idle(ms) { const a = await byType(); await sleep(ms); const b = await byType(); const o = {}; for (const k of Object.keys(b)) o[k] = +((((b[k] - (a[k] ?? 0)) / (ms / 1000)) * 100).toFixed(2)); return o; }
const R = { idle: {}, idleRenders: {}, profile: null };
const p = await openPage(edge.port); await p.setViewport(1920, 1080, 1);
const until = async (js, ms = 20000) => { const t0 = Date.now(); while (Date.now() - t0 < ms) { try { if (await p.eval(js)) return true; } catch { /* */ } await sleep(20); } return false; };
await p.goto(`${BASE}?fresh#/home`, { settle: 8000 }); // let Edge's own start-up services settle
for (const [name, hash, ready] of [["home", "#/home", ".home"], ["knowledge", "#/knowledge", ".kn-svg"], ["automations", "#/automations", ".au-node"], ["timeline", "#/timeline/week", ".tl-week"], ["focus-idle", "#/focus", ".fo"], ["system-3d", "#/system/hardware", "canvas"], ["ai-office-3d", "#/ai/office", "canvas"]]) {
  await p.eval(`location.hash = ${JSON.stringify(hash)}`); await until(`document.querySelector(${JSON.stringify(ready)})`); await sleep(3000);
  const f0 = await p.eval("window.__s3d ? window.__s3d.stats().frames : null"); R.idle[name] = await idle(6000); const f1 = await p.eval("window.__s3d ? window.__s3d.stats().frames : null");
  if (f0 != null) R.idleRenders[name] = { framesIn6s: f1 - f0, animating: await p.eval("window.__s3d.stats().animating") };
  console.log(name, JSON.stringify(R.idle[name]), R.idleRenders[name] ?? "");
}
await p.eval("document.querySelector('[data-aianim]')?.click()"); await sleep(800);
{ const f0 = await p.eval("window.__s3d.stats().frames"); R.idle["ai-office-paused"] = await idle(6000); R.idleRenders["ai-office-paused"] = { framesIn6s: (await p.eval("window.__s3d.stats().frames")) - f0, animating: await p.eval("window.__s3d.stats().animating") }; console.log("office paused", JSON.stringify(R.idle["ai-office-paused"]), R.idleRenders["ai-office-paused"]); }
await p.eval("location.hash = '#/focus'"); await until("document.querySelector('[data-f=start]')"); await p.eval("document.querySelector('[data-f=start]').click()"); await sleep(3000);
R.idle["focus-running"] = await idle(6000); console.log("focus running", JSON.stringify(R.idle["focus-running"]));
await p.eval("window.__sqa.focus.reset()");
// CPU profile of System → AI office
await p.eval("location.hash = '#/system/hardware'"); await until("window.__s3d && window.__s3d.stats().scene === 'hardware' && window.__s3d.stats().frames > 0"); await sleep(1000);
await p.send("Profiler.enable"); await p.send("Profiler.setSamplingInterval", { interval: 200 }); await p.send("Profiler.start");
await p.eval("location.hash = '#/ai/office'"); await until("window.__s3d && window.__s3d.stats().scene === 'office' && window.__s3d.stats().frames > 0"); await sleep(200);
const { profile } = await p.send("Profiler.stop");
const self = new Map(); const dt = profile.timeDeltas; const idx = new Map(profile.nodes.map((n) => [n.id, n]));
profile.samples.forEach((id, i) => { const n = idx.get(id); const f = n.callFrame; const key = `${f.functionName || "(anon)"} @ ${f.url.split("/").pop().split("?")[0]}:${f.lineNumber + 1}`; self.set(key, (self.get(key) ?? 0) + (dt[i] ?? 0) / 1000); });
R.profile = [...self].sort((a, b) => b[1] - a[1]).slice(0, 25).map(([k, v]) => [k, +v.toFixed(1)]);
R.profileTotalMs = +([...self.values()].reduce((a, b) => a + b, 0)).toFixed(1);
console.log("profile total", R.profileTotalMs); R.profile.forEach((x) => console.log("  ", x[1], x[0]));
p.close(); bws.close(); await edge.close();
writeFileSync(join(here, "..", "screenshots", "perf-detail.json"), JSON.stringify(R, null, 2));
