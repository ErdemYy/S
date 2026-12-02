// ═══════════════════════════════════════════════════════════════════════════
// PROTOTYPE ASSISTANT — deterministic, rule-based. There is NO language model: a fixed set of intents is
// recognised by local rules and answered from the shared fixture world. Anything else is reported as
// unsupported. Actions are typed plans over a closed tool list (no shell, no free commands); executing a
// plan only changes demo state after explicit approval (plan → approve → simulate), mirroring ADR-0006.
// ═══════════════════════════════════════════════════════════════════════════
import type { L } from "./world";
import { processes, KERNEL_MB, RAM_USED_MB, RAM_TOTAL_MB, services, containers, WS_OF } from "./world";
import { projects, byId, type Project } from "./projects";
import { storage } from "./storageState";
import { isNative } from "../platform/native";
import { storageState, lowDisk } from "../storage/live";
import { leaves } from "./world";
import { allEvents, summarize, dayStart, fmtDur } from "./activity";
import type { Risk } from "./automations";

export type IntentId = "ram" | "storageProjects" | "prepare" | "todayProjects" | "unusedServices" | "switchUnity" | "handoff" | "todayTime" | "focus" | "knowledge";
/** Closed tool list: every tool is typed, read-only or plan-gated. */
export const TOOLS: Record<string, { risk: Risk; label: L }> = {
  "system.processes.read": { risk: "read", label: { tr: "İşlem listesini oku", en: "Read the process list" } },
  "storage.summary.read": { risk: "read", label: { tr: "S'nin depolama özetlerini oku", en: "Read S's storage summaries" } },
  "storage.tree.read": { risk: "read", label: { tr: "Depolama ağacını oku", en: "Read the storage tree" } },
  "timeline.read": { risk: "read", label: { tr: "Demo zaman çizelgesini oku", en: "Read the demo timeline" } },
  "services.read": { risk: "read", label: { tr: "Servis durumlarını oku", en: "Read service states" } },
  "git.status": { risk: "read", label: { tr: "Git durumunu oku", en: "Read Git status" } },
  "workspace.activate": { risk: "low", label: { tr: "Çalışma alanını etkinleştir", en: "Activate a workspace" } },
  "app.open": { risk: "low", label: { tr: "Kayıtlı uygulamayı aç", en: "Open a registered app" } },
  "project.open": { risk: "low", label: { tr: "Projeyi aç", en: "Open the project" } },
  "service.start": { risk: "confirm", label: { tr: "Geliştirme servisini başlat", en: "Start a dev service" } },
  "service.stop": { risk: "confirm", label: { tr: "Geliştirme servisini durdur", en: "Stop a dev service" } },
  "file.write": { risk: "confirm", label: { tr: "Belge yaz (izinli kök)", en: "Write a document (allowed root)" } },
  "focus.start": { risk: "low", label: { tr: "Focus oturumu başlat", en: "Start a Focus session" } },
  "knowledge.search": { risk: "read", label: { tr: "Demo bilgi araması", en: "Demo knowledge search" } },
};
export interface PlanStep { tool: keyof typeof TOOLS; label: L; preview: L }
/** AssistantActionPlan */
export interface AssistantActionPlan { id: string; intent: IntentId; title: L; steps: PlanStep[]; risk: Risk; changes: L[]; status: "proposed" | "running" | "done" | "cancelled"; progress: number; result?: L[]; project?: string; effect?: { homeState?: "development" | "gamedev" | "study"; focusPreset?: "25/5" | "50/10"; doc?: string } }
export interface Block { kind: "rows" | "text" | "doc"; title?: L; rows?: { k: string | L; v: string | L; p?: number }[]; text?: L; doc?: string }
export interface Link { label: L; href: string }
/** AssistantMessage */
export interface AssistantMessage { id: string; role: "user" | "s"; at: number; text?: string; intent?: IntentId | "unknown"; answer?: L; blocks?: Block[]; tools?: (keyof typeof TOOLS)[]; links?: Link[]; plan?: AssistantActionPlan; context?: string }

const l = (tr: string, en: string): L => ({ tr, en });
export const norm = (s: string) => s.toLocaleLowerCase("tr-TR").normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ı/g, "i");
const gbs = (mb: number) => `${(mb / 1024).toFixed(1).replace(".", ",")} GB`;
const gbe = (mb: number) => `${(mb / 1024).toFixed(1)} GB`;

export const SUGGESTED: { id: IntentId; q: L }[] = [
  { id: "ram", q: l("Bilgisayarım neden fazla RAM kullanıyor?", "Why is my computer using so much RAM?") },
  { id: "storageProjects", q: l("En çok yer kaplayan projelerimi göster", "Show the projects that take the most space") },
  { id: "prepare", q: l("AFET360 çalışma ortamını hazırla", "Prepare the AFET360 workspace") },
  { id: "todayProjects", q: l("Bugün hangi projelerde çalıştım?", "Which projects did I work on today?") },
  { id: "unusedServices", q: l("Kullanılmayan geliştirme servislerini göster", "Show unused development services") },
  { id: "switchUnity", q: l("Unity çalışma ortamına geç", "Switch to the Unity workspace") },
  { id: "handoff", q: l("AI handoff belgesi hazırla", "Prepare an AI handoff document") },
  { id: "todayTime", q: l("Bugünkü çalışma süremi özetle", "Summarise my working time today") },
  { id: "focus", q: l("Bir Focus oturumu başlat", "Start a Focus session") },
];

/** Rule-based recognition. Returns null when the request is not one of the supported intents. */
export function recognise(text: string): { intent: IntentId; project?: Project } | null {
  const q = ` ${norm(text)} `;
  const proj = projects.find((p) => q.includes(` ${norm(p.name)} `) || q.includes(` ${norm(p.name)}`) || q.includes(` ${p.id} `));
  if (/(\bram\b|bellek|memory)/.test(q)) return { intent: "ram" };
  if (/(yer kapla|en buyuk|disk|depolama|storage|space|largest|en cok yer)/.test(q)) return { intent: "storageProjects" };
  if (/(handoff|devir)/.test(q)) return { intent: "handoff", project: proj };
  if (/(unity)/.test(q) && /(gec|switch|ac|calisma ortam|workspace)/.test(q)) return { intent: "switchUnity" };
  if (/(hazirla|prepare|set up|kur\b)/.test(q) && /(ortam|workspace|alan)/.test(q)) return { intent: "prepare", project: proj ?? byId("afet360") };
  if (/(kullanilmayan|unused|idle|bosta)/.test(q) && /(servis|service)/.test(q)) return { intent: "unusedServices" };
  if (/(focus|odak)/.test(q) && /(baslat|start|ac\b|begin)/.test(q)) return { intent: "focus", project: proj };
  if (/(sure|time|ozet|summar)/.test(q) && /(bugun|today|calisma|working)/.test(q)) return { intent: "todayTime" };
  if (/(hangi proje|which project|projects did|calistigim proje|proje(ler)?de calis)/.test(q)) return { intent: "todayProjects" };
  if (/(belge|dokuman|not(lar)?|rapor|document|notes?|reports?)/.test(q) && /(bul|goster|listele|find|show|list)/.test(q)) return { intent: "knowledge" };
  return null;
}

let seq = 0;
const pid = () => `p${++seq}`;
/** Build the deterministic answer for a recognised intent from the shared fixture world. */
/** Native (Phase 06): facts from S's own storage summaries and the volume reader — never a scan, never demo data. */
function liveStorageAnswer(intent: IntentId): Omit<AssistantMessage, "id" | "role" | "at"> {
  const fmt = (n: number, loc: string) => { let v = n, i = 0; const u = ["B", "KB", "MB", "GB", "TB"]; while (v >= 1024 && i < 4) { v /= 1024; i++; } return `${v.toLocaleString(loc, { maximumFractionDigits: i ? 1 : 0 })} ${u[i]}`; };
  const b = (n: number) => l(fmt(n, "tr-TR"), fmt(n, "en-GB"));
  const roots = (storageState().overview?.roots ?? []).filter((r) => r.last).map((r) => ({ label: r.label, kind: r.kind, size: r.last!.sizes.allocated ?? r.last!.sizes.logical ?? 0, state: r.last!.state }))
    .sort((a, c) => c.size - a.size);
  const low = lowDisk();
  const links = [{ label: l("Storage › Projeler", "Storage › Projects"), href: "#/storage/projects" }, { label: l("Temizlik önizlemesi", "Clean-up preview"), href: "#/storage/clean" }];
  const lowTxt = low ? l(` Uyarı: ${low.root.slice(0, 2)} sürücüsünde yalnız ${b(low.free).tr} boş.`, ` Warning: only ${b(low.free).en} free on ${low.root.slice(0, 2)}.`) : l("", "");
  if (!roots.length) return { intent, tools: ["storage.summary.read"], links,
    answer: l(`Henüz taranmış bir klasör, sürücü veya proje yok; S kendiliğinden tarama yapmaz. Storage ekranından bir kök ekleyip taramayı başlatabilirsin.${lowTxt.tr}`, `Nothing has been scanned yet; S never scans on its own. Add a root on the Storage screen and start a scan.${lowTxt.en}`) };
  const top = roots[0];
  return { intent, tools: ["storage.summary.read"], links,
    answer: l(`S'nin son taramalarına göre en büyük kök ${top.label} (${b(top.size).tr}). Ayrıntı ve yeniden oluşturulabilir klasörler Storage ekranında.${lowTxt.tr}`, `By S's latest scans the largest root is ${top.label} (${b(top.size).en}). Details and rebuildable folders are on the Storage screen.${lowTxt.en}`),
    blocks: [{ kind: "rows", title: l("Taranan kökler (son tarama)", "Scanned roots (latest scan)"), rows: roots.slice(0, 8).map((r) => ({ k: r.label, v: b(r.size), p: r.size / (top.size || 1) })) }] };
}

export function answer(intent: IntentId, text: string, ctxProject?: string, project?: Project): Omit<AssistantMessage, "id" | "role" | "at"> {
  const p = project ?? (ctxProject ? byId(ctxProject) : undefined);
  switch (intent) {
    case "ram": {
      const by = new Map<string, number>(); processes.forEach((x) => by.set(x.app, (by.get(x.app) ?? 0) + x.memMB));
      const rows = [...by].sort((a, b) => b[1] - a[1]).slice(0, 5); const top = rows[0];
      return { intent, tools: ["system.processes.read"],
        answer: l(`Demo verisine göre ${gbs(RAM_USED_MB)} / ${gbs(RAM_TOTAL_MB)} kullanımda (%${Math.round((RAM_USED_MB / RAM_TOTAL_MB) * 100)}). En büyük pay ${top[0]} (${gbs(top[1])}): WSL sanal makinesi belleği kendi içinde tutar. ${gbs(KERNEL_MB)} çekirdek, sürücü ve önbellektir; bu sorun değildir, Windows boş belleği önbellek olarak kullanır.`,
          `In the demo data ${gbe(RAM_USED_MB)} of ${gbe(RAM_TOTAL_MB)} is in use (${Math.round((RAM_USED_MB / RAM_TOTAL_MB) * 100)} %). The largest share is ${top[0]} (${gbe(top[1])}): the WSL virtual machine holds memory inside itself. ${gbe(KERNEL_MB)} is kernel, drivers and cache — not a problem; Windows uses free memory as cache.`),
        blocks: [{ kind: "rows", title: l("Uygulamaya göre bellek (demo)", "Memory by app (demo)"), rows: [...rows.map(([k, v]) => ({ k, v: l(gbs(v), gbe(v)), p: v / rows[0][1] })), { k: l("Çekirdek + sürücü + önbellek", "Kernel + drivers + cache"), v: l(gbs(KERNEL_MB), gbe(KERNEL_MB)), p: KERNEL_MB / rows[0][1] }] }],
        links: [{ label: l("System › İşlemler, belleğe göre", "System › Processes, by memory"), href: "#/system/processes" }, { label: l("WSL dağıtımları", "WSL distributions"), href: "#/system/wsl" }] };
    }
    case "storageProjects": {
      if (isNative) return liveStorageAnswer(intent);
      const by = new Map<string, number>(); leaves(storage.tree()).forEach((n) => { if (n.project) by.set(n.project, (by.get(n.project) ?? 0) + n.size); });
      const rows = [...by].sort((a, b) => b[1] - a[1]); const rb = leaves(storage.tree()).filter((n) => n.project && (n.kind === "build" || n.kind === "cache" || n.kind === "deps")).reduce((a, n) => a + n.size, 0);
      return { intent, tools: ["storage.tree.read"],
        answer: l(`Demo depolama ağacına göre en büyük proje ${byId(rows[0][0])?.name} (${gbs(rows[0][1])}). Projelerdeki ${gbs(rb)} yeniden oluşturulabilir (derleme çıktısı, önbellek, bağımlılık).`, `In the demo storage tree the largest project is ${byId(rows[0][0])?.name} (${gbe(rows[0][1])}). ${gbe(rb)} inside projects is rebuildable (build output, caches, dependencies).`),
        blocks: [{ kind: "rows", title: l("Proje boyutları (demo)", "Project sizes (demo)"), rows: rows.map(([k, v]) => ({ k: byId(k)?.name ?? k, v: l(gbs(v), gbe(v)), p: v / rows[0][1] })) }],
        links: [{ label: l("Storage › Projeler", "Storage › Projects"), href: "#/storage/projects" }, { label: l("Güvenli temizlik önizlemesi", "Safe clean-up preview"), href: "#/storage/clean" }] };
    }
    case "todayProjects": case "todayTime": {
      const a = dayStart(Date.now()); const s = summarize(allEvents(), a, a + 864e5);
      const rows = s.projects.map(([k, v]) => ({ k: byId(k)?.name ?? k, v: l(fmtDur(v, "tr"), fmtDur(v, "en")), p: v / (s.projects[0]?.[1] || 1) }));
      if (intent === "todayProjects") return { intent, tools: ["timeline.read"],
        answer: s.projects.length ? l(`Demo geçmişinde bugün ${s.projects.length} projede etkinlik var: ${s.projects.map(([k]) => byId(k)?.name).join(", ")}.`, `The demo history shows activity in ${s.projects.length} projects today: ${s.projects.map(([k]) => byId(k)?.name).join(", ")}.`) : l("Demo geçmişinde bugün henüz proje etkinliği yok.", "The demo history has no project activity yet today."),
        blocks: s.projects.length ? [{ kind: "rows", title: l("Bugün projelerde (birleşik süre)", "In projects today (union time)"), rows }] : [], links: [{ label: l("Timeline › Bugün", "Timeline › Today"), href: "#/timeline/day" }] };
      return { intent, tools: ["timeline.read"],
        answer: l(`Bugün ${fmtDur(s.activeMs, "tr")} aktif kullanım, ${s.sessions.length} çalışma oturumu; Focus ${fmtDur(s.focusMs, "tr")} (${s.focusCount} oturum). Aynı anda açık uygulamalar iki kez sayılmadı. Bu bir üretkenlik puanı değildir.`, `Today: ${fmtDur(s.activeMs, "en")} of active use across ${s.sessions.length} sessions; Focus ${fmtDur(s.focusMs, "en")} (${s.focusCount} sessions). Apps open at the same time were not counted twice. This is not a productivity score.`),
        blocks: rows.length ? [{ kind: "rows", title: l("Projelere göre", "By project"), rows }] : [], links: [{ label: l("Timeline › Bugün", "Timeline › Today"), href: "#/timeline/day" }, { label: l("Haftalık değerlendirme", "Weekly review"), href: "#/timeline/week" }] };
    }
    case "unusedServices": {
      const idle = services.filter((s) => s.kind === "dev" && s.state === "running" && s.project && (byId(s.project)?.lastWorkedMin ?? 0) > 60);
      const stopped = containers.filter((c) => c.state === "exited");
      const plan: AssistantActionPlan | undefined = idle.length ? { id: pid(), intent, title: l("Boştaki servisleri durdur", "Stop idle services"), risk: "confirm", status: "proposed", progress: 0,
        steps: [{ tool: "services.read", label: l("Servis ve proje etkinliğini oku", "Read services and project activity"), preview: l(`${idle.length} servis 60 dk'dan uzun süredir kullanılmayan projelere ait`, `${idle.length} services belong to projects idle for over 60 min`) },
          ...idle.map((s): PlanStep => ({ tool: "service.stop", label: l(`${s.name} durdur (${byId(s.project!)?.name})`, `Stop ${s.name} (${byId(s.project!)?.name})`), preview: l(`:${s.port ?? "—"} serbest kalır; proje dosyaları değişmez`, `:${s.port ?? "—"} is released; project files are untouched`) }))],
        changes: idle.map((s) => l(`${s.name} · ${byId(s.project!)?.name} → durduruldu (demo)`, `${s.name} · ${byId(s.project!)?.name} → stopped (demo)`)) } : undefined;
      return { intent, tools: ["services.read"], plan,
        answer: idle.length ? l(`Kullanılmayan ${idle.length} geliştirme servisi var: projesinde 60 dakikadan uzun süredir etkinlik yok. Durmuş ${stopped.length} kapsayıcı yer kaplamaya devam ediyor ama kaynak kullanmıyor.`, `${idle.length} development services look unused: their project has had no activity for over 60 minutes. ${stopped.length} stopped containers still use disk but no resources.`) : l("Kullanılmayan geliştirme servisi yok.", "No unused development services."),
        blocks: [{ kind: "rows", title: l("Çalışan geliştirme servisleri (demo)", "Running dev services (demo)"), rows: services.filter((s) => s.kind === "dev" && s.state === "running").map((s) => ({ k: `${s.name} · ${byId(s.project!)?.name}`, v: (byId(s.project!)?.lastWorkedMin ?? 0) > 60 ? l(`:${s.port ?? "—"} · boşta`, `:${s.port ?? "—"} · idle`) : l(`:${s.port ?? "—"} · kullanımda`, `:${s.port ?? "—"} · in use`) })) }],
        links: [{ label: l("System › Servisler", "System › Services"), href: "#/system/services" }] };
    }
    case "prepare": {
      const pr = p ?? byId("afet360")!; const ws = WS_OF[pr.id] ?? "development";
      const svc = pr.services.filter((s) => !/Editor/.test(s.name));
      const apps = pr.kind === "game" ? (pr.stack.includes("Unity") ? ["Unity Hub", "VS Code"] : ["Godot Editor", "VS Code"]) : ["VS Code", "Windows Terminal", "Microsoft Edge"];
      const stoppedSvc = svc.filter((s) => !s.running);
      const plan: AssistantActionPlan = { id: pid(), intent, project: pr.id, title: l(`${pr.name} çalışma ortamını hazırla`, `Prepare the ${pr.name} workspace`), status: "proposed", progress: 0, risk: stoppedSvc.length ? "confirm" : "low", effect: { homeState: ws === "gamedev" ? "gamedev" : "development" },
        steps: [
          { tool: "project.open", label: l(`Projeyi belirle: ${pr.name}`, `Identify the project: ${pr.name}`), preview: l(`${pr.stack.join(", ")} · dal ${pr.git.branch}`, `${pr.stack.join(", ")} · branch ${pr.git.branch}`) },
          { tool: "workspace.activate", label: l(`Çalışma alanı: ${ws}`, `Workspace: ${ws}`), preview: l("Home ve Island bu alana geçer", "Home and Island switch to this workspace") },
          ...apps.map((a): PlanStep => ({ tool: "app.open", label: l(`${a} aç`, `Open ${a}`), preview: l("Kayıtlı uygulama listesinden", "From the registered app list") })),
          ...svc.map((s): PlanStep => s.running ? { tool: "services.read", label: l(`${s.name} zaten çalışıyor`, `${s.name} is already running`), preview: l(`:${s.port ?? "—"}`, `:${s.port ?? "—"}`) } : { tool: "service.start", label: l(`${s.name} başlat`, `Start ${s.name}`), preview: l(`${s.port ? `:${s.port} dinlenir` : "port yok"} · onay gerekir`, `${s.port ? `listens on :${s.port}` : "no port"} · needs approval`) }),
          { tool: "git.status", label: l("Git durumunu kontrol et", "Check Git status"), preview: l(`${pr.git.changes} değişiklik · ↑${pr.git.ahead} ↓${pr.git.behind}`, `${pr.git.changes} changes · ↑${pr.git.ahead} ↓${pr.git.behind}`) },
        ],
        changes: [l(`Etkin çalışma alanı → ${ws}`, `Active workspace → ${ws}`), ...apps.map((a) => l(`${a} açılır`, `${a} opens`)), ...stoppedSvc.map((s) => l(`${s.name} başlar`, `${s.name} starts`))] };
      return { intent, tools: ["project.open", "workspace.activate", "app.open", ...(stoppedSvc.length ? ["service.start" as const] : []), "git.status"], plan,
        answer: l(`${pr.name} için ${plan.steps.length} adımlı bir plan hazırladım. Onaylamadan hiçbir şey değişmez; onaylarsan yalnız demo durumu güncellenir.`, `I prepared a ${plan.steps.length}-step plan for ${pr.name}. Nothing changes until you approve; approving updates demo state only.`),
        links: [{ label: l(`${pr.name} proje sayfası`, `${pr.name} project page`), href: `#/projects/${pr.id}` }, { label: l("Çalışma alanları", "Workspaces"), href: "#/workspaces" }] };
    }
    case "switchUnity": {
      const pr = projects.find((x) => x.stack.includes("Unity"))!;
      const plan: AssistantActionPlan = { id: pid(), intent, project: pr.id, title: l("Unity çalışma ortamına geç", "Switch to the Unity workspace"), status: "proposed", progress: 0, risk: "low", effect: { homeState: "gamedev" },
        steps: [{ tool: "workspace.activate", label: l("Çalışma alanı: Oyun geliştirme", "Workspace: Game development"), preview: l("Home ve Island bu alana geçer", "Home and Island switch to it") },
          { tool: "project.open", label: l(`Projeyi aç: ${pr.name}`, `Open project: ${pr.name}`), preview: l(`Unity projesi · ${pr.stack.join(", ")}`, `Unity project · ${pr.stack.join(", ")}`) },
          { tool: "app.open", label: l("Unity Hub aç", "Open Unity Hub"), preview: l("Kayıtlı uygulama", "Registered app") }],
        changes: [l("Etkin çalışma alanı → Oyun geliştirme", "Active workspace → Game development"), l(`${pr.name} açılır`, `${pr.name} opens`)] };
      return { intent, tools: ["workspace.activate", "project.open", "app.open"], plan,
        answer: l(`Unity kullanan tek demo projesi ${pr.name}. Oyun geliştirme alanına geçiş planı hazır; düşük riskli ve geri alınabilir.`, `The only demo project using Unity is ${pr.name}. A low-risk, reversible plan to switch to the game workspace is ready.`),
        links: [{ label: l(`${pr.name} proje sayfası`, `${pr.name} project page`), href: `#/projects/${pr.id}` }, { label: l("Oyun geliştirme alanı", "Game workspace"), href: "#/workspaces/gamedev" }] };
    }
    case "handoff": {
      const pr = p ?? byId("s")!;
      const doc = `# Handoff — ${pr.name}\n\n- Branch: ${pr.git.branch} · ${pr.git.changes} uncommitted · ↑${pr.git.ahead} ↓${pr.git.behind}\n- Phase: ${pr.phases[pr.phase]}\n- Open tasks:\n${pr.tasks.filter((x) => !x.done).map((x) => `  - ${x.en}`).join("\n")}\n- Known issues:\n${pr.issues.map((x) => `  - [${x.sev}] ${x.en}`).join("\n") || "  - none"}\n- Recent AI sessions: ${pr.ai.map((a) => `${a.tool} (${a.sessions})`).join(", ") || "none"}\n\n(prototype draft — generated from demo data)`;
      const plan: AssistantActionPlan = { id: pid(), intent, project: pr.id, title: l(`${pr.name} için devir belgesi`, `Handoff document for ${pr.name}`), status: "proposed", progress: 0, risk: "confirm", effect: { doc },
        steps: [{ tool: "git.status", label: l("Git durumunu oku", "Read Git status"), preview: l(`${pr.git.changes} değişiklik`, `${pr.git.changes} changes`) },
          { tool: "timeline.read", label: l("Son oturumları oku", "Read recent sessions"), preview: l("Demo geçmişi", "Demo history") },
          { tool: "file.write", label: l("HANDOFF.md taslağını yaz", "Write the HANDOFF.md draft"), preview: l(`${pr.name}/docs/HANDOFF.md · izinli kök · onay gerekir`, `${pr.name}/docs/HANDOFF.md · allowed root · needs approval`) }],
        changes: [l(`${pr.name}/docs/HANDOFF.md oluşturulur (demo: dosya yazılmaz)`, `${pr.name}/docs/HANDOFF.md is created (demo: no file is written)`)] };
      return { intent, tools: ["git.status", "timeline.read", "file.write"], plan, blocks: [{ kind: "doc", title: l("Taslak önizleme", "Draft preview"), doc }],
        answer: l(`${pr.name} için bir devir taslağı hazır. Belgeyi yazmak dosya oluşturur; bu yüzden onay gerekir.`, `A handoff draft for ${pr.name} is ready. Writing it creates a file, so it needs your approval.`),
        links: [{ label: l("AI Center › Devir", "AI Center › Handoff"), href: "#/ai/handoff" }] };
    }
    case "focus": {
      const fifty = /\b50\b/.test(norm(text));
      const plan: AssistantActionPlan = { id: pid(), intent, project: p?.id, title: l(`Focus ${fifty ? "50/10" : "25/5"} başlat`, `Start Focus ${fifty ? "50/10" : "25/5"}`), status: "proposed", progress: 0, risk: "low", effect: { focusPreset: fifty ? "50/10" : "25/5" },
        steps: [{ tool: "focus.start", label: l(`Focus ${fifty ? "50/10" : "25/5"} başlat${p ? ` · ${p.name}` : ""}`, `Start Focus ${fifty ? "50/10" : "25/5"}${p ? ` · ${p.name}` : ""}`), preview: l("Ortak zamanlayıcı: Home, Island ve Timeline aynı oturumu görür", "Shared timer: Home, Island and Timeline see the same session") }],
        changes: [l("Focus zamanlayıcısı başlar", "The Focus timer starts")] };
      return { intent, tools: ["focus.start"], plan, answer: l("Focus oturumu başlatmaya hazırım. Onayla, zamanlayıcı başlasın.", "Ready to start a Focus session. Approve and the timer starts."), links: [{ label: l("Focus ekranı", "Focus screen"), href: "#/focus" }] };
    }
    case "knowledge": return { intent, tools: ["knowledge.search"], answer: l("Bu, Knowledge ekranındaki kural tabanlı demo aramayla en iyi cevaplanır. Anlamsal arama veya dil modeli yok; yalnız tanımlı demo belgeler aranır.", "Knowledge's rule-based demo search answers this best. There is no semantic search or language model; only the defined demo documents are searched."),
      links: [{ label: l("Knowledge'da ara", "Search in Knowledge"), href: `#/knowledge/search/${encodeURIComponent(text.trim())}` }] };
  }
}
