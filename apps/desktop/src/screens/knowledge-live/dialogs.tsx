// Dialogs shared by the Knowledge screen and Project Details: a plain confirmation and the content-grant preview
// (metadata only) that must be confirmed before S may read a location (single-use token, 5 minutes).
import { useState } from "react";
import { commands, type SourcePlan_Serialize as Plan } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { reload, startIndex, errKey, fmtNum } from "../../knowledge/live";
import { Modal } from "../workspaces-live/Modal";
import { kindLabel } from "./shared";

export function Confirm({ title, body, action, onOk, onClose }: { title: string; body: string; action: string; onOk: () => Promise<void>; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  return <Modal title={title} onClose={onClose} id="klc"><p>{body}</p>
    <div className="dlg__acts"><button type="button" className="btn btn--ghost" onClick={onClose}>{t("kl.cancel")}</button>
      <button type="button" className="btn btn--primary" disabled={busy} onClick={async () => { setBusy(true); try { await onOk(); onClose(); } catch (e) { toast(t(errKey(e))); setBusy(false); } }}>{action}</button></div></Modal>;
}

/** Preview of a content grant (metadata only) → explicit confirmation → single-use token. */
export function PlanDialog({ plan, onClose }: { plan: Plan; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  const [thenIndex, setThenIndex] = useState(true);
  const close = () => { void commands.knowledgeDiscardPlan(plan.token).catch(() => {}); onClose(); };
  async function grant() {
    setBusy(true);
    try {
      const src = await commands.knowledgeAddSource(plan.token);
      await reload();
      if (thenIndex) await startIndex(src.id).catch((e) => toast(t(errKey(e))));
      toast(t("kl.plan.added", { name: src.label })); onClose();
    } catch (e) { toast(t(errKey(e))); setBusy(false); }
  }
  const skipped: [string, number][] = ([["kl.plan.sensitive", plan.sensitive], ["kl.plan.metadata", plan.metadataOnly], ["kl.plan.cloud", plan.cloudOnly], ["kl.plan.large", plan.tooLarge], ["kl.plan.links", plan.linksSkipped], ["kl.plan.excluded", plan.excludedDirs]] as [string, number][]).filter(([, n]) => n > 0);
  return <Modal title={t("kl.plan.title")} onClose={close} wide id="klp">
    <p className="kl-plan-what"><b>{plan.label}</b> <span className="muted">· {t(`kl.scope.${plan.scope}`)}{plan.projectName ? ` · ${plan.projectName}` : ""}</span></p>
    <p className="muted kl-loc">{plan.location}</p>
    {plan.already && <p className="kl-warn" role="alert">{t("kl.plan.already")}</p>}
    {plan.broad && <p className="kl-warn" role="alert">{t("kl.plan.broad")}</p>}
    <p>{t("kl.plan.reads", { n: fmtNum(plan.documents) })}{plan.limited ? ` ${t("kl.plan.limited")}` : ""}</p>
    {plan.byKind.length > 0 && <ul className="kl-kinds">{plan.byKind.map((k) => <li key={k.kind ?? "x"}>{k.kind ? kindLabel(k.kind) : "—"}: <b>{fmtNum(k.count)}</b></li>)}</ul>}
    {plan.included.length > 0 && <p className="muted">{t("kl.plan.included", { list: plan.included.join(", ") })}</p>}
    {skipped.length > 0 && <><p className="overline">{t("kl.plan.skipped")}</p><ul className="kl-kinds">{skipped.map(([k, n]) => <li key={k}>{t(k)}: <b>{fmtNum(n)}</b></li>)}</ul></>}
    <ul className="kl-points"><li>{t("kl.plan.p1")}</li><li>{t("kl.plan.p2")}</li><li>{t("kl.plan.p3")}</li></ul>
    <label className="kl-check"><input type="checkbox" checked={thenIndex} onChange={(e) => setThenIndex(e.target.checked)} /> {t("kl.plan.thenIndex")}</label>
    <div className="dlg__acts"><button type="button" className="btn btn--ghost" onClick={close}>{t("kl.cancel")}</button>
      <button type="button" className="btn btn--primary" disabled={busy || plan.already} onClick={() => void grant()}>{t("kl.plan.grant")}</button></div>
  </Modal>;
}
