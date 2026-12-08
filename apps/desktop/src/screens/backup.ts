// Phase 21 — S Backup (ADR-0030): Overview · Create · Backups · Restore · Schedule · History · Settings. Native only.
// The engine decides everything; this screen collects choices and shows state. Paths come from native dialogs and are
// only displayed. A password lives in its input field until the operation starts, is sent once and is cleared; it is
// never kept in the store or any web storage. A restore needs the previewed plan's single-use token, a confirmation
// dialog and a restart. Nothing polls: the engine's change event redraws the status.
import "../core/i18n-bkp";
import "../styles/settings.css";
import "../styles/center.css";
import "../styles/backup.css";
import {
  commands, type BackupCategory as Cat, type BackupEstimate as Est, type BackupHistoryRow_Serialize as Hist, type BackupItem_Serialize as Item,
  type BackupProtection as Prot, type BackupSettings as Settings, type BackupStatus_Serialize as Status,
} from "../ipc/bindings";
import { t, hasKey, lang } from "../core/i18n";
import { esc } from "../core/dom";
import { toast } from "../components/ui";
import { confirmDialog } from "../components/intel";
import { isNative } from "../platform/native";
import { onBackup, refreshBackup } from "../core/backup";
import { router, type Route } from "../core/router";

const VIEWS = ["overview", "create", "library", "restore", "schedule", "history", "settings"] as const;
type View = (typeof VIEWS)[number];
const loc = () => (lang() === "tr" ? "tr-TR" : "en-GB");
const when = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(loc(), { day: "2-digit", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" }) : t("bkp.never"));
const clock = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleTimeString(loc(), { hour: "2-digit", minute: "2-digit" }) : "—");
const size = (b: number | null | undefined) => {
  if (b == null) return t("bkp.unknown");
  const u = ["B", "KB", "MB", "GB"]; let i = 0; let n = b;
  while (n >= 1024 && i < 3) { n /= 1024; i++; }
  return `${n.toLocaleString(loc(), { maximumFractionDigits: i ? 1 : 0 })} ${u[i]}`;
};
/** Only S's own error keys become text. */
const err = (e: unknown) => { const k = typeof e === "string" ? e : (e as { messageKey?: string } | null)?.messageKey; return t(typeof k === "string" && /^(bkp\.err|errors)\.[A-Za-z_.]+$/.test(k) && hasKey(k) ? k : "bkp.err.generic"); };

export function mountBackup(view: HTMLElement, route: Route) {
  const parse = (r: Route): View => ((VIEWS as readonly string[]).includes(r.params.view) ? (r.params.view as View) : "overview");
  let cur = parse(route); let dead = false;
  let st: Status | null = null; let est: Est[] = []; let items: Item[] = []; let hist: Hist[] = []; let failed = ""; let ready = false;
  // create form
  let cats = new Set<Cat>(); let prot: Prot = "account"; let ack = false; let touched = false;
  let picks: Record<"chats" | "notes", { on: boolean; list: { id: string; title: string }[]; sel: Set<string> }> = { chats: { on: false, list: [], sel: new Set() }, notes: { on: false, list: [], sel: new Set() } };
  let done: { path: string } | null = null; let cancelling = false; let lastOp = ""; let mine = false; // an operation started here whose result has not been shown
  // restore / schedule drafts
  let reCats = new Set<Cat>(); let planTok = ""; let draft: Settings | null = null;

  view.innerHTML = `<section class="uni bkp" aria-busy="true"><header class="in-head"><p class="overline">${esc(t("bkp.kicker"))}</p><h1>${esc(t("nav.backup"))}</h1><p class="in-head__sub">${esc(t("bkp.sub"))}</p></header>
    <nav class="in-tabs uni-tabs" aria-label="${esc(t("nav.backup"))}"></nav><div class="bkp-op" role="status" aria-live="polite"></div><div class="uni-body" tabindex="-1"></div></section>`;
  const root = view.querySelector<HTMLElement>(".bkp")!; const body = view.querySelector<HTMLElement>(".uni-body")!; const opEl = view.querySelector<HTMLElement>(".bkp-op")!;
  if (!isNative) { body.innerHTML = `<p class="uni-empty">${esc(t("bkp.desktopOnly"))}</p>`; root.setAttribute("aria-busy", "false"); return { destroy() {} }; }

  const catName = (c: Cat) => esc(t(`bkp.cat.${c}`));
  const row = (title: string, desc: string, ctl: string) => `<div class="set-group__row"><div class="se-txt"><b>${esc(title)}</b>${desc ? `<span>${esc(desc)}</span>` : ""}</div><div class="se-ctl">${ctl}</div></div>`;
  const group = (title: string, inner: string) => `<section class="set-group"><h2 class="bkp-h">${esc(title)}</h2>${inner}</section>`;
  const warn = (text: string) => `<p class="bkp-warn"><svg class="i" aria-hidden="true"><use href="#i-warning"/></svg><span>${esc(text)}</span></p>`;

  async function load() {
    failed = "";
    try {
      if (cur === "create" || cur === "schedule") est = await commands.backupEstimate();
      if (cur === "library" || cur === "restore" || cur === "overview") items = await commands.backupList();
      if (cur === "history") hist = await commands.backupGetHistory();
      if (cur === "create" && !touched) { cats = new Set(est.map((e) => e.category)); touched = true; }
    } catch (e) { failed = err(e); }
    ready = true;
    if (!dead) draw();
  }

  function drawOp() {
    const o = st?.op;
    if (!o) { opEl.innerHTML = ""; lastOp = ""; return; }
    const pct = o.total && o.done != null ? Math.min(100, Math.round((o.done / o.total) * 100)) : null;
    // keep the same elements while the phase stays: a focused Cancel button and the screen reader are not disturbed
    const key = `${o.kind}|${o.phase}|${cancelling}|${pct == null}`;
    if (key !== lastOp) {
      lastOp = key;
      opEl.innerHTML = `<div class="bkp-prog"><div><b>${esc(t(`bkp.op.${o.kind}`))}</b> <span class="uni-meta">${esc(t(`bkp.ph.${o.phase}`))}${o.estimate ? ` · ${esc(t("bkp.cr.size", { s: size(o.estimate) }))}` : ""}</span></div>
        <progress max="100" ${pct == null ? "" : `value="${pct}"`} aria-label="${esc(t(`bkp.ph.${o.phase}`))}"></progress>
        <button type="button" class="btn btn--sm" data-a="cancel" ${cancelling ? "disabled" : ""}>${esc(t(cancelling ? "bkp.cancelling" : "bkp.cancel"))}</button></div>`;
    } else if (pct != null) opEl.querySelector("progress")?.setAttribute("value", String(pct));
  }

  function draw() {
    root.setAttribute("aria-busy", ready && st ? "false" : "true");
    view.querySelector(".uni-tabs")!.innerHTML = VIEWS.map((v) => `<a href="#/backup/${v}" class="in-tab" ${v === cur ? 'aria-current="page"' : ""}>${esc(t(`bkp.v.${v}`))}</a>`).join("");
    drawOp();
    if (failed) { body.innerHTML = `<div class="uni-off" role="alert"><p>${esc(failed)}</p><button type="button" class="btn btn--sm" data-a="reload">${esc(t("bkp.retry"))}</button></div>`; return; }
    if (!ready || !st) { body.innerHTML = `<p class="uni-empty">${esc(t("bkp.loading"))}</p>`; return; }
    const keep = document.activeElement instanceof HTMLElement && body.contains(document.activeElement) ? document.activeElement.dataset.f ?? "" : "";
    body.innerHTML = { overview, create, library, restore, schedule, history, settings }[cur](st);
    if (keep) body.querySelector<HTMLElement>(`[data-f="${CSS.escape(keep)}"]`)?.focus({ preventScroll: true });
  }

  const histLine = (h: Hist) => `${esc(t(`bkp.op.${h.kind}`))}${h.backupKind && h.kind !== "schedule" ? ` <span class="uni-meta">(${esc(t(`bkp.k.${h.backupKind}`))})</span>` : ""} — ${esc(t(`bkp.st.${h.state}`))}${h.count > 1 ? ` · ${esc(t("bkp.hi.count", { n: h.count }))}` : ""}${h.reason ? `<br><span class="uni-meta">${esc(err(h.reason))}</span>` : ""}`;

  function pending(s: Status) {
    const p = s.pending; if (!p) return "";
    const rec = p.state === "recoveryRequired";
    return `<div class="bkp-pending" role="alert"><h2>${esc(t(rec ? "bkp.re.recT" : "bkp.re.armedT"))}</h2><p>${esc(rec ? t("bkp.re.rec") : t("bkp.re.armed", { t: clock(p.expiresAt) }))}</p>
      <p class="uni-meta">${p.categories.map(catName).join(" · ")}</p>
      <div class="bkp-acts"><button type="button" class="btn btn--primary" data-f="restart" data-a="${rec ? "retry" : "restart"}">${esc(t(rec ? "bkp.re.recRetry" : "bkp.re.restart"))}</button><button type="button" class="btn" data-a="discard">${esc(t(rec ? "bkp.re.recDrop" : "bkp.re.discard"))}</button></div></div>`;
  }

  // ── Overview ──
  function overview(s: Status) {
    const fact = (k: string, v: string) => `<div><dt>${esc(t(k))}</dt><dd>${v}</dd></div>`;
    return `${pending(s)}${s.stateReset ? warn(t("bkp.ov.reset")) : ""}${s.missed ? warn(t("bkp.ov.missed", { n: s.missed, t: when(s.lastMissed) })) : ""}
      <dl class="bkp-facts">${fact("bkp.ov.last", esc(when(s.lastBackupAt)))}${fact("bkp.ov.count", String(items.length))}${fact("bkp.ov.next", esc(s.settings.schedule.enabled ? when(s.nextDue) : t("bkp.ov.off")))}${fact("bkp.ov.target", esc(s.target ?? t("bkp.ov.noTarget")))}</dl>
      ${items.length ? "" : `<p class="uni-empty">${esc(t("bkp.ov.empty"))}</p>`}
      ${s.last ? `<p class="bkp-last"><b>${esc(t("bkp.ov.lastOp"))}</b> · ${esc(when(s.last.at))}<br>${histLine(s.last)}</p>` : ""}
      <a class="btn btn--primary" href="#/backup/create">${esc(t("bkp.ov.create"))}</a>
      <div class="bkp-two"><section><h2 class="bkp-h">${esc(t("bkp.ov.in"))}</h2><p>${esc(t("bkp.ov.inD"))}</p></section><section><h2 class="bkp-h">${esc(t("bkp.ov.out"))}</h2><p>${esc(t("bkp.ov.outD"))}</p></section></div>`;
  }

  // ── Create ──
  const chosen = () => est.filter((e) => cats.has(e.category));
  const problem = (s: Status) => (!cats.size || (["chats", "notes"] as const).some((k) => cats.has(k) && picks[k].on && !picks[k].sel.size) ? "bkp.cr.needScope" : !s.target ? "bkp.cr.needTarget" : "");
  const summary = (s: Status) => { const c = chosen(); const n = c.reduce((a, e) => a + ((e.category === "chats" || e.category === "notes") && picks[e.category].on ? picks[e.category].sel.size : e.records), 0); return t("bkp.cr.previewD", { c: c.length, n, p: t(`bkp.p.${prot}`), t: s.target ?? t("bkp.ov.noTarget") }); };
  function catList(set: Set<Cat>, name: string) {
    return `<ul class="bkp-cats" role="list">${est.map((e) => `<li><label><input type="checkbox" data-c="${name}" data-f="${name}-${e.category}" value="${e.category}" ${set.has(e.category) ? "checked" : ""}> <span>${catName(e.category)}</span>${e.sensitive ? ` <span class="tag">${esc(t("bkp.cr.personal"))}</span>` : ""}<span class="uni-meta">${esc(t("bkp.cr.records", { n: e.records }))} · ${esc(size(e.bytes))}</span></label></li>`).join("")}</ul>`;
  }
  function picker(k: "chats" | "notes") {
    if (!cats.has(k)) return "";
    const p = picks[k];
    return `<div class="bkp-pick"><label><input type="checkbox" data-pick="${k}" data-f="pick-${k}" ${p.on ? "checked" : ""}> ${esc(t(k === "chats" ? "bkp.cr.pickChats" : "bkp.cr.pickNotes"))}${p.on ? ` <span class="uni-meta">${esc(t("bkp.cr.picked", { n: p.sel.size }))}</span>` : ""}</label>
      ${p.on ? (p.list.length ? `<ul role="list">${p.list.map((x) => `<li><label><input type="checkbox" data-item="${k}" data-f="it-${k}-${esc(x.id)}" value="${esc(x.id)}" ${p.sel.has(x.id) ? "checked" : ""}> ${esc(x.title || t("bkp.cr.untitled"))}</label></li>`).join("")}</ul>` : `<p class="uni-empty">${esc(t("bkp.cr.pickNone"))}</p>`) : ""}</div>`;
  }
  function targetRow(s: Status) {
    return row(t("bkp.ov.target"), t("bkp.cr.targetD"), `<span class="bkp-path">${esc(s.target ?? t("bkp.ov.noTarget"))}</span><button type="button" class="btn btn--sm" data-a="target" data-f="target">${esc(t(s.target ? "bkp.cr.change" : "bkp.cr.choose"))}</button>`);
  }
  function create(s: Status) {
    const opt = (p: Prot, k: string) => `<label class="bkp-prot"><input type="radio" name="bkp-prot" value="${p}" data-f="prot-${p}" ${prot === p ? "checked" : ""}><span><b>${esc(t(`bkp.cr.${k}`))}</b><span>${esc(t(`bkp.cr.${k}D`))}</span></span></label>`;
    const sens = chosen().some((e) => e.sensitive); const why = problem(s);
    return `${pending(s)}${done ? `<div class="bkp-done" role="status"><p><b>${esc(t("bkp.cr.done"))}</b></p><p>${esc(t("bkp.cr.where"))}: <span class="bkp-path">${esc(done.path)}</span></p><a class="btn btn--sm" href="#/backup/library">${esc(t("bkp.v.library"))}</a></div>` : ""}
      ${group(t("bkp.cr.scope"), `<div class="bkp-acts"><button type="button" class="btn btn--sm" data-a="full">${esc(t("bkp.cr.full"))}</button><button type="button" class="btn btn--sm" data-a="config">${esc(t("bkp.cr.config"))}</button><button type="button" class="btn btn--sm btn--ghost" data-a="none">${esc(t("bkp.cr.none"))}</button></div>${catList(cats, "cat")}${picker("chats")}${picker("notes")}<p class="uni-note">${esc(t("bkp.cr.size", { s: size(chosen().reduce((a, e) => a + (e.bytes ?? 0), 0)) }))}</p>`)}
      ${group(t("bkp.cr.target"), targetRow(s))}
      ${group(t("bkp.cr.protect"), `<div role="radiogroup" aria-label="${esc(t("bkp.cr.protect"))}">${opt("account", "account")}${opt("password", "password")}${opt("none", "plain")}</div>
        ${prot === "password" ? `<div class="bkp-pw"><label>${esc(t("bkp.cr.pw1"))}<input type="password" id="bkp-pw1" data-f="pw1" autocomplete="new-password" maxlength="256"></label><label>${esc(t("bkp.cr.pw2"))}<input type="password" id="bkp-pw2" data-f="pw2" autocomplete="new-password" maxlength="256"></label></div>` : ""}
        ${prot === "none" && sens ? `<label class="bkp-ack"><input type="checkbox" data-ack data-f="ack" ${ack ? "checked" : ""}> ${esc(t("bkp.cr.ack"))}</label>` : ""}<p class="uni-note">${esc(t("bkp.cr.dbNote"))}</p>`)}
      ${group(t("bkp.cr.preview"), `<p>${esc(summary(s))}</p><p class="bkp-cr-err" role="alert">${why ? esc(t(why)) : ""}</p><button type="button" class="btn btn--primary" data-a="create" data-f="create" ${why || s.op || s.pending || (prot === "none" && sens && !ack) ? "disabled" : ""}>${esc(t("bkp.cr.go"))}</button>`)}`;
  }

  // ── Backups ──
  function library(s: Status) {
    const busy = s.op || s.pending ? "disabled" : "";
    const cards = items.map((i) => {
      const bad = i.missing || i.integrity === "damaged";
      const mig = i.kind === "preMigration";
      return `<li class="uni-ap bkp-card" data-id="${esc(i.id)}"><div class="uni-ap__head"><h3>${esc(when(i.createdAt))}</h3><span class="int-badge">${esc(t(`bkp.k.${i.kind}`))}</span></div>
        <dl class="uni-dl"><dt>${esc(t("bkp.li.size"))}</dt><dd>${esc(size(i.size))}</dd><dt>${esc(t("bkp.li.protect"))}</dt><dd>${esc(t(`bkp.p.${i.protection}`))}</dd>
          <dt>${esc(t("bkp.li.integrity"))}</dt><dd class="${bad ? "bkp-bad" : ""}">${esc(t(i.missing ? "bkp.i.missing" : `bkp.i.${i.integrity}`))}</dd><dt>${esc(t("bkp.li.compat"))}</dt><dd>${esc(t(`bkp.c.${i.compat}`))}</dd>
          <dt>${esc(t("bkp.li.cats"))}</dt><dd>${i.categories.length ? `${i.categories.length}/18${i.partial ? ` · ${esc(t("bkp.li.partial"))}` : ""}` : esc(t("bkp.li.catsUnknown"))}</dd><dt>${esc(t("bkp.li.where"))}</dt><dd class="bkp-path">${esc(i.path)}</dd></dl>
        <details data-d="${esc(i.id)}"><summary>${esc(t("bkp.li.details"))}</summary><p class="uni-meta">${i.categories.map(catName).join(" · ") || esc(t("bkp.li.catsUnknown"))}</p><p class="uni-meta">${esc(t("bkp.li.checked"))}: ${esc(when(i.checkedAt))} · ${esc(t("bkp.li.app"))}: ${esc(i.appVersion ?? t("bkp.unknown"))}</p></details>
        <div class="bkp-acts"><button type="button" class="btn btn--sm" data-a="verify" data-f="v-${esc(i.id)}" ${busy || (i.missing ? "disabled" : "")}>${esc(t("bkp.li.verify"))}</button><button type="button" class="btn btn--sm" data-a="reveal" ${i.missing ? "disabled" : ""}>${esc(t("bkp.li.reveal"))}</button>
          <button type="button" class="btn btn--sm" data-a="prepare" data-f="p-${esc(i.id)}" ${busy || (bad || i.compat === "newer" ? "disabled" : "")}>${esc(t("bkp.li.restore"))}</button>${mig ? "" : `<button type="button" class="btn btn--sm btn--ghost" data-a="remove" ${busy}>${esc(t("bkp.li.remove"))}</button>`}</div></li>`;
    }).join("");
    return `<p class="uni-lede">${esc(t("bkp.li.lede"))}</p><div class="bkp-acts"><button type="button" class="btn btn--sm" data-a="add" data-f="add">${esc(t("bkp.li.add"))}</button></div>${cards ? `<ul class="uni-aps bkp-list">${cards}</ul>` : `<p class="uni-empty">${esc(t("bkp.li.empty"))}</p>`}`;
  }

  // ── Restore ──
  function restore(s: Status) {
    if (s.pending) return pending(s);
    const p = s.plan;
    if (!p) {
      const ok = items.filter((i) => !i.missing && i.integrity !== "damaged" && i.compat !== "newer");
      return `<p class="uni-lede">${esc(t("bkp.re.lede"))}</p>${ok.length ? `<ul class="bkp-choose" role="list" aria-label="${esc(t("bkp.re.pick"))}">${ok.map((i) => `<li data-id="${esc(i.id)}"><span><b>${esc(when(i.createdAt))}</b> <span class="uni-meta">${esc(t(`bkp.k.${i.kind}`))} · ${esc(size(i.size))} · ${esc(t(`bkp.p.${i.protection}`))}</span></span><button type="button" class="btn btn--sm" data-a="prepare" data-f="p-${esc(i.id)}" ${s.op ? "disabled" : ""}>${esc(t("bkp.li.restore"))}</button></li>`).join("")}</ul>` : `<p class="uni-empty">${esc(t("bkp.re.none"))}</p>`}
        <button type="button" class="btn btn--sm" data-a="add" data-f="add">${esc(t("bkp.li.add"))}</button>`;
    }
    if (p.token !== planTok) { planTok = p.token; reCats = new Set(p.diffs.filter((d) => d.backup > 0 || d.remove > 0).map((d) => d.category)); }
    const rows = p.diffs.map((d) => {
      const x = [d.add ? t("bkp.re.d.add", { n: d.add }) : "", d.change ? t("bkp.re.d.change", { n: d.change }) : "", d.remove ? t("bkp.re.d.remove", { n: d.remove }) : ""].filter(Boolean).join(", ");
      return `<tr><td><label><input type="checkbox" data-c="re" data-f="re-${d.category}" value="${d.category}" ${reCats.has(d.category) ? "checked" : ""}> ${catName(d.category)}</label></td><td>${esc(t(`bkp.re.s.${d.strategy}`))}</td><td class="num">${d.current}</td><td class="num">${d.backup}</td><td class="${d.remove ? "bkp-bad" : ""}">${esc(x || t("bkp.re.d.none"))}</td></tr>`;
    }).join("");
    return `<h2 class="bkp-h">${esc(t("bkp.re.from", { t: when(p.createdAt) }))}</h2>${p.liveOk ? "" : warn(t("bkp.re.bad"))}${p.partial ? warn(t("bkp.re.partial")) : ""}${p.compat === "older" ? `<p class="uni-note">${esc(t("bkp.re.older"))}</p>` : ""}
      <div class="bkp-acts"><button type="button" class="btn btn--sm" data-a="reall">${esc(t("bkp.re.all"))}</button><button type="button" class="btn btn--sm" data-a="reconfig">${esc(t("bkp.re.config"))}</button></div>
      <div class="bkp-tw"><table class="dtable"><caption class="sr-only">${esc(t("bkp.re.plan"))}</caption><thead><tr><th>${esc(t("bkp.re.col.cat"))}</th><th>${esc(t("bkp.re.col.how"))}</th><th>${esc(t("bkp.re.col.now"))}</th><th>${esc(t("bkp.re.col.bak"))}</th><th>${esc(t("bkp.re.col.diff"))}</th></tr></thead><tbody>${rows}</tbody></table></div>
      <p class="uni-note">${esc(t("bkp.re.safe"))}</p><p class="uni-note">${esc(t("bkp.re.expires", { t: clock(p.expiresAt) }))}</p>
      <div class="bkp-acts"><button type="button" class="btn btn--primary" data-a="confirm" data-f="confirm" ${reCats.size && !s.op ? "" : "disabled"}>${esc(t("bkp.re.go"))}</button><button type="button" class="btn" data-a="discard" ${s.op ? "disabled" : ""}>${esc(t("bkp.re.discard"))}</button></div>`;
  }

  // ── Schedule / Settings (one settings document) ──
  const two = (n: number) => String(n).padStart(2, "0");
  function schedule(s: Status) {
    draft ??= structuredClone(s.settings); const c = draft.schedule;
    const sel = (id: string, label: string, opts: [string, string][], v: string) => `<label class="field se-sel"><select data-s="${id}" data-f="s-${id}" aria-label="${esc(label)}">${opts.map(([a, b]) => `<option value="${a}" ${a === v ? "selected" : ""}>${esc(b)}</option>`).join("")}</select></label>`;
    return `<p class="uni-lede">${esc(t("bkp.sc.lede"))}</p>${s.missed ? warn(t("bkp.ov.missed", { n: s.missed, t: when(s.lastMissed) })) : ""}
      <section class="set-group">${row(t("bkp.sc.on"), s.target ? t("bkp.sc.onD") : t("bkp.sc.needTarget"), `<input class="switch" type="checkbox" data-s="enabled" data-f="s-enabled" ${c.enabled ? "checked" : ""} ${s.target || c.enabled ? "" : "disabled"} aria-label="${esc(t("bkp.sc.on"))}">`)}
      ${targetRow(s)}${row(t("bkp.sc.every"), "", sel("every", t("bkp.sc.every"), [["daily", t("bkp.sc.daily")], ["weekly", t("bkp.sc.weekly")], ["days", t("bkp.sc.days")]], c.every))}
      ${c.every === "weekly" ? row(t("bkp.sc.weekday"), "", sel("weekday", t("bkp.sc.weekday"), [1, 2, 3, 4, 5, 6, 7].map((n) => [String(n), t(`bkp.sc.wd${n}`)]), String(c.weekday))) : ""}
      ${c.every === "days" ? row(t("bkp.sc.n"), "", `<input class="bkp-num" type="number" min="2" max="30" data-s="days" data-f="s-days" value="${c.days}" aria-label="${esc(t("bkp.sc.n"))}">`) : ""}
      ${row(t("bkp.sc.time"), "", `<input class="bkp-num" type="time" data-s="time" data-f="s-time" value="${two(c.hour)}:${two(c.minute)}" aria-label="${esc(t("bkp.sc.time"))}">`)}
      ${row(t("bkp.ov.next"), "", esc(s.settings.schedule.enabled ? when(s.nextDue) : t("bkp.ov.off")))}${row(t("bkp.sc.protect"), t("bkp.sc.protectD"), esc(t("bkp.p.account")))}</section>
      ${group(t("bkp.sc.scope"), catList(new Set(draft.categories), "sc"))}<section class="set-group">${row(t("bkp.sc.upgrade"), t("bkp.sc.upgradeD"), "")}</section>
      <button type="button" class="btn btn--primary" data-a="save" data-f="save">${esc(t("bkp.sc.save"))}</button>`;
  }
  function settings(s: Status) {
    draft ??= structuredClone(s.settings);
    const sw = (k: "notify" | "timeline") => `<input class="switch" type="checkbox" data-s="${k}" data-f="s-${k}" ${draft![k] ? "checked" : ""} aria-label="${esc(t(`bkp.se.${k}`))}">`;
    return `<section class="set-group">${targetRow(s)}${row(t("bkp.se.keep"), t("bkp.se.keepD"), `<input class="bkp-num" type="number" min="1" max="60" data-s="keep" data-f="s-keep" value="${draft.keep}" aria-label="${esc(t("bkp.se.keep"))}">`)}
      ${row(t("bkp.se.notify"), t("bkp.se.notifyD"), sw("notify"))}${row(t("bkp.se.timeline"), t("bkp.se.timelineD"), sw("timeline"))}${row(t("bkp.se.privacy"), t("bkp.se.privacyD"), "")}</section>
      <button type="button" class="btn btn--primary" data-a="save" data-f="save">${esc(t("bkp.sc.save"))}</button>`;
  }
  function history() {
    return `<p class="uni-lede">${esc(t("bkp.hi.lede"))}</p>${hist.length ? `<ul class="bkp-hist" role="list">${hist.map((h) => `<li data-state="${h.state}"><time>${esc(when(h.at))}</time><span>${histLine(h)}</span></li>`).join("")}</ul>` : `<p class="uni-empty">${esc(t("bkp.hi.empty"))}</p>`}`;
  }

  // ── password dialog (value returned once, never stored) ──
  function askPassword(note: string, optional: boolean): Promise<string | null> {
    return new Promise((res) => {
      const back = document.activeElement as HTMLElement | null;
      const d = document.createElement("dialog"); d.className = "bkp-dlg";
      d.innerHTML = `<form method="dialog"><h2 id="bkp-dt">${esc(t("bkp.pw.t"))}</h2>${note ? `<p>${esc(note)}</p>` : ""}<label>${esc(t("bkp.pw.l"))}<input type="password" id="bkp-pw" autocomplete="off" maxlength="256" ${optional ? "" : "required"}></label><div class="bkp-acts"><button type="button" class="btn" data-x>${esc(t("cmd.risk.cancel"))}</button><button type="submit" class="btn btn--primary">${esc(t("bkp.pw.ok"))}</button></div></form>`;
      d.setAttribute("aria-labelledby", "bkp-dt");
      const inp = () => d.querySelector<HTMLInputElement>("input")!;
      let out: string | null = null;
      d.querySelector("form")!.addEventListener("submit", () => { out = inp().value; });
      d.querySelector("[data-x]")!.addEventListener("click", () => d.close());
      const off = router.onChange(() => d.close());
      d.addEventListener("close", () => { inp().value = ""; off(); d.remove(); if (back?.isConnected) back.focus(); res(out); });
      document.body.append(d); d.showModal(); inp().focus();
    });
  }

  const run = async (f: () => Promise<unknown>, ok?: string) => { try { await f(); if (ok) toast(t(ok)); return true; } catch (e) { toast(err(e)); return false; } finally { await refreshBackup(); } };
  const start = async (f: () => Promise<unknown>) => { done = null; cancelling = false; await run(async () => { await f(); mine = true; }); };
  const item = (el: HTMLElement) => items.find((i) => i.id === el.closest<HTMLElement>("[data-id]")?.dataset.id);

  async function act(a: string, el: HTMLElement) {
    const s = st; if (!s && a !== "reload") return;
    switch (a) {
      case "reload": await refreshBackup(); await load(); break;
      case "cancel": cancelling = true; drawOp(); await commands.backupCancel().catch(() => {}); break;
      case "full": cats = new Set(est.map((e) => e.category)); draw(); break;
      case "config": cats = new Set(est.filter((e) => e.config).map((e) => e.category)); draw(); break;
      case "none": cats = new Set(); draw(); break;
      case "target": await run(() => commands.backupPickTarget()); draw(); break;
      case "add": if (await run(() => commands.backupAddFile())) await load(); break;
      case "create": {
        const p1 = body.querySelector<HTMLInputElement>("#bkp-pw1"); const p2 = body.querySelector<HTMLInputElement>("#bkp-pw2"); const out = body.querySelector(".bkp-cr-err")!;
        if (prot === "password") {
          if ([...(p1?.value ?? "")].length < 10) { out.textContent = t("bkp.cr.pwShort"); p1?.focus(); return; }
          if (p1!.value !== p2?.value) { out.textContent = t("bkp.cr.pwDiff"); p2?.focus(); return; }
        }
        const password = prot === "password" ? p1!.value : null;
        if (p1) p1.value = ""; if (p2) p2.value = "";
        const some = (k: "chats" | "notes") => (cats.has(k) && picks[k].on ? [...picks[k].sel] : null);
        await start(() => commands.backupCreate({ categories: [...cats], chats: some("chats"), notes: some("notes")?.map(Number) ?? null, protection: prot, password, plainAck: prot === "none" && ack }));
        break;
      }
      case "verify": {
        const i = item(el); if (!i) return;
        const pw = i.protection === "password" ? await askPassword(t("bkp.pw.verify"), true) : "";
        if (pw !== null) await start(() => commands.backupVerify(i.id, pw || null));
        break;
      }
      case "reveal": { const i = item(el); if (i) await run(() => commands.backupReveal(i.id)); break; }
      case "prepare": {
        const i = item(el); if (!i) return;
        const pw = i.protection === "password" ? await askPassword("", false) : "";
        if (pw === null) return;
        if (cur !== "restore") router.go("#/backup/restore");
        await start(() => commands.backupPrepareRestore(i.id, pw || null));
        break;
      }
      case "remove": {
        const i = item(el); if (!i) return;
        try {
          const p = await commands.backupPlanRemove(i.id);
          if (await confirmDialog({ title: t("bkp.li.rmT"), body: `<p>${esc(when(i.createdAt))}</p><p>${esc(t(p.deletesFile ? "bkp.li.rmFile" : "bkp.li.rmList"))}</p>`, confirm: t("bkp.li.remove"), danger: true })) await run(() => commands.backupExecuteRemove(p.token), "bkp.li.removed");
        } catch (e) { toast(err(e)); }
        await load(); break;
      }
      case "reall": reCats = new Set(s!.plan?.diffs.map((d) => d.category)); draw(); break;
      case "reconfig": { if (!est.length) est = await commands.backupEstimate().catch(() => []); const c = new Set(est.filter((e) => e.config).map((e) => e.category)); reCats = new Set(s!.plan?.diffs.map((d) => d.category).filter((x) => c.has(x))); draw(); break; }
      case "confirm": {
        const p = s!.plan; if (!p) return;
        const sel = p.diffs.filter((d) => reCats.has(d.category)); const lost = sel.reduce((n, d) => n + d.remove + d.change, 0);
        const ok = await confirmDialog({ title: t("bkp.re.cT"), body: `<p>${esc(t(p.liveOk ? "bkp.re.cB" : "bkp.re.cBad", { n: sel.length }))}</p>${lost ? `<p><b>${esc(t("bkp.re.removes", { n: lost }))}</b></p>` : ""}`, confirm: t("bkp.re.go"), danger: true });
        if (ok) await start(() => commands.backupExecuteRestore(p.token, sel.map((d) => d.category)));
        break;
      }
      case "discard": await run(() => commands.backupDiscardRestore()); break;
      case "restart": await run(() => commands.backupExecuteRestart(false)); break;
      case "retry": await run(() => commands.backupExecuteRestart(true)); break;
      case "save": if (draft && (await run(() => commands.backupSetSettings(draft!), "bkp.saved"))) { draft = null; draw(); } break;
    }
  }
  const onClick = (e: Event) => { const el = (e.target as HTMLElement).closest<HTMLElement>("[data-a]"); if (el && !el.hasAttribute("disabled")) void act(el.dataset.a!, el); };

  async function onChange(e: Event) {
    const el = e.target as HTMLInputElement; const d = el.dataset;
    const flip = <T,>(s: Set<T>, v: T) => (el.checked ? s.add(v) : s.delete(v));
    if (d.c === "cat") flip(cats, el.value as Cat);
    else if (d.c === "re") flip(reCats, el.value as Cat);
    else if (d.c === "sc" && draft) { const s = new Set(draft.categories); flip(s, el.value as Cat); draft.categories = [...s]; return; }
    else if (el.name === "bkp-prot") { prot = el.value as Prot; ack = false; }
    else if (d.ack !== undefined) ack = el.checked;
    else if (d.pick) {
      const k = d.pick as "chats" | "notes"; const p = picks[k]; p.on = el.checked;
      if (p.on) {
        p.list = k === "chats" ? (await commands.assistantListConversations().catch(() => [])).map((c) => ({ id: c.id, title: c.title })) : (await commands.knowledgeListNotes(null, null, null).catch(() => [])).map((n) => ({ id: String(n.id), title: n.title }));
        p.sel = new Set(p.list.map((x) => x.id));
      }
    } else if (d.item) flip(picks[d.item as "chats" | "notes"].sel, el.value);
    else if (d.s && draft) {
      const c = draft.schedule;
      if (d.s === "enabled") c.enabled = el.checked;
      else if (d.s === "notify" || d.s === "timeline") draft[d.s] = el.checked;
      else if (d.s === "every") c.every = el.value as typeof c.every;
      else if (d.s === "weekday") c.weekday = Number(el.value);
      else if (d.s === "days") c.days = Math.min(30, Math.max(2, Math.round(Number(el.value)) || 2));
      else if (d.s === "keep") draft.keep = Math.min(60, Math.max(1, Math.round(Number(el.value)) || 1));
      else if (d.s === "time") { const m = /^(\d{2}):(\d{2})/.exec(el.value); if (m) { c.hour = +m[1]; c.minute = +m[2]; } }
      // only the frequency changes which fields exist
      if (d.s !== "every") return;
    } else return;
    if (!dead) draw();
  }
  root.addEventListener("click", onClick); root.addEventListener("change", (e) => void onChange(e));

  const off = onBackup((s) => {
    const was = st; st = s;
    if (dead) return;
    if (!s) { failed = t("bkp.err.database"); draw(); return; }
    // a small backup can be over before the first status arrives: `mine` still shows its result
    const ended = (was?.op || mine) && !s.op;
    if (!was) { if (ready) draw(); return; }
    if (ended) {
      const from = mine; mine = false; cancelling = false;
      void (async () => {
        const h = await commands.backupGetHistory().catch(() => [] as Hist[]); const last = h[0];
        if (from && last && last.state !== "completed" && last.state !== "planned") toast(last.reason ? err(last.reason) : t(`bkp.st.${last.state}`));
        else if (from && last?.kind === "create" && last.state === "completed") { const i = (await commands.backupList().catch(() => [])).find((x) => x.id === last.backupId); if (i) done = { path: i.path }; }
        if (!dead) await load();
      })();
      return;
    }
    // progress only: the form below stays as it is (typed passwords, open details)
    if (was.op && s.op) { drawOp(); return; }
    // a typed password survives an operation another surface started
    if (cur === "create" && body.querySelector<HTMLInputElement>("#bkp-pw1")?.value) { drawOp(); return; }
    draw();
  });
  void load();

  return {
    update(r: Route) { const v = parse(r); if (v !== cur) { cur = v; ready = false; done = null; draft = null; draw(); void load(); body.focus({ preventScroll: true }); } },
    destroy() { dead = true; off(); },
  };
}
