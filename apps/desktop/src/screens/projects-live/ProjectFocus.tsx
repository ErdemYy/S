// Project Details → Focus (Phase 10). Observed Focus work time for this project over the last 7 local days (interval
// union computed natively) + a start button that ties the block to the project. No score, no estimate.
import { useEffect, useState } from "react";
import "../../core/i18n-fs";
import { commands } from "../../ipc/bindings";
import { t, lang } from "../../core/i18n";
import * as focus from "../../core/focus";

const addDays = (ts: number, n: number) => { const d = new Date(ts); d.setDate(d.getDate() + n); return d.setHours(0, 0, 0, 0); };
const key = (ts: number) => { const d = new Date(ts); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; };

export function ProjectFocus({ id }: { id: string }) {
  const [ms, setMs] = useState<number | null>(null); const [n, setN] = useState(0); const [st, setSt] = useState(focus.focusState().status);
  useEffect(() => {
    let dead = false; let last = "";
    const load = () => {
      const d1 = addDays(Date.now(), 1); const buckets = Array.from({ length: 7 }, (_, i) => { const a = addDays(d1, i - 7); return { from: a, to: addDays(a, 1), day: key(a) }; });
      commands.activityGetSummary({ buckets, projectId: id }).then((r) => { if (dead) return; setMs(r.reduce((s, b) => s + (b.focusMs ?? 0), 0)); setN(r.reduce((s, b) => s + b.sessionsCompleted, 0)); }).catch(() => { if (!dead) setMs(null); });
    };
    load();
    const off = focus.onFocus(() => { const s = focus.focusState(); const k = `${s.status}|${s.sessionId ?? ""}`; setSt(s.status); if (k !== last) { last = k; load(); } });
    return () => { dead = true; off(); };
  }, [id]);
  const m = Math.round((ms ?? 0) / 60_000);
  const busy = st === "running" || st === "paused";
  return <section className="pws" aria-labelledby="pfo-h">
    <h3 className="overline" id="pfo-h">{t("fs.pd.title")}</h3>
    <p className="muted">{ms == null ? t("fs.unavailable") : t("fs.pd.week", { m: m.toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB"), n })}</p>
    <p><button type="button" className="btn btn--sm" disabled={busy} onClick={() => { focus.start({ project: id }); location.hash = "#/focus"; }}>{t("fs.pd.start")}</button>{" "}
      <a className="btn btn--sm btn--ghost" href="#/timeline/week">{t("fs.toTimeline")}</a></p>
  </section>;
}
