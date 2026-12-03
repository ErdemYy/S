// Timeline adapter (Phase 07, native): S's own AI session records (from official hook events) as a separate block,
// never merged into the demo history. Shows times and states only — no prompts, responses or tool input exist.
import { t, locale } from "../core/i18n";
import { esc } from "../core/dom";
import { aiState, reload, visual, providerName, shortId } from "./live";

export async function loadAiHistory() { if (!aiState().loaded) await reload(); }

export function aiHistoryHtml(): string {
  const head = `<h3 class="overline" id="tl-ai-h">${esc(t("ail.tl.title"))} <span class="proto-chip proto-chip--live">${esc(t("wl.live"))}</span></h3>`;
  const a = aiState();
  if (!a.loaded) return `${head}<p class="muted" role="status">…</p>`;
  if (a.error || !a.overview) return `${head}<p class="muted">${esc(t(a.error ?? "errors.ai.db"))}</p>`;
  const list = [...a.overview.sessions].sort((x, y) => (y.lastEvent ?? 0) - (x.lastEvent ?? 0)).slice(0, 20);
  if (!list.length) return `${head}<p class="muted">${esc(t("ail.tl.none"))}</p>`;
  const fmt = (ms: number | null) => (ms ? new Date(ms).toLocaleString(locale(), { dateStyle: "medium", timeStyle: "short" }) : "—");
  return `${head}<ol class="tl-wsruns__list">${list.map((s) => `<li><time class="num">${esc(fmt(s.startedAt ?? s.firstSeen))}</time>`
    + `<a href="#/ai/office/${esc(s.id)}">${esc(providerName(s.provider))} · <span class="mono">${esc(shortId(s.providerSession))}</span></a>`
    + `<span class="muted">${esc(t("ail.tl.last", { when: fmt(s.lastEvent) }))}</span>`
    + `<span class="tstate tstate--${visual(s.state)}"><i aria-hidden="true"></i>${esc(t(`ail.st.${s.state}`))}</span></li>`).join("")}</ol>`;
}
