// Live Hardware Laboratory. The approved 3D scene (three/hardware.ts) is reused unchanged as a *schematic*
// representation through an imperative adapter: the scene is built once per mount; live values only update the
// HTML label text and the React datasheet — they never rebuild geometry or start a render loop.
import { memo, useEffect, useRef, useState } from "react";
import "../../core/i18n-atl";
import { t } from "../../core/i18n";
import { reduced } from "../../core/motion";
import type { RuntimeApi } from "../../three/runtime";
import type { PartId } from "../../data/world";
import { history as fetchHistory } from "../../system/telemetry";
import { pct, bytes, rate, numFmt, mhz, show } from "../../system/format";
import type { LiveState, Metric } from "../../system/types";
import type { HistoryRange, HistorySeries } from "../../ipc/bindings";
import { L, useTopics, useNow, SheetRows, Tech, Val, Spark, ratio, type Row } from "./ui";
import { HealthPanel } from "./Infra";

const PART_ORDER: PartId[] = ["cpu", "gpu", "ram", "ssd", "cooler", "psu", "board", "io"];
// session view state (kept while S runs, like the approved prototype)
const ui = { mode: "3d" as "3d" | "2d", exploded: false, labels: true, part: null as PartId | null, gpu: 0, disk: 0, range: "min15" as HistoryRange };

const partName = (id: PartId) => t(`sys.part.${id}`);

/** Short live value shown next to a part in the scene (text only; null = no value). */
function partValue(id: PartId, s: LiveState, now: number): string | null {
  const l = L();
  const txt = (m: Metric | undefined, f?: (v: number) => string) => show(m, l, now, f).text;
  switch (id) {
    case "cpu": return txt(s.cpu?.total);
    case "gpu": return txt(s.gpu?.gpus[ui.gpu]?.util);
    case "ram": return txt(s.memory?.usedPct);
    case "ssd": { const d = s.disk?.disks[ui.disk]; return d ? txt(d.active) : null; }
    case "io": { const a = s.network?.adapters.find((x) => x.connected && x.kind !== "virtual"); return a ? txt(a.rx, (v) => `↓ ${rate(v, l)}`) : null; }
    default: return null;
  }
}

const Stage = memo(function Stage({ onSelect, onFail }: { onSelect: (id: PartId | null) => void; onFail: () => void }) {
  const host = useRef<HTMLDivElement>(null);
  const rtRef = useRef<RuntimeApi | null>(null);
  useEffect(() => {
    let dead = false;
    void Promise.all([import("../../three/runtime"), import("../../three/hardware")]).then(([{ createRuntime, webglAvailable }, { buildHardware }]) => {
      if (dead || !host.current) return;
      if (!webglAvailable()) { onFail(); return; }
      const labels = Object.fromEntries(PART_ORDER.map((p) => [p, partName(p)])) as Record<PartId, string>;
      try { rtRef.current = createRuntime(host.current, buildHardware(labels), { reduced, label: t("sys.live.sceneLabel"), name: "hardware" }); }
      catch { onFail(); return; }
      const rt = rtRef.current;
      host.current.querySelector(".ws-loading")?.setAttribute("hidden", "");
      rt.setLabels(ui.labels); if (ui.exploded) rt.setExploded(true);
      rt.onSelect((id) => onSelect(id as PartId | null));
      if (ui.part) rt.select(ui.part);
      (host.current as HTMLElement & { __rt?: RuntimeApi }).__rt = rt;
    });
    // unmount → the WebGL context, geometry and listeners are released (runtime.destroy)
    return () => { dead = true; rtRef.current?.destroy(); rtRef.current = null; };
  }, [onSelect, onFail]);
  return <div ref={host} className="hwlab__gl"><div className="ws-loading" role="status">{t("ws.loading")}</div></div>;
});

const rtOf = (root: HTMLElement | null) => (root?.querySelector(".hwlab__gl") as (HTMLElement & { __rt?: RuntimeApi }) | null)?.__rt ?? null;

export function Hardware({ sel = "" }: { sel?: string }) {
  const s = useTopics("system", ["cpu", "memory", "gpu", "disk", "network", "inventory", "health"], "live");
  const now = useNow();
  const [mode, setMode] = useState(ui.mode);
  const [part, setPart] = useState<PartId | null>(ui.part);
  const [exploded, setExploded] = useState(ui.exploded);
  const [labels, setLabels] = useState(ui.labels);
  const [webgl, setWebgl] = useState(true);
  const root = useRef<HTMLDivElement>(null);
  const select = useRef((id: PartId | null) => { ui.part = id; setPart(id); }).current;
  const fail = useRef(() => { setWebgl(false); ui.mode = "2d"; setMode("2d"); }).current;

  // live values next to the parts: plain DOM text on the existing label buttons (no 3D re-render)
  useEffect(() => {
    root.current?.querySelectorAll<HTMLElement>(".s3d-label[data-obj]").forEach((el) => {
      const id = el.dataset.obj as PartId; const v = partValue(id, s, now);
      const name = partName(id);
      if (el.firstChild?.textContent !== name || el.childNodes.length !== (v ? 2 : 1)) { el.textContent = name; if (v) el.append(document.createElement("small")); }
      const sm = el.querySelector("small"); if (sm && sm.textContent !== v) sm.textContent = v;
    });
  });

  // deep link #/system/hardware/<part> (S Command "CPU", "RAM" …)
  useEffect(() => { if ((PART_ORDER as string[]).includes(sel) && sel !== ui.part) { select(sel as PartId); rtOf(root.current)?.select(sel as PartId); } }, [sel, select]);
  const pick = (id: PartId) => { const next = part === id ? null : id; select(next); rtOf(root.current)?.select(next); };
  const setM = (m: "3d" | "2d") => { ui.mode = m; setMode(m); };

  return <div className="hwlab" ref={root}>
    <div className="stage3d__view hwlab__stage" id="hw-stage" data-theme="dark">
      {mode === "3d" ? <Stage onSelect={select} onFail={fail} /> : <Hw2d s={s} now={now} part={part} pick={pick} webgl={webgl} />}
      <div className="stage3d__bar"><span className="proto-chip proto-chip--live">{t("sys.live.schematic")}</span>
        <div className="glassbar"><div className="seg" role="radiogroup" aria-label={t("ws.viewMode")}>
          <button type="button" role="radio" aria-checked={mode === "3d"} disabled={!webgl} onClick={() => setM("3d")}>3D</button>
          <button type="button" role="radio" aria-checked={mode === "2d"} onClick={() => setM("2d")}>{t("ws.view2d")}</button></div>
          {mode === "3d" ? <>
            <span className="glassbar__sep" aria-hidden="true" />
            <button type="button" className="btn btn--ghost btn--sm" aria-pressed={exploded} onClick={() => { const v = !exploded; ui.exploded = v; setExploded(v); rtOf(root.current)?.setExploded(v); }}>{t(exploded ? "sys.hw.assemble" : "sys.hw.explode")}</button>
            <button type="button" className="btn btn--ghost btn--sm" aria-pressed={labels} onClick={() => { const v = !labels; ui.labels = v; setLabels(v); rtOf(root.current)?.setLabels(v); }}>{t("sys.hw.labels")}</button>
            <span className="glassbar__sep" aria-hidden="true" />
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.zoomOut")} data-tip={t("ws.zoomOut")} onClick={() => rtOf(root.current)?.zoom(1.25)}><svg className="i" aria-hidden="true"><use href="#i-minus" /></svg></button>
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.zoomIn")} data-tip={t("ws.zoomIn")} onClick={() => rtOf(root.current)?.zoom(0.8)}><svg className="i" aria-hidden="true"><use href="#i-plus" /></svg></button>
            <button type="button" className="btn btn--ghost btn--sm btn--icon" aria-label={t("ws.reset")} data-tip={t("ws.reset")} onClick={() => rtOf(root.current)?.reset()}><svg className="i" aria-hidden="true"><use href="#i-reset" /></svg></button>
          </> : null}</div></div>
      <Sheet s={s} now={now} part={part} onFocus={mode === "3d" && part ? () => rtOf(root.current)?.focus(part) : undefined} />
      {mode === "3d" ? <p className="ctl-hint">{t("ws.controls")} · {t("ws.keys")}</p> : null}
    </div>
    <ul className="partstrip" aria-label={t("sys.hw.parts")}>{PART_ORDER.map((id) => <li key={id}><button type="button" data-part={id} aria-pressed={id === part} onClick={() => pick(id)}>{partName(id)}</button></li>)}</ul>
  </div>;
}

function Hw2d({ s, now, part, pick, webgl }: { s: LiveState; now: number; part: PartId | null; pick: (id: PartId) => void; webgl: boolean }) {
  return <div className="hw2d"><p className="plan2d__warn" hidden={webgl}>{t("ws.webglMissing")}</p><ol className="hw2d__list">{PART_ORDER.map((id) => {
    const v = partValue(id, s, now);
    return <li key={id}><button type="button" data-part={id} aria-pressed={id === part} onClick={() => pick(id)}><b>{partName(id)}</b><span className="mono">{specOf(id, s)}</span><span className="hw2d__m">{v ?? <span className="muted">—</span>}</span></button></li>;
  })}</ol></div>;
}

function specOf(id: PartId, s: LiveState): string {
  const inv = s.inventory; const l = L();
  if (!inv) return "…";
  switch (id) {
    case "cpu": return [inv.cpu.model, inv.cpu.physicalCores != null ? `${inv.cpu.physicalCores} / ${inv.cpu.logical}` : `${inv.cpu.logical}`].filter(Boolean).join(" · ");
    case "gpu": return inv.gpus.map((g) => g.name).join(" + ") || "—";
    case "ram": { const total = s.memory?.total.value; const mods = inv.memory.modules; return [total != null ? bytes(total, l, 0) : null, mods.length ? `${mods.length} × ${mods[0].kind ?? ""} ${mods[0].configuredMts ?? mods[0].speedMts ?? ""}`.trim() : null].filter(Boolean).join(" · "); }
    case "ssd": return inv.disks.map((d) => `${d.model ?? "?"}${d.sizeBytes != null ? ` · ${bytes(d.sizeBytes, l, 0)}` : ""}`).join(" + ") || "—";
    case "board": return [inv.computer.boardVendor, inv.computer.board].filter(Boolean).join(" ") || "—";
    case "io": return (s.network?.adapters.filter((a) => a.kind !== "virtual").map((a) => a.name).join(" · ")) || "—";
    default: return t("sys.st.unsupported");
  }
}

function Sheet({ s, now, part, onFocus }: { s: LiveState; now: number; part: PartId | null; onFocus?: () => void }) {
  const l = L();
  const [, force] = useState(0);
  const inv = s.inventory;
  let title = t("sys.live.overview"), spec = inv?.computer.model ?? "", rows: Row[] = [], extra: React.ReactNode = null, note: string | null = null;
  const na = (why: string): Metric => ({ value: null, unit: "count", at: 0, source: "none", status: "UNSUPPORTED", intervalMs: 0, quality: "none", reason: why });
  if (!part) {
    const g = s.gpu?.gpus[0]; const c = s.disk?.volumes.find((v) => v.kind === "fixed");
    rows = [
      { k: "cpu", label: partName("cpu"), m: s.cpu?.total, bar: s.cpu?.total.value != null ? s.cpu.total.value / 100 : null },
      { k: "ram", label: partName("ram"), m: s.memory?.used, fmt: (v) => `${bytes(v, l)} / ${s.memory?.total.value != null ? bytes(s.memory.total.value, l) : "?"}`, bar: ratio(s.memory?.used, s.memory?.total) },
      { k: "gpu", label: g?.name ?? partName("gpu"), m: g?.util, bar: g?.util.value != null ? g.util.value / 100 : null },
      { k: "disk", label: c?.root ?? partName("ssd"), m: c?.free, fmt: (v) => `${bytes(v, l)} ${t("sys.m.free").toLocaleLowerCase(l)}`, bar: c?.usedPct.value != null ? c.usedPct.value / 100 : null },
    ];
    extra = <><History /><HealthPanel s={s} compact /></>;
  } else if (part === "cpu") {
    const c = s.cpu; title = partName("cpu"); spec = specOf("cpu", s);
    rows = [
      { k: "util", label: t("sys.m.util"), m: c?.total, bar: c?.total.value != null ? c.total.value / 100 : null },
      { k: "utilTime", label: t("sys.m.utilTime"), m: c?.totalTime },
      { k: "freq", label: t("sys.m.freq"), m: c?.freqMhz },
      { k: "base", label: t("sys.m.base"), text: inv?.cpu.baseMhz != null ? mhz(inv.cpu.baseMhz, l) : <Val m={na("sys.reason.unsupported")} now={now} /> },
      { k: "cores", label: t("sys.m.cores"), text: inv ? `${inv.cpu.physicalCores ?? "?"} / ${inv.cpu.logical}` : "…" },
      { k: "temp", label: t("sys.m.temp"), m: c?.temp },
      { k: "uptime", label: t("sys.m.uptime"), m: c?.uptimeS },
      { k: "procs", label: `${t("sys.m.procs")} · ${t("sys.m.threads")}`, m: c?.processes, fmt: (v) => `${numFmt(v, l)} · ${c?.threads.value != null ? numFmt(c.threads.value, l) : "?"}` },
    ];
    extra = c && c.perCoreStatus === "AVAILABLE" ? <div className="pcores" role="img" aria-label={`${t("sys.m.perCore")}: ${c.perCore.map((v) => (v == null ? "?" : pct(v, l))).join(", ")}`}>
      <p className="overline">{t("sys.m.perCore")}</p><div className="pcores__g">{c.perCore.map((v, i) => <i key={i} style={{ ["--p" as string]: `${Math.round(v ?? 0)}%` }} className={v == null ? "is-na" : ""} title={`${i}: ${v == null ? "—" : pct(v, l)}`} />)}</div></div> : null;
    note = t("sys.x.cpuTotal");
  } else if (part === "gpu") {
    const list = s.gpu?.gpus ?? []; const g = list[Math.min(ui.gpu, Math.max(0, list.length - 1))]; title = g?.name ?? partName("gpu"); spec = inv?.gpus.find((x) => x.id === g?.id)?.vendor ?? "";
    rows = g ? [
      { k: "util", label: t("sys.m.util"), m: g.util, bar: g.util.value != null ? g.util.value / 100 : null },
      { k: "vram", label: t("sys.m.vram"), m: g.dedicatedUsed, fmt: (v) => `${bytes(v, l)} / ${g.dedicatedTotal.value != null ? bytes(g.dedicatedTotal.value, l) : "?"}`, bar: ratio(g.dedicatedUsed, g.dedicatedTotal) },
      { k: "shared", label: t("sys.m.shared"), m: g.sharedUsed, fmt: (v) => `${bytes(v, l)} / ${g.sharedTotal.value != null ? bytes(g.sharedTotal.value, l) : "?"}` },
      { k: "temp", label: t("sys.m.temp"), m: g.temp },
      { k: "power", label: t("sys.m.power"), m: g.powerW },
      { k: "clock", label: t("sys.m.clock"), m: g.clockCore },
      { k: "mclock", label: t("sys.m.memClock"), m: g.clockMem },
    ] : [];
    extra = <>{list.length > 1 ? <div className="seg seg--sm" role="radiogroup" aria-label={partName("gpu")}>{list.map((x, i) => <button key={x.id} type="button" role="radio" aria-checked={i === ui.gpu} onClick={() => { ui.gpu = i; force((n) => n + 1); }}>{x.name.replace(/\(TM\)|NVIDIA GeForce |Laptop GPU/g, "").trim()}</button>)}</div> : null}
      {g && g.engines.length ? <p className="sheet__eng"><span className="overline">{t("sys.m.engines")}</span> {g.engines.filter((e) => e.pct != null).sort((a, b) => (b.pct ?? 0) - (a.pct ?? 0)).slice(0, 4).map((e) => `${e.kind} ${pct(e.pct ?? 0, l)}`).join(" · ")}</p> : null}</>;
    note = `${t("sys.x.gpuUtil")} ${g && inv?.gpus.find((x) => x.id === g.id)?.vendorLib ? t("sys.x.nvml") : ""}`;
  } else if (part === "ram") {
    const m = s.memory; title = partName("ram"); spec = specOf("ram", s);
    rows = [
      { k: "used", label: t("sys.m.inUse"), m: m?.used, fmt: (v) => `${bytes(v, l)} / ${m?.total.value != null ? bytes(m.total.value, l) : "?"}`, bar: ratio(m?.used, m?.total) },
      { k: "avail", label: t("sys.m.avail"), m: m?.available },
      { k: "commit", label: t("sys.m.commit"), m: m?.commitUsed, fmt: (v) => `${bytes(v, l)} / ${m?.commitLimit.value != null ? bytes(m.commitLimit.value, l) : "?"}` },
      { k: "cached", label: t("sys.m.cached"), m: m?.cached },
    ];
    const mods = inv?.memory;
    extra = mods ? <><p className="overline" style={{ marginTop: 14 }}>{t("sys.m.modules")}{mods.slotsTotal ? ` · ${mods.modules.length}/${mods.slotsTotal} ${t("sys.m.slots").toLocaleLowerCase(l)}` : ""}</p>
      {mods.status === "AVAILABLE" ? <ul className="sheet__mods">{mods.modules.map((x, i) => <li key={i}><b>{bytes(x.capacityBytes ?? 0, l, 0)} {x.kind} {x.configuredMts ?? x.speedMts ?? ""}{x.configuredMts || x.speedMts ? " MT/s" : ""}</b><span className="mono muted">{[x.slot, x.manufacturer, x.part].filter(Boolean).join(" · ")}</span></li>)}</ul>
        : <Val m={na(mods.reason ?? "sys.reason.unsupported")} now={now} />}</> : null;
    note = t("sys.x.memUsed");
  } else if (part === "ssd") {
    const disks = inv?.disks ?? []; const di = disks[Math.min(ui.disk, Math.max(0, disks.length - 1))]; const live = s.disk?.disks.find((d) => d.index === di?.index);
    title = di?.model ?? partName("ssd"); spec = di ? `${di.bus} · ${di.media === "ssd" ? t("sys.m.ssd") : di.media === "hdd" ? t("sys.m.hdd") : t("sys.m.unknownMedia")}${di.sizeBytes != null ? ` · ${bytes(di.sizeBytes, l, 0)}` : ""}` : "";
    rows = [
      { k: "read", label: t("sys.m.read"), m: live?.read }, { k: "write", label: t("sys.m.write"), m: live?.write },
      { k: "active", label: t("sys.m.active"), m: live?.active, bar: live?.active.value != null ? live.active.value / 100 : null },
      { k: "lat", label: t("sys.m.latency"), m: live?.latencyMs }, { k: "temp", label: t("sys.m.temp"), m: live?.temp },
      { k: "wear", label: t("sys.m.wear"), m: live?.wearPct }, { k: "spare", label: t("sys.m.spare"), m: live?.sparePct },
      ...(live?.criticalWarning != null ? [{ k: "crit", label: t("sys.m.critical"), text: t(live.criticalWarning ? "sys.m.yes" : "sys.m.none") }] : []),
    ];
    const vols = s.disk?.volumes.filter((v) => di && v.diskIndex === di.index) ?? [];
    extra = <>{disks.length > 1 ? <div className="seg seg--sm" role="radiogroup" aria-label={partName("ssd")}>{disks.map((x, i) => <button key={x.index} type="button" role="radio" aria-checked={i === ui.disk} onClick={() => { ui.disk = i; force((n) => n + 1); }}>Disk {x.index}</button>)}</div> : null}
      {vols.length ? <><p className="overline" style={{ marginTop: 14 }}>{t("sys.m.volumes")}</p><SheetRows now={now} rows={vols.map((v) => ({ k: v.root, label: `${v.root}${v.label ? ` ${v.label}` : ""}`, m: v.free, fmt: (x) => `${bytes(x, l)} ${t("sys.m.free").toLocaleLowerCase(l)} / ${v.total.value != null ? bytes(v.total.value, l) : "?"}`, bar: v.usedPct.value != null ? v.usedPct.value / 100 : null }))} /></> : null}</>;
    note = t("sys.x.disk");
  } else if (part === "io") {
    title = partName("io"); spec = "";
    const ads = (s.network?.adapters ?? []).filter((a) => a.kind !== "virtual");
    rows = ads.flatMap((a) => [{ k: `${a.id}d`, label: `${a.name} ${t("sys.m.down").toLocaleLowerCase(l)}`, m: a.rx }, { k: `${a.id}u`, label: `${a.name} ${t("sys.m.up").toLocaleLowerCase(l)}`, m: a.tx }, { k: `${a.id}l`, label: `${a.name} · ${t("sys.m.link").toLocaleLowerCase(l)}`, m: a.linkBps }]);
    note = t("sys.n.live.note");
  } else if (part === "board") {
    title = partName("board"); spec = inv?.computer.model ?? "";
    const c = inv?.computer; const tx = (v: string | null | undefined) => v ?? <Val m={na("sys.reason.smbiosUnavailable")} now={now} />;
    rows = [{ k: "maker", label: t("sys.m.model"), text: tx(c?.manufacturer) }, { k: "board", label: t("sys.m.board"), text: tx([c?.boardVendor, c?.board].filter(Boolean).join(" ") || null) }, { k: "bios", label: t("sys.m.bios"), text: tx(c?.bios) }, { k: "os", label: t("sys.m.os"), text: tx(c?.osBuild) }];
  } else {
    title = partName(part); spec = t("sys.st.unsupported");
    rows = [{ k: "x", label: part === "cooler" ? t("sys.m.fan") : t("sys.m.psu"), m: na("sys.reason.permissionDenied") }];
    note = t("sys.x.fan");
  }
  // Phase 12: the same component in the unified Atlas (canonical ids of s-atlas; a GPU's id = inventory index + adapter id)
  const gl = s.gpu?.gpus ?? []; const gid = part === "gpu" ? gl[Math.min(ui.gpu, Math.max(0, gl.length - 1))]?.id : undefined; const gi = gid ? inv?.gpus.findIndex((x) => x.id === gid) ?? -1 : -1;
  const atlasId = part === "cpu" ? "hw:cpu" : part === "ram" ? "hw:mem" : part === "ssd" && inv?.disks.length ? `hw:disk-${inv.disks[Math.min(ui.disk, inv.disks.length - 1)].index}` : gid && gi >= 0 && /^[A-Za-z0-9._-]{1,64}$/.test(gid) ? `hw:gpu-${gi}-${gid}` : !part ? "pc" : null;
  return <aside className="sheet" aria-labelledby="sheet-h" data-part={part ?? "overview"}>
    <p className="overline">{t("sys.sheet")} · {t("sys.live.chip")}</p><h2 id="sheet-h">{title}</h2>{spec ? <p className="sheet__spec mono">{spec}</p> : null}
    <SheetRows rows={rows} now={now} />{extra}
    {note ? <p className="sheet__hint">{note}</p> : !part ? <p className="sheet__hint">{t("sys.live.hint")}</p> : null}
    <Tech rows={rows} now={now} />
    {onFocus || part === "cpu" || part === "ram" || atlasId ? <div className="sheet__acts">{onFocus ? <button type="button" className="btn btn--sm" onClick={onFocus}>{t("ws.focusObj")}</button> : null}{part === "cpu" || part === "ram" ? <a className="btn btn--sm btn--ghost" href="#/system/processes">{t("sys.v.processes")}</a> : null}{atlasId ? <a className="btn btn--sm btn--ghost" href={`#/atlas/node/${encodeURIComponent(atlasId)}`}>{t("atl.missionOpen")}</a> : null}</div> : null}
  </aside>;
}

const RANGES: HistoryRange[] = ["min15", "hour24", "day7", "day30"];
function History() {
  const [range, setRange] = useState<HistoryRange>(ui.range);
  const [data, setData] = useState<{ cpu?: HistorySeries; mem?: HistorySeries }>({});
  useEffect(() => {
    let dead = false;
    const load = () => Promise.all([fetchHistory("cpu", range), fetchHistory("mem", range)]).then(([cpu, mem]) => { if (!dead) setData({ cpu, mem }); }).catch(() => {});
    void load();
    const id = window.setInterval(load, range === "min15" ? 10_000 : 60_000);
    return () => { dead = true; window.clearInterval(id); };
  }, [range]);
  const l = L(); const f = (v: number) => pct(v, l);
  return <section className="hist" aria-label={t("sys.hist.title")}>
    <div className="hist__head"><p className="overline">{t("sys.hist.title")}</p>
      <div className="seg seg--sm" role="radiogroup" aria-label={t("sys.hist.title")}>{RANGES.map((r) => <button key={r} type="button" role="radio" aria-checked={r === range} onClick={() => { ui.range = r; setRange(r); }}>{t(`sys.hist.r.${r}`)}</button>)}</div></div>
    {(["cpu", "mem"] as const).map((k) => { const sr = data[k]; const what = k === "cpu" ? partName("cpu") : partName("ram");
      return <div key={k} className="hist__row"><span className="hist__lbl">{what}</span>{sr ? <Spark points={sr.points} res={sr.resS} label={t("sys.hist.label", { what, range: t(`sys.hist.r.${range}`) })} fmt={f} /> : <span className="muted">…</span>}</div>; })}
  </section>;
}
