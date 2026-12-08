// Project views: Overview (developer mission), Project Environment, Runtimes, Dependencies, Graphify.
import { useState } from "react";
import { commands, type DevProjectEnv_Serialize as Env, type DevTool } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { moduleOff } from "../../core/modules";
import { devState } from "../../core/developer";
import { Empty, err, Facts, Lede, num, openTerminal, Reload, Sec, size, State, useLoad, Wait, when } from "./ui";
import { handProfile } from "./runs";
import { GRAPHIFY, presets } from "./rules";

const TOOL: Partial<Record<DevTool, string>> = { node: "Node.js", npm: "npm", pnpm: "pnpm", python: "Python", uv: "uv", rustc: "Rust", cargo: "Cargo", docker: "Docker", compose: "Docker Compose", java: "Java", dotnet: ".NET", go: "Go", cmake: "CMake", unity: "Unity", arduinoCli: "Arduino CLI" };
const tn = (x: DevTool) => TOOL[x] ?? x;
const list = (v: string[]) => (v.length ? v.join(", ") : t("dev.none"));
const missing = (e: Env) => [...new Set(e.requirements.filter((r) => !r.installed).map((r) => r.tool))];

export function Overview({ id }: { id: string }) {
  const l = useLoad(async () => {
    const [env, git, graph, ai] = await Promise.all([
      commands.developerGetEnvironment(id), commands.projectsGetGit(id, false).catch(() => null), commands.developerGetGraph(id).catch(() => null), commands.orchGetOverview().catch(() => null),
    ]);
    return { env, git, graph, ai: ai?.tasks.filter((x) => x.projectId === id) ?? null };
  }, id);
  const s = devState(); const live = s?.runs.live.filter((r) => r.projectId === id) ?? []; const last = s?.runs.results.find((r) => r.projectId === id);
  const terms = s?.terms.filter((x) => x.projectId === id && x.state !== "exited") ?? []; const profiles = s?.runs.profiles.filter((p) => p.projectId === id) ?? [];
  const go = (v: string, x: React.ReactNode) => <a href={`#/developer/${v}/${id}`}>{x}</a>;
  return <Wait l={l}>{({ env, git, graph, ai }) => { const m = missing(env); const ports = [...new Set(live.flatMap((r) => r.ports))]; return <>
    <div className="dv-acts"><a className="btn btn--sm" href={`#/projects/${id}`}>{t("dev.ov.open")}</a>{!moduleOff("terminal") && <button type="button" className="btn btn--sm" onClick={() => void openTerminal("powerShell", id)}>{t("dev.tm.open")}</button>}<Reload l={l} /></div>
    <Facts rows={[
      [t("dev.ov.tech"), go("env", list(env.technologies))],
      [t("dev.ov.branch"), go("git", git ? (git.detached ? t("dev.git.detached") : git.branch ?? t("dev.none")) : t("dev.unknown"))],
      [t("dev.ov.changes"), git && git.staged != null ? num((git.staged ?? 0) + (git.unstaged ?? 0) + (git.untracked ?? 0)) : t("dev.unknown")],
      [t("dev.ov.tools"), go("runtimes", m.length ? t("dev.ov.missing", { m: m.map(tn).join(", ") }) : t("dev.ov.allThere"))],
      [t("dev.ov.manifests"), go("deps", String(env.manifests.length))],
      [t("dev.ov.profiles"), go("runs", String(profiles.length))],
      [t("dev.ov.live"), live.length ? live.map((r) => r.name).join(", ") : t("dev.none")],
      [t("dev.ov.ports"), ports.length ? go("services", ports.map((p) => `localhost:${p}`).join(", ")) : t("dev.none")],
      [t("dev.ov.last"), last ? <>{last.name} <State s={last.state} /></> : t("dev.ov.nothing")],
      [t("dev.ov.terms"), go("terminal", String(terms.length))],
      [t("dev.ov.ai"), <a href="#/ai/tasks">{ai ? ai.length : t("dev.unknown")}</a>],
      [t("dev.ov.graph"), go("graph", graph?.present ? when(graph.updatedAt) : t("dev.none"))],
    ]} /></>; }}</Wait>;
}

export function Environment({ id }: { id: string }) {
  const l = useLoad(() => commands.developerGetEnvironment(id), id);
  return <><Lede k="dev.env.lede"><Reload l={l} /></Lede><Wait l={l}>{(e) => !e.manifests.length ? <p className="uni-empty">{t("dev.env.noManifest")}</p> : <>
    <Facts rows={[[t("dev.ov.tech"), list(e.technologies)], [t("dev.env.managers"), list(e.managers)], [t("dev.env.tests"), list(e.testFrameworks)]]} />{e.truncated && <p className="uni-note">{t("dev.env.cut")}</p>}
    <Req e={e} />
    <Sec title={t("dev.ov.manifests")}><ul className="dv-rows">{e.manifests.map((m) => <li key={m.path}><span className="mono">{m.path}</span>{m.unreadable && <span className="dv-st" data-s="failed">{t("dev.env.unreadable")}</span>}</li>)}</ul></Sec>
    {e.scripts.length > 0 && <Sec title={t("dev.env.scripts")}><p className="uni-note dv-first">{t("dev.env.scriptsD")}</p><ul className="dv-rows">{e.scripts.slice(0, 80).map((s, i) => { const p = presets(e).find((x) => x.args[0] === "run" && x.args[1] === s.name && x.dir === s.dir); return <li key={i}><b className="mono">{s.name}</b><code>{s.text}</code><span className="uni-meta">{s.manifest}</span>{p && <a className="btn btn--sm btn--ghost" href={`#/developer/runs/${id}`} onClick={() => handProfile(p)}>{t("dev.env.mk")}</a>}</li>; })}</ul></Sec>}
  </>}</Wait></>;
}
const Req = ({ e }: { e: Env }) => (e.requirements.length ? <Sec title={t("dev.env.req")}><table className="dtable"><thead><tr><th scope="col">{t("dev.tl.name")}</th><th scope="col">{t("dev.env.want")}</th><th scope="col">{t("dev.env.installed")}</th><th scope="col">{t("dev.env.src")}</th></tr></thead>
  <tbody>{e.requirements.map((r, i) => <tr key={i}><td>{tn(r.tool)}</td><td className="mono">{r.want ?? t("dev.env.any")}</td><td>{t(r.installed ? "dev.yes" : "dev.no")}</td><td className="mono">{r.source}</td></tr>)}</tbody></table></Sec> : null);

export function Runtimes({ id }: { id: string }) {
  const l = useLoad(() => commands.developerGetEnvironment(id), id);
  return <><Lede k="dev.rt.lede"><Reload l={l} /></Lede><Wait l={l}>{(e) => { const m = missing(e); return <>
    {m.length > 0 && <Sec title={t("dev.rt.missing")}><ul className="dv-rows">{m.map((x) => <li key={x}><span>{tn(x)}</span><button type="button" className="btn btn--sm" onClick={() => void commands.developerOpenSite(x).catch((er) => toast(err(er)))}>{t("dev.rt.site")}</button></li>)}</ul></Sec>}
    <Sec title={t("dev.rt.venv")}>{!e.venvs.length ? <p className="uni-empty">{t("dev.rt.noVenv")}</p> : <ul className="dv-rows">{e.venvs.map((v) => <li key={v.dir}><span className="mono">{v.dir}</span><span className="uni-meta">Python {v.version ?? t("dev.unknown")}</span>{!moduleOff("terminal") && <button type="button" className="btn btn--sm" onClick={() => void openTerminal("powerShell", id, { venv: v.dir })}>{t("dev.rt.term")}</button>}</li>)}</ul>}</Sec>
    <Req e={e} />
    <Sec title={t("dev.rt.files")}>{!e.envFiles.length ? <p className="uni-empty">{t("dev.rt.noFiles")}</p> : <ul className="dv-rows">{e.envFiles.map((f) => <li key={f}><span className="mono">{f}</span></li>)}</ul>}</Sec></>; }}</Wait></>;
}

export function Deps({ id }: { id: string }) {
  const l = useLoad(() => commands.developerListDependencies(id), id); const [q, setQ] = useState(""); const [max, setMax] = useState(200);
  return <><Lede k="dev.dp.lede"><Reload l={l} /></Lede><Wait l={l}>{(d) => { if (!d.length) return <p className="uni-empty">{t("dev.dp.none")}</p>; const f = q.trim().toLowerCase(); const hit = d.filter((x) => x.name.toLowerCase().includes(f)); return <>
    <div className="dv-inline"><label>{t("dev.dp.find")}<input type="search" value={q} onChange={(e) => setQ(e.target.value)} /></label><span className="uni-meta" role="status">{t("dev.dp.n", { n: hit.length })}</span></div>
    <div className="tblwrap" tabIndex={0} role="region" aria-label={t("dev.v.deps")}><table className="dtable"><thead><tr>{["name", "kind", "declared", "locked", "src"].map((k) => <th key={k} scope="col">{t(`dev.dp.${k}`)}</th>)}</tr></thead>
      <tbody>{hit.slice(0, max).map((x, i) => <tr key={i}><td className="mono">{x.name}</td><td>{t(`dev.dp.k.${x.kind}`)}</td><td className="mono">{x.declared ?? "—"}</td><td className="mono">{x.locked ?? t("dev.unknown")}</td><td className="mono">{x.manifest}</td></tr>)}</tbody></table></div>
    {hit.length > max && <button type="button" className="btn btn--sm" onClick={() => setMax(max + 300)}>{t("dev.more", { n: hit.length - max })}</button>}</>; }}</Wait></>;
}

export function Graph({ id }: { id: string }) {
  const l = useLoad(() => commands.developerGetGraph(id), id);
  const mk = <a className="btn btn--sm" href={`#/developer/runs/${id}`} onClick={() => handProfile(GRAPHIFY)}>{t("dev.gr.mk")}</a>;
  return <><Lede k="dev.gr.lede"><Reload l={l} /></Lede><Wait l={l}>{(g) => !g.present ? <Empty title={t("dev.gr.none.t")} text={t("dev.gr.none.d")}>{mk}</Empty> : <>
    <div className="dv-acts">{mk}<a className="btn btn--sm btn--ghost" href="#/atlas">{t("dev.gr.atlas")}</a></div>
    <Facts rows={[[t("dev.gr.at"), when(g.updatedAt)], [t("dev.gr.nodes"), num(g.nodes)], [t("dev.gr.edges"), num(g.edges)], [t("dev.gr.comm"), num(g.communities)], [t("dev.gr.commit"), <code>{g.commit?.slice(0, 10) ?? t("dev.unknown")}</code>], [t("dev.gr.size"), size(g.graphBytes)]]} />
    <Sec title={`${t("dev.gr.cycles")} (${num(g.cycleCount)})`}>{g.cycles.length ? <ul className="dv-rows">{g.cycles.map((c, i) => <li key={i}><code>{c}</code></li>)}</ul> : g.cycleCount === 0 ? <p className="uni-empty">{t("dev.gr.noCycles")}</p> : null}</Sec></>}</Wait></>;
}
