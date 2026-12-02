// Layout Studio (Phase 05): a schematic of the real monitors (from Rust; work areas exclude the taskbar) with one
// box per laid-out app. Drag to move, corner handle to resize, or use the keyboard (arrows move, Shift+arrows
// resize, Alt = 1% steps). Coordinates are normalised to the monitor work area; invalid boxes are never saved —
// Rust validates them again. Nothing moves on screen here: the layout is applied only by a confirmed activation.
import { useEffect, useMemo, useRef, useState } from "react";
import { commands, type Monitor, type NRect, type Preset, type RegisteredApp, type Slot, type Topology, type Workspace, type WsApp } from "../../ipc/bindings";
import { t } from "../../core/i18n";
import { toast } from "../../components/ui";
import { errKey, reload, appKey, sameApp } from "../../workspaces/live";
import { Modal } from "./Modal";

const PRESETS: Preset[] = ["full", "split50", "split60", "split70", "threeColumns", "mainTwo", "quad", "multiMonitor"];
const MIN = 0.05, EPS = 1e-6;
const n = (v: number | null) => v ?? 0;
const valid = (r: NRect) => n(r.w) >= MIN - EPS && n(r.h) >= MIN - EPS && n(r.x) >= -EPS && n(r.y) >= -EPS && n(r.x) + n(r.w) <= 1 + EPS && n(r.y) + n(r.h) <= 1 + EPS;
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const round = (v: number) => Math.round(v * 1000) / 1000;
const pct = (v: number | null) => Math.round(n(v) * 1000) / 10;

function moveRect(r: NRect, dx: number, dy: number): NRect {
  const w = n(r.w), h = n(r.h);
  return { x: round(clamp(n(r.x) + dx, 0, 1 - w)), y: round(clamp(n(r.y) + dy, 0, 1 - h)), w, h };
}
function sizeRect(r: NRect, dw: number, dh: number): NRect {
  const x = n(r.x), y = n(r.y);
  return { x, y, w: round(clamp(n(r.w) + dw, MIN, 1 - x)), h: round(clamp(n(r.h) + dh, MIN, 1 - y)) };
}
const toRef = (m: Monitor) => ({ key: m.key, index: m.index, primary: m.primary });

export function LayoutStudio({ ws, onClose }: { ws: Workspace; onClose: () => void }) {
  const [topo, setTopo] = useState<Topology | null>(null);
  const [apps, setApps] = useState<RegisteredApp[]>([]);
  const [items, setItems] = useState<WsApp[]>(ws.spec?.apps ?? []);
  const [preset, setPreset] = useState<Preset | null>(ws.spec?.preset ?? null);
  const [sel, setSel] = useState<string | null>(null);
  const [mon, setMon] = useState(0);
  const [unplaced, setUnplaced] = useState(0);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const area = useRef<HTMLDivElement>(null);

  useEffect(() => {
    commands.workspacesGetTopology().then((tp) => { setTopo(tp); const p = tp.monitors.findIndex((m) => m.primary); setMon(p >= 0 ? p : 0); }, (e) => setErr(errKey(e)));
    commands.workspacesListApps().then(setApps, () => {});
  }, []);

  const info = (w: WsApp) => apps.find((a) => sameApp(a.app, w.app));
  const label = (w: WsApp) => info(w)?.label ?? appKey(w.app);
  const layoutable = (w: WsApp) => !info(w)?.console;
  const monOf = (s: Slot) => topo?.monitors.findIndex((m) => m.key === s.monitor.key) ?? -1;
  const update = (k: string, f: (w: WsApp) => WsApp) => setItems((xs) => xs.map((x) => (appKey(x.app) === k ? f(x) : x)));
  const setRect = (k: string, r: NRect) => update(k, (x) => (x.slot ? { ...x, slot: { ...x.slot, rect: r } } : x));

  // schematic scale: all monitors' physical bounds fit into the drawing area
  const geo = useMemo(() => {
    if (!topo || !topo.monitors.length) return null;
    const d = topo.desktop; const W = 720, H = 300;
    const s = Math.min(W / Math.max(1, d.w), H / Math.max(1, d.h));
    return { s, ox: d.x, oy: d.y, w: d.w * s, h: d.h * s };
  }, [topo]);

  const applyPreset = async () => {
    if (!topo) return;
    let slots; try { slots = await commands.workspacesPresetSlots(preset ?? "full", mon); } catch (e) { toast(t(errKey(e))); return; }
    let i = 0;
    const next = items.map((x) => {
      if (!layoutable(x)) return { ...x, slot: null };
      const sl = slots[i++]; if (!sl || !topo.monitors[sl.monitor]) return { ...x, slot: null };
      return { ...x, slot: { monitor: toRef(topo.monitors[sl.monitor]), rect: sl.rect, maximized: false } };
    });
    setItems(next); setUnplaced(Math.max(0, i - slots.length));
  };

  const addSlot = (w: WsApp) => { if (!topo) return; const m = topo.monitors[mon] ?? topo.monitors[0]; update(appKey(w.app), (x) => ({ ...x, slot: { monitor: toRef(m), rect: { x: 0.25, y: 0.2, w: 0.5, h: 0.6 }, maximized: false } })); setSel(appKey(w.app)); };
  const toPrimary = (w: WsApp) => { if (!topo) return; const m = topo.monitors.find((x) => x.primary) ?? topo.monitors[0]; update(appKey(w.app), (x) => (x.slot ? { ...x, slot: { ...x.slot, monitor: toRef(m) } } : x)); };

  const onKey = (e: React.KeyboardEvent, w: WsApp) => {
    if (!w.slot || !["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)) return;
    e.preventDefault();
    const st = e.altKey ? 0.01 : 0.05;
    const dx = e.key === "ArrowLeft" ? -st : e.key === "ArrowRight" ? st : 0, dy = e.key === "ArrowUp" ? -st : e.key === "ArrowDown" ? st : 0;
    setRect(appKey(w.app), e.shiftKey ? sizeRect(w.slot.rect, dx, dy) : moveRect(w.slot.rect, dx, dy));
  };

  const drag = (e: React.PointerEvent, w: WsApp, mode: "move" | "size") => {
    if (!w.slot || !geo || !topo) return;
    const m = topo.monitors[monOf(w.slot)]; if (!m) return;
    e.preventDefault(); e.stopPropagation(); setSel(appKey(w.app));
    const el = e.currentTarget as HTMLElement; el.setPointerCapture(e.pointerId);
    const sx = e.clientX, sy = e.clientY, r0 = w.slot.rect, k = appKey(w.app);
    const pw = m.work.w * geo.s, ph = m.work.h * geo.s;
    const snap = (v: number) => (e.altKey ? round(v) : Math.round(v * 20) / 20);
    const mv = (ev: PointerEvent) => {
      const dx = (ev.clientX - sx) / pw, dy = (ev.clientY - sy) / ph;
      const r = mode === "move" ? moveRect(r0, dx, dy) : sizeRect(r0, dx, dy);
      setRect(k, mode === "move" ? moveRect({ ...r, x: snap(n(r.x)), y: snap(n(r.y)) }, 0, 0) : sizeRect({ ...r, w: Math.max(MIN, snap(n(r.w))), h: Math.max(MIN, snap(n(r.h))) }, 0, 0));
    };
    const up = () => { el.removeEventListener("pointermove", mv); el.removeEventListener("pointerup", up); el.removeEventListener("pointercancel", up); };
    el.addEventListener("pointermove", mv); el.addEventListener("pointerup", up); el.addEventListener("pointercancel", up);
  };

  const invalid = items.some((x) => x.slot && !valid(x.slot.rect));
  const save = async () => {
    if (invalid || !ws.spec) return;
    setBusy(true);
    try {
      await commands.workspacesSave(ws.id, { name: ws.name, description: ws.description, category: ws.category, projectId: ws.project?.id ?? null, spec: { ...ws.spec, apps: items, preset } }, ws.revision);
      await reload(); toast(t("ls.saved")); onClose();
    } catch (e) { toast(t(errKey(e))); } finally { setBusy(false); }
  };

  const selW = items.find((x) => appKey(x.app) === sel) ?? null;
  const selM = selW?.slot && topo ? topo.monitors[monOf(selW.slot)] : undefined;

  return <Modal title={t("ls.title", { name: ws.name })} onClose={onClose} wide id="ls">
    <p className="dlg__b">{t("ls.lede")}</p>
    {err && <p className="wplan__warnline" role="alert">{t(err)}</p>}
    {geo && topo && <div className="lstudio" ref={area} style={{ width: geo.w, height: geo.h }} role="group" aria-label={t("ls.title", { name: ws.name })}>
      {topo.monitors.map((m, i) => <div key={m.key} className={`lstudio__mon${i === mon ? " is-sel" : ""}`} style={{ left: (m.bounds.x - geo.ox) * geo.s, top: (m.bounds.y - geo.oy) * geo.s, width: m.bounds.w * geo.s, height: m.bounds.h * geo.s }}>
        <button type="button" className="lstudio__monlabel" aria-pressed={i === mon} onClick={() => setMon(i)}>{t("ls.monitor", { n: i + 1 })}{m.primary ? ` · ${t("ls.primary")}` : ""} · {m.bounds.w}×{m.bounds.h}</button>
        <div className="lstudio__work" title={t("ls.workArea")} style={{ left: (m.work.x - m.bounds.x) * geo.s, top: (m.work.y - m.bounds.y) * geo.s, width: m.work.w * geo.s, height: m.work.h * geo.s }}>
          {items.filter((x) => x.slot && monOf(x.slot) === i).map((x) => { const r = x.slot!.rect; const k = appKey(x.app);
            return <div key={k} className={`lstudio__box${k === sel ? " is-sel" : ""}${valid(r) ? "" : " is-bad"}`} tabIndex={0} role="button" aria-pressed={k === sel}
              aria-label={`${label(x)} · ${pct(r.x)}%, ${pct(r.y)}% · ${pct(r.w)}×${pct(r.h)}%`}
              style={{ left: `${n(r.x) * 100}%`, top: `${n(r.y) * 100}%`, width: `${n(r.w) * 100}%`, height: `${n(r.h) * 100}%` }}
              onFocus={() => setSel(k)} onKeyDown={(e) => onKey(e, x)} onPointerDown={(e) => drag(e, x, "move")}>
              <span>{label(x)}{x.slot!.maximized ? " ⤢" : ""}</span>
              <i className="lstudio__handle" aria-hidden="true" onPointerDown={(e) => drag(e, x, "size")} />
            </div>; })}
        </div>
      </div>)}
    </div>}
    <p className="muted lstudio__kbd">{t("ls.kbd")}</p>
    <div className="lstudio__tools">
      <label><span>{t("ls.presets")}</span><select value={preset ?? "full"} onChange={(e) => setPreset(e.target.value as Preset)}>{PRESETS.map((p) => <option key={p} value={p}>{t(`ls.p.${p}`)}</option>)}</select></label>
      <button type="button" className="btn btn--sm" onClick={() => void applyPreset()} disabled={!topo}>{t("ls.apply")}</button>
      <button type="button" className="btn btn--sm btn--ghost" onClick={() => { setItems(ws.spec?.apps ?? []); setPreset(ws.spec?.preset ?? null); setUnplaced(0); }}>{t("ls.revert")}</button>
      <button type="button" className="btn btn--sm btn--ghost" onClick={() => { setItems((xs) => xs.map((x) => ({ ...x, slot: null }))); setPreset(null); }}>{t("ls.reset")}</button>
    </div>
    {unplaced > 0 && <p className="wplan__warnline">{t("ls.unplaced", { n: unplaced })}</p>}
    {invalid && <p className="wplan__warnline" role="alert">{t("ls.invalid")}</p>}
    <ul className="lstudio__list">{items.map((x) => { const k = appKey(x.app); const r = x.slot?.rect; const missing = x.slot && monOf(x.slot) < 0;
      return <li key={k} className={k === sel ? "is-sel" : ""}><b>{label(x)}</b>
        {!layoutable(x) ? <span className="muted">{t("ls.consoleNote")}</span>
          : !x.slot ? <><span className="muted">{t("ls.noLayout")}</span><button type="button" className="btn btn--sm btn--ghost" onClick={() => addSlot(x)} disabled={!topo}>{t("ls.add")}</button></>
          : <>{missing ? <span className="wplan__warn">{t("ls.missingMon")}</span> : <span className="muted num">{pct(r!.x)}%, {pct(r!.y)}% · {pct(r!.w)}×{pct(r!.h)}%</span>}
            {missing && <button type="button" className="btn btn--sm btn--ghost" onClick={() => toPrimary(x)}>{t("ls.toPrimary")}</button>}
            <label className="pcheck"><input type="checkbox" checked={x.slot.maximized} onChange={(e) => update(k, (y) => (y.slot ? { ...y, slot: { ...y.slot, maximized: e.target.checked } } : y))} />{t("ls.max")}</label>
            <button type="button" className="btn btn--sm btn--ghost" onClick={() => update(k, (y) => ({ ...y, slot: null }))}>{t("ls.clear")}</button></>}
      </li>; })}</ul>
    {selW?.slot && selM && <p className="muted num">{t("ls.px", { w: Math.round(n(selW.slot.rect.w) * selM.work.w), h: Math.round(n(selW.slot.rect.h) * selM.work.h), lw: Math.round((n(selW.slot.rect.w) * selM.work.w * 96) / selM.dpi), lh: Math.round((n(selW.slot.rect.h) * selM.work.h * 96) / selM.dpi), dpi: selM.dpi })}</p>}
    <div className="dlg__acts"><button type="button" className="btn" onClick={onClose}>{t("we.cancel")}</button><button type="button" className="btn btn--primary" disabled={busy || invalid || !ws.spec} onClick={() => void save()}>{t("ls.save")}</button></div>
  </Modal>;
}
