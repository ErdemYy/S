// Docker, WSL, Development Tools and Terminal Studio (the terminals themselves live in the separate S Terminal window).
import { useState } from "react";
import { commands, type Container_Serialize as Ctr, type DockerAction, type ShellKind } from "../../ipc/bindings";
import { hasKey, lang, t } from "../../core/i18n";
import { esc } from "../../core/dom";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { moduleOff } from "../../core/modules";
import { devState, refreshDev } from "../../core/developer";
import { Empty, err, Lede, openTerminal, Reload, Sec, size, TextDialog, useLoad, Wait, when } from "./ui";
import { numFmt } from "../../system/format";

const site = (tool: "docker" | "wsl" | "gh") => void commands.developerOpenSite(tool).catch((e) => toast(err(e)));

export function Docker() {
  const l = useLoad(() => commands.developerGetDocker(), "docker");
  const [log, setLog] = useState<{ name: string; text: string } | null>(null); const [use, setUse] = useState<Record<string, string>>({});
  const act = async (c: Ctr, a: DockerAction) => {
    try {
      const p = await commands.developerPlanDocker(c.id, a);
      if (!(await confirmDialog({ title: t(`dev.dk.q.${a}`, { m: p.name }), body: `<p>${esc(t("dev.dk.qd", { s: p.state }))}</p>`, confirm: t(`dev.dk.${a}`) }))) return;
      await commands.developerExecuteDocker(p.token); toast(t("dev.dk.done"));
    } catch (e) { toast(err(e)); }
    l.reload();
  };
  const stats = async (c: Ctr) => {
    try { const s = await commands.developerDockerStats(c.id); setUse((o) => ({ ...o, [c.id]: t("dev.dk.statsV", { c: s.cpuPercent == null ? t("dev.unknown") : `%${numFmt(s.cpuPercent, lang(), 1)}`, m: size(s.memoryBytes), p: s.processes ?? t("dev.unknown") }) })); } catch (e) { toast(err(e)); }
  };
  return <><Lede k="dev.dk.lede"><Reload l={l} /></Lede><Wait l={l}>{(d) => {
    if (d.state !== "running") { const k = !d.installed && d.state === "notRunning" ? "noInst" : d.state === "notRunning" ? "off" : d.state; return <Empty title={t(`dev.dk.${k}.t`)} text={t(`dev.dk.${k}.d`)}>{k === "noInst" && <button type="button" className="btn" onClick={() => site("docker")}>{t("dev.rt.site")}</button>}</Empty>; }
    const none = <p className="uni-empty">{t("dev.dk.empty")}</p>;
    return <><p className="uni-meta">Docker Engine {d.version ?? ""}</p>{d.externalContext && <p className="dv-warn">{t("dev.dk.ctx")}</p>}
      <Sec title={`${t("dev.dk.containers")} (${d.containers.length})`}>{!d.containers.length ? none : <ul className="dv-cards">{d.containers.map((c) => { const on = c.state === "running"; return <li key={c.id} data-container={c.name}><header><h3>{c.name}</h3><span className="dv-st" data-s={on ? "passed" : "cancelled"}>{c.state}</span></header><p className="mono uni-meta">{c.image}</p><p className="uni-meta">{c.status}{c.composeProject ? ` · ${c.composeProject}` : ""}</p>{use[c.id] && <p role="status">{use[c.id]}</p>}
        <div className="dv-acts">{on ? <><button type="button" className="btn btn--sm" onClick={() => void act(c, "stop")}>{t("dev.dk.stop")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void act(c, "restart")}>{t("dev.dk.restart")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void stats(c)}>{t("dev.dk.stats")}</button></> : <button type="button" className="btn btn--sm" onClick={() => void act(c, "start")}>{t("dev.dk.start")}</button>}
          <button type="button" className="btn btn--sm btn--ghost" onClick={() => void commands.developerDockerLogs(c.id).then((text) => setLog({ name: c.name, text }), (e) => toast(err(e)))}>{t("dev.dk.logs")}</button></div></li>; })}</ul>}</Sec>
      {d.compose.length > 0 && <Sec title={t("dev.dk.compose")}><ul className="dv-rows">{d.compose.map((c) => <li key={c.name}><span>{c.name}</span><span className="uni-meta">{t("dev.dk.ofN", { a: c.running, b: c.total })}</span></li>)}</ul></Sec>}
      <Sec title={`${t("dev.dk.images")} (${d.images.length})`}>{!d.images.length ? none : <ul className="dv-rows">{d.images.map((i, n) => <li key={n}><span className="mono">{i.tags.join(", ") || "<none>"}</span><span className="uni-meta">{size(i.size)}</span></li>)}</ul>}</Sec>
      <Sec title={`${t("dev.dk.volumes")} (${d.volumes.length})`}>{!d.volumes.length ? none : <ul className="dv-rows">{d.volumes.map((v) => <li key={v.name}><span className="mono">{v.name}</span><span className="uni-meta">{v.driver}</span></li>)}</ul>}</Sec>
      <Sec title={`${t("dev.dk.networks")} (${d.networks.length})`}>{!d.networks.length ? none : <ul className="dv-rows">{d.networks.map((v) => <li key={v.name}><span className="mono">{v.name}</span><span className="uni-meta">{v.driver} · {v.scope}</span></li>)}</ul>}</Sec></>;
  }}</Wait>{log && <TextDialog title={log.name} note={t("dev.dk.logsD")} text={log.text || t("dev.dk.logsNone")} onClose={() => setLog(null)} />}</>;
}

export function Wsl() {
  const l = useLoad(() => Promise.all([commands.developerGetWsl(), commands.terminalListShells().catch(() => null)]), "wsl");
  return <><Lede k="dev.wsl.lede"><Reload l={l} /></Lede><Wait l={l}>{([w, sh]) => !w.distros.length
    ? <Empty title={t("dev.wsl.none.t")} text={t("dev.wsl.none.d")}><button type="button" className="btn" onClick={() => site("wsl")}>{t("dev.rt.site")}</button></Empty>
    : <ul className="dv-cards">{w.distros.map((d) => { const usable = !!sh?.distros.includes(d.name); return <li key={d.name} data-distro={d.name}><header><h3>{d.name}</h3>{d.default && <span className="tag">{t("dev.wsl.default")}</span>}</header>
      <p className="uni-meta">{d.version ? t("dev.wsl.ver", { v: d.version }) : t("dev.unknown")} · {d.running == null ? t("dev.unknown") : t(d.running ? "dev.wsl.running" : "dev.wsl.stopped")}</p>
      {usable ? <div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void openTerminal("wsl", null, { distro: d.name })}>{t("dev.wsl.term")}</button></div> : sh && <p className="uni-meta">{t("dev.wsl.service")}</p>}</li>; })}</ul>}</Wait></>;
}

export function Tools() {
  const [fresh, setFresh] = useState(0);
  const l = useLoad(() => commands.developerListTools(fresh > 0), `tools${fresh}`);
  return <><Lede k="dev.tl.lede"><button type="button" className="btn btn--sm" disabled={l.busy} onClick={() => setFresh(fresh + 1)}>{t("dev.refresh")}</button></Lede><Wait l={l}>{(d) => <>
    <p className="uni-meta">{t("dev.tl.at", { t: when(d[0]?.checkedAt) })}</p>
    <p className="uni-meta">{t("visc.dev")} <a href="#/vision/capture/error">{t("visc.dev.b")}</a></p>
    <div className="tblwrap" tabIndex={0} role="region" aria-label={t("dev.v.tools")}><table className="dtable"><thead><tr>{["name", "state", "version", "path", "cap"].map((k) => <th key={k} scope="col">{t(`dev.tl.${k}`)}</th>)}<th /></tr></thead><tbody>{d.map((x) => <tr key={x.id} data-tool={x.id}><td>{x.name}</td>
      <td><span className="dv-st" data-s={x.state === "installed" ? "passed" : x.state === "unusable" ? "timedOut" : "cancelled"}>{t(`dev.tl.${x.state}`)}</span></td><td className="mono">{x.version ?? (x.state === "installed" ? t("dev.unknown") : "—")}</td><td className="mono dv-path">{x.path ?? "—"}</td><td>{t(`dev.cap.${x.capability}`)}</td>
      <td>{x.state === "missing" && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void commands.developerOpenSite(x.id).catch((e) => toast(err(e)))}>{t("dev.rt.site")}</button>}</td></tr>)}</tbody></table></div></>}</Wait></>;
}

export function Terminals({ projects, initial }: { projects: [string, string][]; initial: string }) {
  const off = moduleOff("terminal");
  const l = useLoad(off ? null : () => commands.terminalListShells(), `sh${off}`);
  const [shell, setShell] = useState<ShellKind | "">(""); const [project, setProject] = useState(initial); const [distro, setDistro] = useState("");
  if (off) return <Empty title={t("dev.tm.off")} text={t("dev.tm.lede")}><a className="btn" href="#/settings/modules">{t("bkc.off.b")}</a></Empty>;
  const terms = devState()?.terms ?? [];
  const close = async (id: string) => {
    try {
      const run = (await commands.terminalList()).find((s) => s.id === id)?.programs ?? []; // now, not when the screen was drawn
      if (run.length && !(await confirmDialog({ title: t("dev.tm.busy.t"), body: `<p>${esc(t("dev.tm.busy.d", { p: run.slice(0, 6).join(", ") }))}</p>`, confirm: t("dev.tm.busy.ok"), danger: true }))) return;
      const r = await commands.terminalClose(id);
      if (r.forceToken && (await confirmDialog({ title: t("dev.force.t"), body: `<p>${esc(t("dev.force.d"))}</p>`, confirm: t("dev.force.ok"), danger: true }))) await commands.terminalExecuteKill(r.forceToken);
      if (r.ended) toast(t("dev.tm.ended"));
    } catch (e) { toast(err(e)); }
    void refreshDev();
  };
  return <><Lede k="dev.tm.lede"><button type="button" className="btn btn--sm" onClick={() => void commands.terminalShow(null).catch((e) => toast(err(e)))}>{t("dev.tm.win")}</button></Lede>
    <Wait l={l}>{(d) => {
      const usable = d.shells.filter((s) => s.shell !== "githubLogin"); const cur = (shell || usable.find((s) => s.available)?.shell) ?? "powerShell"; const need = usable.find((s) => s.shell === cur)?.needsProject;
      return <form className="dv-inline" onSubmit={(e) => { e.preventDefault(); void openTerminal(cur, project || null, cur === "wsl" ? { distro: distro || d.distros[0] } : {}); }}>
        <label>{t("dev.tm.shell")}<select value={cur} onChange={(e) => setShell(e.target.value as ShellKind)}>{usable.map((s) => <option key={s.shell} value={s.shell} disabled={!s.available}>{t(`dev.sh.${s.shell}`)}{s.available ? "" : ` — ${s.reason && hasKey(s.reason) ? t(s.reason) : ""}`}</option>)}</select></label>
        {cur === "wsl" && <label>{t("dev.tm.distro")}<select value={distro} onChange={(e) => setDistro(e.target.value)}>{d.distros.map((x) => <option key={x}>{x}</option>)}</select></label>}
        <label>{t("dev.tm.folder")}<select value={project} onChange={(e) => setProject(e.target.value)}><option value="">{t("dev.tm.home")}</option>{projects.map(([id, n]) => <option key={id} value={id}>{n}</option>)}</select></label>
        <button type="submit" className="btn btn--primary" disabled={need && !project}>{t("dev.tm.open")}</button></form>;
    }}</Wait>
    <Sec title={t("dev.tm.active")}>{!terms.length ? <p className="uni-empty">{t("dev.tm.none")}</p> : <ul className="dv-cards">{terms.map((s) => <li key={s.id} data-term={s.id}><header><h3>{s.title}</h3><span className="dv-st" data-s={s.state === "running" ? "running" : "cancelled"}>{s.state === "exited" ? t("dev.tm.exited", { c: s.exitCode ?? t("dev.unknown") }) : t(`dev.tm.${s.state}`)}</span></header>
      <p className="uni-meta">{t(`dev.sh.${s.shell}`)} · {t(s.attached ? "dev.tm.shown" : "dev.tm.bg")} · {when(s.startedAt)}{s.memoryBytes ? ` · ${size(s.memoryBytes)}` : ""}</p>{s.programs.length > 0 && <p className="mono uni-meta">{s.programs.join(", ")}</p>}
      <div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void commands.terminalShow(s.id).catch((e) => toast(err(e)))}>{t("dev.tm.show")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void close(s.id)}>{t("dev.close")}</button></div></li>)}</ul>}</Sec></>;
}
