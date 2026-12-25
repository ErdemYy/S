// Run profiles, Test & Build results, Local Services.
import { useEffect, useMemo, useRef, useState } from "react";
import { commands, type DevParser, type DevProfile_Serialize as Profile, type DevProfileInput_Deserialize as Input, type DevProjectEnv_Serialize as Env, type DevRunInfo_Serialize as Run, type DevRunKind, type DevRunOutput, type DevTool } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { esc } from "../../core/dom";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { devState, refreshDev } from "../../core/developer";
import { moduleOff } from "../../core/modules";
import { router } from "../../core/router";
import "../../core/i18n-not-core";
import { Lede, loc, Reload, Sec, startRun, State, stopRun, TextDialog, useLoad, Wait, when, err } from "./ui";
import { argLines, envLines, portList, presets } from "./rules";

const TOOLS: [DevTool, string][] = [["cargo", "Cargo"], ["node", "Node.js"], ["npm", "npm"], ["pnpm", "pnpm"], ["python", "Python"], ["uv", "uv"], ["dotnet", ".NET"], ["go", "Go"], ["cmake", "CMake"], ["java", "Java"], ["compose", "Docker Compose"], ["graphify", "Graphify"], ["arduinoCli", "Arduino CLI"]];
const KINDS: DevRunKind[] = ["service", "test", "build", "task"];
const PARSERS: DevParser[] = ["none", "cargoTest", "pytest", "vitest", "nodeTest", "playwright", "goTest", "dotnetTest"];
export const BLANK: Input = { name: "", kind: "task", tool: "node", venv: null, args: [], dir: "", env: [], ports: [], parser: "none", timeoutSecs: 1800 };
export const toolName = (id: DevTool) => TOOLS.find((x) => x[0] === id)?.[1] ?? id;

/** A profile another view prepared (from a script or for Graphify); the user still edits, saves and confirms it. */
let handed: Input | null = null;
export const handProfile = (i: Input) => { handed = i; };

export function Output({ id, name, onClose }: { id: string; name: string; onClose: () => void }) {
  const [o, set] = useState<DevRunOutput | null>(null);
  const live = !!devState()?.runs.live.some((r) => r.id === id);
  useEffect(() => {
    let dead = false;
    const load = () => commands.developerRunOutput(id).then((x) => { if (!dead) set(x); }, () => { if (!dead) set({ text: "", cut: false, gone: true }); });
    void load();
    // only while this dialog is open and the program runs
    const iv = live ? window.setInterval(() => { if (!document.hidden) void load(); }, 1000) : 0;
    return () => { dead = true; clearInterval(iv); };
  }, [id, live]);
  return <TextDialog title={t("dev.out.t", { m: name })} note={o?.gone ? t("dev.out.gone") : o?.cut ? t("dev.out.cut") : null} text={o ? o.text || (o.gone ? "" : t("dev.out.empty")) : t("dev.loading")} onClose={onClose} />;
}

function Form({ project, env, start, id, onDone }: { project: string; env: Env | null; start: Input; id: string | null; onDone: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [f, set] = useState({ ...start, args: start.args.join("\n"), env: start.env.map((e) => `${e.name}=${e.value}`).join("\n"), ports: start.ports.join(", "), min: String(Math.ceil(start.timeoutSecs / 60)) });
  const [msg, setMsg] = useState("");
  useEffect(() => { const d = ref.current; d?.showModal(); return () => d?.close(); }, []);
  const up = (p: Partial<typeof f>) => set({ ...f, ...p });
  const save = async () => {
    const ports = portList(f.ports); const vars = envLines(f.env); const min = Number(f.min);
    if (!ports || !vars || !Number.isFinite(min) || min < 0) return setMsg(t("dev.err.profile"));
    try {
      await commands.developerSaveProfile(id, project, { name: f.name.trim(), kind: f.kind, tool: f.tool, venv: f.tool === "python" ? f.venv : null, args: argLines(f.args), dir: f.dir.trim().replace(/\\/g, "/"), env: vars, ports, parser: f.parser, timeoutSecs: Math.round(min * 60) });
      await refreshDev(); onDone();
    } catch (e) { setMsg(err(e)); }
  };
  return <dialog ref={ref} className="dv-dlg" aria-labelledby="dv-pf" onCancel={(e) => { e.preventDefault(); onDone(); }}>
    <form onSubmit={(e) => { e.preventDefault(); void save(); }}>
      <h2 id="dv-pf">{t(id ? "dev.edit" : "dev.run.new")}</h2>
      <label>{t("dev.run.f.name")}<input value={f.name} maxLength={80} required autoFocus onChange={(e) => up({ name: e.target.value })} /></label>
      <div className="dv-two">
        <label>{t("dev.run.f.kind")}<select value={f.kind} onChange={(e) => up({ kind: e.target.value as DevRunKind })}>{KINDS.map((k) => <option key={k} value={k}>{t(`dev.k.${k}`)}</option>)}</select></label>
        <label>{t("dev.run.f.tool")}<select value={f.tool} onChange={(e) => up({ tool: e.target.value as DevTool })}>{TOOLS.map(([k, n]) => <option key={k} value={k}>{n}</option>)}</select></label>
      </div>
      {f.tool === "python" && <label>{t("dev.run.f.venv")}<select value={f.venv ?? ""} onChange={(e) => up({ venv: e.target.value || null })}><option value="">{t("dev.run.f.noVenv")}</option>{(env?.venvs ?? []).map((v) => <option key={v.dir} value={v.dir}>{v.dir}{v.version ? ` (${v.version})` : ""}</option>)}</select></label>}
      <label>{t("dev.run.f.args")}<textarea className="mono" rows={4} value={f.args} spellCheck={false} aria-describedby="dv-ad" onChange={(e) => up({ args: e.target.value })} /><small id="dv-ad">{t("dev.run.f.argsD")}</small></label>
      <label>{t("dev.run.f.dir")}<input className="mono" value={f.dir} placeholder="." spellCheck={false} onChange={(e) => up({ dir: e.target.value })} /></label>
      <div className="dv-two">
        <label>{t("dev.run.f.ports")}<input className="mono" value={f.ports} placeholder="5173, 8000" onChange={(e) => up({ ports: e.target.value })} /></label>
        <label>{t("dev.run.f.timeout")}<input type="number" min={0} max={360} value={f.min} aria-describedby="dv-tl" onChange={(e) => up({ min: e.target.value })} /><small id="dv-tl">{t("dev.run.f.timeoutD")}</small></label>
      </div>
      {f.kind === "test" && <label>{t("dev.run.f.parser")}<select value={f.parser} onChange={(e) => up({ parser: e.target.value as DevParser })}>{PARSERS.map((p) => <option key={p} value={p}>{t(`dev.p.${p}`)}</option>)}</select></label>}
      <label>{t("dev.run.f.env")}<textarea className="mono" rows={2} value={f.env} spellCheck={false} aria-describedby="dv-ev" onChange={(e) => up({ env: e.target.value })} /><small id="dv-ev">{t("dev.run.f.envD")}</small></label>
      <p className="dv-err" role="alert">{msg}</p>
      <div className="dv-acts"><button type="button" className="btn" onClick={onDone}>{t("dev.cancel")}</button><button type="submit" className="btn btn--primary">{t("dev.save")}</button></div>
    </form></dialog>;
}

export function Runs({ id }: { id: string }) {
  const env = useLoad(() => commands.developerGetEnvironment(id), id);
  const [form, setForm] = useState<{ id: string | null; input: Input } | null>(null);
  const [out, setOut] = useState<{ id: string; name: string } | null>(null);
  useEffect(() => { if (handed) { const h = handed; handed = null; setForm({ id: null, input: h }); } }, [id]);
  const s = devState()?.runs;
  const mine = (s?.profiles ?? []).filter((p) => p.projectId === id);
  const sug = useMemo(() => (env.data ? presets(env.data).filter((p) => !mine.some((m) => m.tool === p.tool && m.dir === p.dir && m.args.join("\n") === p.args.join("\n"))) : []), [env.data, mine.length]); // eslint-disable-line
  const del = async (p: Profile) => {
    if (!(await confirmDialog({ title: t("dev.run.delT"), body: `<p><b>${esc(p.name)}</b></p><p>${esc(t("dev.run.delD"))}</p>`, confirm: t("dev.delete"), danger: true }))) return;
    await commands.developerDeleteProfile(p.id).catch((e) => toast(err(e))); void refreshDev();
  };
  return <>
    <Lede k="dev.run.lede"><button type="button" className="btn btn--sm btn--primary" onClick={() => setForm({ id: null, input: BLANK })}>{t("dev.run.new")}</button></Lede>
    {!mine.length ? <p className="uni-empty">{t("dev.run.none")}</p> : <ul className="dv-cards">{mine.map((p) => {
      const run = s?.live.find((r) => r.profileId === p.id); const last = s?.results.find((r) => r.profileId === p.id); const any = run ?? last;
      return <li key={p.id} data-profile={p.id}><header><h3>{p.name}</h3><span className="tag">{t(`dev.k.${p.kind}`)}</span><span className="uni-meta">{t(p.approved ? "dev.run.confirmed" : "dev.run.unconfirmed")}</span></header>
        <code className="dv-cmd">{[toolName(p.tool), ...p.args].join(" ")}</code>{p.dir && <p className="uni-meta">{p.dir}</p>}
        {any && <p><State s={any.state} /> <span className="uni-meta">{when(any.endedAt ?? any.startedAt ?? any.queuedAt)}</span></p>}
        <div className="dv-acts">{run ? <button type="button" className="btn btn--sm" disabled={run.state === "stopping"} onClick={() => void stopRun(run.id)}>{t("dev.run.stop")}</button> : <button type="button" className="btn btn--sm" onClick={() => void startRun(p.id)}>{t(p.approved ? "dev.run.start" : "dev.run.review")}</button>}
          {any && <button type="button" className="btn btn--sm btn--ghost" onClick={() => setOut({ id: any.id, name: p.name })}>{t("dev.run.out")}</button>}
          <button type="button" className="btn btn--sm btn--ghost" disabled={!!run} onClick={() => setForm({ id: p.id, input: p })}>{t("dev.edit")}</button>
          <button type="button" className="btn btn--sm btn--ghost" disabled={!!run} onClick={() => void del(p)}>{t("dev.delete")}</button></div></li>;
    })}</ul>}
    {sug.length > 0 && <Sec title={t("dev.run.presets")}><ul className="dv-rows">{sug.slice(0, 24).map((p, i) => <li key={i}><span>{p.name}</span><code>{[toolName(p.tool), ...p.args].join(" ")}</code><span className="uni-meta">{p.dir}</span><button type="button" className="btn btn--sm" onClick={() => setForm({ id: null, input: p })}>{t("dev.env.mk")}</button></li>)}</ul></Sec>}
    {form && <Form key={form.id ?? form.input.name} project={id} env={env.data} id={form.id} start={form.input} onDone={() => setForm(null)} />}
    {out && <Output {...out} onClose={() => setOut(null)} />}
  </>;
}

const dur = (r: Run) => { if (!r.startedAt || !r.endedAt) return "—"; const s = (r.endedAt - r.startedAt) / 1000; return s < 90 ? `${s.toLocaleString(loc(), { maximumFractionDigits: 1 })} s` : t("dev.plan.min", { n: Math.round(s / 60) }); };
/** Phase 27: a run's facts as a note — name, state, counts, exit code, duration, commit. Never its output (it may hold
 *  secrets); the user can paste a part of it themselves. */
async function runNote(r: Run, project: string) {
  const c = r.counts ? t("dev.ts.countsV", { p: r.counts.passed, f: r.counts.failed, s: r.counts.skipped }) : "—";
  const body = [`- ${t("dev.ts.state")}: ${t(`dev.rs.${r.state}`)}`, `- ${t("dev.ts.counts")}: ${c}`, `- ${t("dev.ts.exit")}: ${r.exitCode ?? "—"}`, `- ${t("dev.ts.dur")}: ${dur(r)}`, `- ${t("dev.ts.commit")}: ${r.commit?.slice(0, 12) ?? "—"}${r.dirty ? ` (${t("dev.ts.dirty")})` : ""}`, `- ${t("dev.ts.when")}: ${when(r.endedAt ?? r.startedAt)}`].join("\n");
  try {
    const id = await commands.notesCreate({ title: `${r.name}${project ? ` · ${project}` : ""}`.slice(0, 200), body: `${body}\n`, spaceId: null, folderId: null, projectId: r.projectId, tags: ["s-developer"], sources: [] });
    toast(t("ntc.dev.done")); router.go(`#/notes/note/${id}`);
  } catch (e) { toast(err(e)); }
}

export function Tests({ names }: { names: Map<string, string> }) {
  const [out, setOut] = useState<{ id: string; name: string } | null>(null);
  const prefs = useLoad(() => commands.developerGetPrefs(), "prefs");
  const s = devState()?.runs; const rows = [...(s?.live ?? []), ...(s?.results ?? [])];
  return <>
    <Lede k="dev.ts.lede" />
    {prefs.data && <label className="dv-chk"><input type="checkbox" className="switch" checked={prefs.data.notify} onChange={(e) => void commands.developerSetPrefs({ ...prefs.data!, notify: e.target.checked }).then(prefs.reload, (x) => toast(err(x)))} /><span>{t("dev.ts.notify")}<small>{t("dev.ts.notifyD")}</small></span></label>}
    {!rows.length ? <p className="uni-empty">{t("dev.ts.none")}</p> : <div className="tblwrap" tabIndex={0} role="region" aria-label={t("dev.v.tests")}><table className="dtable"><thead><tr>{["name", "state", "counts", "exit", "dur", "commit", "when", "by"].map((k) => <th key={k} scope="col">{t(`dev.ts.${k}`)}</th>)}<th /></tr></thead>
      <tbody>{rows.map((r) => <tr key={r.id} data-run={r.id}><td>{r.name}<br /><span className="uni-meta">{names.get(r.projectId) ?? ""} · {t(`dev.k.${r.kind}`)}</span></td><td><State s={r.state} /></td>
        <td>{r.counts ? t("dev.ts.countsV", { p: r.counts.passed, f: r.counts.failed, s: r.counts.skipped }) : r.kind === "test" ? t("dev.unknown") : "—"}</td><td className="mono">{r.exitCode ?? "—"}</td><td>{dur(r)}</td>
        <td><code>{r.commit?.slice(0, 8) ?? "—"}</code>{r.dirty && <><br /><span className="uni-meta">{t("dev.ts.dirty")}</span></>}</td><td>{when(r.endedAt ?? r.startedAt ?? r.queuedAt)}</td><td>{t(`dev.ts.by.${r.origin}`)}</td>
        <td><button type="button" className="btn btn--sm btn--ghost" onClick={() => setOut({ id: r.id, name: r.name })}>{t("dev.run.out")}</button>{r.endedAt && !moduleOff("notes") && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void runNote(r, names.get(r.projectId) ?? "")}>{t("ntc.dev.note")}</button>}</td></tr>)}</tbody></table></div>}
    {out && <Output {...out} onClose={() => setOut(null)} />}
  </>;
}

export function Services({ names }: { names: Map<string, string> }) {
  const l = useLoad(() => commands.developerListPorts(), "ports");
  const [tcp, setTcp] = useState(true); const [res, setRes] = useState<Record<number, string>>({});
  const live = devState()?.runs.live.map((r) => `${r.id}${r.state}`).join() ?? "";
  const first = useRef(true);
  useEffect(() => { if (first.current) first.current = false; else l.reload(); }, [live]); // eslint-disable-line
  const check = async (p: number) => {
    try { const c = await commands.developerCheckPort(p); setRes((o) => ({ ...o, [p]: !c.open ? t("dev.sv.down") : c.http ? t("dev.sv.http", { c: c.http, ms: c.ms }) : t("dev.sv.up", { ms: c.ms }) })); } catch (e) { toast(err(e)); }
  };
  return <><Lede k="dev.sv.lede"><label className="dv-chk"><input type="checkbox" checked={tcp} onChange={(e) => setTcp(e.target.checked)} /><span>{t("dev.sv.only")}</span></label><Reload l={l} /></Lede>
    <Wait l={l}>{(d) => {
      const rows = d.filter((p) => !tcp || p.proto === "tcp").sort((a, b) => Number(!(a.runId || a.terminalId)) - Number(!(b.runId || b.terminalId)) || a.port - b.port);
      return !rows.length ? <p className="uni-empty">{t("dev.sv.none")}</p> : <><p className="uni-note dv-first">{t("dev.sv.mine")}</p><div className="tblwrap dv-tall" tabIndex={0} role="region" aria-label={t("dev.v.services")}><table className="dtable"><thead><tr>{["port", "bind", "process", "conns", "owner"].map((k) => <th key={k} scope="col">{t(`dev.sv.${k}`)}</th>)}<th scope="col">{t("dev.project")}</th><th /></tr></thead>
        <tbody>{rows.map((p, i) => <tr key={i} data-port={p.port}><td className="mono">{p.port} <span className="uni-meta">{p.proto}</span></td><td title={p.address}>{t(`dev.sv.bind.${p.bind}`)}</td><td>{p.process ?? t("dev.unknown")} <span className="uni-meta">PID {p.pid}</span></td><td>{p.proto === "tcp" ? p.connections : "—"}</td>
          <td>{t(p.runId ? "dev.sv.run" : p.terminalId ? "dev.sv.term" : "dev.sv.ext")}</td><td>{p.projectId ? names.get(p.projectId) ?? "—" : "—"}</td>
          <td><div className="dv-acts">{p.registered && <><button type="button" className="btn btn--sm" onClick={() => void commands.developerOpenPort(p.port).catch((e) => toast(err(e)))}>{t("dev.sv.open")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void check(p.port)}>{t("dev.sv.check")}</button></>}
            {p.runId && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void stopRun(p.runId!)}>{t("dev.sv.stop")}</button>}{res[p.port] && p.registered && <span className="uni-meta" role="status">{res[p.port]}</span>}</div></td></tr>)}</tbody></table></div></>;
    }}</Wait></>;
}
