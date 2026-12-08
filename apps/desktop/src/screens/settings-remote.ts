// Settings › Remote Access (Phase 17, ADR-0027, native only). Everything here talks to S's remote engine:
// - Off by default. While off there is no listener; turning it off stops the listener before the call returns.
// - S listens on 127.0.0.1 only. A phone reaches it through the user's own private HTTPS proxy (Tailscale Serve).
//   S never runs or changes Tailscale, never opens a firewall port, never uses UPnP or a public relay.
// - Pairing: a one-time QR code (shown only here), a comparison code, and the user's approval with chosen scopes.
// - New devices get read-only scopes; power actions are never granted to a phone.
import "../core/i18n-remote";
import { listen } from "@tauri-apps/api/event";
import { commands, type RmtStatus_Serialize as Status, type RmtDevice_Serialize as Device, type RmtPairing as Pairing, type RmtScope as Scope, type RmtSettings_Deserialize as Settings, type RmtAuditRow_Serialize as Audit, type KnowledgeSource } from "../ipc/bindings";
import { t, lang } from "../core/i18n";
import { esc } from "../core/dom";
import { confirmDialog } from "../components/intel";
import { toast } from "../components/ui";

const SCOPES: Scope[] = ["systemRead", "aiRead", "projectRead", "focusRead", "notificationsRead", "media", "appLaunch", "workspace", "assistant", "aiPlan", "aiExecute", "automation", "focusControl", "windowsControl", "knowledge", "power"];
const DEFAULTS: Scope[] = ["systemRead", "aiRead", "focusRead", "notificationsRead"];
const RISK: Record<Scope, "read" | "low" | "approval" | "local"> = {
  systemRead: "read", aiRead: "read", projectRead: "read", focusRead: "read", notificationsRead: "read", knowledge: "read",
  media: "low", focusControl: "low", windowsControl: "low",
  appLaunch: "approval", workspace: "approval", assistant: "approval", aiPlan: "approval", aiExecute: "approval", automation: "approval",
  power: "local",
};
const rerr = (e: unknown) => { const k = (e as { messageKey?: string } | null)?.messageKey; return t(typeof k === "string" && /^rmt\.[a-zA-Z_.]+$/.test(k) ? k : "rmt.err.generic"); };
const when = (ms: number | null | undefined) => (ms ? new Date(ms).toLocaleString(lang() === "tr" ? "tr-TR" : "en-GB", { dateStyle: "short", timeStyle: "short" }) : "—");
const hhmm = (m: number | null | undefined) => (m == null ? "" : `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`);
const fromHhmm = (s: string) => { const m = /^(\d{2}):(\d{2})$/.exec(s); return m ? +m[1] * 60 + +m[2] : null; };

let unlisten: (() => void) | null = null;

export async function fillRemote(el: HTMLElement) {
  let st: Status; let devices: Device[] = []; let pairing: Pairing = { state: "none" }; let audit: Audit[] = []; let sources: KnowledgeSource[] = [];
  let qr: { svg: string; expiresAt: number } | null = null;
  let pick = new Set<Scope>(DEFAULTS);
  let pairTimer: number | null = null;
  try { st = await commands.remoteGetStatus(); } catch (e) { el.removeAttribute("aria-busy"); el.textContent = rerr(e); return; }

  const reload = async () => {
    try {
      [st, devices, pairing, audit] = await Promise.all([commands.remoteGetStatus(), commands.remoteListDevices(), commands.remoteGetPairing(), commands.remoteListAudit()]);
    } catch { /* keep the last view */ }
    if (!el.isConnected) { stop(); return; }
    draw();
  };
  void commands.knowledgeListSources().then((s) => { sources = s; draw(); }, () => {});
  unlisten?.();
  void listen("remote://changed", () => void reload()).then((u) => { unlisten = u; });
  const stop = () => { if (pairTimer) clearInterval(pairTimer); pairTimer = null; unlisten?.(); unlisten = null; };

  const row = (title: string, desc: string, ctl: string) => `<div class="set-group__row"><div class="se-txt"><b>${esc(title)}</b>${desc ? `<span>${esc(desc)}</span>` : ""}</div><div class="se-ctl">${ctl}</div></div>`;
  const group = (title: string, body: string, id = "") => `<section class="set-group"${id ? ` id="${id}"` : ""}><h3>${esc(title)}</h3>${body}</section>`;
  const sw = (k: string, on: boolean, label: string, dis = false) => `<input class="switch" type="checkbox" data-n="${k}" ${on ? "checked" : ""} ${dis ? "disabled" : ""} aria-label="${esc(label)}">`;
  const scopeBoxes = (name: string, set: Set<Scope>) => `<ul class="rmt-scopes" role="list">${SCOPES.map((s) => {
    const locked = s === "power";
    return `<li><label><input type="checkbox" data-scope="${name}" value="${s}" ${set.has(s) && !locked ? "checked" : ""} ${locked ? "disabled" : ""}> ${esc(t(`rmt.scope.${s}`))} <span class="tag rmt-risk-${RISK[s]}">${esc(t(`rmt.risk.${RISK[s]}`))}</span></label></li>`;
  }).join("")}</ul>`;

  function statusBlock() {
    const running = st.server === "running";
    const seen = st.privateSeenAt ? t("rmt.s.privateSeen", { t: when(st.privateSeenAt) }) : st.privateUrl ? t("rmt.s.privateUnseen") : "";
    return `<p class="se-note" role="status"><b>${esc(t(`rmt.st.${st.server}`))}</b>${st.reason ? ` — ${esc(t(st.reason))}` : ""}</p>` +
      (running ? `<p class="se-note">${esc(t("rmt.s.counts", { d: st.devices, s: st.sessions, l: st.streams, a: st.pendingApprovals }))}</p>` : "") +
      (running && st.localUrl ? row(t("rmt.s.local"), t("rmt.s.local.d"), `<code>${esc(st.localUrl)}</code>`) : "") +
      (st.privateUrl ? row(t("rmt.s.private"), seen, `<code>${esc(st.privateUrl)}</code>`) : "");
  }

  function pairBlock() {
    if (st.server !== "running") return `<p class="se-note">${esc(t("rmt.p.needOn"))}</p>`;
    if (pairing.state === "claimed") {
      return `<div class="rmt-claim" role="alert"><p>${esc(t("rmt.p.claimed", { n: pairing.name, c: pairing.client }))}</p>
        <p class="rmt-code mono" aria-label="${esc(t("rmt.p.code"))}">${esc(pairing.code.slice(0, 3))} ${esc(pairing.code.slice(3))}</p>
        <p class="se-note">${esc(t("rmt.p.compare"))}</p>
        <label class="field"><span>${esc(t("rmt.p.name"))}</span><input id="rmt-pname" maxlength="40" value="${esc(pairing.name)}"></label>
        <p class="se-note">${esc(t("rmt.p.scopes"))}</p>${scopeBoxes("pair", pick)}
        <div class="se-acts"><button type="button" class="btn btn--primary" data-act="approve" data-id="${esc(pairing.id)}">${esc(t("rmt.p.approve"))}</button>
        <button type="button" class="btn" data-act="deny" data-id="${esc(pairing.id)}">${esc(t("rmt.p.deny"))}</button></div></div>`;
    }
    if (pairing.state === "open" && qr) {
      const src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(qr.svg)}`;
      return `<div class="rmt-qr"><img src="${src}" width="240" height="240" alt="${esc(t("rmt.p.qrAlt"))}">
        <div><p>${esc(t("rmt.p.scan"))}</p><p class="se-note">${esc(t("rmt.p.qrNote"))}</p><p class="se-note" data-expires="${qr.expiresAt}"></p>
        <button type="button" class="btn btn--ghost btn--sm" data-act="cancelPair">${esc(t("rmt.p.cancel"))}</button></div></div>`;
    }
    const last = pairing.state === "approved" ? t("rmt.p.approved") : pairing.state === "denied" ? t("rmt.p.denied") : pairing.state === "expired" ? t("rmt.p.expired") : "";
    return (last ? `<p class="se-note" role="status">${esc(last)}</p>` : "") +
      `<div class="se-acts"><button type="button" class="btn btn--primary" data-act="pair" ${st.privateUrl ? "" : "disabled"}>${esc(t("rmt.p.start"))}</button></div>` +
      (st.privateUrl ? "" : `<p class="se-note">${esc(t("rmt.p.needHost"))}</p>`);
  }

  function deviceRow(d: Device) {
    const set = new Set<Scope>(d.scopes);
    return `<li class="rmt-dev" data-dev="${esc(d.id)}"><div class="se-txt"><b>${esc(d.name)}</b>
      <span>${esc(d.client)} · ${esc(t("rmt.d.seen", { t: when(d.lastSeenAt) }))} · ${esc(t("rmt.d.sessions", { n: d.sessions }))}${d.streams ? ` · ${esc(t("rmt.d.live"))}` : ""}</span>
      <span class="muted">${esc(t("rmt.d.paired", { t: when(d.createdAt) }))} · ${esc(t("rmt.d.expires", { t: when(d.credentialExpiresAt) }))}</span></div>
      <details><summary>${esc(t("rmt.d.manage"))}</summary>
        <label class="field"><span>${esc(t("rmt.p.name"))}</span><input data-rename="${esc(d.id)}" maxlength="40" value="${esc(d.name)}"></label>
        ${scopeBoxes(d.id, set)}
        <div class="se-acts"><button type="button" class="btn btn--sm" data-act="saveDev" data-id="${esc(d.id)}">${esc(t("rmt.d.save"))}</button>
        <button type="button" class="btn btn--sm" data-act="endDev" data-id="${esc(d.id)}">${esc(t("rmt.d.end"))}</button>
        <button type="button" class="btn btn--sm btn--danger" data-act="revoke" data-id="${esc(d.id)}">${esc(t("rmt.d.revoke"))}</button></div>
      </details></li>`;
  }

  function draw() {
    if (!el.isConnected) { stop(); return; }
    const s = st.settings; const n = s.notify;
    el.removeAttribute("aria-busy");
    el.innerHTML = `<p class="se-note">${esc(t("rmt.s.lede"))}</p>` +
      (st.locked ? `<p class="se-note rmt-locked" role="status"><strong>${esc(t("rmt.lock.t"))}</strong> ${esc(t("rmt.lock.d"))}</p>` : "") +
      group(t("rmt.s.title"),
        row(t("rmt.s.enable"), t("rmt.s.enable.d"), sw("enabled", s.enabled && !st.locked, t("rmt.s.enable"), st.locked)) + statusBlock() +
        row(t("rmt.s.port"), t("rmt.s.port.d"), `<input type="number" id="rmt-port" min="1024" max="65535" value="${s.port}" aria-label="${esc(t("rmt.s.port"))}">`) +
        row(t("rmt.s.host"), t("rmt.s.host.d"), `<input id="rmt-host" maxlength="253" placeholder="pc-name.tailnet.ts.net" value="${esc(s.privateHost ?? "")}" aria-label="${esc(t("rmt.s.host"))}" spellcheck="false">`) +
        `<div class="se-acts"><button type="button" class="btn btn--sm" data-act="saveConn">${esc(t("rmt.s.save"))}</button></div>`) +
      group(t("rmt.ts.title"), `<p class="se-note">${esc(t("rmt.ts.d"))}</p><pre class="rmt-cmd"><code lang="en">tailscale serve --bg --https=443 http://127.0.0.1:${s.port}</code></pre>
        <div class="se-acts"><button type="button" class="btn btn--sm" data-act="copyCmd">${esc(t("rmt.ts.copy"))}</button></div>
        <ul class="se-note">${["1", "2", "3", "4"].map((k) => `<li>${esc(t(`rmt.ts.n${k}`))}</li>`).join("")}</ul>`) +
      group(t("rmt.p.title"), pairBlock(), "rmt-pair") +
      group(t("rmt.d.title"), devices.length ? `<ul class="rmt-devs" role="list">${devices.map(deviceRow).join("")}</ul><div class="se-acts"><button type="button" class="btn btn--sm" data-act="endAll">${esc(t("rmt.d.endAll"))}</button></div>` : `<p class="muted">${esc(t("rmt.d.none"))}</p>`) +
      group(t("rmt.n.title"),
        (["ai", "approvals", "automation", "focus", "system", "devices", "island"] as const).map((k) => row(t(`rmt.n.${k}`), "", sw(`notify.${k}`, n[k], t(`rmt.n.${k}`)))).join("") +
        row(t("rmt.n.quiet"), t("rmt.n.quiet.d"), `<input type="time" id="rmt-qs" value="${hhmm(n.quietStart)}" aria-label="${esc(t("rmt.n.quietFrom"))}"> – <input type="time" id="rmt-qe" value="${hhmm(n.quietEnd)}" aria-label="${esc(t("rmt.n.quietTo"))}">`) +
        `<p class="se-note">${esc(t("rmt.n.inApp"))}</p>`) +
      group(t("rmt.k.title"), `<p class="se-note">${esc(t("rmt.k.d"))}</p>` + (sources.length ? `<ul class="rmt-scopes" role="list">${sources.map((x) => `<li><label><input type="checkbox" data-ks value="${x.id}" ${s.knowledgeSources.includes(String(x.id)) ? "checked" : ""}> ${esc(x.label)}</label></li>`).join("")}</ul>` : `<p class="muted">${esc(t("rmt.k.none"))}</p>`)) +
      group(t("rmt.a.title"),
        row(t("rmt.a.keep"), t("rmt.a.keep.d"), `<select id="rmt-audit-days" aria-label="${esc(t("rmt.a.keep"))}">${[1, 7, 30, 90].map((d) => `<option value="${d}" ${d === s.auditDays ? "selected" : ""}>${esc(t("rmt.a.days", { n: d }))}</option>`).join("")}</select>`) +
        (audit.length ? `<table class="dtable"><thead><tr><th>${esc(t("rmt.a.when"))}</th><th>${esc(t("rmt.a.device"))}</th><th>${esc(t("rmt.a.what"))}</th><th>${esc(t("rmt.a.result"))}</th></tr></thead><tbody>${audit.slice(0, 50).map((a) => `<tr><td>${esc(when(a.at))}</td><td class="mono">${esc(a.device)}</td><td><code>${esc(a.category)}</code>${a.approval ? ` <span class="muted">${esc(a.approval)}</span>` : ""}</td><td>${esc(a.result)}</td></tr>`).join("")}</tbody></table>` : `<p class="muted">${esc(t("rmt.a.none"))}</p>`) +
        `<p class="se-note">${esc(t("rmt.a.note"))}</p><div class="se-acts"><button type="button" class="btn btn--sm" data-act="clearAudit">${esc(t("rmt.a.clear"))}</button></div>`) +
      group(t("rmt.h.title"), `<ul class="se-note">${["1", "2", "3", "4", "5", "6"].map((k) => `<li>${esc(t(`rmt.h.${k}`))}</li>`).join("")}</ul>`);
    tickExpiry();
  }

  function tickExpiry() {
    const p = el.querySelector<HTMLElement>("[data-expires]"); if (!p) return;
    const left = Math.max(0, Math.round((+p.dataset.expires! - Date.now()) / 1000));
    p.textContent = t("rmt.p.expiresIn", { s: left });
  }

  function current(): Settings {
    const s = st.settings;
    const ks = [...el.querySelectorAll<HTMLInputElement>("[data-ks]")].filter((x) => x.checked).map((x) => x.value);
    return {
      enabled: s.enabled, port: s.port, privateHost: s.privateHost, auditDays: s.auditDays, knowledgeSources: ks.length || el.querySelector("[data-ks]") ? ks : s.knowledgeSources,
      notify: { ...s.notify },
    };
  }
  async function save(next: Settings) {
    try { st = await commands.remoteSetSettings(next); toast(t("rmt.s.saved")); }
    catch (e) { toast(rerr(e)); }
    await reload();
  }

  function pollPairing(on: boolean) {
    if (pairTimer) { clearInterval(pairTimer); pairTimer = null; }
    if (!on) return;
    pairTimer = window.setInterval(async () => {
      if (!el.isConnected) { stop(); return; }
      tickExpiry();
      try {
        const p = await commands.remoteGetPairing();
        if (p.state !== pairing.state) {
          pairing = p;
          if (p.state !== "open") qr = null;
          if (p.state !== "open" && p.state !== "claimed") pollPairing(false);
          draw();
        }
      } catch { /* */ }
    }, 1000);
  }

  el.onchange = async (ev) => {
    const x = ev.target as HTMLInputElement;
    if (x.dataset.n === "enabled") { const n = current(); n.enabled = x.checked; await save(n); return; }
    if (x.dataset.n?.startsWith("notify.")) { const n = current(); (n.notify as Record<string, unknown>)[x.dataset.n.slice(7)] = x.checked; await save(n); return; }
    if (x.id === "rmt-qs" || x.id === "rmt-qe") {
      const a = fromHhmm((el.querySelector("#rmt-qs") as HTMLInputElement).value); const b = fromHhmm((el.querySelector("#rmt-qe") as HTMLInputElement).value);
      if ((a == null) !== (b == null)) return; const n = current(); n.notify.quietStart = a; n.notify.quietEnd = b; await save(n); return;
    }
    if (x.id === "rmt-audit-days") { const n = current(); n.auditDays = +x.value; await save(n); return; }
    if (x.dataset.ks !== undefined) { await save(current()); return; }
    if (x.dataset.scope === "pair") { if (x.checked) pick.add(x.value as Scope); else pick.delete(x.value as Scope); }
  };
  el.onclick = async (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLButtonElement>("button[data-act]"); if (!b) return;
    const id = b.dataset.id ?? "";
    switch (b.dataset.act) {
      case "saveConn": {
        const n = current(); n.port = +(el.querySelector("#rmt-port") as HTMLInputElement).value;
        const h = (el.querySelector("#rmt-host") as HTMLInputElement).value.trim(); n.privateHost = h || null; await save(n); break;
      }
      case "copyCmd": await navigator.clipboard.writeText(`tailscale serve --bg --https=443 http://127.0.0.1:${st.settings.port}`).then(() => toast(t("rmt.ts.copied")), () => {}); break;
      case "pair": {
        try { const p = await commands.remoteStartPairing(); qr = { svg: p.qrSvg, expiresAt: p.expiresAt ?? Date.now() + 120_000 }; pairing = { state: "open", id: p.id, expiresAt: p.expiresAt }; pick = new Set(DEFAULTS); draw(); pollPairing(true); }
        catch (e) { toast(rerr(e)); }
        break;
      }
      case "cancelPair": await commands.remoteCancelPairing().catch(() => {}); qr = null; pollPairing(false); await reload(); break;
      case "approve": {
        const name = (el.querySelector("#rmt-pname") as HTMLInputElement | null)?.value.trim() || null;
        try { await commands.remoteApprovePairing(id, [...pick].filter((s) => s !== "power"), name); toast(t("rmt.p.approved")); }
        catch (e) { toast(rerr(e)); }
        pollPairing(false); await reload(); break;
      }
      case "deny": await commands.remoteDenyPairing(id).catch(() => {}); pollPairing(false); await reload(); break;
      case "saveDev": {
        const li = el.querySelector(`[data-dev="${CSS.escape(id)}"]`); if (!li) break;
        const scopes = [...li.querySelectorAll<HTMLInputElement>(`[data-scope="${CSS.escape(id)}"]`)].filter((x) => x.checked).map((x) => x.value as Scope);
        const name = (li.querySelector("[data-rename]") as HTMLInputElement).value.trim();
        try { await commands.remoteSetScopes(id, scopes); if (name) await commands.remoteRenameDevice(id, name); toast(t("rmt.d.saved")); }
        catch (e) { toast(rerr(e)); }
        await reload(); break;
      }
      case "endDev": await commands.remoteEndSessions(id).catch(() => 0); await reload(); break;
      case "endAll": await commands.remoteEndSessions(null).catch(() => 0); await reload(); break;
      case "revoke": {
        const d = devices.find((x) => x.id === id);
        if (await confirmDialog({ title: t("rmt.d.revokeT"), body: esc(t("rmt.d.revokeB", { n: d?.name ?? "" })), confirm: t("rmt.d.revoke"), danger: true })) {
          await commands.remoteRevokeDevice(id).catch(() => false); await reload();
        }
        break;
      }
      case "clearAudit": await commands.remoteClearAudit().catch(() => 0); await reload(); break;
    }
  };
  await reload();
  const ps = (pairing as Pairing).state;
  if (ps === "open" || ps === "claimed") pollPairing(true);
}
