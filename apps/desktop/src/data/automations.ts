// ═══════════════════════════════════════════════════════════════════════════
// PROTOTYPE AUTOMATION MODEL — node catalog, risk classes, validation (connections, cycles, policy),
// dry-run and simulated execution. Nothing here touches the operating system: a "run" only walks the
// graph and derives messages from the shared fixture world (world.ts / projects.ts).
// Real execution (Phase 11) will go through SafeCommand + plan_* → token → execute_* (ADR-0006).
// ═══════════════════════════════════════════════════════════════════════════
import type { L } from "./world";
import { containers, services, CPU_UTIL, RAM_USED_MB, RAM_TOTAL_MB } from "./world";
import { projects, byId } from "./projects";

export type NodeKind = "trigger" | "condition" | "action";
/** Risk classes, shown as text + glyph, never by colour alone. */
export type Risk = "read" | "low" | "confirm" | "privileged";
export type ParamType = "text" | "select" | "number" | "time";
export interface ParamSpec { key: string; label: L; type: ParamType; options?: { v: string; l: L }[]; def: string | number; min?: number; max?: number }
export interface NodeSpec { id: string; kind: NodeKind; icon: string; risk: Risk; label: L; desc: L; params: ParamSpec[] }

/** AutomationNode / AutomationConnection / AutomationDefinition / AutomationRun — typed demo contracts. */
export interface AutomationNode { id: string; spec: string; x: number; y: number; params: Record<string, string | number> }
export interface AutomationConnection { id: string; from: string; to: string }
export interface AutomationDefinition { id: string; name: string; desc: string; template?: string; nodes: AutomationNode[]; edges: AutomationConnection[]; enabled: boolean; updated: number }
export type StepStatus = "pending" | "running" | "ok" | "skipped" | "failed" | "blocked" | "stopped";
export interface RunStep { node: string; status: StepStatus; msg: L; ms: number }
export interface AutomationRun { id: string; automationId: string; name: string; mode: "dry" | "sim"; start: number; end?: number; status: "running" | "succeeded" | "failed" | "stopped" | "blocked"; steps: RunStep[] }

const l = (tr: string, en: string): L => ({ tr, en });
const projOpts = projects.map((p) => ({ v: p.id, l: l(p.name, p.name) }));
const wsOpts = [["development", "Development", "Development"], ["gamedev", "Oyun geliştirme", "Game development"], ["study", "Ders", "Study"], ["creative", "Yaratıcı", "Creative"]].map(([v, tr, en]) => ({ v, l: l(tr, en) }));
const appOpts = ["VS Code", "Microsoft Edge", "Windows Terminal", "Godot Editor", "Unity Hub", "Docker Desktop", "Obsidian", "Spotify"].map((a) => ({ v: a, l: l(a, a) }));

export const CATALOG: NodeSpec[] = [
  // triggers
  { id: "t.manual", kind: "trigger", icon: "play", risk: "read", label: l("Elle başlat", "Manual start"), desc: l("Yalnız sen başlattığında çalışır.", "Runs only when you start it."), params: [] },
  { id: "t.time", kind: "trigger", icon: "timeline", risk: "read", label: l("Belirli saat", "At a time"), desc: l("Seçilen saatte, seçilen günlerde.", "At the chosen time on the chosen days."), params: [{ key: "at", label: l("Saat", "Time"), type: "time", def: "09:00" }, { key: "days", label: l("Günler", "Days"), type: "select", def: "weekdays", options: [{ v: "weekdays", l: l("Hafta içi", "Weekdays") }, { v: "daily", l: l("Her gün", "Every day") }, { v: "weekend", l: l("Hafta sonu", "Weekend") }] }] },
  { id: "t.startup", kind: "trigger", icon: "system", risk: "read", label: l("Bilgisayar başlangıcı", "Computer start-up"), desc: l("Oturum açıldıktan sonra (S açıksa).", "After sign-in (when S is running)."), params: [{ key: "delay", label: l("Gecikme (sn)", "Delay (s)"), type: "number", def: 30, min: 0, max: 600 }] },
  { id: "t.project", kind: "trigger", icon: "repo", risk: "read", label: l("Proje açıldığında", "Project opened"), desc: l("Seçilen proje S içinde açıldığında.", "When the chosen project is opened in S."), params: [{ key: "project", label: l("Proje", "Project"), type: "select", def: "afet360", options: projOpts }] },
  { id: "t.file", kind: "trigger", icon: "file", risk: "read", label: l("Dosya değiştiğinde", "File changed"), desc: l("İzinli bir kökteki desen değiştiğinde.", "When a pattern in an allowed root changes."), params: [{ key: "glob", label: l("Desen", "Pattern"), type: "text", def: "docs/**/*.md" }, { key: "project", label: l("Proje", "Project"), type: "select", def: "s", options: projOpts }] },
  { id: "t.appClose", kind: "trigger", icon: "app", risk: "read", label: l("Uygulama kapandığında", "App closed"), desc: l("Seçilen uygulamanın son penceresi kapandığında.", "When the chosen app's last window closes."), params: [{ key: "app", label: l("Uygulama", "App"), type: "select", def: "Godot Editor", options: appOpts }] },
  { id: "t.threshold", kind: "trigger", icon: "warning", risk: "read", label: l("CPU / RAM eşiği", "CPU / RAM threshold"), desc: l("Değer süre boyunca eşiği aşarsa.", "When the value stays above the threshold."), params: [{ key: "metric", label: l("Ölçü", "Metric"), type: "select", def: "ram", options: [{ v: "cpu", l: l("CPU", "CPU") }, { v: "ram", l: l("RAM", "RAM") }] }, { key: "pct", label: l("Eşik (%)", "Threshold (%)"), type: "number", def: 85, min: 10, max: 100 }, { key: "min", label: l("Süre (dk)", "For (min)"), type: "number", def: 5, min: 1, max: 60 }] },
  { id: "t.ai", kind: "trigger", icon: "ai", risk: "read", label: l("AI görevi tamamlandığında", "AI task completed"), desc: l("Seçilen projedeki bir demo AI oturumu bittiğinde.", "When a demo AI session on the project completes."), params: [{ key: "project", label: l("Proje", "Project"), type: "select", def: "s", options: projOpts }] },
  // conditions
  { id: "c.time", kind: "condition", icon: "timeline", risk: "read", label: l("Saat aralığındaysa", "If within hours"), desc: l("Yalnız bu aralıkta devam eder.", "Continues only inside this window."), params: [{ key: "from", label: l("Başlangıç", "From"), type: "time", def: "08:00" }, { key: "to", label: l("Bitiş", "To"), type: "time", def: "19:00" }] },
  { id: "c.git", kind: "condition", icon: "repo", risk: "read", label: l("Kaydedilmemiş değişiklik varsa", "If uncommitted changes"), desc: l("Projede commit edilmemiş değişiklik varsa devam eder.", "Continues if the project has uncommitted changes."), params: [{ key: "project", label: l("Proje", "Project"), type: "select", def: "s", options: projOpts }] },
  { id: "c.cpu", kind: "condition", icon: "system", risk: "read", label: l("Sistem boştaysa", "If the system is idle"), desc: l("CPU kullanımı eşiğin altındaysa devam eder.", "Continues if CPU use is below the threshold."), params: [{ key: "pct", label: l("CPU < %", "CPU < %"), type: "number", def: 30, min: 5, max: 95 }] },
  // actions
  { id: "a.app", kind: "action", icon: "app", risk: "low", label: l("Uygulama aç", "Open app"), desc: l("Kayıtlı uygulama listesinden açar.", "Opens an app from the registered list."), params: [{ key: "app", label: l("Uygulama", "App"), type: "select", def: "VS Code", options: appOpts }] },
  { id: "a.project", kind: "action", icon: "repo", risk: "low", label: l("Proje aç", "Open project"), desc: l("Projeyi S içinde ve editörde açar.", "Opens the project in S and the editor."), params: [{ key: "project", label: l("Proje", "Project"), type: "select", def: "afet360", options: projOpts }] },
  { id: "a.workspace", kind: "action", icon: "workspaces", risk: "low", label: l("Çalışma ortamını değiştir", "Switch workspace"), desc: l("Çalışma alanını etkinleştirir (yalnız demo durumu).", "Activates a workspace (demo state only)."), params: [{ key: "ws", label: l("Alan", "Workspace"), type: "select", def: "development", options: wsOpts }] },
  { id: "a.git", kind: "action", icon: "repo", risk: "read", label: l("Git durumunu kontrol et", "Check Git status"), desc: l("Dal, değişiklik ve ileri/geri sayısını okur.", "Reads branch, changes and ahead/behind."), params: [{ key: "project", label: l("Proje", "Project"), type: "select", def: "s", options: projOpts }] },
  { id: "a.docker", kind: "action", icon: "cube", risk: "read", label: l("Docker durumunu kontrol et", "Check Docker status"), desc: l("Kapsayıcı durumlarını okur; hiçbirini başlatmaz.", "Reads container states; starts nothing."), params: [] },
  { id: "a.notify", kind: "action", icon: "info", risk: "low", label: l("Bildirim göster", "Show notification"), desc: l("S içinde bir bildirim gösterir.", "Shows a notification inside S."), params: [{ key: "text", label: l("Metin", "Text"), type: "text", def: "Hazır" }] },
  { id: "a.focus", kind: "action", icon: "focus", risk: "low", label: l("Focus oturumu başlat", "Start a Focus session"), desc: l("Ortak Focus zamanlayıcısını başlatır.", "Starts the shared Focus timer."), params: [{ key: "preset", label: l("Düzen", "Preset"), type: "select", def: "25/5", options: [{ v: "25/5", l: l("25 / 5", "25 / 5") }, { v: "50/10", l: l("50 / 10", "50 / 10") }, { v: "free", l: l("Serbest", "Free") }] }] },
  { id: "a.analyze", kind: "action", icon: "storage", risk: "confirm", label: l("Dosya analizi iste", "Request file analysis"), desc: l("İzinli bir kökte boyut analizi ister; tarama kullanıcı onayı gerektirir.", "Requests a size analysis of an allowed root; scanning needs your approval."), params: [{ key: "root", label: l("Kök", "Root"), type: "select", def: "C:/Dev", options: [{ v: "C:/Dev", l: l("C:/Dev", "C:/Dev") }, { v: "Downloads", l: l("İndirilenler", "Downloads") }] }] },
  { id: "a.handoff", kind: "action", icon: "ai", risk: "confirm", label: l("AI handoff belgesi hazırla", "Prepare AI handoff document"), desc: l("Proje durumundan bir devir belgesi taslağı yazar (dosya yazar → onay).", "Drafts a handoff document from project state (writes a file → approval)."), params: [{ key: "project", label: l("Proje", "Project"), type: "select", def: "s", options: projOpts }, { key: "to", label: l("Alıcı araç", "Receiving tool"), type: "select", def: "codex", options: ["claude", "codex", "gemini", "local"].map((v) => ({ v, l: l(v === "local" ? "Local AI" : v[0].toUpperCase() + v.slice(1), v === "local" ? "Local AI" : v[0].toUpperCase() + v.slice(1)) })) }] },
  { id: "a.stopSvc", kind: "action", icon: "automations", risk: "confirm", label: l("Geliştirme servisini durdur", "Stop a dev service"), desc: l("Projeye ait bir geliştirme servisini durdurur.", "Stops a development service that belongs to a project."), params: [{ key: "svc", label: l("Servis", "Service"), type: "select", def: "s:vite", options: services.filter((s) => s.kind === "dev").map((s) => ({ v: s.id, l: l(`${s.name} · ${byId(s.project!)?.name}`, `${s.name} · ${byId(s.project!)?.name}`) })) }] },
  { id: "a.winSvc", kind: "action", icon: "permission", risk: "privileged", label: l("Windows hizmetini yeniden başlat", "Restart a Windows service"), desc: l("Yönetici yetkisi gerekir. S yönetici yetkisi istemez; bu düğüm çalıştırılamaz.", "Needs administrator rights. S never asks for them; this node cannot run."), params: [{ key: "svc", label: l("Hizmet", "Service"), type: "select", def: "win:spooler", options: services.filter((s) => s.kind === "windows").map((s) => ({ v: s.id, l: l(s.name, s.name) })) }] },
];
export const spec = (id: string) => CATALOG.find((s) => s.id === id)!;
export const RISK_ORDER: Risk[] = ["read", "low", "confirm", "privileged"];

// ── validation ──
export type IssueCode = "noTrigger" | "manyTriggers" | "orphan" | "cycle" | "intoTrigger" | "selfLoop" | "duplicate" | "privileged" | "emptyParam" | "danglingAction" | "fromAction";
export interface Issue { code: IssueCode; node?: string; edge?: string; severity: "error" | "warning" }
/** Can `from → to` be connected? Returns the reason it cannot, or null. */
export function canConnect(def: AutomationDefinition, from: string, to: string): IssueCode | null {
  if (from === to) return "selfLoop";
  const b = def.nodes.find((n) => n.id === to); if (!b) return "orphan";
  if (spec(b.spec).kind === "trigger") return "intoTrigger";
  if (def.edges.some((e) => e.from === from && e.to === to)) return "duplicate";
  if (reaches(def, to, from)) return "cycle";
  return null;
}
/** Is there a path a → … → b? */
export function reaches(def: AutomationDefinition, a: string, b: string): boolean {
  const seen = new Set<string>(); const st = [a];
  while (st.length) { const x = st.pop()!; if (x === b) return true; if (seen.has(x)) continue; seen.add(x); def.edges.filter((e) => e.from === x).forEach((e) => st.push(e.to)); }
  return false;
}
export function findCycle(def: AutomationDefinition): string[] | null {
  const color = new Map<string, 0 | 1 | 2>(); const stack: string[] = [];
  const dfs = (n: string): string[] | null => {
    color.set(n, 1); stack.push(n);
    for (const e of def.edges.filter((x) => x.from === n)) {
      const c = color.get(e.to) ?? 0;
      if (c === 1) return stack.slice(stack.indexOf(e.to));
      if (c === 0) { const r = dfs(e.to); if (r) return r; }
    }
    stack.pop(); color.set(n, 2); return null;
  };
  for (const n of def.nodes) if (!color.get(n.id)) { const r = dfs(n.id); if (r) return r; }
  return null;
}
export function validate(def: AutomationDefinition): Issue[] {
  const out: Issue[] = [];
  const trig = def.nodes.filter((n) => spec(n.spec).kind === "trigger");
  if (!trig.length) out.push({ code: "noTrigger", severity: "error" });
  if (trig.length > 1) trig.slice(1).forEach((n) => out.push({ code: "manyTriggers", node: n.id, severity: "error" }));
  const cyc = findCycle(def); if (cyc) cyc.forEach((n) => out.push({ code: "cycle", node: n, severity: "error" }));
  for (const e of def.edges) { const b = def.nodes.find((n) => n.id === e.to); if (b && spec(b.spec).kind === "trigger") out.push({ code: "intoTrigger", edge: e.id, severity: "error" }); }
  for (const n of def.nodes) {
    const s = spec(n.spec);
    if (s.kind !== "trigger" && !def.edges.some((e) => e.to === n.id)) out.push({ code: "orphan", node: n.id, severity: "error" });
    if (s.kind === "condition" && !def.edges.some((e) => e.from === n.id)) out.push({ code: "danglingAction", node: n.id, severity: "warning" });
    if (s.risk === "privileged") out.push({ code: "privileged", node: n.id, severity: "error" });
    for (const p of s.params) { const v = n.params[p.key]; if (v === undefined || String(v).trim() === "") out.push({ code: "emptyParam", node: n.id, severity: "error" }); }
  }
  return out;
}
export const blocking = (issues: Issue[]) => issues.filter((i) => i.severity === "error");

/** Topological execution order from the trigger (BFS by layers; deterministic). */
export function order(def: AutomationDefinition): string[] {
  const trig = def.nodes.find((n) => spec(n.spec).kind === "trigger"); if (!trig) return [];
  const indeg = new Map(def.nodes.map((n) => [n.id, def.edges.filter((e) => e.to === n.id).length]));
  const q = [trig.id]; const out: string[] = []; const seen = new Set<string>();
  while (q.length) {
    const x = q.shift()!; if (seen.has(x)) continue; seen.add(x); out.push(x);
    def.edges.filter((e) => e.from === x).sort((a, b) => (def.nodes.find((n) => n.id === a.to)!.y - def.nodes.find((n) => n.id === b.to)!.y)).forEach((e) => { indeg.set(e.to, indeg.get(e.to)! - 1); if (indeg.get(e.to)! <= 0) q.push(e.to); });
  }
  return out;
}

/** What a node would do / did, derived from the shared fixture world (never measured). */
export function outcome(n: AutomationNode, dry: boolean): { status: StepStatus; msg: L } {
  const s = spec(n.spec); const p = n.params; const pr = byId(String(p.project ?? ""));
  const would = (tr: string, en: string) => (dry ? l(`Yapılacak: ${tr}`, `Would: ${en}`) : l(`${tr} (simülasyon)`, `${en} (simulated)`));
  switch (s.id) {
    case "t.manual": return { status: "ok", msg: l("Elle başlatıldı", "Started manually") };
    case "t.time": return { status: "ok", msg: l(`Tetikleyici: ${p.at} · simülasyonda şimdi`, `Trigger: ${p.at} · fired now in simulation`) };
    case "t.startup": return { status: "ok", msg: l(`Başlangıç tetikleyicisi · ${p.delay} sn gecikme`, `Start-up trigger · ${p.delay} s delay`) };
    case "t.project": case "t.ai": case "t.file": return { status: "ok", msg: l(`Tetikleyici: ${pr?.name ?? "?"}`, `Trigger: ${pr?.name ?? "?"}`) };
    case "t.appClose": return { status: "ok", msg: l(`Tetikleyici: ${p.app} kapandı`, `Trigger: ${p.app} closed`) };
    case "t.threshold": { const v = p.metric === "cpu" ? CPU_UTIL : Math.round((RAM_USED_MB / RAM_TOTAL_MB) * 100); return { status: "ok", msg: l(`Demo değeri %${v}; simülasyonda tetiklendi`, `Demo value ${v} %; fired in simulation`) }; }
    case "c.time": return { status: "ok", msg: l(`${p.from}–${p.to} aralığında kabul edildi (demo saati)`, `Accepted inside ${p.from}–${p.to} (demo clock)`) };
    case "c.git": return pr && pr.git.changes > 0 ? { status: "ok", msg: l(`${pr.name}: ${pr.git.changes} değişiklik → devam`, `${pr.name}: ${pr.git.changes} changes → continue`) } : { status: "skipped", msg: l(`${pr?.name}: değişiklik yok → dal durdu`, `${pr?.name}: no changes → branch stops`) };
    case "c.cpu": return CPU_UTIL < Number(p.pct) ? { status: "ok", msg: l(`CPU %${CPU_UTIL} < %${p.pct} → devam`, `CPU ${CPU_UTIL} % < ${p.pct} % → continue`) } : { status: "skipped", msg: l(`CPU %${CPU_UTIL} ≥ %${p.pct} → dal durdu`, `CPU ${CPU_UTIL} % ≥ ${p.pct} % → branch stops`) };
    case "a.app": return { status: "ok", msg: would(`${p.app} açılır`, `open ${p.app}`) };
    case "a.project": return { status: "ok", msg: would(`${pr?.name} açılır`, `open ${pr?.name}`) };
    case "a.workspace": return { status: "ok", msg: would(`çalışma alanı → ${p.ws}`, `workspace → ${p.ws}`) };
    case "a.git": return pr ? { status: "ok", msg: l(`${pr.name}: ${pr.git.branch} · ${pr.git.changes} değişiklik · ↑${pr.git.ahead} ↓${pr.git.behind} (demo verisi)`, `${pr.name}: ${pr.git.branch} · ${pr.git.changes} changes · ↑${pr.git.ahead} ↓${pr.git.behind} (demo data)`) } : { status: "failed", msg: l("Proje bulunamadı", "Project not found") };
    case "a.docker": { const up = containers.filter((c) => c.state === "running").map((c) => c.name), down = containers.filter((c) => c.state !== "running").map((c) => c.name); return { status: "ok", msg: l(`Çalışan: ${up.join(", ") || "—"} · Duran: ${down.join(", ") || "—"} (demo verisi)`, `Running: ${up.join(", ") || "—"} · Stopped: ${down.join(", ") || "—"} (demo data)`) }; }
    case "a.notify": return { status: "ok", msg: would(`bildirim: “${p.text}”`, `notify: “${p.text}”`) };
    case "a.focus": return { status: "ok", msg: would(`Focus ${p.preset} başlar`, `start Focus ${p.preset}`) };
    case "a.analyze": return { status: "ok", msg: would(`${p.root} için analiz isteği (onaylı)`, `analysis request for ${p.root} (approved)`) };
    case "a.handoff": return { status: "ok", msg: would(`${pr?.name} → ${p.to} devir taslağı`, `${pr?.name} → ${p.to} handoff draft`) };
    case "a.stopSvc": { const sv = services.find((x) => x.id === p.svc); return sv?.state === "running" ? { status: "ok", msg: would(`${sv.name} durdurulur`, `stop ${sv.name}`) } : { status: "skipped", msg: l(`${sv?.name ?? "?"} zaten durmuş`, `${sv?.name ?? "?"} is already stopped`) }; }
    case "a.winSvc": return { status: "blocked", msg: l("Yönetici yetkisi gerekir — engellendi", "Needs administrator rights — blocked") };
  }
  return { status: "ok", msg: l("—", "—") };
}

// ── templates (become editable definitions) ──
let seq = 0;
const N = (spec: string, x: number, y: number, params: Record<string, string | number> = {}): AutomationNode => {
  const s = CATALOG.find((c) => c.id === spec)!; const def = Object.fromEntries(s.params.map((p) => [p.key, p.def]));
  return { id: `n${++seq}`, spec, x, y, params: { ...def, ...params } };
};
const chain = (nodes: AutomationNode[], links: [number, number][]): AutomationConnection[] => links.map(([a, b], i) => ({ id: `e${nodes[a].id}-${nodes[b].id}-${i}`, from: nodes[a].id, to: nodes[b].id }));
export interface Template { id: string; name: L; desc: L; build: () => { nodes: AutomationNode[]; edges: AutomationConnection[] } }
export const TEMPLATES: Template[] = [
  { id: "dev-startup", name: l("Geliştirme başlangıcı", "Development Startup"), desc: l("Sabah: Development alanı, AFET360, Git ve Docker kontrolü.", "Morning: Development workspace, AFET360, Git and Docker checks."),
    build: () => { const n = [N("t.time", 60, 200, { at: "09:00" }), N("a.workspace", 330, 90, { ws: "development" }), N("a.project", 330, 210, { project: "afet360" }), N("a.git", 600, 150, { project: "afet360" }), N("a.docker", 330, 340), N("a.notify", 870, 150, { text: "Geliştirme ortamı hazır" })]; return { nodes: n, edges: chain(n, [[0, 1], [0, 2], [2, 3], [0, 4], [3, 5]]) }; } },
  { id: "end-session", name: l("Çalışma oturumu sonu", "End of Work Session"), desc: l("Akşam: değişiklik varsa uyar, servisleri durdur, devir belgesi.", "Evening: warn on changes, stop services, handoff note."),
    build: () => { const n = [N("t.manual", 60, 200), N("c.git", 330, 120, { project: "s" }), N("a.notify", 600, 120, { text: "Commit edilmemiş değişiklikler var" }), N("a.stopSvc", 330, 290, { svc: "s:vite" }), N("a.handoff", 600, 290, { project: "s", to: "codex" })]; return { nodes: n, edges: chain(n, [[0, 1], [1, 2], [0, 3], [3, 4]]) }; } },
  { id: "storage-review", name: l("Depolama incelemesi", "Storage Review"), desc: l("RAM / disk eşiğinde analiz iste ve bildir.", "On a resource threshold, request an analysis and notify."),
    build: () => { const n = [N("t.threshold", 60, 200, { metric: "ram", pct: 85 }), N("c.cpu", 330, 200, { pct: 40 }), N("a.analyze", 600, 140, { root: "C:/Dev" }), N("a.notify", 600, 280, { text: "Depolama analizi hazır" })]; return { nodes: n, edges: chain(n, [[0, 1], [1, 2], [1, 3]]) }; } },
  { id: "gamedev", name: l("Oyun geliştirme kurulumu", "Game Development Setup"), desc: l("Wrong Floor açılınca Godot, oyun alanı ve odak.", "When Wrong Floor opens: Godot, game workspace and focus."),
    build: () => { const n = [N("t.project", 60, 200, { project: "wrong-floor" }), N("a.workspace", 330, 110, { ws: "gamedev" }), N("a.app", 330, 290, { app: "Godot Editor" }), N("a.focus", 600, 200, { preset: "50/10" })]; return { nodes: n, edges: chain(n, [[0, 1], [0, 2], [1, 3]]) }; } },
  { id: "study", name: l("Ders oturumu", "Study Session"), desc: l("Akşam ders alanı, not uygulaması ve 50/10 odak.", "Evening study workspace, notes app and 50/10 focus."),
    build: () => { const n = [N("t.time", 60, 200, { at: "19:00", days: "weekdays" }), N("c.time", 330, 200, { from: "18:00", to: "23:00" }), N("a.workspace", 600, 110, { ws: "study" }), N("a.app", 600, 290, { app: "Obsidian" }), N("a.focus", 870, 200, { preset: "50/10" })]; return { nodes: n, edges: chain(n, [[0, 1], [1, 2], [1, 3], [2, 4]]) }; } },
  { id: "ai-handoff", name: l("AI devir akışı", "AI Handoff Workflow"), desc: l("Claude oturumu bitince Git kontrolü ve Codex'e devir taslağı.", "When a Claude session finishes: Git check and a handoff draft for Codex."),
    build: () => { const n = [N("t.ai", 60, 200, { project: "s" }), N("a.git", 330, 200, { project: "s" }), N("a.handoff", 600, 200, { project: "s", to: "codex" }), N("a.notify", 870, 200, { text: "Devir belgesi taslağı hazır" })]; return { nodes: n, edges: chain(n, [[0, 1], [1, 2], [2, 3]]) }; } },
];
export function fromTemplate(tid: string, lang: "tr" | "en"): AutomationDefinition {
  const tpl = TEMPLATES.find((t) => t.id === tid)!; const { nodes, edges } = tpl.build();
  return { id: `${tid}`, name: tpl.name[lang], desc: tpl.desc[lang], template: tid, nodes, edges, enabled: tid !== "storage-review", updated: Date.now() - (TEMPLATES.indexOf(tpl) + 1) * 3600e3 * 7 };
}
export const newNodeId = () => `n${++seq}`;
/** Highest risk in a definition. */
export const maxRisk = (def: AutomationDefinition): Risk => def.nodes.reduce<Risk>((m, n) => (RISK_ORDER.indexOf(spec(n.spec).risk) > RISK_ORDER.indexOf(m) ? spec(n.spec).risk : m), "read");
