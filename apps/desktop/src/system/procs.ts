// Pure process-list logic for the Processes view (unit-tested). READ_ONLY: there is no action here.
import type { ProcRow } from "./types.ts";

export type SortKey = "name" | "group" | "pid" | "cpu" | "privateWs" | "workingSet" | "threads";
export type Kind = "all" | "user" | "system";
export interface ProcQuery { q: string; group: string; kind: Kind; sort: SortKey; dir: 1 | -1; grouped: boolean }
export const defaultQuery = (): ProcQuery => ({ q: "", group: "", kind: "all", sort: "cpu", dir: -1, grouped: false });

/** Session 0 = Windows services / system; other sessions = the signed-in user's apps. */
export const kindOf = (p: ProcRow): Exclude<Kind, "all"> => (p.session === 0 ? "system" : "user");

/** Warming-up CPU (null) sorts after every measured value in both directions — never as 0. */
export function compare(a: ProcRow, b: ProcRow, key: SortKey, dir: 1 | -1): number {
  const x = a[key], y = b[key];
  if (x == null && y == null) return a.pid - b.pid;
  if (x == null) return 1;
  if (y == null) return -1;
  const c = typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y), "tr", { sensitivity: "base" });
  return (c || a.pid - b.pid) * dir;
}

export function filterSort(rows: readonly ProcRow[], q: ProcQuery): ProcRow[] {
  const nq = q.q.trim().toLocaleLowerCase("tr");
  const out = rows.filter((p) => (!nq || `${p.name} ${p.group} ${p.pid}`.toLocaleLowerCase("tr").includes(nq))
    && (!q.group || p.group === q.group) && (q.kind === "all" || kindOf(p) === q.kind));
  return out.sort((a, b) => compare(a, b, q.sort, q.dir));
}

export interface Group { name: string; rows: ProcRow[]; cpu: number | null; privateWs: number }
/** Groups ordered by private memory; group CPU is null only if every member is still warming up. */
export function groupRows(rows: readonly ProcRow[]): Group[] {
  const m = new Map<string, ProcRow[]>();
  for (const r of rows) m.set(r.group, [...(m.get(r.group) ?? []), r]);
  return [...m.entries()].map(([name, rs]) => {
    const known = rs.filter((r) => r.cpu != null);
    return { name, rows: rs, cpu: known.length ? known.reduce((s, r) => s + (r.cpu ?? 0), 0) : null, privateWs: rs.reduce((s, r) => s + (r.privateWs ?? 0), 0) };
  }).sort((a, b) => b.privateWs - a.privateWs || a.name.localeCompare(b.name));
}

export function totals(rows: readonly ProcRow[]) {
  const known = rows.filter((r) => r.cpu != null);
  return { n: rows.length, cpu: known.length ? known.reduce((s, r) => s + (r.cpu ?? 0), 0) : null, privateWs: rows.reduce((s, r) => s + (r.privateWs ?? 0), 0), warming: rows.length - known.length };
}

/** Stable identity of a process row (PIDs are reused; creation time disambiguates). */
export const procKey = (p: Pick<ProcRow, "pid" | "start">) => `${p.pid}@${Math.round(p.start ?? 0)}`;
