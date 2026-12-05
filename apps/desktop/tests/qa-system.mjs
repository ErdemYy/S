// Phase 03 — native System Engine QA on the REAL release S.exe (Windows, WebView2, real hardware).
// Compares S's values with Windows' own tools at (nearly) the same moment, checks IPC validation, the React
// System screen lifecycle (subscriptions, timers, WebGL released), source switches, minimise behaviour,
// history and read-only guarantees. The user's S database is backed up first and restored at the end.
// Methods: GERÇEK = real native measurement; comparisons state their tolerance and why.
import { copyFileSync, existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { execFile } from "node:child_process";
const psAsync = (script) => new Promise((res, rej) => execFile("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8" }, (e, out) => (e ? rej(e) : res(out.trim()))));
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DATA, freshTestData, productionFingerprint, cleanupTestData, mainHwnd } from "./native.mjs";

const PROD0 = productionFingerprint(); // the user's real S folder is never opened (isolated s-test-* dir)
const OUT = join(ROOT, "apps", "desktop", "tests", "out"); const SHOTS = join(OUT, "phase03"); mkdirSync(SHOTS, { recursive: true });
const PORT = 9243;
const R = []; let group = "";
const DUMP = []; const check = (name, ok, info = "") => { if (!ok) DUMP.push(name); R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 60) : (e.code || "REJECTED"))`, true);
const until = async (p, expr, ms = 10000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await p.eval(expr)) return true; } catch { /* busy */ } await sleep(100); } return false; };
const go = (p, h) => p.eval(`location.hash = ${JSON.stringify(h)}`);
const status = (p) => invoke(p, "system_get_status");
const iv = (st) => Object.fromEntries(st.intervals);
/** dd text of a datasheet row */
const dd = (p, k) => p.eval(`(() => { const d = document.querySelector('.sheet [data-metric="${k}"] dd'); return d ? { text: d.textContent.trim(), status: d.querySelector('[data-status]')?.dataset.status ?? null } : null; })()`);
const num = (s) => { const m = String(s).replace(/\s/g, "").replace(/\./g, "").replace(",", ".").match(/-?\d+(\.\d+)?/); return m ? +m[0] : NaN; };
const shot = async (p, name) => writeFileSync(join(SHOTS, `${name}.png`), await p.screenshot());

let cur = null; const EXC = [];
async function start() {
  const { pid } = launch({ debugPort: PORT });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(page, "!!document.querySelector('#view > *')");
  page.on("Runtime.exceptionThrown", (e) => EXC.push((e.exceptionDetails.exception?.description ?? e.exceptionDetails.text).split(String.fromCharCode(10)).slice(0, 4).join(" | ")));
  page.on("Runtime.consoleAPICalled", (e) => { if (e.type === "error") EXC.push("console.error " + e.args.map((a) => a.value ?? a.description ?? "").join(" ").slice(0, 300)); });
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

freshTestData();

try {
  const { pid, page } = await start();
  // ═════ IPC validation (negative tests) ═════
  group = "ipc";
  check("system_subscribe: unknown topic rejected", (await invokeErr(page, "system_subscribe", { client: "system", topics: ["registry"], rate: "live", channel: "__CHANNEL__:1" })).startsWith("REJECTED"));
  check("system_subscribe: unknown rate rejected", (await invokeErr(page, "system_subscribe", { client: "system", topics: ["cpu"], rate: "turbo", channel: "__CHANNEL__:1" })).startsWith("REJECTED"));
  check("system_subscribe: unknown client rejected", (await invokeErr(page, "system_subscribe", { client: "evil", topics: ["cpu"], rate: "live", channel: "__CHANNEL__:1" })).startsWith("REJECTED"));
  check("system_subscribe: empty topic list rejected", (await invokeErr(page, "system_subscribe", { client: "system", topics: [], rate: "live", channel: "__CHANNEL__:1" })) !== "ACCEPTED");
  check("system_get_history: metric outside allowlist rejected", (await invokeErr(page, "system_get_history", { metric: "cpu; DROP TABLE metric_history", range: "min15" })) === "INVALID_INPUT");
  check("system_get_history: unknown range rejected", (await invokeErr(page, "system_get_history", { metric: "cpu", range: "forever" })).startsWith("REJECTED"));
  check("system_get_process: pid 0 rejected", (await invokeErr(page, "system_get_process", { pid: 0, start: 1 })) === "INVALID_INPUT");
  check("system_get_process: negative start rejected", (await invokeErr(page, "system_get_process", { pid: 4, start: -5 })) === "INVALID_INPUT");
  check("security_list_audit: limit out of range rejected", (await invokeErr(page, "security_list_audit", { limit: 5000 })) === "INVALID_INPUT");
  for (const cmd of ["plugin:shell|execute", "plugin:fs|read_file", "plugin:process|kill", "system_kill_process", "system_run_command", "docker_exec"]) {
    check(`no such capability: ${cmd}`, (await invokeErr(page, cmd, {})) !== "ACCEPTED");
  }

  // ═════ idle demand ═════
  group = "sampler";
  await go(page, "#/focus"); await sleep(1500);
  let st = await status(page);
  check("no UI subscriber (Focus) → processes/services/docker/wsl idle", iv(st).processes === 0 && iv(st).services === 0 && iv(st).docker === 0 && iv(st).wsl === 0, JSON.stringify(iv(st)));
  check("history baseline only: CPU sampled every 5 s", iv(st).cpu === 5000, `cpu=${iv(st).cpu}`);

  // ═════ hardware, compared with Windows ═════
  group = "hardware";
  await go(page, "#/system/hardware");
  check("React System screen mounted", await until(page, "!!document.querySelector('.sys--live .sheet')", 10000));
  check("live chip shown, no demo chip on System", await page.eval(`!!document.querySelector('.sys--live .proto-chip--live') && !document.querySelector('.sys--live .in-head .proto-chip:not(.proto-chip--live)')`));
  check("3D scene renders real part labels", await until(page, "document.querySelectorAll('.s3d-label').length >= 6", 10000));
  check("CPU value available within 4 s (first sample warms up, never 0)", await until(page, `document.querySelector('.sheet [data-metric="cpu"] [data-status]')?.dataset.status === "AVAILABLE"`, 6000));
  st = await status(page);
  check("System view → fast metrics at 1 s", iv(st).cpu === 1000 && iv(st).memory === 1000 && iv(st).gpu === 1000, JSON.stringify(iv(st)));
  // CPU: Task Manager's counter via CIM (English class name works on Turkish Windows); ±20 pts — two independent 1 s windows on a busy machine
  await go(page, "#/system/hardware/cpu"); await until(page, `!!document.querySelector('.sheet [data-metric="util"]')`);
  await sleep(1200);
  // Same definition, same window: S's time-based utilisation (% Processor Time) vs the OS idle/total tick
  // deltas (os.cpus(), NtQuerySystemInformation) over the same ~5 s. Utility (Task Manager) is reported as info.
  const os = await import('node:os');
  const snap = () => os.cpus().reduce((a, c) => { const t = c.times; a.idle += t.idle; a.total += t.user + t.nice + t.sys + t.idle + t.irq; return a; }, { idle: 0, total: 0 });
  const t0 = snap(); const sT = [], sU = [];
  for (let i = 0; i < 5; i++) { await sleep(1000); sT.push(num((await dd(page, 'utilTime')).text)); sU.push(num((await dd(page, 'util')).text)); }
  const t1 = snap(); const osBusy = (1 - (t1.idle - t0.idle) / (t1.total - t0.total)) * 100;
  const avg = (x) => x.reduce((q, v) => q + v, 0) / x.length;
  check('CPU time-based utilisation vs OS tick counters, same 5 s window (±7 pts)', Math.abs(avg(sT) - osBusy) <= 7, `S ${avg(sT).toFixed(1)} · OS ${osBusy.toFixed(1)} (S ${sT.join("/")})`);
  note("CPU utility (Task Manager counter) in the same window", `S utility avg ${avg(sU).toFixed(1)} vs time-based ${avg(sT).toFixed(1)} — utility is frequency-aware and can differ at boost clocks`);
  const temp = await dd(page, "temp");
  check("CPU temperature is UNSUPPORTED, not 0 °C", temp.status === "UNSUPPORTED" && !/\b0\s*°C/.test(temp.text), temp.text);
  const cores = await page.eval(`document.querySelectorAll('.pcores__g i').length`);
  const logical = +ps(`(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors`);
  check("per-logical-processor bars = Windows logical processors", cores === logical, `${cores} / ${logical}`);
  const invCpu = await page.eval(`document.querySelector('.sheet__spec')?.textContent ?? ""`);
  const wName = ps(`(Get-CimInstance Win32_Processor).Name`).trim();
  check("CPU model matches Windows", invCpu.includes(wName.split(" with ")[0]), `${invCpu} | ${wName}`);
  // RAM
  await go(page, "#/system/hardware/ram"); await until(page, `!!document.querySelector('.sheet [data-metric="avail"] [data-status="AVAILABLE"]')`);
  const sAvail = num((await dd(page, "avail")).text);
  const wAvailGb = +ps(`[string]([math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB, 2))`).replace(",", ".");
  check("available memory vs Windows (±0.4 GB — moving target)", Math.abs(sAvail - wAvailGb) <= 0.4, `S ${sAvail} GB · Windows ${wAvailGb} GB`);
  const mods = await page.eval(`document.querySelectorAll('.sheet__mods li').length`);
  const wMods = +ps(`@(Get-CimInstance Win32_PhysicalMemory).Count`);
  check("memory modules (SMBIOS) = Windows Win32_PhysicalMemory", mods === wMods, `${mods} / ${wMods}`);
  // GPU
  await go(page, "#/system/hardware/gpu"); await until(page, `!!document.querySelector('.sheet [data-metric="util"] [data-status]')`, 8000);
  const gName = await page.eval(`document.querySelector('#sheet-h')?.textContent ?? ""`);
  const wGpus = ps(`(Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name) -join '|'`);
  check("GPU name from DXGI matches a Windows video controller", wGpus.split("|").some((n) => n.trim() === gName.trim()), `${gName} in ${wGpus}`);
  await sleep(1500);
  const gTemp = await dd(page, "temp");
  let smi = ""; try { smi = ps(`& nvidia-smi --query-gpu=temperature.gpu,memory.used --format=csv,noheader,nounits`); } catch { /* no NVIDIA tool */ }
  if (smi && gTemp?.status === "AVAILABLE") { const [tc] = smi.split(",").map((x) => +x.trim()); check("GPU temperature vs nvidia-smi (±3 °C)", Math.abs(num(gTemp.text) - tc) <= 3, `S ${gTemp.text} · nvidia-smi ${tc} °C`); }
  else note("GPU temperature comparison", `S status ${gTemp?.status}; nvidia-smi ${smi ? "available" : "not available"}`);
  check("GPU utilisation is ≤ 100 % (engines never summed)", num((await dd(page, "util")).text) <= 100);
  // Disk
  await go(page, "#/system/hardware/ssd"); await until(page, `[...document.querySelectorAll('.sheet [data-metric]')].some((d) => d.dataset.metric === "C:" + String.fromCharCode(92) && d.querySelector('[data-status="AVAILABLE"]'))`, 8000);
  const cFree = await page.eval(`[...document.querySelectorAll('.sheet [data-metric]')].find((d) => d.dataset.metric === "C:" + String.fromCharCode(92))?.querySelector("dd")?.textContent ?? ""`);
  const wFree = +ps(`[string]([math]::Round((Get-PSDrive C).Free / 1GB, 1))`).replace(",", ".");
  check("C: free space vs Windows (±1 GB)", Math.abs(num(cFree) - wFree) <= 1, `S ${cFree} · Windows ${wFree} GB`);
  const model = await page.eval(`document.querySelector('#sheet-h')?.textContent ?? ""`);
  const wDisk = ps(`(Get-PhysicalDisk | Select-Object -ExpandProperty FriendlyName) -join '|'`);
  check("disk model matches Windows", wDisk.split("|").some((n) => n.replace(/\s/g, "").includes(model.replace(/\s/g, "").slice(0, 12)) || model.replace(/[\s_]/g, "").includes(n.replace(/[\s_]/g, "").slice(0, 10))), `${model} | ${wDisk}`);
  await shot(page, "hardware-ssd");
  // Board / fans
  await go(page, "#/system/hardware/cooler"); await sleep(300);
  check("fan speed shown as unavailable, never a number", (await dd(page, "x"))?.status === "UNSUPPORTED");
  await go(page, "#/system/hardware"); await sleep(1200); await shot(page, "hardware-overview-tr-dark");

  // ═════ processes ═════
  group = "processes";
  await go(page, "#/system/processes");
  check("process table renders", await until(page, "document.querySelectorAll('.procview tbody tr[data-key]').length > 20", 8000));
  st = await status(page);
  check("Processes view → processes every 2 s", iv(st).processes === 2000, `processes=${iv(st).processes}`);
  const sumText = await page.eval(`document.querySelector('.tblview__sum')?.textContent ?? ""`);
  const sCount = num(sumText); const wCount = +ps(`@(Get-Process).Count`);
  check("process count vs Get-Process (±15; processes start/exit between the two reads)", Math.abs(sCount - wCount) <= 15, `S ${sCount} · Windows ${wCount}`);
  const rendered = await page.eval(`document.querySelectorAll('.procview tbody tr[data-key]').length`);
  check("virtualised list keeps the DOM small", rendered <= 70, `${rendered} rows in DOM for ${sCount} processes`);
  const dumpView = async (tag) => console.log("   DOM[" + tag + "] hash=" + await page.eval("location.hash") + " :: " + (await page.eval("(document.querySelector('#view')?.innerText ?? '').slice(0, 300)")).split(String.fromCharCode(10)).join(" | "));
  globalThis.dumpView = dumpView;
  await dumpView("before-search");
  await page.eval(`(() => { const i = document.querySelector('#pq'); const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; set.call(i, 'S.exe'); i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await sleep(800); await dumpView("after-search");
  check("search finds S.exe", await until(page, `[...document.querySelectorAll('.procview tbody tr[data-key] b')].some((b) => b.textContent === 'S.exe')`, 4000));
  await page.eval(`[...document.querySelectorAll('.procview tbody tr[data-key] .linkish')].find((b) => b.textContent === 'S.exe')?.click()`);
  check("detail panel opens with publisher/path read on demand", await until(page, `!!document.querySelector('.pdetail .pdetail__path')`, 4000));
  check("no end/suspend/priority action exists (READ_ONLY)", await page.eval(`![...document.querySelectorAll('.procview button')].some((b) => /sonland|end task|kill|suspend|askıya|öncelik|priority/i.test(b.textContent))`));
  const pidReuse = await invokeErr(page, "system_get_process", { pid, start: 1_000_000_000_000 });
  check("PID-reuse guard: wrong start time → NOT_FOUND", pidReuse === "NOT_FOUND", pidReuse);
  await shot(page, "processes");

  // ═════ services / ports / network / docker / wsl ═════
  group = "infra";
  await go(page, "#/system/services");
  check("services listed", await until(page, "document.querySelectorAll('.dtable tbody tr[data-key]').length > 50", 10000));
  await dumpView("services");
  const sSvc = await page.eval(`document.querySelectorAll('.dtable tbody tr[data-key]').length`);
  const wSvc = +ps(`@(Get-Service -ErrorAction SilentlyContinue | Where-Object { $_.ServiceType -notmatch 'Driver' }).Count`);
  check("service count vs Get-Service (±10 %)", Math.abs(sSvc - wSvc) <= Math.max(10, wSvc * 0.1), `S ${sSvc} · Windows ${wSvc}`);
  check("no start/stop buttons on services (READ_ONLY)", await page.eval(`![...document.querySelectorAll('.tblview button:not([role=radio])')].some((b) => /başlat|durdur|start|stop/i.test(b.textContent))`));
  await go(page, "#/system/ports");
  check("ports listed", await until(page, "document.querySelectorAll('.dtable tbody tr[data-key]').length > 3", 8000));
  const sTcp = num(await page.eval(`document.querySelector('.tblview__sum')?.textContent ?? ""`));
  // Same definition as S (IP Helper endpoints = address + port + PID, IPv4 and IPv6 separately): netstat -ano.
  // Get-NetTCPConnection (CIM) hides the IPv4 side of some dual-stack kernel listeners (e.g. 445, 5357) → info only.
  const wTcp = +ps(`@(netstat -ano -p TCP; netstat -ano -p TCPv6) | Where-Object { $_ -match 'LISTENING' } | ForEach-Object { $c = ($_ -split '\\s+') | Where-Object { $_ }; "$($c[1])|$($c[4])" } | Sort-Object -Unique | Measure-Object | Select-Object -ExpandProperty Count`);
  const cimTcp = +ps(`@(Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Select-Object LocalAddress,LocalPort,OwningProcess -Unique).Count`);
  check("TCP listening endpoints vs netstat -ano (same IP Helper definition, ±2 for sockets opening/closing between reads)", Math.abs(sTcp - wTcp) <= 2, `S ${sTcp} · netstat ${wTcp}`);
  note("TCP listeners per Get-NetTCPConnection (CIM view, omits some dual-stack IPv4 entries)", `${cimTcp}`);
  await go(page, "#/system/network");
  check("network adapters with live rates", await until(page, "document.querySelectorAll('.netnode').length >= 1 && !!document.querySelector('.netnode [data-status=\"AVAILABLE\"]')", 8000));
  const wifi = ps(`(Get-NetAdapter -Physical | Where-Object Status -eq 'Up' | Select-Object -First 1 -ExpandProperty Name)`);
  check("connected physical adapter shown", !wifi || (await page.eval(`[...document.querySelectorAll('.netnode b')].some((b) => b.textContent === ${JSON.stringify(wifi)})`)), wifi);
  await go(page, "#/system/docker");
  check("Docker state resolved", await until(page, "!!document.querySelector('.dockview .infra__head .state')", 12000));
  const dState = await page.eval(`document.querySelector('.dockview .infra__head .state')?.textContent ?? ""`);
  const pipe = ps(`Test-Path '\\\\.\\pipe\\docker_engine'`) === "True";
  check("Docker state matches the engine pipe (running ⇔ pipe present)", pipe ? /çalışıyor|running/i.test(dState) && !/çalışmıyor|not running/i.test(dState) : /çalışmıyor|bulunamadı|not running|not found/i.test(dState), dState);
  check("no container start/stop/prune buttons (READ_ONLY)", await page.eval(`![...document.querySelectorAll('.dockview button')].some((b) => /başlat|durdur|start|stop|prune|sil|delete|pull/i.test(b.textContent))`));
  await go(page, "#/system/wsl");
  check("WSL distributions listed", await until(page, "document.querySelectorAll('.dtable tbody tr[data-key]').length >= 1 || !!document.querySelector('.lstate[aria-busy=false]')", 12000));
  const sDist = await page.eval(`[...document.querySelectorAll('.dtable tbody tr[data-key]')].map((r) => r.dataset.key).sort().join(',')`);
  const wDist = ps(`(Get-ChildItem HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Lxss -ErrorAction SilentlyContinue | ForEach-Object { (Get-ItemProperty $_.PSPath).DistributionName } | Sort-Object) -join ','`);
  check("WSL distributions = registry", sDist === wDist, `${sDist} | ${wDist}`);
  check("WSL running state read (or honestly unknown)", await until(page, `[...document.querySelectorAll('.dtable tbody td:nth-child(2)')].every((td) => /çalışıyor|durdurulmuş|bilinmiyor|running|stopped|unknown/i.test(td.textContent))`, 8000));

  // ═════ React lifecycle: leaving System releases everything ═════
  group = "lifecycle";
  const before = await page.eval(`document.getElementsByTagName('*').length`);
  for (let i = 0; i < 5; i++) {
    await go(page, "#/system/hardware"); await until(page, "!!document.querySelector('.hwlab canvas')", 8000); await sleep(400);
    await go(page, "#/system/processes"); await until(page, "document.querySelectorAll('.procview tbody tr').length > 5", 8000);
    await go(page, "#/focus"); await sleep(400);
  }
  check("after leaving: React root unmounted", await page.eval(`!document.querySelector('.react-host')`));
  check("after leaving: WebGL canvas released (0 canvases)", (await page.eval(`document.querySelectorAll('canvas').length`)) === 0);
  await sleep(1200);
  st = await status(page);
  check("after leaving: no System subscription remains", !st.clients.includes("system") && iv(st).processes === 0, `clients=${JSON.stringify(st.clients)} processes=${iv(st).processes}`);
  const after = await page.eval(`document.getElementsByTagName('*').length`);
  check("DOM size stable after 5 System round trips", Math.abs(after - before) < 200, `${before} → ${after}`);

  // ═════ Home / Command / Atlas ═════
  group = "surfaces";
  await go(page, "#/home");
  check("Home system line is live (real CPU value, live chip)", await until(page, `!!document.querySelector('#home-sys .proto-chip--live') && /CPU\\s*%\\d/.test(document.querySelector('#home-sys').textContent)`, 8000));
  st = await status(page);
  check("Home subscribes at the normal rate (3 s)", st.clients.includes("home") && iv(st).cpu === 3000, `cpu=${iv(st).cpu}`);
  await page.eval(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }))`);
  await sleep(300);
  await page.eval(`(() => { const i = document.querySelector('.cmd input, [role=combobox]'); const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; set.call(i, 'cpu'); i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  check("S Command offers 'CPU kullanımını göster' (live, navigation only)", await until(page, `[...document.querySelectorAll('[role=option]')].some((o) => /CPU kullanımını göster/.test(o.textContent))`, 3000));
  await page.eval(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
  // Phase 12 replaced the native Atlas (#/atlas → atlas-live). These two checks were stale since then (qa-system was
  // skipped in Phase 12) and were updated in Phase 13 to the same intent on the new Atlas.
  await go(page, "#/atlas");
  check("Atlas shows the live map built from real engines (not the demo map)", await until(page, "!!document.querySelector('.atl svg.at-svg') && !document.querySelector('.at-map')", 10000));
  const ag = await page.eval(`window.__TAURI_INTERNALS__.invoke("atlas_get_graph", { query: { layers: [], search: null, focus: null, depth: null, projectId: null, includeIdle: true, limit: 400 } })`, true);
  check("Atlas: every relation carries evidence and a basis (no guessed links)", ag.nodes.length > 3 && ag.edges.every((x) => x.evidence && x.basis?.startsWith("atl.b.")), `${ag.nodes.length} nodes · ${ag.edges.length} edges`);

  // ═════ settings drive native behaviour ═════
  group = "settings";
  await go(page, "#/settings/system");
  check("Permission Center lists sources", await until(page, "document.querySelectorAll('#sys-perm tr[data-src]').length === 9", 8000));
  await page.eval(`document.querySelector('[data-sw="src.processes"]').click()`); await sleep(600);
  await go(page, "#/system/processes");
  check("processes switched off → explicit 'disabled' state, no demo fallback", await until(page, `/Ayarlar|Settings/.test(document.querySelector('.sys__main')?.textContent ?? '') && !document.querySelector('.procview tbody tr[data-key]')`, 6000));
  st = await status(page);
  check("switched-off source has zero demand", iv(st).processes === 0, `processes=${iv(st).processes}`);
  const audit = await invoke(page, "security_list_audit", { limit: 20 });
  check("permission change written to the audit log", audit.some((a) => a.kind === "permission" && a.subject === "Processes"), JSON.stringify(audit.slice(0, 2)));
  await go(page, "#/settings/system"); await until(page, "!!document.querySelector('[data-sw=\"src.processes\"]')");
  await page.eval(`document.querySelector('[data-sw="src.processes"]').click()`); await sleep(400);
  await page.eval(`document.querySelector('[data-sw="sys.enabled"]').click()`); await sleep(800);
  st = await status(page);
  check("telemetry off → every interval 0 (nothing is read)", st.intervals.every(([, ms]) => ms === 0), JSON.stringify(iv(st)));
  await go(page, "#/system/hardware");
  check("telemetry off → System says so (no stale values)", await until(page, `/kapalı|off/i.test(document.querySelector('.sys__main .lstate')?.textContent ?? '')`, 5000));
  await go(page, "#/settings/system"); await until(page, "!!document.querySelector('[data-sw=\"sys.enabled\"]')");
  await page.eval(`document.querySelector('[data-sw="sys.enabled"]').click()`); await sleep(800);
  st = await status(page);
  check("telemetry on again → baseline resumes", iv(st).cpu === 5000, `cpu=${iv(st).cpu}`);

  // ═════ minimise ═════
  group = "window";
  await go(page, "#/system/hardware"); await until(page, "!!document.querySelector('.hwlab canvas')"); await sleep(1500);
  const HW = mainHwnd(pid); // captured while visible (unreliable when minimised)
  await page.eval(`document.querySelector('[data-win=min]').click()`); await sleep(1200);
  st = await status(page);
  check("minimised → UI sampling paused (only the 5 s history baseline)", st.visible === "minimized" && iv(st).cpu === 5000 && iv(st).processes === 0, `${st.visible} ${JSON.stringify(iv(st))}`);
  ps(`Add-Type -Namespace S -Name R -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);'; [void][S.R]::ShowWindow([IntPtr]${HW}, 9)`);
  await sleep(1500);
  st = await status(page);
  check("restored → 1 s sampling resumes", st.visible === "visible" && iv(st).cpu === 1000, `${st.visible} cpu=${iv(st).cpu}`);

  // ═════ history ═════
  group = "history";
  const h = await invoke(page, "system_get_history", { metric: "cpu", range: "min15" });
  check("15-min CPU history has points (memory ring)", h.points.length >= 3 && h.origin === "memory", `${h.points.length} points`);
  const stats = await invoke(page, "system_get_history_stats");
  check("history stats report an upper bound for the retention", stats.enabled && stats.estMaxBytes > 0 && stats.days === 7, JSON.stringify(stats));
  const cleared = await invoke(page, "system_clear_history");
  check("clear history works (S's own data only)", typeof cleared === "number");
  check("history clear audited", (await invoke(page, "security_list_audit", { limit: 5 })).some((a) => a.kind === "history_clear"));

  // ═════ language ═════
  group = "i18n";
  await go(page, "#/settings/general"); await until(page, "!!document.querySelector('[data-seg=\"lang\"] [data-v=\"en\"]')");
  await page.eval(`document.querySelector('[data-seg="lang"] [data-v="en"]').click()`); await sleep(400);
  await go(page, "#/system/hardware/cpu"); await until(page, "!!document.querySelector('.sheet [data-metric=\"temp\"]')");
  check("English UI on the live screen", await page.eval(`document.querySelector('.sys--live h1')?.textContent === 'Hardware Laboratory' && /Not supported/.test(document.querySelector('.sheet [data-metric="temp"]').textContent)`));
  await go(page, "#/system/hardware"); await sleep(1500); await shot(page, "hardware-overview-en-dark");
  await go(page, "#/settings/general"); await until(page, "!!document.querySelector('[data-seg=\"lang\"] [data-v=\"tr\"]')");
  await page.eval(`document.querySelector('[data-seg="lang"] [data-v="tr"]').click()`); await sleep(300);

  // ═════ quit ═════
  group = "quit";
  const left = await quit();
  check("quit ends every S process (sampler threads stopped)", left.length === 0, `${left.length} left`);
} catch (e) {
  check("suite aborted", false, e.stack?.split("\n").slice(0, 3).join(" | "));
  if (cur) { try { await quit(); } catch { /* ignore */ } }
} finally {
  await sleep(500);
  group = "isolation";
  check("user's production S folder unchanged (SHA-256 of every file)", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0), Object.keys(PROD0).join(","));
  cleanupTestData();
}
if (EXC.length) console.log("page exceptions: " + [...new Set(EXC)].slice(0, 10).join(" || "));
const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length, info = R.filter((r) => r.ok === null).length;
writeFileSync(join(OUT, "qa-system.json"), JSON.stringify(R, null, 2));
console.log(`QA-system: ${pass}/${pass + fail} passed · ${info} info`);
process.exit(fail ? 1 : 0);
