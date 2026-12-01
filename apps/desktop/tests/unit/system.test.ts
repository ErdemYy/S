// Frontend unit tests for the Phase 03 system data layer (node --test; Node strips TS types natively).
// Pure modules only — React/DOM behaviour is covered by the native QA (tests/qa-system.mjs) in the real app.
import { test } from "node:test";
import assert from "node:assert/strict";
import { show, effectiveStatus, bytes, rate, bits, pct, ratio, byUnit } from "../../src/system/format.ts";
import { filterSort, groupRows, totals, defaultQuery, compare, procKey } from "../../src/system/procs.ts";
import { mergeFrame, emptyState } from "../../src/system/merge.ts";
import type { Metric, ProcRow, Frame } from "../../src/system/types.ts";

const M = (p: Partial<Metric>): Metric => ({ value: null, unit: "percent", at: 0, source: "pdh", status: "AVAILABLE", intervalMs: 1000, quality: "measured", reason: null, ...p });

test("missing values are never rendered as numbers", () => {
  for (const status of ["WARMING_UP", "UNSUPPORTED", "PERMISSION_DENIED", "UNAVAILABLE", "ERROR"] as const) {
    const s = show(M({ status, value: null, reason: "x" }), "tr", 1000);
    assert.equal(s.text, null); assert.equal(s.status, status);
  }
  assert.equal(show(undefined, "en", 0).status, "LOADING");
});

test("a real zero stays a real zero", () => {
  const s = show(M({ value: 0, at: 1000 }), "en", 1500);
  assert.equal(s.text, "0%"); assert.equal(s.status, "AVAILABLE");
  assert.equal(show(M({ value: 0, unit: "bytesPerSec", at: 1000 }), "tr", 1500).text, "0 B/s");
});

test("frontend marks old values stale but keeps them", () => {
  const m = M({ value: 42, at: 1000, intervalMs: 1000 });
  assert.equal(effectiveStatus(m, 2000), "AVAILABLE");
  assert.equal(effectiveStatus(m, 1000 + 3000 + 2001), "STALE");
  const s = show(m, "tr", 10_000);
  assert.equal(s.text, "%42"); assert.equal(s.status, "STALE");
});

test("units format consistently in tr and en", () => {
  assert.equal(bytes(1536, "en"), "1.5 KB");
  assert.equal(bytes(16 * 1024 ** 3, "tr"), "16,0 GB");
  assert.equal(rate(2048, "en"), "2.0 KB/s");
  assert.equal(bits(866_700_000, "tr"), "866,7 Mb/s");
  assert.equal(bits(1_000_000_000, "en"), "1 Gb/s");
  assert.equal(pct(8.72, "tr", 1), "%8,7");
  assert.equal(byUnit(2120, "mhz", "en"), "2.12 GHz");
  assert.equal(byUnit(48, "celsius", "tr"), "48 °C");
  assert.equal(ratio(M({ value: 5 }), M({ value: 10 })), 0.5);
  assert.equal(ratio(M({ value: 5 }), M({ value: null, status: "UNSUPPORTED" })), null, "no meter without a total");
});

const P = (pid: number, name: string, cpu: number | null, mem: number, session = 1, group = name): ProcRow =>
  ({ pid, ppid: 0, start: 1e12 + pid, name, group, cpu, workingSet: mem, privateWs: mem, privateBytes: mem, threads: 1, handles: 1, session, suspended: false });
const rows = [P(4, "System", 0.5, 10, 0), P(100, "code.exe", 3, 500, 1, "Visual Studio Code"), P(101, "code.exe", null, 200, 1, "Visual Studio Code"), P(200, "node.exe", 12, 300)];

test("process filter, kind and search", () => {
  assert.deepEqual(filterSort(rows, { ...defaultQuery(), q: "visual" }).map((r) => r.pid), [100, 101]);
  assert.deepEqual(filterSort(rows, { ...defaultQuery(), kind: "system" }).map((r) => r.pid), [4]);
  assert.deepEqual(filterSort(rows, { ...defaultQuery(), q: "200" }).map((r) => r.pid), [200]);
});

test("warming-up CPU sorts last in both directions, never as 0", () => {
  const desc = filterSort(rows, { ...defaultQuery(), sort: "cpu", dir: -1 }).map((r) => r.pid);
  const asc = filterSort(rows, { ...defaultQuery(), sort: "cpu", dir: 1 }).map((r) => r.pid);
  assert.deepEqual(desc, [200, 100, 4, 101]);
  assert.deepEqual(asc, [4, 100, 200, 101]);
  assert.ok(compare(rows[2], rows[0], "cpu", -1) > 0);
});

test("grouping and totals", () => {
  const g = groupRows(rows);
  assert.equal(g[0].name, "Visual Studio Code"); assert.equal(g[0].privateWs, 700); assert.equal(g[0].cpu, 3);
  const t = totals(rows);
  assert.equal(t.n, 4); assert.equal(t.warming, 1); assert.equal(t.cpu, 15.5);
  assert.equal(totals([P(1, "x", null, 1)]).cpu, null, "all warming → no total, not 0");
});

test("PID reuse yields a different identity", () => {
  assert.notEqual(procKey({ pid: 5, start: 1000 }), procKey({ pid: 5, start: 2000 }));
});

test("frame merge keeps untouched topics and clears everything when telemetry is switched off", () => {
  const s = emptyState("native");
  const cpu = { total: M({ value: 5, at: 1 }) } as unknown as Frame["cpu"];
  assert.deepEqual(mergeFrame(s, { seq: 1, at: 1, disabled: false, cpu } as Frame, 10), ["cpu"]);
  assert.deepEqual(mergeFrame(s, { seq: 2, at: 2, disabled: false, memory: {} } as unknown as Frame, 20), ["memory"]);
  assert.ok(s.cpu && s.memory);
  const ch = mergeFrame(s, { seq: 3, at: 3, disabled: true } as Frame, 30);
  assert.ok(ch.includes("cpu")); assert.equal(s.disabled, true); assert.equal(s.cpu, undefined);
  assert.deepEqual(mergeFrame(s, { seq: 4, at: 4, disabled: true } as Frame, 40), [], "repeated 'disabled' does not re-notify");
});
