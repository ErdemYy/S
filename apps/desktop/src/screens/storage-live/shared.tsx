// Helpers shared by the live Storage views: the storage-state hook, the folder-view cache (one response feeds the
// treemap, sunburst and folder tree), relative times and the data-state chip.
import { useEffect, useState } from "react";
import { commands, type TreeView_Serialize } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { onStorage, storageState, ago } from "../../storage/live";

export function useLive() {
  const [, set] = useState(0);
  useEffect(() => onStorage(() => set((x) => x + 1)), []);
  return storageState();
}

/** Small cache of folder views (same response feeds treemap and sunburst). */
export const viewCache = new Map<string, TreeView_Serialize>();
export async function loadView(scan: number, node: number, depth = 3): Promise<TreeView_Serialize> {
  const k = `${scan}:${node}:${depth}`;
  const hit = viewCache.get(k); if (hit) return hit;
  const v = await commands.storageGetView(scan, node, depth);
  viewCache.set(k, v); if (viewCache.size > 24) viewCache.delete(viewCache.keys().next().value!);
  return v;
}

export function ago2(ms: number | null | undefined) { const a = ago(ms); return a ? t(`sl.ago.${a.unit}`, { n: a.n }) : "—"; }
export function StateChip({ s }: { s: string }) { return <span className={`sl-state sl-state--${s}`}>{t(`sl.state.${s}`)}</span>; }

