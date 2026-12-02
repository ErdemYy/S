// Project Details → storage summary (Phase 06). Reads S's latest scan covering this project; never starts a scan
// by itself. "Analyse" registers the project as a storage root and opens Storage, where the scope is shown first.
import { useEffect, useState } from "react";
import "../../core/i18n-storage";
import { commands, type ProjectStorage_Serialize } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { router } from "../../core/router";
import { toast } from "../../components/ui";
import { bytes, ago, errKey, selectRoot, reload } from "../../storage/live";

export function ProjectStorage({ id }: { id: string }) {
  const [row, setRow] = useState<ProjectStorage_Serialize | null | undefined>(undefined);
  useEffect(() => { let live = true; commands.storageListProjects().then((r) => live && setRow(r.find((x) => x.project.id === id) ?? null)).catch(() => live && setRow(null)); return () => { live = false; }; }, [id]);
  if (row === undefined) return null;
  const analyse = async () => { try { const r = await commands.storageAddProject(id); await reload(); selectRoot(r.id); router.go("#/storage/map"); } catch (e) { toast(t(errKey(e))); } };
  const a = row ? ago(row.measuredAt) : null;
  const tot = row ? row.total.allocated ?? row.total.logical : null;
  const reb = row ? row.byCategory.filter((c) => ["dependency", "generatedBuild", "cache", "temporary"].includes(c.category)).reduce((s, c) => s + (c.allocated ?? c.logical ?? 0), 0) : 0;
  return <section className="pws" aria-labelledby="pst-h">
    <h3 className="overline" id="pst-h">{t("sl.pd.title")}</h3>
    {!row ? <p className="muted">{t("sl.pd.none")}</p> : <>
      <p><b>{bytes(tot)}</b> · {t("st.rebuildable", { size: bytes(reb) })}{a ? ` · ${t(`sl.ago.${a.unit}`, { n: a.n })}` : ""}{row.delta != null ? ` · ${row.delta >= 0 ? "+" : "−"}${bytes(Math.abs(row.delta))}` : ""}</p>
      {row.artifacts.length > 0 && <ul className="pws__list">{row.artifacts.slice(0, 5).map((x) => <li key={x.name}><span>{x.artifact ? t(`sl.art.${x.artifact}`) : x.name}</span><span className="num">{bytes(x.allocated ?? x.logical)}</span></li>)}</ul>}
    </>}
    <button type="button" className="btn btn--sm btn--ghost" onClick={() => void analyse()}>{row ? t("sl.pd.open") : t("sl.pd.analyse")}</button>
  </section>;
}
