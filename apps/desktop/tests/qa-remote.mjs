// Phase 17 — S Remote Command Center QA on the REAL release S.exe (isolated s-test-* data directory, fresh DB).
// The "phone" is (a) a Node HTTP client talking to S's loopback listener with the Host / Origin a private HTTPS proxy
// (Tailscale Serve) would forward, and (b) headless Microsoft Edge in iPhone / Android viewports going through a local
// TLS proxy that plays Tailscale Serve's part (throw-away self-signed certificate, test profile only).
// Neither is a real iPhone, Safari or Tailscale: those are MANUAL (docs/guides/IPHONE_REMOTE_SETUP_TR.md).
// Nothing leaves the machine: no Tailscale command is run, no firewall rule, no public port. Side effects on the
// computer (media, volume, app launch) are SIMULATED by S's synthetic control adapter in test mode; AI tasks run the
// synthetic provider fixture (never Claude / Codex); the Assistant uses S's local rules (no model, no network).
import http from "node:http";
import https from "node:https";
import net from "node:net";
import { mkdirSync, writeFileSync, readFileSync, existsSync, copyFileSync, mkdtempSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DB, freshTestData, productionFingerprint, cleanupTestData, rmDir } from "./native.mjs";
import { launchEdge, openPage } from "../../../design/studio/tests/cdp.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase17"); mkdirSync(OUT, { recursive: true });
const PORT = 9267;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info !== "" ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const until = async (fn, ms = 10000) => { const t = Date.now(); while (Date.now() - t < ms) { try { const v = await fn(); if (v) return v; } catch { /* busy */ } await sleep(80); } return false; };
const dbRows = (sql) => { const db = new DatabaseSync(TEST_DB, { readOnly: true }); try { return db.prepare(sql).all(); } finally { db.close(); } };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).catch((e) => { throw new Error(${lit(cmd)} + ": " + JSON.stringify(e)); })`, true);
const rejected = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => false, () => true)`, true);
const mbTree = (root) => Math.round(Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`)) / 1048576);
const listeners = (pid) => {
  const s = ps(`$ids=@(${tree(pid).map((x) => x.pid).join(",")}); @(Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object { $ids -contains $_.OwningProcess } | ForEach-Object { "$($_.LocalAddress)|$($_.LocalPort)" }) -join ' '`).trim();
  return s ? s.split(/\s+/).map((x) => { const i = x.lastIndexOf("|"); return { addr: x.slice(0, i), port: +x.slice(i + 1) }; }).filter((x) => x.port !== PORT) : [];
};
const canConnect = (port, host = "127.0.0.1") => new Promise((res) => { const s = net.connect({ port, host, timeout: 1500 }); s.on("connect", () => { s.destroy(); res(true); }); s.on("error", () => res(false)); s.on("timeout", () => { s.destroy(); res(false); }); });
// below Windows' dynamic range (49152+): a port from that range can be taken by any program's outgoing connection
const canBind = (p) => new Promise((res) => { const s = net.createServer(); s.once("error", () => res(false)); s.listen(p, "127.0.0.1", () => s.close(() => res(true))); });
const freePort = async () => { for (;;) { const p = 41000 + Math.floor(Math.random() * 6000); if (await canBind(p)) return p; } };

// ── the Node "phone" ──
const PRIV = "qa-pc.s-test.ts.net";
let RP = 0;
const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const PIXEL = "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";
const agent = new http.Agent({ keepAlive: true, maxSockets: 8 });
class Phone {
  jar = {}; raw = [];
  cookie() { return Object.entries(this.jar).map(([k, v]) => `${k}=${v}`).join("; "); }
  take(res) {
    for (const c of res.headers["set-cookie"] ?? []) {
      this.raw.push(c); const [kv] = c.split(";"); const i = kv.indexOf("="); const v = kv.slice(i + 1);
      if (v) this.jar[kv.slice(0, i)] = v; else delete this.jar[kv.slice(0, i)];
    }
  }
  req(method, path, { body, headers = {}, drop = [], raw, key, keep = true } = {}) {
    const h = { Host: PRIV, "X-S-Remote": "1", "User-Agent": IPHONE };
    if (method === "POST") Object.assign(h, { Origin: `https://${PRIV}`, "Content-Type": "application/json", "Idempotency-Key": key ?? randomBytes(16).toString("hex") });
    if (this.cookie()) h.Cookie = this.cookie();
    Object.assign(h, headers); for (const d of drop) delete h[d];
    const payload = raw ?? (method === "POST" ? JSON.stringify(body ?? {}) : undefined);
    if (payload !== undefined) h["Content-Length"] = Buffer.byteLength(payload);
    return new Promise((res, rej) => {
      const r = http.request({ host: "127.0.0.1", port: RP, method, path: path.startsWith("/") ? path : `/api/v1/${path}`, headers: h, agent: keep ? agent : false, setHost: false }, (m) => {
        const b = []; m.on("data", (d) => b.push(d));
        m.on("end", () => { this.take(m); const t = Buffer.concat(b).toString("utf8"); let j = null; try { j = JSON.parse(t); } catch { /* not json */ } res({ status: m.statusCode, headers: m.headers, text: t, json: j }); });
      });
      r.on("error", rej); r.setTimeout(25000, () => r.destroy(new Error("client timeout")));
      if (payload !== undefined) r.write(payload); r.end();
    });
  }
  get(p, o) { return this.req("GET", p, o); }
  post(p, body, o) { return this.req("POST", p, { body, ...o }); }
  stream(topics = "") {
    const s = { events: [], open: false, closed: false, status: 0 };
    const r = http.request({ host: "127.0.0.1", port: RP, path: `/api/v1/events?topics=${topics}`, headers: { Host: PRIV, "X-S-Remote": "1", Cookie: this.cookie() }, agent: false, setHost: false }, (m) => {
      s.status = m.statusCode; s.open = true; let buf = "";
      m.on("data", (d) => { buf += d; let i; while ((i = buf.indexOf("\n\n")) >= 0) { const c = buf.slice(0, i); buf = buf.slice(i + 2); const k = /^event: (.*)$/m.exec(c); if (k) s.events.push({ kind: k[1] }); } });
      m.on("error", () => {}); m.on("close", () => { s.closed = true; });
    });
    r.on("error", () => { s.closed = true; }); r.end(); s.stop = () => r.destroy(); return s;
  }
}
const ALL = ["systemRead", "aiRead", "projectRead", "focusRead", "notificationsRead", "media", "appLaunch", "workspace", "assistant", "aiPlan", "aiExecute", "automation", "focusControl", "windowsControl", "knowledge"];
const secretOf = (start) => start.url.split("#pair=")[1];
async function pairPhone(page, scopes, name) {
  const st = await invoke(page, "remote_start_pairing"); const ph = new Phone();
  const c = await ph.post("pair/claim", { pairing: secretOf(st), name });
  if (c.status !== 200) throw new Error(`claim ${c.status} ${c.text}`);
  await invoke(page, "remote_approve_pairing", { id: st.id, scopes, name: null });
  const s = await ph.get("pair/status"); if (s.json?.state !== "approved") throw new Error(`pair status ${s.text}`);
  ph.id = (await ph.get("session")).json.device.id; return ph;
}

// ── synthetic fixtures ──
const FIXSRC = join(ROOT, "target", "release", "s-ai-fixture.exe");
if (!existsSync(FIXSRC)) { console.error(`missing ${FIXSRC} — cargo build -p s-orchestrator --bin s-ai-fixture --release`); process.exit(2); }
const BIN = mkdtempSync(join(tmpdir(), "s-test-rmtbin-")); const FIXTURE = join(BIN, "s-ai-fixture.exe"); copyFileSync(FIXSRC, FIXTURE);
const LOG = mkdtempSync(join(tmpdir(), "s-test-rmtlog-")); const FIX = mkdtempSync(join(tmpdir(), "s-test-rmtfix-")); const TLS = mkdtempSync(join(tmpdir(), "s-test-rmttls-"));
const put = (rel, c) => { const p = join(FIX, rel); mkdirSync(join(p, ".."), { recursive: true }); writeFileSync(p, c); };
put("zzrmt-app/package.json", `{"name":"zzrmt-app"}`); put("zzrmt-app/README.md", "# zzrmt-app\nUzaktan arama icin kirpikotu anahtar kelimesi.\n");
put("zzrmt-hidden/package.json", `{"name":"zzrmt-hidden"}`); put("zzrmt-hidden/README.md", "# zzrmt-hidden\nBu kaynak telefona kapali: kirpikotu gizlisozcuk.\n");

freshTestData();
let cur = null, edge = null, proxy = null;
async function start(unlock) {
  const { pid } = launch({ debugPort: PORT, env: { S_TEST_PICK_FOLDER: FIX, S_TEST_AI_FIXTURE: FIXTURE, S_FIXTURE_LOG: LOG, ...(unlock ? { S_TEST_REMOTE_UNLOCK: "1" } : {}) } });
  await waitTitle(pid, "S · ", 20000); const page = await attach(PORT);
  await until(() => page.eval("!!document.querySelector('#view > *')"), 15000); cur = { pid, page }; return cur;
}
async function quit() {
  if (!cur) return []; const pids = tree(cur.pid).map((x) => x.pid);
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 60 && left.length; i++) { await sleep(150); left = alive(pids); }
  try { cur.page.close(); } catch { /* */ } cur = null; return left;
}

try {
  RP = await freePort();
  let { pid, page } = await start(true);
  const setRemote = async (o) => { const s = (await invoke(page, "remote_get_status")).settings; return invoke(page, "remote_set_settings", { settings: { ...s, ...o } }); };
  const gate = async (name, want, p) => { const r = await p; check(name, want.includes(r.status), `${r.status} ${r.json?.error ?? ""}`); return r; };

  group = "off = nothing listens";
  const s0 = await invoke(page, "remote_get_status");
  check("off by default on a fresh database", s0.settings.enabled === false && s0.server === "off" && !s0.localUrl && s0.settings.privateHost === null);
  check("S owns no listening TCP socket while off", listeners(pid).length === 0, JSON.stringify(listeners(pid)));
  check("pairing cannot start while off", await rejected(page, "remote_start_pairing"));
  for (const [l, o] of [
    ["a privileged port", { port: 80 }], ["an IP literal as private name", { privateHost: "192.168.1.5" }], ["a URL as private name", { privateHost: "https://x.ts.net/" }],
    ["a wildcard name", { privateHost: "*.ts.net" }], ["half-set quiet hours", { notify: { ...s0.settings.notify, quietStart: 60, quietEnd: null } }],
  ]) check(`settings refuse ${l}`, await rejected(page, "remote_set_settings", { settings: { ...s0.settings, ...o } }));
  const ram0 = mbTree(pid);

  group = "listener";
  await setRemote({ enabled: true, port: RP, privateHost: PRIV });
  const on = await until(async () => { const s = await invoke(page, "remote_get_status"); return s.server === "running" && s; });
  check("turned on: running, private https address shown", on && on.privateUrl?.startsWith(`https://${PRIV}`), on?.privateUrl ?? JSON.stringify(await invoke(page, "remote_get_status").then((x) => [x.server, x.reason, x.settings.port])));
  const ls = listeners(pid);
  check("exactly one listener, bound to 127.0.0.1 only", ls.length === 1 && ls[0].addr === "127.0.0.1" && ls[0].port === RP, JSON.stringify(ls));
  const lan = ps(`(Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' } | Select-Object -First 1).IPAddress`).trim();
  if (lan) check("not reachable on the computer's network address", !(await canConnect(RP, lan))); else note("network address", "none found — NOT_RUN");
  note("listener cost", `S tree ${ram0} MB → ${mbTree(pid)} MB private working set`);

  group = "request gate";
  const anon = new Phone();
  await gate("wrong Host (DNS rebinding) → 421", [421], anon.get("hello", { headers: { Host: "evil.example" } }));
  await gate("private name with a foreign port → 421", [421], anon.get("hello", { headers: { Host: `${PRIV}:8443` } }));
  await gate("X-Forwarded-Host cannot rescue a wrong Host", [421], anon.get("hello", { headers: { Host: "evil.example", "X-Forwarded-Host": PRIV } }));
  await gate("cross-site fetch → 403", [403], anon.get("hello", { headers: { "Sec-Fetch-Site": "cross-site" } }));
  await gate("no CSRF header → 403", [403], anon.get("hello", { drop: ["X-S-Remote"] }));
  await gate("foreign Origin → 403", [403], anon.post("pair/claim", {}, { headers: { Origin: "https://evil.example" } }));
  await gate("http Origin for the private name → 403 (no downgrade)", [403], anon.post("pair/claim", {}, { headers: { Origin: `http://${PRIV}` } }));
  await gate("POST without Origin → 403", [403], anon.post("pair/claim", {}, { drop: ["Origin"] }));
  await gate("form content type → 415", [415], anon.post("pair/claim", {}, { headers: { "Content-Type": "application/x-www-form-urlencoded" } }));
  await gate("PUT → 405", [405], anon.req("PUT", "session"));
  await gate("OPTIONS preflight gets no CORS grant", [405, 403], anon.req("OPTIONS", "session"));
  await gate("body over 32 KiB → 413", [413], anon.post("pair/claim", null, { raw: JSON.stringify({ x: "a".repeat(40000) }), keep: false }));
  const hello = await anon.get("hello");
  check("hello says only the API version", hello.status === 200 && Object.keys(hello.json).join() === "apiVersion", hello.text);
  check("no CORS header", !Object.keys(hello.headers).some((k) => k.startsWith("access-control-")));
  const un = []; for (const p of ["session", "home", "system", "projects", "ai/tasks", "approvals", "notifications", "focus", "apps", "events", "knowledge/search?q=a"]) un.push((await anon.get(p)).status);
  check("every read endpoint refuses an unauthenticated phone", un.every((s) => s === 401), un.join(","));
  await gate("guessed cookies → 401", [401], anon.get("home", { headers: { Cookie: `__Host-s_sid=${"ab".repeat(32)}; __Host-s_dev=${"cd".repeat(32)}` } }));

  group = "static shell";
  const root = await anon.get("/");
  check("S Remote's own page with strict CSP, nosniff, no framing, HSTS on the private name", root.status === 200 && root.text.includes("data-s-remote") && /frame-ancestors 'none'/.test(root.headers["content-security-policy"]) && !/unsafe/.test(root.headers["content-security-policy"]) && root.headers["x-content-type-options"] === "nosniff" && !!root.headers["strict-transport-security"]);
  check("/index.html is the phone page, never the desktop app", (await anon.get("/index.html")).text.includes("data-s-remote"));
  const st200 = []; for (const p of ["/", "/sw.js", "/manifest.webmanifest", "/icon-192.png", "/icon-512.png", "/apple-touch-icon.png"]) st200.push((await anon.get(p)).status);
  check("every file of the installable web app is served", st200.every((x) => x === 200), st200.join(","));
  const st404 = []; for (const p of ["/island.html", "/dock.html", "/../Cargo.toml", "/assets/../index.html", "/assets/%2e%2e/index.html", "/src/main.ts", "/assets/nope.js"]) st404.push((await anon.get(p)).status);
  check("desktop pages, traversal and unknown files → 404", st404.every((s) => s === 404), st404.join(","));

  group = "pairing";
  const p1 = await invoke(page, "remote_start_pairing");
  check("the QR address is the private https name, the secret only in the fragment", p1.url.startsWith(`https://${PRIV}/#pair=`) && !p1.url.includes("?") && p1.qrSvg.includes("<svg"));
  const A = new Phone(), B = new Phone();
  await gate("a wrong secret is refused", [403], A.post("pair/claim", { pairing: `${p1.id}.${"00".repeat(32)}`, name: "x" }));
  const cl = await A.post("pair/claim", { pairing: secretOf(p1), name: "QA iPhone" });
  const view = await invoke(page, "remote_get_pairing");
  check("phone and desktop show the same comparison code", cl.status === 200 && view.state === "claimed" && view.code === cl.json.code && view.name === "QA iPhone" && view.client === "iPhone · Safari", view.client);
  check("a claim gives no access before the desktop approves", (await A.get("home")).status === 401 && (await A.get("pair/status")).json.state === "waiting");
  await gate("the same QR cannot be claimed twice", [409, 410, 403], B.post("pair/claim", { pairing: secretOf(p1), name: "thief" }));
  check("power can never be granted", await rejected(page, "remote_approve_pairing", { id: p1.id, scopes: ["systemRead", "power"], name: null }));
  await invoke(page, "remote_approve_pairing", { id: p1.id, scopes: ["systemRead"], name: null });
  const ok = await A.get("pair/status"); const sess = await A.get("session"); A.id = sess.json?.device?.id;
  check("approved: a session with exactly the chosen scope", ok.json.state === "approved" && sess.json.scopes.join() === "systemRead");
  const ck = A.raw.filter((c) => /^__Host-s_(sid|dev)=[0-9a-f]/.test(c));
  check("cookies: __Host-, HttpOnly, Secure, SameSite=Strict, Path=/, no Domain", ck.length === 2 && ck.every((c) => /HttpOnly/.test(c) && /Secure/.test(c) && /SameSite=Strict/.test(c) && /Path=\//.test(c) && !/Domain=/i.test(c)));
  const p2 = await invoke(page, "remote_start_pairing"); const D = new Phone(); await D.post("pair/claim", { pairing: secretOf(p2), name: "denied" }); await invoke(page, "remote_deny_pairing", { id: p2.id });
  const den = await D.get("pair/status");
  check("denied on the desktop: no credential", (den.json.state === "denied" || den.status === 410) && !D.jar["__Host-s_sid"], den.text);
  const p3 = await invoke(page, "remote_start_pairing");
  for (let i = 0; i < 6; i++) await B.post("pair/claim", { pairing: `${p3.id}.${randomBytes(32).toString("hex")}`, name: "x" });
  await gate("after 5 wrong secrets the QR is dead even for the right secret", [403, 409, 410, 429], B.post("pair/claim", { pairing: secretOf(p3), name: "x" }));
  const p4 = await invoke(page, "remote_start_pairing"); await invoke(page, "remote_cancel_pairing");
  await gate("a cancelled QR cannot be claimed", [403, 409, 410], B.post("pair/claim", { pairing: secretOf(p4), name: "x" }));

  group = "authorization";
  const dr = [];
  for (const p of ["projects", "ai/tasks", "focus", "notifications", "apps", "workspaces", "automations", "knowledge/search?q=kirpikotu"]) dr.push((await A.get(p)).status);
  for (const [p, b] of [["media/next", {}], ["volume", { percent: 10 }], ["focus/start", { minutes: 25 }], ["assistant/send", { conversationId: null, text: "x", lang: "tr" }], ["ai/drafts", {}], ["apps/notepad/plan", {}]]) dr.push((await A.post(p, b)).status);
  check("a read-only device gets 403 on every other scope", dr.every((s) => s === 403), dr.join(","));
  const hm = await A.get("home");
  check("Home carries only the granted section", hm.status === 200 && !!hm.json.data.system && !hm.json.data.ai && !hm.json.data.media && !hm.json.data.focus, Object.keys(hm.json?.data ?? {}).join(","));

  group = "fixture data";
  await invoke(page, "projects_pick_root", { kind: "parent" });
  await until(async () => (await invoke(page, "projects_list")).filter((p) => /zzrmt/.test(p.name)).length === 2, 30000);
  const projs = await invoke(page, "projects_list"); const P = projs.find((p) => p.name === "zzrmt-app"), H = projs.find((p) => p.name === "zzrmt-hidden");
  const srcs = [];
  for (const x of [P, H]) {
    const pl = await invoke(page, "knowledge_plan_project", { projectId: x.id, all: false }); const sr = await invoke(page, "knowledge_add_source", { token: pl.token });
    await invoke(page, "knowledge_start_index", { sourceId: sr.id }); srcs.push(sr);
    await until(async () => (await invoke(page, "knowledge_get_project", { projectId: x.id })).indexed >= 1, 30000);
  }
  const wsId = await invoke(page, "workspaces_save", { id: null, revision: null, input: { name: "zzrmt-ws", description: "", category: "development", projectId: P.id, spec: { v: 1, apps: [], preset: null, focus: { start: false, minutes: 25 } } } });
  const tpls = await invoke(page, "automation_list_templates").catch((e) => { note("automation templates", e.message.slice(0, 120)); return []; });
  for (const tp of tpls.slice(0, 3)) await invoke(page, "automation_create_from_template", { template: tp.id, lang: "tr" });
  check("synthetic projects, sources, workspace ready", !!P && !!H && srcs.length === 2 && !!wsId, `${tpls.length} templates`);
  const F = await pairPhone(page, ALL, "QA full");

  group = "idempotency, replay, approvals";
  const k = randomBytes(16).toString("hex"); const v1 = await F.post("volume", { percent: 30 }, { key: k }); const v2 = await F.post("volume", { percent: 30 }, { key: k });
  check("a repeated tap replays the stored answer", v1.status === 200 && v2.status === 200 && !!v2.headers["idempotent-replay"] && !v1.headers["idempotent-replay"], v1.text);
  await gate("the same key with another request → 422", [422], F.post("volume", { percent: 90 }, { key: k }));
  await gate("no key → 400", [400], F.post("volume", { percent: 30 }, { drop: ["Idempotency-Key"] }));
  await gate("volume out of range → 400", [400], F.post("volume", { percent: 101 }));
  await gate("unknown field → 400", [400], F.post("volume", { percent: 30, admin: true }));
  const appsR = await F.get("apps"); const apps = appsR.json ?? [];
  check("applications are offered without file paths", apps.length > 0 && !/[A-Z]:\\\\/.test(appsR.text), apps.length);
  const planApp = async () => { const r = await F.post(`apps/${encodeURIComponent(apps[0].id)}/plan`, {}); if (!r.json?.approval) throw new Error(`app plan ${r.status} ${r.text}`); return r.json.approval; };
  const decide = (ph, a, decision, target = a.target) => ph.post(`approvals/${a.id}`, { decision, target, kind: a.kind });
  const a1 = await planApp();
  check("an approval carries no native token", !!a1.id && !/token|native/i.test(JSON.stringify(a1)), Object.keys(a1).join(","));
  await gate("approving with another target is refused", [409, 403, 400], decide(F, a1, "approve", "something-else"));
  const a2 = await planApp(); const G = await pairPhone(page, ["appLaunch"], "QA other");
  await gate("another paired phone cannot approve it", [403, 404, 410, 409], decide(G, a2, "approve"));
  const a3 = await planApp(); const r3 = await decide(F, a3, "approve");
  check("the owner's approval runs (simulated in test mode)", r3.status === 200, r3.text.slice(0, 120));
  await gate("replaying the same approval with a new key is refused", [404, 409, 410], decide(F, a3, "approve"));
  const a4 = await planApp(); await gate("reject works", [200], decide(F, a4, "reject")); await gate("a rejected approval cannot be approved later", [404, 409, 410], decide(F, a4, "approve"));
  const lo = []; for (const p of ["power/shutdown", "control/radio", "permissions/grant", "knowledge/sources/add"]) { const r = await F.post(p, {}); lo.push(`${r.status}:${r.json?.error}`); }
  check("power, radios, permissions and sources always need the desktop", lo.every((x) => x === "403:localRequired"), lo.join(","));

  group = "modules through the phone";
  const pj = await F.get("projects"); check("projects listed without file paths", pj.status === 200 && pj.json.some((x) => x.id === P.id) && !pj.text.includes("s-test-") && !/[A-Z]:\\\\/.test(pj.text));
  const pd = await F.get(`projects/${P.id}`); check("project detail without file paths", pd.status === 200 && pd.json.name === "zzrmt-app" && !pd.text.includes("s-test-"));
  check("knowledge is closed until sources are chosen for phones", (await F.get("knowledge/search?q=kirpikotu")).json?.error === "knowledgeOff");
  await setRemote({ knowledgeSources: [String(srcs[0].id)] });
  const kn = await F.get("knowledge/search?q=kirpikotu"); check("only the chosen source is searched, no paths", kn.status === 200 && kn.json.hits.length > 0 && !kn.text.includes("gizlisozcuk") && !kn.text.includes("s-test-"), `${kn.json?.hits?.length} hits`);
  const sy = await F.get("system"); check("system summary", sy.status === 200 && "cpu" in sy.json);
  const f1 = await F.post("focus/start", { minutes: 25 }), f2 = await F.post("focus/pause"), f3 = await F.post("focus/resume"), f4 = await F.post("focus/complete");
  check("focus start / pause / resume / complete drive the real timer", f1.json?.ticking === true && f2.json?.ticking === false && f3.json?.ticking === true && f4.status === 200, [f1, f2, f3, f4].map((x) => x.json?.state ?? x.status).join(" → "));
  const dr1 = await F.post("ai/drafts", { title: "QA remote", prompt: "Summarise the README.", provider: "claude", projectId: P.id, taskType: "codeReview" });
  check("an AI draft is saved and does not run", dr1.status === 200 && dr1.json.state === "draft" && readdirSync(LOG).length === 0, dr1.text.slice(0, 100));
  const planR = await F.post(`ai/tasks/${dr1.json.id}/plan`, {}); const ap = planR.json?.approval;
  check("the approval shows the exact prompt and read-only scope", ap?.summary.tasks[0].prompt.includes("Summarise the README.") && ap.summary.tasks[0].scope === "readOnly", ap ? "" : planR.text.slice(0, 150));
  check("nothing ran before approval", (await F.get(`ai/tasks/${dr1.json.id}`)).json.startedAt == null);
  if (ap) {
    const run = await decide(F, ap, "approve"); let lastTask = null;
    const done = await until(async () => { lastTask = (await F.get(`ai/tasks/${dr1.json.id}`)).json; await sleep(400); return ["completed", "failed", "cancelled"].includes(lastTask.state) && lastTask; }, 25000);
    check("the approved task runs through the orchestrator (synthetic provider) and reports a result", run.status === 200 && done?.state === "completed" && !!done.result, `${run.status} ${lastTask?.state}`);
  }
  const send = await F.post("assistant/send", { conversationId: null, text: "Bilgisayarımın durumunu göster", lang: "tr" }); const cid = (send.json?.data ?? send.json)?.conversationId;
  const conv = cid && await until(async () => { const r = await F.get(`assistant/conversations/${cid}`); await sleep(300); return (r.json.data ?? r.json).messages?.at(-1)?.role === "assistant" && r; }, 20000);
  check("the Assistant answers on the phone (local rules)", !!conv, `${send.status}`);
  if (cid) {
    const G2 = await pairPhone(page, ["assistant"], "QA spy"); await gate("another phone cannot read that conversation", [404], G2.get(`assistant/conversations/${cid}`));
    check("revoking a device from the desktop works", (await invoke(page, "remote_revoke_device", { id: G2.id })) === true && (await G2.get("session")).status === 401);
  }
  const wl = (await F.get("workspaces")).json; const wp = await F.post(`workspaces/${wsId}/plan`, {}); check("workspace listed and planned behind an approval", wl?.some((w) => w.id === wsId) && wp.json?.approval?.kind === "workspace", wp.text.slice(0, 100));
  const au = (await F.get("automations")).json ?? [];
  if (au.length) { const d = await F.post(`automations/${encodeURIComponent(au[0].id)}/dry-run`, {}); check("automation dry run", d.status === 200 && "steps" in d.json, d.text.slice(0, 140)); } else note("automations", "no template created — NOT_RUN");
  await gate("media control (simulated in test mode)", [200], F.post("media/playPause", {}));
  const cc = []; for (const p of ["home", "system", "projects", "ai/tasks", "approvals", "notifications", "apps", "workspaces", "automations"]) { const r = await F.get(p); cc.push(`${r.status}:${/no-store/.test(r.headers["cache-control"] ?? "")}`); }
  check("every answer is 200 and never cacheable", cc.every((x) => x === "200:true"), cc.join(" "));

  group = "live events, scopes, revocation, credential theft";
  const st1 = F.stream("system"); check("event stream opens", !!(await until(() => st1.events.some((e) => e.kind === "ready"))), st1.status);
  check("system frames arrive while subscribed", !!(await until(() => st1.events.some((e) => e.kind === "system"), 12000)));
  const st2 = F.stream(); await until(() => st2.open); const st3 = F.stream(); await until(() => st3.open); check("a third stream of one device → 429", st3.status === 429, st3.status); st3.stop(); st2.stop();
  await invoke(page, "remote_set_scopes", { id: F.id, scopes: ["systemRead", "appLaunch"] });
  check("a scope change applies at once and the phone is told", (await F.get("projects")).status === 403 && !!(await until(() => st1.events.some((e) => e.kind === "session"), 4000)));
  await invoke(page, "remote_rename_device", { id: F.id, name: "Yeni ad" }); check("rename from the desktop", (await invoke(page, "remote_list_devices")).some((d) => d.id === F.id && d.name === "Yeni ad"));
  const t0 = Date.now(); await invoke(page, "remote_revoke_device", { id: F.id }); const cut = await until(() => st1.closed, 4000);
  check("revoking closes the open stream at once", !!cut && st1.events.some((e) => e.kind === "revoked"), `${Date.now() - t0} ms`);
  const rv = await F.get("home"); check("a revoked phone is told so and stays out", rv.status === 401 && rv.json.auth === "revoked", rv.text);
  await invoke(page, "remote_end_sessions", { id: G.id }); const old = { ...G.jar }; const g1 = await G.get("session");
  check("ended session: the device credential renews it and rotates", g1.status === 200 && G.jar["__Host-s_dev"] !== old["__Host-s_dev"], g1.status);
  const late = new Phone(); late.jar = { ...old }; const l1 = await late.get("session");
  check("a request already on its way with the old cookies is told to retry, not treated as theft", l1.status === 409 && l1.json.error === "sessionRefresh" && (await G.get("session")).status === 200, l1.text);
  await sleep(10500); const th = new Phone(); th.jar = { "__Host-s_dev": old["__Host-s_dev"] }; const tr = await th.get("session");
  check("later reuse of the rotated credential = theft → device revoked", tr.status === 401 && tr.json.auth === "revoked" && (await G.get("session")).status === 401, tr.text);
  const L = await pairPhone(page, ["systemRead"], "QA logout"); const Lj = { ...L.jar }; await L.post("session/forget", {});
  check("forget on the phone removes the device on the computer", !(await invoke(page, "remote_list_devices")).some((d) => d.id === L.id) && (await L.get("session")).status === 401);
  check("device commands refuse malformed ids and the power scope", (await rejected(page, "remote_revoke_device", { id: "../x" })) && (await rejected(page, "remote_set_scopes", { id: A.id, scopes: ["power"] })));

  group = "local data privacy";
  const blob = JSON.stringify(dbRows("SELECT key, value FROM app_meta WHERE key LIKE 'remote.%'"));
  const secrets = [A.jar, F.jar, G.jar, Lj, old].flatMap((j) => Object.values(j)).filter((v) => v.length > 20).concat(secretOf(p1).split(".")[1]);
  check("no cookie, pairing secret or prompt is stored in plain text", blob.length > 50 && secrets.length > 4 && !secrets.some((v) => blob.includes(v)) && !blob.includes("Summarise the README"), `${secrets.length} secrets searched`);
  const aud = await invoke(page, "remote_list_audit");
  check("the audit has rows but no content", aud.length > 5 && !/kirpikotu|Summarise|zzrmt/.test(JSON.stringify(aud)), `${aud.length} rows`);
  const isl = await attach(PORT, 8000, "island").catch(() => null);
  if (isl) { check("the Island window cannot pair or revoke", (await rejected(isl, "remote_start_pairing")) && (await rejected(isl, "remote_revoke_device", { id: "d0000000000000000" }))); isl.close(); } else note("Island window", "not open — NOT_RUN");

  group = "desktop settings screen";
  await page.eval(`location.hash = "#/settings/remote"`);
  const shown = await until(() => page.eval(`!!document.querySelector('[data-act="pair"]')`), 8000); check("Settings › Remote renders with pairing", !!shown, await page.eval("location.hash"));
  if (shown) {
    await page.eval(`document.querySelector('[data-act="pair"]').click()`);
    check("pressing Pair shows a QR image", !!(await until(() => page.eval(`(() => { const i = document.querySelector('.rmt-qr img'); return !!i && i.complete && i.naturalWidth > 0; })()`), 6000)));
    await page.eval(`document.querySelector('[data-act="cancelPair"]')?.click()`); await sleep(500); writeFileSync(join(OUT, "desktop-settings-remote.png"), await page.screenshot());
  }

  group = "mobile web app (Edge emulation + TLS proxy — not a real phone)";
  const ssl = ["usr", "mingw64"].map((d) => join(process.env.ProgramFiles ?? "", "Git", d, "bin", "openssl.exe")).find((p) => existsSync(p));
  if (!ssl) note("TLS proxy", "openssl not found — NOT_RUN");
  else {
    const gen = spawnSync(ssl, ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", `/CN=${PRIV}`, "-addext", `subjectAltName=DNS:${PRIV}`, "-keyout", join(TLS, "k.pem"), "-out", join(TLS, "c.pem")], { encoding: "utf8" });
    if (gen.status !== 0) throw new Error(`openssl ${gen.stderr.slice(-200)}`);
    let up = true;
    proxy = https.createServer({ key: readFileSync(join(TLS, "k.pem")), cert: readFileSync(join(TLS, "c.pem")) }, (q, s) => {
      if (!up) { q.socket.destroy(); return; }
      const f = http.request({ host: "127.0.0.1", port: RP, method: q.method, path: q.url, headers: q.headers, setHost: false }, (m) => { s.writeHead(m.statusCode, m.headers); m.pipe(s); m.on("error", () => s.destroy()); });
      f.on("error", () => s.destroy()); s.on("close", () => f.destroy()); q.pipe(f);
    });
    const TP = await freePort(); await new Promise((r) => proxy.listen(TP, "127.0.0.1", r));
    edge = await launchEdge({ port: 9268, args: [`--host-resolver-rules=MAP ${PRIV}:443 127.0.0.1:${TP}`, "--ignore-certificate-errors"] });
    const phone = await openPage(9268); const errors = [];
    phone.on("Runtime.exceptionThrown", (e) => errors.push(e.exceptionDetails.exception?.description ?? e.exceptionDetails.text));
    phone.on("Log.entryAdded", (e) => { if (/Content Security|Refused to/.test(e.entry.text)) errors.push(e.entry.text); });
    const device = async (w, h, ua) => {
      await phone.send("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: 3, mobile: true });
      await phone.send("Emulation.setTouchEmulationEnabled", { enabled: true }); await phone.send("Emulation.setUserAgentOverride", { userAgent: ua, acceptLanguage: "tr-TR" });
    };
    const shot = async (n) => writeFileSync(join(OUT, `mobile-${n}.png`), await phone.screenshot());
    const press = (re) => phone.eval(`(() => { const b = [...document.querySelectorAll('button')].find((b) => ${re}.test(b.textContent)); b?.click(); return !!b; })()`);
    const live = (ms = 15000) => until(() => phone.eval(`!!document.querySelector('.conn.live')`), ms);
    await device(393, 852, IPHONE);
    const q = await invoke(page, "remote_start_pairing"); await phone.goto(q.url, { settle: 800 });
    check("the pairing secret leaves the address bar immediately", !(await phone.eval("location.href")).includes("pair="));
    check("pairing form suggests the phone's kind as name", await phone.eval(`document.querySelector('#dn')?.value === 'iPhone'`)); await shot("pair");
    await phone.eval(`document.querySelector('form button.primary').click()`);
    const code = await until(() => phone.eval(`document.querySelector('.code')?.textContent.replace(/\\s/g, '') || ''`), 6000);
    check("the phone shows the desktop's code", !!code && code === (await invoke(page, "remote_get_pairing")).code);
    await invoke(page, "remote_approve_pairing", { id: q.id, scopes: ALL, name: null });
    check("after approval Home opens by itself", !!(await until(() => phone.eval(`!!document.querySelector('nav.tabs') && !!document.querySelector('.card')`), 10000)));
    check("live connection shown", !!(await live()));
    check("no credential readable by scripts or kept in localStorage", await phone.eval(`document.cookie === '' && !Object.values(localStorage).some((v) => v.length > 12)`));
    const nav = async (r) => { await phone.eval(`location.hash = '#/${r}'`); await sleep(900); };
    const screens = ["home", "system", "ai", "ai/new", "approvals", "assistant", "controls", "focus", "projects", `projects/${P.id}`, "automations", "knowledge", "notifications", "settings", "more"];
    const audit = `(() => { const bad = []; if (document.documentElement.scrollWidth > innerWidth + 1) bad.push('overflow ' + document.documentElement.scrollWidth);
      for (const e of document.querySelectorAll('button, input, select, textarea')) { const box = e.type === 'checkbox' ? e.closest('label') ?? e : e; const r = box.getBoundingClientRect(); const n = (e.getAttribute('aria-label') || e.textContent || e.labels?.[0]?.textContent || '').trim();
        if (r.width && r.height < 43.5) bad.push((n || e.tagName).slice(0, 22) + ' h' + Math.round(r.height)); if (!n) bad.push('unnamed ' + e.tagName + '#' + e.id); } return bad; })()`;
    for (const [dn, w, h, ua] of [["iPhone 16 Pro", 393, 852, IPHONE], ["iPhone SE", 375, 667, IPHONE], ["Pixel 9", 412, 915, PIXEL], ["small Android", 360, 640, PIXEL], ["landscape", 852, 393, IPHONE]]) {
      await device(w, h, ua); const probs = [];
      for (const r of screens) {
        await nav(r); if (!(await phone.eval(`!!document.querySelector('main h1')`))) probs.push(`${r}: empty`);
        const rawKey = (await phone.eval("document.body.innerText")).match(/\b(rmt|appr|asst|auto|common|conn|ctl|err|focus|home|kn|nav|notes|proj|scope|set|sys|voice|ai)\.[a-z][A-Za-z.]+/); if (rawKey) probs.push(`${r}: untranslated ${rawKey[0]}`);
        if (await phone.eval(`!!document.querySelector('.err')`)) probs.push(`${r}: error "${await phone.eval(`document.querySelector('.err').textContent`)}"`);
        for (const b of await phone.eval(audit)) probs.push(`${r.split("/")[0]}: ${b}`);
        if (dn === "iPhone 16 Pro") await shot(r === "ai/new" ? "ai-new" : r.includes("/") ? "project" : r);
      }
      check(`${dn} ${w}×${h}: 15 screens, no sideways scroll, targets ≥ 44 px, all controls named`, !probs.length, [...new Set(probs)].slice(0, 8).join(" · "));
    }
    await device(393, 852, IPHONE); await nav("settings"); await press("/^English$/"); await sleep(300);
    check("language switches on the phone", (await phone.eval("document.body.innerText")).includes("Settings"));
    await press("/^Light$/"); await nav("home"); await shot("home-en-light"); check("light theme applied", await phone.eval(`document.documentElement.dataset.theme === 'light'`));
    await nav("controls"); const pressed = await until(() => press("/Prepare launch/i"), 8000);
    const card = pressed && await until(() => phone.eval(`location.hash === '#/approvals' && document.querySelectorAll('.card .actions .btn.primary').length`), 6000);
    check("a launch prepared on the phone becomes an approval card", !!card, card);
    if (card) { await shot("approval-card"); await phone.eval(`document.querySelector('.card .actions .btn.primary').click()`); check("approving on the phone completes it", !!(await until(() => phone.eval(`document.querySelectorAll('.card .actions .btn.primary').length < ${Number(card)}`), 8000))); }
    const reg = await phone.eval(`navigator.serviceWorker.register('/sw.js', { scope: '/' }).then((r) => Promise.race([navigator.serviceWorker.ready.then(() => 'ready'), new Promise((x) => setTimeout(() => x('not ready: ' + (r.installing?.state ?? r.waiting?.state ?? r.active?.state ?? 'redundant')), 8000))]), (e) => String(e))`, true);
    const cached = reg === "ready" ? await phone.eval(`caches.keys().then(async (ks) => { const u = []; for (const k of ks) for (const r of await (await caches.open(k)).keys()) u.push(new URL(r.url).pathname); return u; })`, true) : [];
    check("the service worker installs and keeps only the static shell", cached.length > 0 && !cached.some((x) => x.startsWith("/api")), reg === "ready" ? `${cached.length} files` : reg);
    await phone.send("Page.reload"); await live(); // the second load fills the shell cache through the worker
    up = false; proxy.closeAllConnections(); check("connection loss is shown", !!(await until(() => phone.eval(`!document.querySelector('.conn.live')`), 10000)));
    await phone.send("Page.reload"); await sleep(3000); check("reloading offline opens the cached shell and says S can't be reached", (await phone.eval("document.body.innerText").catch(() => "")).includes("can't be reached")); await shot("offline");
    up = true; await press("/Retry/"); check("Retry reconnects without pairing again", !!(await live()));
    const dev = await until(async () => (await invoke(page, "remote_list_devices")).find((d) => d.streams > 0), 5000);
    await invoke(page, "remote_end_sessions", { id: dev.id }); await sleep(600); await phone.send("Page.reload");
    check("a renewed session with parallel requests keeps the phone paired", !!(await live()) && (await invoke(page, "remote_list_devices")).some((d) => d.id === dev.id));
    await invoke(page, "remote_revoke_device", { id: dev.id });
    check("revoked on the desktop: the phone drops its data at once", !!(await until(() => phone.eval(`!document.querySelector('nav.tabs') && /removed on the computer/.test(document.body.innerText)`), 6000)));
    check("no script error or CSP violation on the phone", errors.length === 0, errors.slice(0, 3).join(" | ").slice(0, 300)); phone.close();
  }

  group = "limits";
  const Z = await pairPhone(page, ["systemRead"], "QA flood"); const codes = await Promise.all(Array.from({ length: 230 }, () => Z.get("session").then((r) => r.status, () => 0)));
  const n = (c) => codes.filter((x) => x === c).length;
  check("a flooding device is slowed down (429) and S stays responsive", n(429) > 0 && n(200) <= 180 && (await page.eval("1 + 1")) === 2, `200×${n(200)} 429×${n(429)} other×${codes.length - n(200) - n(429)}`);
  const socks = await Promise.all(Array.from({ length: 60 }, () => new Promise((res) => { const s = net.connect(RP, "127.0.0.1", () => res(s)); s.on("error", () => res(null)); s.resume(); s.on("close", () => { s.gone = true; }); })));
  await sleep(11500); const open = socks.filter((s) => s && !s.gone).length; socks.forEach((s) => s?.destroy());
  check("60 idle connections are dropped by the 10 s header timeout", open <= 2, `${open} left`);
  check("S answers again afterwards", (await until(() => new Phone().get("hello", { keep: false }), 5000))?.status > 0);

  group = "restart and off";
  await sleep(50000); // the claim / anonymous windows of the flood test run out
  const K = await pairPhone(page, ["systemRead"], "QA restart");
  const left = await quit(); check("S exits with the listener running; the port is closed", left.length === 0 && !(await canConnect(RP)), left.join(","));
  ({ pid, page } = await start(true)); await until(async () => (await invoke(page, "remote_get_status")).server === "running", 8000);
  await gate("after a restart the paired phone renews its session without pairing again", [200], K.get("session", { keep: false }));
  const kst = K.stream(); await until(() => kst.open); const tOff = Date.now(); await setRemote({ enabled: false });
  check("turning it off ends the stream and closes the port before the call returns", !(await canConnect(RP)) && !!(await until(() => kst.closed, 3000)), `${Date.now() - tOff} ms`);
  check("no listening socket left", listeners(pid).length === 0);
  await setRemote({ enabled: true }); await quit();

  group = "without the test switch: fail-closed lock";
  ({ pid, page } = await start(false)); await sleep(1500); const lk = await invoke(page, "remote_get_status");
  check("locked: even with 'enabled' stored nothing listens", lk.locked === true && lk.server !== "running" && listeners(pid).length === 0 && !(await canConnect(RP)), lk.server);
  check("locked: pairing refused", await rejected(page, "remote_start_pairing"));
  await quit();
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 4).join(" | "));
} finally {
  await quit().catch(() => {}); try { await edge?.close(); } catch { /* */ } try { proxy?.closeAllConnections(); proxy?.close(); } catch { /* */ }
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  cleanupTestData(); for (const d of [FIX, BIN, LOG, TLS]) rmDir(d);
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-remote.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-remote: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
