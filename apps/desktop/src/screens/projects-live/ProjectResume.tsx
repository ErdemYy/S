// Phase 19 (PI-09) — the project resume card on Project Details › Overview. It reads the Personal Intelligence
// continuity of this one project (`intel_get_continuity`: the user's own decisions / next steps, open AI tasks, the
// last Focus session, cached Git status) and only links to the screen that owns each item. It never edits code,
// runs a shell command or starts an AI tool. Memory text is user content: rendered as React text (escaped).
import { useEffect, useState } from "react";
import "../../core/i18n-uni";
import "../../core/i18n-int";
import "../../styles/center.css";
import { commands, type IntContinuity_Serialize as Continuity } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { safeHref } from "../../core/safe";

type St = { kind: "loading" } | { kind: "off" } | { kind: "hidden" } | { kind: "ok"; c: Continuity };

export function ProjectResume({ id }: { id: string }) {
  const [st, setSt] = useState<St>({ kind: "loading" });
  useEffect(() => {
    let dead = false;
    commands.intelGetContinuity(id).then(
      (c) => { if (!dead) setSt({ kind: "ok", c }); },
      (e) => { if (!dead) setSt({ kind: (e as { messageKey?: string } | null)?.messageKey === "int.err.off" ? "off" : "hidden" }); },
    );
    return () => { dead = true; };
  }, [id]);
  if (st.kind === "loading" || st.kind === "hidden") return null;
  if (st.kind === "off") return <section className="uni-resume" aria-label={t("uni.pr.title")}><h2>{t("uni.pr.title")}</h2><p className="muted">{t("uni.pr.off")} <a href="#/intelligence">{t("nav.intelligence")}</a></p></section>;
  const c = st.c;
  const empty = !c.decisions.length && !c.nextSteps.length && !c.openTasks.length && !c.aiActive.length && !c.aiReview.length && !c.lastFocus && !c.lastNote;
  const route = (r: string | null) => (r ? safeHref(r) : null);
  const tk = (k: string) => (/^int\.[A-Za-z.]+$/.test(k) ? t(k) : k);
  return (
    <section className="uni-resume" aria-label={t("uni.pr.title")}>
      <h2>{t("uni.pr.title")}</h2>
      <p className="muted">{t("uni.pr.lede")}</p>
      {empty ? <p className="muted">{t("uni.pr.empty")}</p> : (
        <div className="uni-resume__cols">
          {c.decisions.length > 0 && <div><h3>{t("uni.pr.decisions")}</h3><ul>{c.decisions.slice(0, 4).map((m) => <li key={m.id}><a href={`#/intelligence/memory/${encodeURIComponent(m.id)}`}>{m.content.slice(0, 140)}</a></li>)}</ul></div>}
          {c.nextSteps.length > 0 && <div><h3>{t("uni.pr.next")}</h3><ul>{c.nextSteps.slice(0, 4).map((m) => <li key={m.id}><a href={`#/intelligence/memory/${encodeURIComponent(m.id)}`}>{m.content.slice(0, 140)}</a></li>)}</ul></div>}
          {(c.aiActive.length > 0 || c.aiReview.length > 0) && <div><h3>{t("uni.pr.ai")}</h3><ul>
            {c.aiActive.slice(0, 3).map((a) => <li key={a.id}><a href={`#/ai/tasks/${encodeURIComponent(a.id)}`}>{a.title}</a></li>)}
            {c.aiReview.slice(0, 3).map((a) => <li key={`r${a.id}`}><a href={`#/ai/review/${encodeURIComponent(a.id)}`}>{a.title}</a></li>)}</ul></div>}
          {c.plan.length > 0 && <div><h3>{t("uni.pr.more")}</h3><ul>{c.plan.slice(0, 4).map((p, i) => { const h = route(p.route); return <li key={i}>{h ? <a href={h}>{tk(p.key)}{p.text ? ` — ${p.text.slice(0, 100)}` : ""}</a> : <>{tk(p.key)}{p.text ? ` — ${p.text.slice(0, 100)}` : ""}</>}</li>; })}</ul></div>}
          {(c.lastFocus || c.git) && <div><h3>{t("uni.pr.focus")}</h3><ul>
            {c.lastFocus && <li><a href="#/focus">{t("uni.pl.min", { n: c.lastFocus.minutes })}</a></li>}
            {c.git && <li>{t("uni.pr.git")}: {c.git.branch ?? "—"} · {c.git.changed}</li>}</ul></div>}
        </div>
      )}
      <p><a href={`#/intelligence/continuity`}>{t("uni.pr.more")}</a></p>
    </section>
  );
}
