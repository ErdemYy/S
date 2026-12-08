// UI descriptors of the engine's closed node set (Phase 09). Risk, approval, ports and timeouts come from the
// backend catalog (`automation_get_catalog`); this file only says how a node looks and which typed fields the
// properties panel edits. Targets are picked from S's own registries (projects, workspaces, registered apps,
// storage roots) — never typed as a path, command or URL.
import type { Spec_Deserialize as Spec, Expr_Deserialize as Expr, Field, Cmp } from "../ipc/bindings";

export type L = { tr: string; en: string };
const l = (tr: string, en: string): L => ({ tr, en });
export type Source = "projects" | "workspaces" | "apps" | "roots" | "profiles";
export type ParamType = "text" | "number" | "time" | "date" | "select" | "ref" | "cond";
export interface ParamSpec { key: string; label: L; type: ParamType; options?: { v: string; l: L }[]; source?: Source; min?: number; max?: number; optional?: boolean }
export interface UiSpec { id: Spec["type"]; icon: string; label: L; desc: L; params: ParamSpec[]; make: () => Spec }

const o = (v: string, tr: string, en: string) => ({ v, l: l(tr, en) });
const DAYS = [o("weekdays", "Hafta içi", "Weekdays"), o("daily", "Her gün", "Every day"), o("weekend", "Hafta sonu", "Weekend"), o("once", "Tek sefer", "Once")];
const PRESETS = [o("25/5", "25 / 5", "25 / 5"), o("50/10", "50 / 10", "50 / 10"), o("free", "Serbest", "Free")];
const SCREENS = [o("home", "Ana sayfa", "Home"), o("projects", "Projeler", "Projects"), o("workspaces", "Çalışma alanları", "Workspaces"), o("system", "Sistem", "System"), o("storage", "Depolama", "Storage"), o("ai", "AI Center", "AI Center"), o("knowledge", "Knowledge", "Knowledge"), o("automations", "Otomasyonlar", "Automations"), o("timeline", "Zaman çizelgesi", "Timeline"), o("focus", "Focus", "Focus")];
const IDES = [o("vsCode", "VS Code", "VS Code"), o("visualStudio", "Visual Studio", "Visual Studio"), o("unity", "Unity", "Unity"), o("jetBrains", "JetBrains", "JetBrains"), o("terminal", "Terminal", "Terminal")];
const RULES = [o("any", "Herhangi bir uyarı", "Any alert"), o("sustainedCpu", "Sürekli yüksek CPU", "Sustained high CPU"), o("memory", "Yüksek bellek", "High memory"), o("lowDisk", "Düşük disk", "Low disk"), o("gpuTemp", "GPU sıcaklığı", "GPU temperature")];
const OUTCOMES = [o("any", "Her sonuç", "Any result"), o("succeeded", "Başarılı", "Succeeded"), o("failed", "Başarısız", "Failed")];
const AIEV = [o("completed", "Tamamlandı", "Completed"), o("failed", "Hata", "Failed"), o("waitingForApproval", "Onay bekliyor", "Waiting for approval")];
const PROV = [o("", "Herhangi", "Any"), o("claude", "Claude", "Claude"), o("codex", "Codex", "Codex")];
const TASKEV = [o("created", "Oluşturuldu", "Created"), o("started", "Başladı", "Started"), o("completed", "Tamamlandı", "Completed"), o("failed", "Hata", "Failed"), o("awaitingApproval", "Onay bekliyor", "Awaiting approval"), o("cancelled", "İptal edildi", "Cancelled")];
const FOCUSEV = [o("started", "Başladı", "Started"), o("completed", "Tamamlandı", "Completed"), o("cancelled", "İptal edildi", "Cancelled")];
const DESKEV = [o("acDisconnected", "Şarj çıkarıldı", "Charger unplugged"), o("acConnected", "Şarj takıldı", "Charger plugged in"), o("batteryLow", "Pil azaldı", "Battery low"), o("audioDeviceChanged", "Ses aygıtı değişti", "Audio device changed"), o("displayChanged", "Ekran düzeni değişti", "Display layout changed"), o("networkConnected", "İnternet erişimi geldi", "Internet access is back"), o("networkDisconnected", "İnternet erişimi gitti", "Internet access is gone")];
const UNKNOWN = [o("skip", "Dalı atla", "Skip the branch"), o("fail", "Hata olarak bildir", "Report as failure")];
const P = (key: string, tr: string, en: string, type: ParamType, extra: Partial<ParamSpec> = {}): ParamSpec => ({ key, label: l(tr, en), type, ...extra });
const proj = P("projectId", "Kayıtlı proje", "Registered project", "ref", { source: "projects" });
const ws = P("workspaceId", "Çalışma alanı", "Workspace", "ref", { source: "workspaces" });
export const DEFAULT_EXPR: Expr = { kind: "test", field: "cpuPct", cmp: { op: "lt", value: 50 }, subject: null };

export const UI: UiSpec[] = [
  // triggers
  { id: "manual", icon: "play", label: l("Elle başlat", "Manual start"), desc: l("Çalıştır düğmesi, S Command veya Home'dan siz başlatırsınız.", "You start it: Run button, S Command or Home."), params: [], make: () => ({ type: "manual" }) },
  { id: "schedule", icon: "timeline", label: l("Belirli saat", "At a time"), desc: l("Yerel saatle; yalnız S çalışırken. Kaçırılan saatler sonradan çalıştırılmaz.", "Local time; only while S runs. Missed times are not made up."), params: [P("at", "Saat", "Time", "time"), P("days", "Günler", "Days", "select", { options: DAYS }), P("date", "Tarih (tek sefer)", "Date (once)", "date", { optional: true })], make: () => ({ type: "schedule", at: "09:00", days: "weekdays", date: null }) },
  { id: "interval", icon: "refresh", label: l("Sınırlı periyodik", "Bounded interval"), desc: l("Her N dakikada, günde en fazla M kez (S çalışırken).", "Every N minutes, at most M times a day (while S runs)."), params: [P("minutes", "Aralık (dk)", "Every (min)", "number", { min: 15, max: 1440 }), P("maxPerDay", "Günlük en fazla", "Max per day", "number", { min: 1, max: 24 })], make: () => ({ type: "interval", minutes: 60, maxPerDay: 8 }) },
  { id: "cpuHigh", icon: "system", label: l("Sürekli yüksek CPU", "Sustained high CPU"), desc: l("Önbellekteki telemetriyle; veri yoksa veya eskiyse tetiklenmez.", "From cached telemetry; never fires on missing or stale data."), params: [P("pct", "Eşik (%)", "Threshold (%)", "number", { min: 50, max: 100 }), P("minutes", "Süre (dk)", "For (min)", "number", { min: 1, max: 60 })], make: () => ({ type: "cpuHigh", pct: 90, minutes: 5 }) },
  { id: "memoryHigh", icon: "system", label: l("Yüksek bellek", "High memory"), desc: l("Bellek kullanımı süre boyunca eşiğin üstündeyse.", "When memory use stays above the threshold."), params: [P("pct", "Eşik (%)", "Threshold (%)", "number", { min: 50, max: 100 }), P("minutes", "Süre (dk)", "For (min)", "number", { min: 1, max: 60 })], make: () => ({ type: "memoryHigh", pct: 85, minutes: 5 }) },
  { id: "diskLow", icon: "storage", label: l("Düşük disk alanı", "Low disk space"), desc: l("Sabit sürücülerden birinin boş alanı eşiğin altına inince.", "When a fixed drive's free space drops below the threshold."), params: [P("freePct", "Boş alan < %", "Free < %", "number", { min: 1, max: 50 })], make: () => ({ type: "diskLow", freePct: 10 }) },
  { id: "systemAlert", icon: "warning", label: l("Doğrulanmış sistem uyarısı", "Verified system alert"), desc: l("Phase 03 sağlık kurallarından yeni bir uyarı.", "A new alert from the Phase 03 health rules."), params: [P("rule", "Kural", "Rule", "select", { options: RULES })], make: () => ({ type: "systemAlert", rule: "any" }) },
  { id: "projectOpened", icon: "repo", label: l("Proje S'den açıldı", "Project opened in S"), desc: l("Bir proje S üzerinden açıldığında.", "When a project is opened through S."), params: [{ ...proj, optional: true }], make: () => ({ type: "projectOpened", projectId: null }) },
  { id: "workspaceActivated", icon: "workspaces", label: l("Çalışma alanı etkinleşti", "Workspace activated"), desc: l("Etkinleştirme sonucu bildirildiğinde.", "When an activation result is reported."), params: [{ ...ws, optional: true }, P("outcome", "Sonuç", "Result", "select", { options: OUTCOMES })], make: () => ({ type: "workspaceActivated", workspaceId: null, outcome: "any" }) },
  { id: "aiEvent", icon: "ai", label: l("Doğrulanmış AI olayı", "Verified AI event"), desc: l("Resmî hook köprüsünden gelen olay. Test olayları tetiklemez; bu akış dışarıda bir şey değiştiremez.", "From the official hook bridge. Test events never fire; this flow cannot change anything outside S."), params: [P("event", "Olay", "Event", "select", { options: AIEV }), P("provider", "Sağlayıcı", "Provider", "select", { options: PROV })], make: () => ({ type: "aiEvent", event: "completed", provider: null }) },
  { id: "aiTaskEvent", icon: "ai", label: l("AI görevi olayı", "AI task event"), desc: l("S'nin AI görev orkestratöründen gelen durum değişikliği. Bu akış dışarıda onay gerektiren bir şey değiştiremez.", "A state change from S's AI task orchestrator. This flow cannot change anything outside S that needs approval."), params: [P("event", "Olay", "Event", "select", { options: TASKEV }), P("provider", "Sağlayıcı", "Provider", "select", { options: PROV })], make: () => ({ type: "aiTaskEvent", event: "completed", provider: null }) },
  { id: "focusEvent", icon: "focus", label: l("Focus olayı", "Focus event"), desc: l("Focus oturumu başladığında, bittiğinde veya iptal edildiğinde.", "When a Focus session starts, completes or is cancelled."), params: [P("event", "Olay", "Event", "select", { options: FOCUSEV })], make: () => ({ type: "focusEvent", event: "completed" }) },
  { id: "desktopEvent", icon: "control", label: l("Masaüstü olayı", "Desktop event"), desc: l("Windows'un S'ye bildirdiği gerçek bir değişiklik: şarj, pil, ses aygıtı, ekran düzeni veya internet erişimi.", "A real change Windows reports to S: charger, battery, audio device, display layout or internet access."), params: [P("event", "Olay", "Event", "select", { options: DESKEV })], make: () => ({ type: "desktopEvent", event: "acDisconnected" }) },
  // condition
  { id: "condition", icon: "filter", label: l("Koşul", "Condition"), desc: l("Tipli veri alanı; erişilemeyen veya eski veri bilinmiyor sayılır, asla 0 değil.", "Typed data field; unavailable or stale data is unknown, never 0."), params: [P("expr", "Koşul", "Condition", "cond"), P("waitS", "Bekleme (sn)", "Wait (s)", "number", { min: 0, max: 600 }), P("onUnknown", "Veri yoksa", "If data is unknown", "select", { options: UNKNOWN })], make: () => ({ type: "condition", expr: DEFAULT_EXPR, waitS: 0, onUnknown: "skip" }) },
  // flow
  { id: "delay", icon: "clock", label: l("Bekle", "Wait"), desc: l("Belirli süre bekler (iptal edilebilir).", "Waits for a while (cancellable)."), params: [P("seconds", "Süre (sn)", "Seconds", "number", { min: 1, max: 3600 })], make: () => ({ type: "delay", seconds: 60 }) },
  { id: "approval", icon: "permission", label: l("Onay iste", "Ask for approval"), desc: l("Devam etmeden önce sizden tek kullanımlık onay ister.", "Asks you for a single-use approval before continuing."), params: [], make: () => ({ type: "approval" }) },
  { id: "success", icon: "ok", label: l("Başarı", "Success"), desc: l("Akış başarıyla biter.", "The flow ends successfully."), params: [], make: () => ({ type: "success" }) },
  { id: "failure", icon: "error", label: l("Hata", "Failure"), desc: l("Açık hata dalı: akış başarısız biter.", "Explicit failure branch: the flow ends as failed."), params: [], make: () => ({ type: "failure" }) },
  { id: "end", icon: "stop", label: l("Bitir", "End"), desc: l("Dal burada biter.", "The branch ends here."), params: [], make: () => ({ type: "end" }) },
  // actions
  { id: "notify", icon: "info", label: l("S bildirimi", "S notification"), desc: l("S içinde bildirim gösterir.", "Shows a notification inside S."), params: [P("text", "Metin", "Text", "text")], make: () => ({ type: "notify", text: "" }) },
  { id: "activityLog", icon: "timeline", label: l("Aktivite kaydı", "Activity record"), desc: l("Çalıştırma geçmişine ve S aktivitesine kayıt.", "A record in the run history and S activity."), params: [P("text", "Metin", "Text", "text")], make: () => ({ type: "activityLog", text: "" }) },
  { id: "openScreen", icon: "home", label: l("S ekranı aç", "Open an S screen"), desc: l("S içinde bir ekrana geçer.", "Switches to a screen inside S."), params: [P("screen", "Ekran", "Screen", "select", { options: SCREENS })], make: () => ({ type: "openScreen", screen: "home" }) },
  { id: "openProject", icon: "repo", label: l("Kayıtlı projeyi aç", "Open registered project"), desc: l("Proje ayrıntılarını S içinde açar.", "Opens the project's details in S."), params: [proj], make: () => ({ type: "openProject", projectId: "" }) },
  { id: "openProjectFolder", icon: "folder", label: l("Proje klasörünü aç", "Open project folder"), desc: l("Explorer'da açar; her çalıştırmada onay ister.", "Opens it in Explorer; asks for approval on every run."), params: [proj], make: () => ({ type: "openProjectFolder", projectId: "" }) },
  { id: "openIde", icon: "code", label: l("Desteklenen IDE'de aç", "Open in a supported IDE"), desc: l("Phase 04 başlatıcısıyla; her çalıştırmada onay ister.", "Through the Phase 04 launcher; asks for approval on every run."), params: [proj, P("tool", "Araç", "Tool", "select", { options: IDES })], make: () => ({ type: "openIde", projectId: "", tool: "vsCode" }) },
  { id: "openApp", icon: "app", label: l("Kayıtlı uygulamayı aç", "Open registered app"), desc: l("Kayıtlı uygulama listesinden; AI araçları hariç; onay ister.", "From the registered list; AI tools excluded; asks for approval."), params: [P("appKey", "Uygulama", "App", "ref", { source: "apps" })], make: () => ({ type: "openApp", appKey: "" }) },
  { id: "workspacePrepare", icon: "workspaces", label: l("Çalışma alanı planı", "Prepare workspace plan"), desc: l("Etkinleştirme planını hazırlar; hiçbir şey açmaz.", "Prepares the activation plan; opens nothing."), params: [ws], make: () => ({ type: "workspacePrepare", workspaceId: "" }) },
  { id: "workspaceApply", icon: "workspaces", label: l("Çalışma alanını etkinleştir", "Activate workspace"), desc: l("Planı gösterir, onayınızla uygular. Geri alma yoktur.", "Shows the plan and applies it after your approval. There is no undo."), params: [ws], make: () => ({ type: "workspaceApply", workspaceId: "" }) },
  { id: "focusStart", icon: "focus", label: l("Focus başlat", "Start Focus"), desc: l("Çalışan bir oturumu kesmez.", "Never interrupts a running session."), params: [P("preset", "Düzen", "Preset", "select", { options: PRESETS })], make: () => ({ type: "focusStart", preset: "25/5" }) },
  { id: "focusStop", icon: "pause", label: l("Focus durdur", "Stop Focus"), desc: l("Çalışan Focus oturumunu bitirir.", "Ends the running Focus session."), params: [], make: () => ({ type: "focusStop" }) },
  { id: "openKnowledgeDoc", icon: "knowledge", label: l("Knowledge belgesini aç", "Open Knowledge document"), desc: l("Yetkilendirilmiş kaynaktaki belgeyi kimliğiyle açar; onay ister.", "Opens a document from an authorised source by id; asks for approval."), params: [P("docId", "Belge kimliği", "Document id", "number", { min: 1, max: 4294967295 })], make: () => ({ type: "openKnowledgeDoc", docId: 0 }) },
  { id: "storageScan", icon: "storage", label: l("Depolama taraması", "Storage scan"), desc: l("İzinli kökte salt okunur tarama; onay ister. Silme yok.", "Read-only scan of a granted root; asks for approval. No deletion."), params: [P("rootId", "Kök", "Root", "ref", { source: "roots" })], make: () => ({ type: "storageScan", rootId: 0 }) },
  { id: "runProfile", icon: "terminal", label: l("Çalıştırma profilini başlat", "Start run profile"), desc: l("Geliştirici Merkezi'nde onayladığınız profili başlatır; her çalıştırmada onay ister.", "Starts a profile you confirmed in the Developer Hub; asks for approval on every run."), params: [P("profileId", "Profil", "Profile", "ref", { source: "profiles" })], make: () => ({ type: "runProfile", profileId: "" }) },
  { id: "systemSummary", icon: "system", label: l("Sistem özeti", "System summary"), desc: l("Önbellekteki CPU/RAM ve en çok bellek kullananları bildirir. İşlem kapatmaz.", "Reports cached CPU/RAM and top memory users. Ends no process."), params: [], make: () => ({ type: "systemSummary" }) },
  { id: "storageSummary", icon: "storage", label: l("Depolama özeti", "Storage summary"), desc: l("Sabit sürücülerin boş alanını bildirir.", "Reports free space of fixed drives."), params: [], make: () => ({ type: "storageSummary" }) },
  // Phase 14 — Windows Control Engine
  { id: "setVolume", icon: "control", label: l("Sesi ayarla", "Set volume"), desc: l("Varsayılan çıkış aygıtının sesini ayarlar; her çalıştırmada onay ister.", "Sets the default output volume; asks for approval on every run."), params: [P("percent", "Ses (%)", "Volume (%)", "number", { min: 0, max: 100 })], make: () => ({ type: "setVolume", percent: 30 }) },
  { id: "pauseMedia", icon: "pause", label: l("Medyayı duraklat", "Pause media"), desc: l("Çalan medya oturumunu duraklatır (varsa); her çalıştırmada onay ister.", "Pauses the playing media session (if any); asks for approval on every run."), params: [], make: () => ({ type: "pauseMedia" }) },
  { id: "setBrightness", icon: "control", label: l("Parlaklığı ayarla", "Set brightness"), desc: l("Windows'un izin verdiği ekranlarda parlaklığı ayarlar; her çalıştırmada onay ister.", "Sets brightness on displays Windows lets S control; asks for approval on every run."), params: [P("percent", "Parlaklık (%)", "Brightness (%)", "number", { min: 0, max: 100 })], make: () => ({ type: "setBrightness", percent: 50 }) },
  { id: "lockComputer", icon: "permission", label: l("Bilgisayarı kilitle", "Lock the computer"), desc: l("Oturumu kilitler; her çalıştırmada onay ister. Kapatma, yeniden başlatma ve uyku iş akışlarında yoktur.", "Locks the session; asks for approval on every run. Shutdown, restart and sleep do not exist in workflows."), params: [], make: () => ({ type: "lockComputer" }) },
];
export const ui = (id: string): UiSpec => UI.find((s) => s.id === id) ?? UI[0];

// ── conditions (a single typed test; AND/OR/NOT trees from templates are shown read-only) ──
export const FIELDS: { v: Field; l: L; ty: "number" | "bool" | "text"; subject?: boolean }[] = [
  { v: "cpuPct", l: l("CPU %", "CPU %"), ty: "number" }, { v: "memoryUsedPct", l: l("Bellek %", "Memory %"), ty: "number" },
  { v: "memoryAvailableGb", l: l("Boş bellek (GB)", "Available memory (GB)"), ty: "number" }, { v: "diskFreePct", l: l("En düşük boş disk %", "Lowest free disk %"), ty: "number" },
  { v: "hour", l: l("Saat (0–23)", "Hour (0–23)"), ty: "number" }, { v: "weekday", l: l("Gün (1=Pzt)", "Weekday (1=Mon)"), ty: "number" },
  { v: "aiWaitingSessions", l: l("Onay bekleyen AI oturumu", "AI sessions waiting"), ty: "number" }, { v: "aiWorkingSessions", l: l("Çalışan AI oturumu", "AI sessions working"), ty: "number" },
  { v: "focusState", l: l("Focus durumu", "Focus state"), ty: "text" }, { v: "projectGitDirty", l: l("Projede değişiklik var", "Project has changes"), ty: "bool", subject: true },
  { v: "projectGitBranch", l: l("Proje dalı", "Project branch"), ty: "text", subject: true }, { v: "projectRunning", l: l("Proje çalışıyor (doğrulanmış)", "Project running (verified)"), ty: "bool", subject: true },
  { v: "workspaceActivating", l: l("Çalışma alanı etkinleşiyor", "Workspace activating"), ty: "bool" },
];
export const OPS: { v: Cmp["op"]; l: L; ty: ("number" | "bool" | "text")[] }[] = [
  { v: "gt", l: l(">", ">"), ty: ["number"] }, { v: "lt", l: l("<", "<"), ty: ["number"] }, { v: "between", l: l("arasında", "between"), ty: ["number"] },
  { v: "eq", l: l("=", "="), ty: ["number", "bool", "text"] }, { v: "ne", l: l("≠", "≠"), ty: ["number", "bool", "text"] }, { v: "contains", l: l("içerir", "contains"), ty: ["text"] },
  { v: "isAvailable", l: l("erişilebilir", "is available"), ty: ["number", "bool", "text"] }, { v: "isUnavailable", l: l("erişilemez", "is unavailable"), ty: ["number", "bool", "text"] },
];
export const fieldTy = (f: Field) => FIELDS.find((x) => x.v === f)?.ty ?? "number";

/** Build a typed comparison from the panel's raw inputs (the backend validates again). */
export function makeCmp(op: Cmp["op"], ty: "number" | "bool" | "text", a: string, b: string): Cmp {
  const n = (s: string) => (Number.isFinite(Number(s)) && s.trim() !== "" ? Number(s) : 0);
  const val = ty === "number" ? n(a) : ty === "bool" ? a === "true" : a.slice(0, 60);
  switch (op) {
    case "gt": return { op, value: n(a) }; case "lt": return { op, value: n(a) };
    case "between": return { op, lo: n(a), hi: n(b) };
    case "contains": return { op, text: a.slice(0, 60) };
    case "eq": return { op, value: val }; case "ne": return { op, value: val };
    default: return { op } as Cmp;
  }
}
