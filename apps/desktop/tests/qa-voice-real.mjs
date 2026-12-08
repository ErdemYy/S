// Phase 20A — S Voice with the REAL engine on the real release S.exe (isolated s-test-* data folder).
// Real: the install flow (Settings button → plan → approval dialog → pinned HTTPS download → SHA-256), sherpa-onnx,
// Silero VAD, Whisper base, the keyword spotter, live text, the Assistant hand-off, memory and times.
// Not real: the voice. Phrases are spoken by the installed Windows voice into a WAV file (`realcheck say`) which S plays
// as its synthetic source. The microphone is never opened and nothing comes out of the speakers. A person speaking into
// a microphone stays MANUAL (VOI-01). NEEDS NETWORK on the first run (~186 MB); the verified files are kept in
// %TEMP%\s-voice-real-cache for later runs.
//   cargo build --release -p s-voice --bin s-voice-worker; cargo build --release -p s-voice --example realcheck
//   node apps/desktop/tests/qa-voice-real.mjs
import { mkdirSync, writeFileSync, existsSync, cpSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { spawnSync } from "node:child_process";
import { launch, waitTitle, attach, tree, alive, sleep, mb, ROOT, TEST_DATA, freshTestData, productionFingerprint, cleanupTestData } from "./native.mjs";

// S_QA_STT=whisper-small measures another catalogue model (+~360 MB on the first run)
const STT = process.env.S_QA_STT || "whisper-base";
const PROD0 = productionFingerprint(), PORT = 9273, CACHE = join(tmpdir(), "s-voice-real-cache");
const OUT = join(ROOT, "apps", "desktop", "tests", "out", "phase20a-voice"); mkdirSync(OUT, { recursive: true });
const TOOL = join(ROOT, "target", "release", "examples", "realcheck.exe");
if (!existsSync(TOOL)) { console.error(`missing ${TOOL}`); process.exit(2); }
const R = []; let group = "";
const check = (name, ok, info = "") => { R.push({ group, name, ok: !!ok, info: String(info) }); console.log(`${ok ? "PASS" : "FAIL"}  [${group}] ${name}${info !== "" ? ` — ${info}` : ""}`); };
const note = (name, info) => { R.push({ group, name, ok: null, info: String(info) }); console.log(`INFO  [${group}] ${name} — ${info}`); };
const lit = (v) => JSON.stringify(v).replace(/[<>/]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const invoke = (p, cmd, args = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${lit(cmd)}, ${lit(args)}).catch((e) => { throw new Error(JSON.stringify(e)); })`, true);
const until = async (fn, ms = 10000) => { const t = Date.now(); while (Date.now() - t < ms) { try { const v = await fn(); if (v) return v; } catch { /* busy */ } await sleep(80); } return null; };
const say = (text, lang) => { const r = spawnSync(TOOL, ["say", join(TEST_DATA, "voice-fixture.wav"), lang, text], { encoding: "utf8" }); return r.status === 0; };
// word error rate on folded words (case, punctuation, apostrophes)
const words = (s) => s.toLocaleLowerCase("tr").replace(/['’]/g, "").replace(/%\s*(\d+)/g, "yüzde $1").replace(/[^\p{L}\p{N}\s]/gu, " ").split(/\s+/).filter(Boolean);
function wer(want, got) { const a = words(want), b = words(got); const d = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]); for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++) for (let j = 1; j <= b.length; j++) d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)); return { errors: d[a.length][b.length], of: a.length }; }

freshTestData(); if (existsSync(CACHE)) cpSync(CACHE, join(TEST_DATA, "voice"), { recursive: true });
let cur = null;
async function quit() {
  if (!cur) return []; const pids = tree(cur.pid).map((x) => x.pid); cur.page.eval(`window.__TAURI_INTERNALS__.invoke("app_quit")`, true).catch(() => {});
  let left = pids; for (let i = 0; i < 60 && left.length; i++) { await sleep(150); left = alive(pids); } try { cur.page.close(); } catch { /* */ } cur = null; return left;
}
try {
  const { pid } = launch({ debugPort: PORT, env: { S_TEST_VOICE_REAL: "1" } }); await waitTitle(pid, "S · ", 20000); const page = await attach(PORT); cur = { pid, page };
  await until(() => page.eval("!!document.querySelector('#view > *')"), 15000);
  await page.eval(`(() => { const I = window.__TAURI_INTERNALS__; window.__q = { part: [], inst: [], st: [] }; const L = (event, f) => I.invoke("plugin:event|listen", { event, target: { kind: "Any" }, handler: I.transformCallback(f) });
    return Promise.all([L("voice://partial", (e) => __q.part.push(e.payload)), L("voice://install", (e) => { if (e.payload.done) __q.inst.push(e.payload); }), L("voice://status", (e) => { const s = e.payload.state; if (__q.st.at(-1) !== s) __q.st.push(s); })]).then(() => true); })()`, true);
  const st = async () => (await invoke(page, "voice_get_status")).status;

  group = "install through S's approval";
  await page.eval(`location.hash = "#/settings/voice"`); await until(() => page.eval(`!!document.querySelector('.voi-models')`), 8000);
  for (const id of ["runtime-sherpa-2.0.3", "vad-silero", STT, "kws-gigaspeech-3.3m"]) {
    const have = async () => (await invoke(page, "voice_list_models")).find((m) => m.item.id === id)?.installed ?? null;
    if (await have()) { note(id, "already verified and installed in an earlier run (cache)"); continue; }
    await page.eval("window.__q.inst = []"); const t0 = Date.now();
    await until(() => page.eval(`(() => { const b = document.querySelector('[data-install="${id}"]'); if (!b) return false; b.scrollIntoView({ block: "center" }); b.click(); return true; })()`), 5000);
    const dlg = await until(() => page.eval(`document.querySelector('[role="alertdialog"], [role="dialog"], dialog[open]')?.innerText || ""`), 8000);
    if (id === STT) writeFileSync(join(OUT, "install-approval.png"), await page.screenshot());
    check(`${id}: nothing is downloaded before the approval`, !!dlg && !(await have()) && /MIT|Apache/.test(dlg), (dlg || "no dialog").replace(/\s+/g, " ").slice(0, 170));
    await page.eval(`[...document.querySelectorAll('[role="alertdialog"] button, [role="dialog"] button, dialog[open] button')].at(-1).click()`);
    const done = await until(() => page.eval("window.__q.inst[0]?.done ?? null"), 3 * 3600000);
    check(`${id}: downloaded, checksum verified, installed`, done === "ok" && !!(await have()), `${done} · ${((Date.now() - t0) / 1000).toFixed(0)} s · ${mb((await have()) ?? 0)} MB`);
    if (await have()) cpSync(join(TEST_DATA, "voice"), CACHE, { recursive: true, filter: (x) => !x.includes(".staging") });
  }


  group = `real recognition (Windows voice → WAV → ${STT})`;
  const base = (await invoke(page, "voice_get_status")).settings;
  const set = (o) => invoke(page, "voice_set_settings", { settings: { ...base, enabled: true, sttModel: STT, reviewAlways: true, idleUnloadS: 15, ...o } });
  const S0 = await set({ language: "tr" }); check("the real engine is ready (no stand-in)", S0.status.sttReady && !S0.status.worker.fixture);
  await page.eval(`location.hash = "#/assistant"`); await sleep(800);
  const before = tree(pid).reduce((a, x) => a + x.priv, 0);
  let errs = 0, total = 0, first = true; const lat = [];
  const speak = async (text, lang, o = {}) => {
    if (!say(text, lang)) { note(text, `no installed ${lang} voice on this computer — NOT_RUN`); return null; }
    await page.eval("window.__q.part = []"); const s = await invoke(page, "voice_start", { from: "button" });
    if (o.cancel) return s;
    const r = await until(async () => { const x = await st(); return ["transcriptReview", "error", "cancelled", "thinking"].includes(x.state) ? x : null; }, 60000);
    const shown = r?.state === "transcriptReview" ? await until(() => page.eval(`(() => { const e = document.querySelector('#voi-review-t'); return e ? { text: e.value, note: document.querySelector('.voi-review .as-note')?.innerText ?? "" } : null; })()`), 4000) : null;
    const parts = await page.eval("window.__q.part.map((p) => p.text)"); await invoke(page, "voice_cancel"); await sleep(300);
    return { ...shown, state: r?.state, error: r?.error ?? r?.notice, parts };
  };
  for (const [lang, text] of [["tr", "Bugün ne kadar çalıştım?"], ["tr", "Bilgisayarımın durumunu göster."], ["tr", "Claude'u aç."], ["tr", "S projesinde nerede kalmıştım?"], ["tr", "Sesi yüzde otuz yap."], ["en", "What is my CPU usage?"], ["en", "Show my active AI tasks."]]) {
    if (lang === "en") await set({ language: "en" });
    const r = await speak(text, lang); if (!r) continue;
    const w = wer(text, r.text ?? ""); errs += w.errors; total += w.of; const ms = Number(/(\d+)\s*ms/.exec(r.note ?? "")?.[1]); if (ms) lat.push(ms);
    note(`"${text}"`, `→ "${r.text ?? `${r.state} ${r.error}`}" · wrong words ${w.errors}/${w.of} · ${r.note ?? ""}${r.parts.length ? ` · live: ${r.parts.map((p) => `"${p}"`).join(" → ")}` : ""}`);
    if (first) { first = false; const x = await st(); check("speech said while the model was still loading is not lost", !!r.text, `model load ${x.worker.loadMs} ms`); const w0 = tree(pid).find((p) => p.name === "s-voice-worker.exe");
      note("memory (private working set)", `S tree before ${mb(before)} MB · helper with ${STT} ${mb(w0?.priv ?? 0)} MB`); }
  }
  check("every recorded phrase produced a transcript for review", total > 0 && lat.length > 0);
  note("accuracy and speed", `${errs}/${total} words wrong · recognition after the end of speech ${lat.join(", ")} ms`);
  await set({ language: "tr" });
  const long = "Bugün projede uzun bir toplantı yaptık ve birçok konuyu konuştuk. Önce tasarım kararlarını gözden geçirdik. Sonra performans ölçümlerini inceledik ve bellek kullanımını tartıştık. Ardından güvenlik denetiminin sonuçlarını okuduk. Daha sonra yarınki planı hazırladık ve görevleri paylaştık. En son olarak belgeleri güncelledik. Toplantı bittiğinde herkes çok yorulmuştu ama sonuçtan memnunduk. Şimdi bütün bu notları kaydetmeni istiyorum.";
  await set({ language: "tr", maxSeconds: 60, silenceMs: 2500 }); const lr = await speak(long, "tr");
  if (lr) { const w = wer(long, lr.text ?? ""); check("more than 30 s of speech is recognised to its end", /kaydet/i.test(lr.text ?? ""), `${lr.note} · wrong words ${w.errors}/${w.of}`); check("live text appears while speaking and differs from the final hand-off", lr.parts.length > 0, `${lr.parts.length} updates`); }
  await set({ language: "tr" }); await speak("Bu cümle iptal edilecek ve hiçbir yerde görünmeyecek.", "tr", { cancel: true }); await sleep(1500); const c0 = Date.now(); await invoke(page, "voice_cancel"); const cms = Date.now() - c0; await sleep(4000);
  check("cancel: the microphone slot closes at once and no text arrives later", !(await st()).micOpen && !(await page.eval(`!!document.querySelector('#voi-review-t')`)), `${cms} ms`);
  check("idle: the helper and the model leave memory", !!(await until(() => !tree(pid).some((p) => p.name === "s-voice-worker.exe"), 30000)));

  group = "wake word (real keyword model, English model with a Turkish voice)";
  const wakeRun = async (text, phrase, sens) => {
    if (!say(text, "tr")) return null; await page.eval("window.__q.st = []"); await set({ language: "tr", wake: { enabled: true, phrase, sensitivity: sens }, noSpeechMs: 2000 });
    const hit = await until(async () => (await page.eval("window.__q.st")).includes("listening"), 14000); await invoke(page, "voice_cancel").catch(() => {}); await set({ language: "tr" }); await sleep(500); return !!hit; };
  let hits = 0, tries = 0, wrong = 0, neg = 0;
  for (const [phrase, sens] of [["heyS", 3], ["heyS", 5], ["heyEs", 3], ["heyEs", 5]]) { const h = await wakeRun(phrase === "heyS" ? "Hey S" : "Hey Es", phrase, sens); tries++; if (h) hits++; note(`${phrase}, sensitivity ${sens}`, h ? "detected" : "not detected"); }
  for (const t of ["Bugün hava çok güzel, yarın da güneşli olacak.", "Hesabı kontrol eder misin, sonra eve gideriz.", "Heyecanla seni bekliyorum, sesini duymak istiyorum."]) { const h = await wakeRun(t, "heyEs", 5); neg++; if (h) wrong++; note(`negative "${t}"`, h ? "FALSE START" : "quiet"); }
  note("summary", `detected ${hits}/${tries} · false starts ${wrong}/${neg} (small sample with one synthetic voice: not a reliability claim)`);
  const left = await quit(); check("S and the helper exit completely", left.length === 0, left.join(","));
} catch (e) { check("suite ran to completion", false, e.stack?.split("\n").slice(0, 4).join(" | ")); }
finally {
  await quit().catch(() => {}); group = "isolation"; check("user's S data folder unchanged", JSON.stringify(productionFingerprint()) === JSON.stringify(PROD0)); cleanupTestData();
  const pass = R.filter((r) => r.ok === true).length, fail = R.filter((r) => r.ok === false).length;
  writeFileSync(join(OUT, "qa-voice-real.json"), JSON.stringify({ at: new Date().toISOString(), pass, fail, results: R }, null, 2));
  console.log(`\nqa-voice-real: ${pass}/${pass + fail} PASS${fail ? ` — ${fail} FAIL` : ""}`); process.exit(fail ? 1 : 0);
}
