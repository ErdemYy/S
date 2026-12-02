// Timeline adapter (Phase 05, native): only S's own workspace activations/restores from its database — nothing
// about other apps or user activity is collected. Shown as its own block, never merged into the demo history.
import { commands, type ActivationRecord } from "../ipc/bindings";
import { t, locale } from "../core/i18n";
import { esc } from "../core/dom";
import { workspacesState, reload } from "./live";

let rows: ActivationRecord[] | null = null; let failed = false;

export async function loadWsHistory() {
  try { if (!workspacesState().loaded) await reload(); rows = await commands.workspacesListHistory(null, 20); failed = false; } catch { rows = []; failed = true; }
}

const FINAL_OK = new Set(["done", "launched"]);
export function wsHistoryHtml(): string {
  const head = `<h3 class="overline" id="tl-ws-h">${esc(t("tl.ws.title"))} <span class="proto-chip proto-chip--live">${esc(t("wl.live"))}</span></h3>`;
  if (rows === null) return `${head}<p class="muted" role="status">…</p>`;
  if (failed) return `${head}<p class="muted">${esc(t("errors.workspaces.db"))}</p>`;
  if (!rows.length) return `${head}<p class="muted">${esc(t("tl.ws.none"))}</p>`;
  const names = new Map(workspacesState().list.map((w) => [w.id, w] as const));
  return `${head}<ol class="tl-wsruns__list">${rows.map((r) => {
    const w = names.get(r.workspaceId); const ok = r.steps.filter((s) => FINAL_OK.has(s.status)).length;
    const when = r.startedAt ? new Date(r.startedAt).toLocaleString(locale(), { dateStyle: "medium", timeStyle: "short" }) : "—";
    const dur = r.startedAt && r.finishedAt ? ` · ${Math.max(0, Math.round((r.finishedAt - r.startedAt) / 100) / 10)} s` : "";
    const name = w ? `<a href="#/workspaces/${esc(w.category)}/${esc(w.id)}">${esc(w.name)}</a>` : `<span class="muted">${esc(t("tl.ws.deleted"))}</span>`;
    return `<li><time class="num">${esc(when)}</time>${name}<span class="muted">${esc(t(r.kind === "restore" ? "tl.ws.restore" : "tl.ws.activate"))}</span><span class="status" data-wstate="${esc(r.state)}">${esc(t(`wl.st.${r.state}`))}</span><span class="muted num">${esc(t("tl.ws.steps", { ok, n: r.steps.length }))}${esc(dur)}</span></li>`;
  }).join("")}</ol>`;
}
