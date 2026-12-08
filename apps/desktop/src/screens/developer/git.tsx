// Git Center and GitHub Center. Every Git change is planned in Rust, shown with its exact command, and applied once.
// GitHub is read-only and is contacted only when the user presses the button.
import { useState } from "react";
import { commands, type CommitDetail_Serialize as Commit, type GhJob, type GhItem, type GhOverview_Serialize as Gh, type GitChange, type GitFile, type GitPatch } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { esc } from "../../core/dom";
import { toast } from "../../components/ui";
import { confirmDialog } from "../../components/intel";
import { Empty, err, Facts, Lede, num, openTerminal, planCode, planHtml, Reload, Sec, size, TextDialog, useLoad, Wait, when } from "./ui";

const idle = (c: string) => c === "" || c === " " || c === ".";
export function Git({ id }: { id: string }) {
  const l = useLoad(() => commands.developerGitOverview(id), id);
  const [sel, setSel] = useState<Set<string>>(new Set()); // "s:path" | "w:path"
  const [msg, setMsg] = useState(""); const [branch, setBranch] = useState("");
  const [patch, setPatch] = useState<{ title: string; p: GitPatch } | null>(null); const [commit, setCommit] = useState<Commit | null>(null);
  const [busy, setBusy] = useState(false);

  const change = async (c: GitChange) => {
    setBusy(true);
    try {
      const p = await commands.developerPlanGit(id, c);
      const files = p.files.slice(0, 100).map(planCode).join("<br>");
      const body = planHtml([[t("dev.project"), esc(p.project)], [t("dev.git.planRepo"), planCode(p.repository)], [t("dev.git.planCmd"), planCode(["git", ...p.command].join(" "))], ...(p.files.length ? [[t("dev.git.planFiles", { n: p.files.length }), files] as [string, string]] : [])], p.warnings);
      if (await confirmDialog({ title: t("dev.git.plan"), body, confirm: t("dev.git.run") })) {
        await commands.developerExecuteGit(p.token); toast(t("dev.git.done")); setSel(new Set());
        if (c.op === "commit") setMsg(""); if (c.op === "createBranch") setBranch("");
      }
    } catch (e) { toast(err(e)); }
    setBusy(false); l.reload();
  };
  const diff = async (f: string, staged: boolean) => { try { setPatch({ title: f, p: await commands.developerGitDiff(id, staged, f) }); } catch (e) { toast(err(e)); } };
  const show = async (c: string) => { try { setCommit(await commands.developerGitCommit(id, c)); } catch (e) { toast(err(e)); } };

  return <><Lede k="dev.git.lede"><Reload l={l} /></Lede><Wait l={l}>{(d) => {
    const conflicted = d.files.filter((f) => f.conflicted); const ok = d.files.filter((f) => !f.conflicted);
    const staged = ok.filter((f) => !idle(f.index) && f.index !== "?"); const fresh = ok.filter((f) => f.index === "?" || f.work === "?"); const work = ok.filter((f) => !idle(f.work) && f.work !== "?");
    const picked = (k: string) => [...sel].filter((s) => s.startsWith(k)).map((s) => s.slice(2));
    const list = (title: string, files: GitFile[], k: "s:" | "w:", mark: (f: GitFile) => string) => files.length > 0 && <Sec title={`${title} (${files.length})`}><ul className="dv-files">{files.slice(0, 300).map((f) => <li key={f.path}>
      <label><input type="checkbox" checked={sel.has(k + f.path)} aria-label={t("dev.git.sel", { f: f.path })} onChange={(e) => setSel((o) => { const n = new Set(o); if (e.target.checked) n.add(k + f.path); else n.delete(k + f.path); return n; })} /><b className="mono">{mark(f)}</b><span className="mono">{f.path}</span></label>
      {f.index !== "?" && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void diff(f.path, k === "s:")}>{t("dev.git.diff")}</button>}</li>)}</ul>{files.length > 300 && <p className="uni-note">{t("dev.more", { n: files.length - 300 })}</p>}</Sec>;
    const refs = (kind: string) => d.refs.filter((r) => r.kind === kind);
    const w = picked("w:"); const s = picked("s:");
    return <>
      <Facts rows={[[t("dev.ov.branch"), d.branch ?? t("dev.git.detached")], ["HEAD", <code>{d.head?.slice(0, 10) ?? "—"}</code>], [t("dev.ov.changes"), d.files.length], [t("dev.git.loose"), num(d.looseObjects)], [t("dev.git.pack"), size(d.packBytes)]]} />
      {d.operation && <p className="dv-warn">{t("dev.git.op", { m: t(`dev.git.op.${d.operation}`) })}</p>}{d.indexLocked && <p className="dv-warn">{t("dev.git.locked")}</p>}{d.truncated && <p className="uni-note">{t("dev.git.cut")}</p>}
      {!d.files.length && <p className="uni-empty">{t("dev.git.clean")}</p>}
      {list(t("dev.git.conflicted"), conflicted, "w:", () => "!")}{list(t("dev.git.staged"), staged, "s:", (f) => f.index)}
      {staged.length > 0 && <form className="dv-commit" onSubmit={(e) => { e.preventDefault(); void change({ op: "commit", message: msg }); }}>
        <label>{t("dev.git.msg")}<textarea rows={3} maxLength={8000} value={msg} onChange={(e) => setMsg(e.target.value)} /></label>
        <div className="dv-acts"><button type="button" className="btn btn--sm" disabled={busy || !s.length} onClick={() => void change({ op: "unstage", paths: s })}>{t("dev.git.unstage")}</button><button type="submit" className="btn btn--sm btn--primary" disabled={busy || !msg.trim()}>{t("dev.git.commit")}</button></div></form>}
      {list(t("dev.git.unstaged"), work, "w:", (f) => f.work)}{list(t("dev.git.untracked"), fresh, "w:", () => "+")}
      {w.length > 0 && <div className="dv-acts"><button type="button" className="btn btn--sm" disabled={busy} onClick={() => void change({ op: "stage", paths: w })}>{t("dev.git.stage")} ({w.length})</button></div>}
      <Sec title={t("dev.git.branches")}><ul className="dv-rows">{refs("branch").map((r) => <li key={r.name}><span className="mono">{r.current ? "● " : ""}{r.name}</span><span className="uni-meta">{r.subject}</span><span className="uni-meta">{r.track ?? ""}</span>{!r.current && <button type="button" className="btn btn--sm btn--ghost" disabled={busy} onClick={() => void change({ op: "switch", name: r.name })}>{t("dev.git.switch")}</button>}</li>)}</ul>
        <form className="dv-inline" onSubmit={(e) => { e.preventDefault(); void change({ op: "createBranch", name: branch.trim() }); }}><label>{t("dev.git.new")}<input className="mono" value={branch} maxLength={200} spellCheck={false} onChange={(e) => setBranch(e.target.value)} /></label><button type="submit" className="btn btn--sm" disabled={busy || !branch.trim()}>{t("dev.git.create")}</button></form></Sec>
      <Sec title={t("dev.git.commits")}>{!d.commits.length ? <p className="uni-empty">{t("dev.git.noCommits")}</p> : <ul className="dv-rows">{d.commits.map((c) => <li key={c.id}><button type="button" className="dv-link mono" onClick={() => void show(c.id)}>{c.id.slice(0, 8)}</button><span>{c.subject}</span><span className="uni-meta">{c.author}</span><span className="uni-meta">{when(c.time)}</span></li>)}</ul>}</Sec>
      {(["remote", "tag"] as const).map((k) => refs(k).length > 0 && <details key={k} className="dv-more"><summary>{t(k === "tag" ? "dev.git.tags" : "dev.git.remotes")} ({refs(k).length})</summary><ul className="dv-rows">{refs(k).slice(0, 200).map((r) => <li key={r.name}><span className="mono">{r.name}</span><span className="uni-meta">{r.subject}</span></li>)}</ul></details>)}
      {d.worktrees.length > 1 && <Sec title={t("dev.git.trees")}><ul className="dv-rows">{d.worktrees.map((x) => <li key={x.path}><span className="mono">{x.path}</span><span className="uni-meta">{x.branch ?? t("dev.git.detached")}</span><span className="uni-meta">{[x.locked && t("dev.git.treeLocked"), x.prunable && t("dev.git.prunable")].filter(Boolean).join(", ")}</span></li>)}</ul></Sec>}
    </>;
  }}</Wait>
    {patch && <TextDialog title={patch.title} note={patch.p.cut ? t("dev.git.patchCut") : null} text={patch.p.text || t("dev.git.patchNone")} diff onClose={() => setPatch(null)} />}
    {commit && <TextDialog title={commit.id.slice(0, 10)} note={commit.patch.cut ? t("dev.git.patchCut") : null} text={commit.patch.text || t("dev.git.patchNone")} diff onClose={() => setCommit(null)}><p className="dv-msg">{commit.message}</p><p className="uni-meta">{commit.author} · {when(commit.time)} · {t("dev.git.planFiles", { n: commit.files.length })}</p></TextDialog>}
  </>;
}

export function Github({ id }: { id: string }) {
  const st = useLoad(() => commands.developerGithubState(id), id);
  const [gh, setGh] = useState<{ id: string; d: Gh } | null>(null); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState(""); const [login, setLogin] = useState(false);
  const [why, setWhy] = useState<{ run: string; jobs: GhJob[] } | null>(null);
  const allow = async (on: boolean) => { try { const p = await commands.developerGetPrefs(); await commands.developerSetPrefs({ ...p, github: on }); setGh(null); } catch (e) { toast(err(e)); } st.reload(); };
  const load = async () => {
    setBusy(true); setMsg(""); setLogin(false);
    try { setGh({ id, d: await commands.developerGithubOverview(id) }); } catch (e) { setMsg(err(e)); setLogin((e as { messageKey?: string }).messageKey === "dev.err.ghLogin"); }
    setBusy(false);
  };
  const open = (u: string) => void commands.developerOpenGithub(u).catch((e) => toast(err(e)));
  const items = (title: string, v: GhItem[] | null) => <Sec title={title}>{!v ? <p className="uni-empty">{t("dev.gh.unavailable")}</p> : !v.length ? <p className="uni-empty">{t("dev.gh.empty")}</p> : <ul className="dv-rows">{v.map((i) => <li key={i.url}><button type="button" className="dv-link" title={t("dev.gh.open")} onClick={() => open(i.url)}>#{i.number}</button><span>{i.title}{i.draft && <span className="tag">{t("dev.gh.draft")}</span>}</span><span className="uni-meta">{i.author}</span><span className="uni-meta">{i.state}</span></li>)}</ul>}</Sec>;
  return <><Lede k="dev.gh.lede" /><Wait l={st}>{(s) => {
    if (!s.installed) return <Empty title={t("dev.err.ghMissing")} text={t("dev.tl.lede")}><button type="button" className="btn" onClick={() => void commands.developerOpenSite("gh").catch((e) => toast(err(e)))}>{t("dev.rt.site")}</button></Empty>;
    if (!s.allowed) return <Empty title={t("dev.gh.allow.t")} text={t("dev.gh.allow.d")}><button type="button" className="btn btn--primary" onClick={() => void allow(true)}>{t("dev.gh.allow.b")}</button></Empty>;
    const d = gh?.id === id ? gh.d : null;
    return <><div className="dv-acts"><button type="button" className="btn btn--sm btn--primary" disabled={busy || !s.repository} onClick={() => void load()}>{busy ? t("dev.loading") : t(d ? "dev.refresh" : "dev.gh.load")}</button><button type="button" className="btn btn--sm btn--ghost" onClick={() => void allow(false)}>{t("dev.gh.deny")}</button><span className="mono uni-meta">{s.repository ?? t("dev.gh.noRepo")}</span></div>
      {msg && <p className="dv-warn" role="alert">{msg}</p>}{login && <div className="dv-acts"><button type="button" className="btn btn--sm" onClick={() => void openTerminal("githubLogin")}>{t("dev.gh.login")}</button><span className="uni-meta">{t("dev.gh.loginD")}</span></div>}
      {d && <><Facts rows={[[d.repo.name, d.repo.description || "—"], [t("dev.gh.vis"), d.repo.visibility], [t("dev.gh.default"), <code>{d.repo.defaultBranch}</code>], [t("dev.gh.protected"), d.repo.protected == null ? t("dev.unknown") : t(d.repo.protected ? "dev.yes" : "dev.no")]]} />
        <Sec title={t("dev.gh.actions")}>{!d.runs ? <p className="uni-empty">{t("dev.gh.unavailable")}</p> : !d.runs.length ? <p className="uni-empty">{t("dev.gh.empty")}</p> : <ul className="dv-rows">{d.runs.map((r) => <li key={r.id}><button type="button" className="dv-link" title={t("dev.gh.open")} onClick={() => open(r.url)}>{r.workflow}</button><span>{r.title}</span><span className="uni-meta">{r.branch}</span><span className="dv-st" data-s={r.conclusion === "success" ? "passed" : r.conclusion === "failure" ? "failed" : "queued"}>{r.conclusion || r.status}</span>
          {r.conclusion === "failure" && <button type="button" className="btn btn--sm btn--ghost" onClick={() => void commands.developerGithubRun(id, r.id).then((jobs) => setWhy({ run: r.title, jobs }), (e) => toast(err(e)))}>{t("dev.gh.why")}</button>}</li>)}</ul>}</Sec>
        {items(t("dev.gh.pulls"), d.pulls)}{items(t("dev.gh.issues"), d.issues)}
        <Sec title={t("dev.gh.releases")}>{!d.releases ? <p className="uni-empty">{t("dev.gh.unavailable")}</p> : !d.releases.length ? <p className="uni-empty">{t("dev.gh.empty")}</p> : <ul className="dv-rows">{d.releases.map((r) => <li key={r.tag}><span className="mono">{r.tag}</span><span>{r.name}</span>{r.prerelease && <span className="tag">{t("dev.gh.pre")}</span>}<span className="uni-meta">{r.published.slice(0, 10)}</span></li>)}</ul>}</Sec></>}
    </>;
  }}</Wait>
    {why && <TextDialog title={why.run} text={why.jobs.filter((j) => j.failedSteps.length || j.conclusion === "failure").map((j) => `${j.name}\n${j.failedSteps.map((s) => `  ${s}`).join("\n")}`).join("\n\n") || t("dev.gh.noSteps")} onClose={() => setWhy(null)} />}
  </>;
}
