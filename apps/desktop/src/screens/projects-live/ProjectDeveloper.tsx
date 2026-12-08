// Project Details → Developer Hub (Phase 22): what runs now, the last result, and the way in. Shared cache, no polling.
import { useEffect, useState } from "react";
import { commands } from "../../ipc/bindings";
import { hasKey, t } from "../../core/i18n";
import "../../core/i18n-dev-core";
import { toast } from "../../components/ui";
import { moduleOff } from "../../core/modules";
import { devState, onDev } from "../../core/developer";

export function ProjectDeveloper({ id }: { id: string }) {
  const [, set] = useState(0);
  useEffect(() => onDev(() => set((x) => x + 1)), []);
  const hub = !moduleOff("developer"); const term = !moduleOff("terminal");
  if (!hub && !term) return null;
  const s = devState(); const live = s?.runs.live.filter((r) => r.projectId === id) ?? []; const last = s?.runs.results.find((r) => r.projectId === id);
  const open = () => void commands.terminalOpen({ shell: "powerShell", projectId: id, distro: null, venv: null }, 100, 30).catch((e: { messageKey?: string }) => toast(t(e.messageKey && hasKey(e.messageKey) ? e.messageKey : "dev.err.generic")));
  return <section className="pws" aria-labelledby="pdv-h">
    <h3 className="overline" id="pdv-h">{t("dvc.prj.t")}</h3>
    {hub && (live.length ? <p>{live.map((r) => r.name).join(", ")} · {t("dvc.prj.live")}</p> : last ? <p>{t("dvc.prj.last")}: {last.name} · {t(`dev.rs.${last.state}`)}</p> : <p className="muted">{t("dvc.prj.none")}</p>)}
    {hub && <a className="btn btn--sm btn--ghost" href={`#/developer/overview/${encodeURIComponent(id)}`}>{t("dvc.prj.open")}</a>}
    {term && <button type="button" className="btn btn--sm btn--ghost" onClick={open}>{t("dvc.prj.term")}</button>}
  </section>;
}
