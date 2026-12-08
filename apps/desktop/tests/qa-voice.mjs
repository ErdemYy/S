// Phase 16 — S Voice QA on the REAL release S.exe (isolated s-test-* data directory, fresh database).
// The microphone is NEVER opened: in test mode S reads a SYNTHETIC WAV written here (`voice-fixture.wav`) and the
// helper `s-voice-worker.exe` runs in its `--fixture` mode (energy gate + the transcript in `voice-fixture.txt`) —
// no speech recogniser, no model and no network. Model downloads are served from `voice-fetch.bin` (random bytes),
// so the integrity check must refuse them. What is real: the voice service, state machine, the helper process
// (Job Object, JSON lines, idle unload), PCM framing, level events, the Assistant hand-off with its approvals, the
// Island voice slot, persistence, timeline opt-in, window-bound capabilities, Windows' installed voice list.
// Not verified here (MANUAL): real microphone capture, real Whisper / VAD / keyword spotting with downloaded models.
import { createServer } from "node:http";
import { mkdirSync, writeFileSync, readFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { join } from "node:path";
import { randomBytes } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { launch, waitTitle, attach, tree, alive, sleep, ps, ROOT, TEST_DB, TEST_DATA, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

const PROD0 = productionFingerprint();
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase16"); mkdirSync(OUT, { recursive: true });
const PORT = 9266;
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)})`, true);
const invokeErr = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).then(() => "ACCEPTED", (e) => typeof e === "string" ? "REJECTED:" + e.slice(0, 160) : "REJECTED:" + (e.messageKey || e.code || ""))`, true);
const reason = async (p, cmd, args) => (await invokeErr(p, cmd, args)).replace(/^REJECTED:/, "");
const until = async (fn, ms = 10000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await fn()) return true; } catch { /* busy */ } await sleep(60); } return false; };
const dbRows = (sql) => { const db = new DatabaseSync(TEST_DB, { readOnly: true }); try { return db.prepare(sql).all(); } finally { db.close(); } };
const mbTree = (root) => Math.round(Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object -Property WorkingSetPrivate -Sum).Sum`)) / 1048576);
const cpuTree = (root) => Number(ps(`$ids=@(${tree(root).map((x) => x.pid).join(",")}); (Get-CimInstance Win32_Process | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { [int64]$_.KernelModeTime + [int64]$_.UserModeTime } | Measure-Object -Sum).Sum`));
const CORES = Number(ps("(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors")) || 1;
const workers = () => { const s = ps(`@(Get-CimInstance Win32_Process -Filter "Name='s-voice-worker.exe'" | ForEach-Object { "$($_.ProcessId):$($_.ParentProcessId):$($_.CommandLine)" }) -join '|'`); return s ? s.split("|").filter(Boolean).map((x) => { const [pid, ppid, ...c] = x.split(":"); return { pid: +pid, ppid: +ppid, cmd: c.join(":") }; }) : []; };
const WORKER = join(ROOT, "target", "release", "s-voice-worker.exe");
if (!existsSync(WORKER)) { console.error(`missing ${WORKER} — cargo build -p s-voice --bin s-voice-worker --release`); process.exit(2); }

// ── synthetic audio (same shape as crates/s-voice/tests/service.rs): quiet · tone · quiet, 16 kHz mono 16-bit ──
function wav(quiet, loud, tail) {
  const x = []; for (const [s, a] of [[quiet, 0.001], [loud, 0.3], [tail, 0.001]]) for (let i = 0; i < Math.floor(s * 16000); i++) x.push(Math.sin(i * 0.09) * a);
  const b = Buffer.alloc(44 + x.length * 2);
  b.write("RIFF", 0); b.writeUInt32LE(36 + x.length * 2, 4); b.write("WAVE", 8); b.write("fmt ", 12); b.writeUInt32LE(16, 16);
  b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(16000, 24); b.writeUInt32LE(32000, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34);
  b.write("data", 36); b.writeUInt32LE(x.length * 2, 40); x.forEach((v, i) => b.writeInt16LE(Math.round(Math.max(-1, Math.min(1, v)) * 32767), 44 + i * 2));
  return b;
}
const fixture = (audio, text) => { writeFileSync(join(TEST_DATA, "voice-fixture.wav"), audio); writeFileSync(join(TEST_DATA, "voice-fixture.txt"), text); };
const SAY = "QA16 bilgisayarın bellek kullanımı nasıl";
const SAY_ACT = "QA16 Chrome'u kapat";
const SAY_GONE = "QA16 bu metin asla görünmemeli";

freshTestData();
writeFileSync(join(TEST_DATA, "voice-fetch.bin"), randomBytes(256 * 1024));
fixture(wav(0.4, 1.4, 1.6), SAY);
// synthetic stand-in for the external recogniser: S only reaches it through the test-mode loopback transport
const STT_KEY = `sk-qa-FAKE-${"z".repeat(24)}`, STT_TEXT = "Bugün ne kadar çalıştım?";
const stt = { hits: [], status: 200 };
const sttServer = createServer((q, r) => { const b = []; q.on("data", (c) => b.push(c)); q.on("end", () => { stt.hits.push({ url: q.url, auth: q.headers.authorization, body: Buffer.concat(b).toString("latin1") }); r.writeHead(stt.status, { "content-type": "application/json" }); r.end(JSON.stringify(stt.status === 200 ? { text: STT_TEXT, languages: [{ code: "tr" }] } : { error: { message: "no" } })); }); });
await new Promise((r) => sttServer.listen(0, "127.0.0.1", r));
process.env.S_TEST_STT_PORT = String(sttServer.address().port);
let cur = null;
async function start() {
  const { pid } = launch({ debugPort: PORT });
  await waitTitle(pid, "S · ", 20000);
  const page = await attach(PORT);
  await until(() => page.eval("!!document.querySelector('#view > *')"), 15000);
  cur = { pid, page }; return cur;
}
async function quit() {
  if (!cur) return [];
  const procs = tree(cur.pid), pids = procs.map((x) => x.pid);
  cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 60 && left.length; i++) { await sleep(150); left = alive(pids); }
  try { cur.page.close(); } catch { /* */ } cur = null;
  return left.map((p) => `${p}:${procs.find((x) => x.pid === p)?.name ?? "?"}`);
}
// event recorder inside the main window (the same Tauri event channel the UI uses)
const RECORD = `(() => { const I = window.__TAURI_INTERNALS__; window.__qa = { lv: 0, live: 0, states: [], tr: 0, inst: [] };
  const L = (event, f) => I.invoke("plugin:event|listen", { event, target: { kind: "Any" }, handler: I.transformCallback(f) });
  return Promise.all([L("voice://level", (e) => { __qa.lv++; if (e.payload.wave.some((x) => x > 0.02)) __qa.live++; }),
    L("voice://status", (e) => { const s = e.payload.state; if (__qa.states[__qa.states.length - 1] !== s) __qa.states.push(s); }),
    L("voice://transcript", () => { __qa.tr++; }), L("voice://install", (e) => { __qa.inst.push(e.payload); })]).then(() => true); })()`;
const qa = (p) => p.eval("JSON.parse(JSON.stringify(window.__qa))");
const resetQa = (p) => p.eval("(window.__qa.lv = 0, window.__qa.live = 0, window.__qa.states = [], window.__qa.tr = 0, window.__qa.inst = [], true)");
const status = async (p) => (await invoke(p, "voice_get_status")).status;
const waitState = (p, states, ms = 15000) => until(async () => states.includes((await status(p)).state), ms);
const msgs = () => dbRows("SELECT role, text FROM assistant_messages ORDER BY rowid");

try {
  const { pid, page } = await start();
  await page.eval(RECORD);

  group = "defaults & privacy";
  const v0 = await invoke(page, "voice_get_status");
  check("voice is off by default", v0.settings.enabled === false && v0.status.state === "disabled", v0.status.state);
  check("wake word, conversation, spoken replies, timeline and ducking are off by default", !v0.settings.wake.enabled && !v0.settings.conversation.enabled && !v0.settings.tts.enabled && !v0.settings.timeline && !v0.settings.ducking);
  check("spoken approval is never allowed", v0.spokenApproval === false);
  check("test mode reported (synthetic source, fixture engine)", v0.status.testMode === true);
  check("off → start refused (no microphone)", (await reason(page, "voice_start", { from: "button" })) === "voi.e.disabled");
  check("off → no voice helper process", workers().length === 0, workers().length);
  check("no voice settings stored before the user changes them", dbRows("SELECT key FROM app_meta WHERE key = 'voice.settings'").length === 0);
  check("no model files shipped or downloaded (voice folder absent)", !existsSync(join(TEST_DATA, "voice", "models")));
  const models = await invoke(page, "voice_list_models");
  check("model catalogue listed with source, licence and size; nothing installed", models.length >= 5 && models.every((m) => m.installed == null && m.size > 0 && m.item.source && m.item.license && m.item.files.length && m.item.files.every((f) => f.url.startsWith("https://") && f.digest?.hex)), models.map((m) => m.item.id).join(","));
  const voices = await invoke(page, "voice_list_voices");
  const langs = [...new Set(voices.map((v) => v.language))];
  note("Windows voices", voices.length ? langs.join(", ") : "none installed");
  check("every Windows voice carries the language Windows reports (BCP-47)", voices.every((v) => /^[a-z]{2,3}(-[A-Za-z0-9]+)*$/.test(v.language)), langs.join(","));
  const dev = await invoke(page, "voice_list_devices");
  note("microphones / permission (listed only, never opened)", `${dev.mics.length} · ${dev.permission}`);

  group = "input validation";
  const base = v0.settings;
  const bad = async (patch, key) => { const s = JSON.parse(JSON.stringify(base)); patch(s); return (await reason(page, "voice_set_settings", { settings: s })) === key; };
  check("max seconds out of range refused", await bad((s) => { s.maxSeconds = 999; }, "voi.e.maxSeconds"));
  check("threads out of range refused", await bad((s) => { s.threads = 64; }, "voi.e.threads"));
  check("wake sensitivity out of range refused", await bad((s) => { s.wake.sensitivity = 9; }, "voi.e.sensitivity"));
  check("unknown STT model id refused", (await reason(page, "voice_set_settings", { settings: { ...base, sttModel: "../../evil" } })).startsWith("voi.e."));
  check("a keyword-spotting model cannot be set as the STT model", (await reason(page, "voice_set_settings", { settings: { ...base, sttModel: "kws-gigaspeech-3.3m" } })).startsWith("voi.e."));
  check("TTS rate out of range refused", (await reason(page, "voice_set_settings", { settings: { ...base, tts: { ...base.tts, rate: 50 } } })).startsWith("voi.e."));
  check("unknown start origin refused", (await invokeErr(page, "voice_start", { from: "wakeWord" })).startsWith("REJECTED"));
  check("stale session id refused", (await reason(page, "voice_stop", { session: 987654 })).startsWith("voi.e."));
  check("unknown progress step refused", (await invokeErr(page, "voice_progress", { session: 1, step: "approved" })).startsWith("REJECTED"));
  check("speak with an unsupported language refused", (await reason(page, "voice_speak", { session: 0, text: "x", lang: "xx" })).startsWith("voi.e."));
  check("speak with too long text refused", (await reason(page, "voice_speak", { session: 0, text: "a".repeat(20000), lang: "tr" })).startsWith("voi.e."));
  check("install plan for an unknown id refused", (await reason(page, "voice_plan_install", { id: "../x" })) === "voi.e.item");
  check("install with a forged token refused", (await reason(page, "voice_execute_install", { token: "deadbeef" })).startsWith("voi.e."));
  check("remove plan for a model that is not installed refused", (await reason(page, "voice_plan_remove", { id: "whisper-base" })) === "voi.e.notInstalled");
  check("remove with a forged token refused", (await reason(page, "voice_execute_remove", { token: "deadbeef" })).startsWith("voi.e."));
  check("nothing changed by the refused calls", dbRows("SELECT key FROM app_meta WHERE key = 'voice.settings'").length === 0);
  { // Phase 20A: ducking is done by Windows (communications stream); the switch is stored and goes back off
    const on = await invoke(page, "voice_set_settings", { settings: { ...base, ducking: true } }); const off = await invoke(page, "voice_set_settings", { settings: base });
    check("ducking is opt-in and can be switched on and off", on.settings.ducking === true && off.settings.ducking === false); }

  group = "install (pinned catalogue, verified)";
  const plan = await invoke(page, "voice_plan_install", { id: "whisper-base" });
  check("plan shows size, licence and hosts; runtime needed first", plan.token && plan.size > 0 && plan.hosts.length >= 1 && plan.hosts.every((h) => /^[a-z0-9.-]+$/.test(h)) && plan.needsRuntime === true, `${plan.hosts.join(",")} · ${plan.size}`);
  await resetQa(page);
  await invoke(page, "voice_execute_install", { token: plan.token });
  await until(async () => (await qa(page)).inst.some((e) => e.done), 10000);
  const nr = (await qa(page)).inst.find((e) => e.done)?.done;
  check("model without the runtime refused at execution (nothing fetched)", nr === "voi.e.needsRuntime", nr);
  check("a plan token is single-use", (await reason(page, "voice_execute_install", { token: plan.token })).startsWith("voi.e."));
  const rplan = await invoke(page, "voice_plan_install", { id: "runtime-sherpa-2.0.3" });
  await resetQa(page);
  await invoke(page, "voice_execute_install", { token: rplan.token });
  await until(async () => (await qa(page)).inst.some((e) => e.done), 30000);
  const done = (await qa(page)).inst.find((e) => e.done);
  check("tampered download (wrong SHA-256) refused", done?.done === "voi.e.integrity", done?.done);
  const vdir = join(TEST_DATA, "voice");
  const leftover = existsSync(vdir) ? readdirSync(vdir, { recursive: true }).filter((f) => statSync(join(vdir, f)).isFile()) : [];
  check("nothing left on disk after the refused download", leftover.length === 0, leftover.slice(0, 4).join(","));
  check("install audited (outcome only)", dbRows("SELECT * FROM audit_log").some((r) => JSON.stringify(r).includes("voice.install")));

  group = "enable";
  const on = await invoke(page, "voice_set_settings", { settings: { ...base, enabled: true, silenceMs: 600 } });
  check("enabled → ready (test mode stands in for a model)", on.settings.enabled && on.status.state === "ready" && on.status.sttReady, on.status.state);
  check("still no helper process until the first session", workers().length === 0);
  check("settings stored (no audio, no text)", dbRows("SELECT value FROM app_meta WHERE key = 'voice.settings'").length === 1);
  await page.eval(`location.hash = "#/assistant"`);
  check("Assistant shows the microphone button", await until(() => page.eval("!!document.querySelector('.voi-mic')"), 10000));
  const isl = await attach(PORT, 15000, "island").catch(() => null);

  group = "push-to-talk → Assistant";
  await resetQa(page);
  const m0 = msgs().length;
  const t0 = Date.now();
  const st1 = await invoke(page, "voice_start", { from: "button" });
  check("button starts a session (listening, synthetic source)", st1.state === "listening" && st1.synthetic && st1.micOpen && st1.origin === "button", st1.state);
  const w1 = workers();
  check("helper started as S's child in fixture mode", w1.length === 1 && w1[0].ppid === pid && /--fixture/.test(w1[0].cmd), w1.map((w) => `${w.ppid}:${w.cmd.slice(-40)}`).join(" "));
  check("a second start is refused while busy", (await reason(page, "voice_start", { from: "button" })) === "voi.e.busy");
  check("waveform drawn while listening", await until(() => page.eval("!!document.querySelector('.voi-wave rect')"), 4000));
  if (isl) {
    const iv = await until(async () => (await invoke(isl, "desktop_get_view")).voice?.active === true, 4000);
    check("Island shows the voice slot during the session", iv);
    check("Island cannot read voice settings or transcripts (window-bound capability)", (await invokeErr(isl, "voice_get_status")).startsWith("REJECTED") && (await invokeErr(isl, "voice_take_transcript")).startsWith("REJECTED") && (await invokeErr(isl, "voice_set_settings", { settings: base })).startsWith("REJECTED"));
    await sleep(300); writeFileSync(join(OUT, "island-voice.png"), await isl.screenshot());
  }
  await sleep(500); writeFileSync(join(OUT, "assistant-listening.png"), await page.screenshot());
  const ended = await waitState(page, ["thinking", "completed", "speaking"], 15000);
  const lat = Date.now() - t0;
  check("end of speech detected by silence; transcript handed over", ended);
  const q1 = await qa(page);
  check("real level events from the samples (not decorative)", q1.lv >= 10 && q1.live >= 3, `${q1.lv} events · ${q1.live} with signal`);
  check("the transcript reached the Assistant as ordinary text", await until(() => msgs().slice(m0).some((m) => m.role === "user" && m.text === SAY), 8000), msgs().slice(m0).map((m) => m.role).join(","));
  check("voice session completes after the reply (spoken replies off)", await waitState(page, ["completed"], 20000), (await status(page)).state);
  const seq = (await qa(page)).states;
  check("state sequence follows the machine (listening → … → completed)", seq[0] === "listening" && seq.includes("thinking") && seq[seq.length - 1] === "completed", seq.join("→"));
  note("speech end → Assistant (fixture engine, end-to-end)", `${lat} ms (1.4 s tone + 0.6 s silence included)`);
  const st2 = await status(page);
  check("microphone closed after the utterance", st2.micOpen === false);
  note("helper", `pid ${st2.worker.pid ?? "—"} · load ${st2.worker.loadMs ?? "—"} ms`);
  check("the transcript is taken only once", (await invoke(page, "voice_take_transcript")) === null);

  group = "review (action words)";
  fixture(wav(0.4, 1.2, 1.4), SAY_ACT);
  const m1 = msgs().length;
  await invoke(page, "voice_start", { from: "button" });
  check("a command with an action word stops for review", await waitState(page, ["transcriptReview"], 15000), (await status(page)).state);
  check("review panel shows the editable transcript and the reason", await until(() => page.eval(`(() => { const t = document.querySelector('#voi-review-t'); return !!t && t.value === ${lit(SAY_ACT)} && !!document.querySelector('.voi-reasons li'); })()`), 6000));
  await sleep(300); writeFileSync(join(OUT, "assistant-review.png"), await page.screenshot());
  check("nothing sent while under review", msgs().length === m1);
  await page.eval(`(() => { const b = [...document.querySelectorAll('.voi-review button')].find((x) => !x.classList.contains('btn--primary')); b?.click(); return !!b; })()`);
  check("discard → cancelled, nothing sent", await waitState(page, ["cancelled", "ready"], 6000) && msgs().length === m1, (await status(page)).state);

  group = "cancel & silence";
  fixture(wav(0.4, 3.0, 1.0), SAY_GONE);
  await invoke(page, "voice_start", { from: "button" }); await sleep(900);
  await page.key("Escape", { keyCode: 27 });
  check("Esc cancels while listening", await waitState(page, ["cancelled"], 4000), (await status(page)).state);
  await sleep(2500);
  check("a cancelled session drops its result (never sent, never takeable)", !msgs().some((m) => m.text === SAY_GONE) && (await invoke(page, "voice_take_transcript")) === null);
  fixture(wav(3.0, 0, 0), SAY_GONE);
  await invoke(page, "voice_set_settings", { settings: { ...(await invoke(page, "voice_get_status")).settings, noSpeechMs: 2000 } });
  await invoke(page, "voice_start", { from: "button" });
  check("silence only → ends with a 'no speech' notice", await until(async () => { const s = await status(page); return !["listening", "processingSpeech"].includes(s.state) && /voi\.i\.(noSpeech|nothingHeard)/.test(s.notice ?? ""); }, 10000), (await status(page)).notice);
  check("nothing was sent for silence", !msgs().some((m) => m.text === SAY_GONE));
  fixture(wav(0.4, 1.0, 3.6), SAY_GONE);
  await resetQa(page);
  const mt = await invoke(page, "voice_start", { from: "micTest" });
  check("microphone test: levels only, ends by itself, recognises nothing", mt.origin === "test" && await until(async () => (await status(page)).state !== "listening", 9000) && (await qa(page)).lv > 5 && (await qa(page)).tr === 0, (await status(page)).notice);

  group = "speech output";
  const trVoice = voices.find((v) => v.language.toLowerCase().startsWith("tr"));
  const tv = await invokeErr(page, "voice_test_voice", { lang: "tr" });
  check(trVoice ? "Turkish voice test plays a Turkish voice" : "no Turkish voice installed → refused, never an English voice", trVoice ? tv === "ACCEPTED" : tv === "REJECTED:voi.e.noVoice.tr", tv);
  if (tv === "ACCEPTED") {
    check("speaking state reported, stop works", await until(async () => (await status(page)).speaking, 4000) && (await invoke(page, "voice_stop_speaking")) && await until(async () => !(await status(page)).speaking, 4000));
  }

  group = "conversation mode (bounded)";
  const cs = (await invoke(page, "voice_get_status")).settings;
  await invoke(page, "voice_set_settings", { settings: { ...cs, tts: { ...cs.tts, enabled: true }, conversation: { ...cs.conversation, enabled: true, maxTurns: 2 } } });
  fixture(wav(0.4, 1.4, 1.6), SAY);
  await resetQa(page);
  const mc = msgs().length;
  await invoke(page, "voice_start", { from: "button" });
  check("reply is spoken (silent playback in test mode), then S listens again — turn 2, origin conversation", await until(async () => { const s = await status(page); return s.turn === 2 && s.state === "listening" && s.origin === "conversation"; }, 60000), JSON.stringify(await status(page)).slice(0, 120));
  check("the session ends after the turn limit", await waitState(page, ["completed"], 60000) && (await status(page)).turn === 2, (await qa(page)).states.join("→"));
  check("both turns reached the Assistant as text", msgs().slice(mc).filter((m) => m.role === "user" && m.text === SAY).length === 2, msgs().slice(mc).map((m) => m.role).join(","));
  check("states include speaking between turns", (await qa(page)).states.includes("speaking"));
  await invoke(page, "voice_set_settings", { settings: { ...cs, tts: { ...cs.tts, enabled: false }, conversation: { ...cs.conversation, enabled: false } } });

  group = "wake word (opt-in, fixture keyword spotter)";
  const ws = (await invoke(page, "voice_get_status")).settings;
  const mw = msgs().length;
  await invoke(page, "voice_set_settings", { settings: { ...ws, wake: { ...ws.wake, enabled: true } } });
  check("wake word on → waiting for the wake word (small buffer, nothing recognised)", await until(async () => { const s = await status(page); return s.state === "waitingForWakeWord" && s.wakeListening; }, 8000), (await status(page)).state);
  check("a wake-word session starts by itself and always stops for review", await waitState(page, ["transcriptReview"], 20000) && (await status(page)).origin === "wakeWord", `${(await status(page)).state} · ${(await status(page)).origin}`);
  const wtr = await until(() => page.eval("!!document.querySelector('#voi-review-t')"), 5000);
  check("review panel shown for the wake-word transcript (nothing sent on its own)", wtr && msgs().length === mw);
  await invoke(page, "voice_cancel");
  check("discarding the wake-word transcript sends nothing", await waitState(page, ["cancelled", "waitingForWakeWord"], 6000) && msgs().length === mw, (await status(page)).state);
  await invoke(page, "voice_set_settings", { settings: { ...ws, wake: { ...ws.wake, enabled: false } } });
  check("wake word off → listener closed", await until(async () => { const s = await status(page); return !s.wakeListening && !s.micOpen; }, 6000));
  await sleep(500);

  group = "external recognition (synthetic provider on this computer)";
  {
    const set = async (x) => invoke(page, "voice_set_settings", { settings: { ...(await invoke(page, "voice_get_status")).settings, ...x } });
    check("off by default; no key → no approval offered", (await status(page)).cloud === false && (await reason(page, "voice_plan_cloud")) === "voi.e.cloudKey");
    await invoke(page, "assistant_set_key", { provider: "openai", key: STT_KEY });
    check("a stored key alone sends nothing and turns nothing on", (await status(page)).cloud === false && stt.hits.length === 0);
    check("settings cannot turn it on; forged token refused", (await reason(page, "voice_set_settings", { settings: { ...(await invoke(page, "voice_get_status")).settings, cloudStt: true } })) === "voi.e.cloudConsent" && (await reason(page, "voice_execute_cloud", { token: "0".repeat(32) })) === "voi.e.token");
    await page.eval(`location.hash = "#/settings/voice"`); await until(() => page.eval("!!document.querySelector('#voi-set [data-cloud]:not(:disabled)')"), 8000);
    await page.eval("document.querySelector('#voi-set [data-cloud]').click()");
    check("the switch opens an approval that names the provider; still off", await until(() => page.eval("/api\\.openai\\.com/.test(document.querySelector('[role=dialog],[role=alertdialog],dialog')?.textContent ?? '')"), 5000) && (await status(page)).cloud === false);
    writeFileSync(join(OUT, "voice-external-approval.png"), await page.screenshot());
    await page.key("Escape", { keyCode: 27 }); await sleep(300);
    const plan = await invoke(page, "voice_plan_cloud");
    await invoke(page, "voice_execute_cloud", { token: plan.token });
    check("approved → on; the token works once", (await status(page)).cloud === true && (await reason(page, "voice_execute_cloud", { token: plan.token })) === "voi.e.token");
    fixture(wav(0.4, 1.2, 2.0), "fixture must not be used"); const n0 = msgs().length;
    await invoke(page, "voice_start", { from: "button" });
    check("the provider's text reaches the Assistant", await until(() => msgs().slice(n0).some((m) => m.role === "user" && m.text === STT_TEXT), 15000), msgs().slice(n0).map((m) => m.text).join(" | "));
    check("exactly one request with key, model and WAV", stt.hits.length === 1 && stt.hits[0].url === "/v1/audio/transcriptions" && stt.hits[0].auth === `Bearer ${STT_KEY}` && stt.hits[0].body.includes("gpt-transcribe") && stt.hits[0].body.includes("RIFF"), stt.hits.map((h) => h.url).join(","));
    await waitState(page, ["completed", "cancelled", "ready"], 20000);
    stt.status = 401; await invoke(page, "voice_start", { from: "button" });
    check("a refused key is an error, no retry and no silent fallback", await until(async () => (await status(page)).error === "voi.e.cloudAuth", 15000) && stt.hits.length === 2, `${(await status(page)).error} ${stt.hits.length}`);
    check("Privacy Center shows it", (await invoke(page, "unified_get_privacy")).find((x) => x.id === "voiceExternal")?.state === "on");
    await set({ cloudStt: false });
    await invoke(page, "assistant_delete_key", { provider: "openai" });
    check("off again; the key is not in S's database", (await status(page)).cloud === false && !dbRows("SELECT value FROM app_meta").some((r) => String(r.value).includes(STT_KEY)));
  }

  group = "timeline (opt-in)";
  check("no voice entries on the Timeline while the option is off", !dbRows("SELECT * FROM activity_events").some((r) => JSON.stringify(r).includes("voice.session")));
  await invoke(page, "voice_set_settings", { settings: { ...(await invoke(page, "voice_get_status")).settings, timeline: true } });
  fixture(wav(0.4, 1.4, 1.6), SAY);
  await invoke(page, "voice_start", { from: "button" });
  await waitState(page, ["completed"], 25000);
  const ev = await until(() => dbRows("SELECT * FROM activity_events").some((r) => JSON.stringify(r).includes("voice.session")), 6000);
  check("opt-in → a session entry with time and outcome only", ev && dbRows("SELECT * FROM activity_events").filter((r) => JSON.stringify(r).includes("voice.")).every((r) => !JSON.stringify(r).includes("QA16")));

  group = "privacy at rest";
  const dbBytes = readFileSync(TEST_DB);
  check("no raw audio in the database (no RIFF/WAVE, no PCM blob)", !dbBytes.includes(Buffer.from("RIFF")) && !dbBytes.includes(Buffer.from("WAVEfmt")));
  check("audit rows hold outcomes only (no transcript words)", dbRows("SELECT * FROM audit_log").every((r) => !JSON.stringify(r).includes("QA16")));
  const stray = readdirSync(TEST_DATA, { recursive: true }).filter((f) => /\.(wav|pcm|raw|f32)$/i.test(f) && !/^voice-fixture\.wav$/.test(f));
  check("no audio files written by S", stray.length === 0, stray.join(","));

  group = "idle unload & off";
  await invoke(page, "voice_set_settings", { settings: { ...(await invoke(page, "voice_get_status")).settings, idleUnloadS: 15 } });
  await page.eval(`location.hash = "#/home"`); await sleep(3000);
  const c1 = cpuTree(pid); await sleep(10000); const c2 = cpuTree(pid);
  const cpuIdle = ((c2 - c1) / 1e7 / 10 / CORES) * 100;
  note("idle with voice on (helper loaded)", `RAM ${mbTree(pid)} MB private (S tree incl. helper) · CPU ${cpuIdle.toFixed(2)} % of ${CORES} logical processors (10 s)`);
  check("idle CPU with voice on below 1 % (no polling, wake word off)", cpuIdle < 1, `${cpuIdle.toFixed(2)} %`);
  check("helper unloaded after the idle time", await until(() => workers().length === 0, 15000), workers().length);
  await invoke(page, "voice_start", { from: "button" }); await sleep(600);
  await invoke(page, "voice_set_settings", { settings: { ...(await invoke(page, "voice_get_status")).settings, enabled: false } });
  check("turning voice off ends the session and the helper", await until(async () => (await status(page)).state === "disabled" && workers().length === 0, 6000));
  await page.eval(`location.hash = "#/settings/voice"`);
  await until(() => page.eval("!!document.querySelector('#voi-set .voi-models')"), 8000); await sleep(500);
  writeFileSync(join(OUT, "settings-voice.png"), await page.screenshot());
  check("Settings › Voice lists the model catalogue", await page.eval("document.querySelectorAll('#voi-set .voi-model').length >= 5"));

  isl?.close();
  const left = await quit();
  check("S exits cleanly, no helper left", left.length === 0 && workers().length === 0, left.join(","));
} catch (e) {
  check("suite ran to completion", false, e.stack?.split("\n").slice(0, 3).join(" | "));
} finally {
  if (cur) await invoke(cur.page, "assistant_delete_key", { provider: "openai" }).catch(() => {}); // fake key, test target only
  sttServer.close();
  await quit().catch(() => {});
  group = "isolation";
  check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0));
  check("no voice helper process left behind", workers().length === 0);
  cleanupTestData();
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-voice.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-voice: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`);
  process.exit(fail ? 1 : 0);
}
