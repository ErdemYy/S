// Phase 10 — Focus Studio, Timeline & privacy strings (tr + en together). Lazy: registered by the chunks that use them.
import { addDict } from "./i18n";
addDict({
  "fo.p.90_15": "90 / 15", "fo.complete": "Tamamla", "fo.extend": "+{m} dk", "fo.suspended": "Bilgisayar uykudaydı; o süre sayılmadı. Hazır olduğunda devam et.",
  "fs.goal": "Bugünkü odak", "fs.noGoal": "hedef yok", "fs.goalSet": "Günlük hedef", "fs.goalNote": "Yalnız S'nin Focus oturumlarında gözlenen çalışma süresi.",
  "fs.plan": "Günün planı", "fs.planEmpty": "Bugün için plan yok.", "fs.planPh": "Plan başlığı", "fs.add": "Ekle", "fs.done": "Bitti", "fs.delete": "Sil",
  "fs.ps.done": "Bitti", "fs.ps.cancelled": "İptal", "fs.ps.planned": "Planlı",
  "fs.m.pomodoro": "Pomodoro 25", "fs.m.deep": "Derin 50", "fs.m.extended": "Uzun 90", "fs.m.open": "Açık", "fs.m.custom": "Özel",
  "fs.sessions": "Bugünkü oturumlar", "fs.sessionsEmpty": "Bugün henüz Focus oturumu yok.", "fs.toTimeline": "Timeline'da gör",
  "fs.ss.completed": "tamamlandı", "fs.ss.cancelled": "erken bitti", "fs.ss.interrupted": "kesildi", "fs.ss.running": "sürüyor", "fs.ss.paused": "duraklatıldı", "fs.ss.break": "molada",
  "fs.unavailable": "Focus verisi okunamadı.", "as.ctxToday": "Bugün Focus", "at.live.g.focus": "Focus (bugün)", "fs.pd.title": "Focus", "fs.pd.week": "Son 7 gün: {m} dk gözlenen çalışma · {n} tamamlanan blok", "fs.pd.start": "Bu proje için Focus başlat", "as.ctxTodayV": "{n} oturum · {m} dk (salt okunur)",
  "errors.activity.invalid": "Geçersiz girdi.", "errors.activity.notFound": "Kayıt bulunamadı.", "errors.activity.confirmInvalid": "Onay geçersiz veya süresi doldu; yeniden önizleyin.",
  "errors.activity.noDatabase": "Veritabanı kullanılamıyor.", "errors.activity.db": "Etkinlik verisi okunamadı.", "errors.activity.unsupported": "Bu sistemde desteklenmiyor.",
  "errors.focus.busy": "Zaten bir Focus bloğu sürüyor.", "errors.focus.state": "Bu işlem şu anki Focus durumunda yapılamaz.", "errors.focus.unavailable": "Focus motoruna ulaşılamadı.",
}, {
  "fo.p.90_15": "90 / 15", "fo.complete": "Complete", "fo.extend": "+{m} min", "fo.suspended": "The computer was asleep; that time was not counted. Resume when you are ready.",
  "fs.goal": "Today's focus", "fs.noGoal": "no goal", "fs.goalSet": "Daily goal", "fs.goalNote": "Only work time observed in S's Focus sessions.",
  "fs.plan": "Today's plan", "fs.planEmpty": "No plan for today.", "fs.planPh": "Plan title", "fs.add": "Add", "fs.done": "Done", "fs.delete": "Delete",
  "fs.ps.done": "Done", "fs.ps.cancelled": "Cancelled", "fs.ps.planned": "Planned",
  "fs.m.pomodoro": "Pomodoro 25", "fs.m.deep": "Deep 50", "fs.m.extended": "Extended 90", "fs.m.open": "Open", "fs.m.custom": "Custom",
  "fs.sessions": "Today's sessions", "fs.sessionsEmpty": "No Focus session yet today.", "fs.toTimeline": "See in Timeline",
  "fs.ss.completed": "completed", "fs.ss.cancelled": "ended early", "fs.ss.interrupted": "interrupted", "fs.ss.running": "running", "fs.ss.paused": "paused", "fs.ss.break": "on break",
  "fs.unavailable": "Focus data could not be read.", "as.ctxToday": "Focus today", "at.live.g.focus": "Focus (today)", "fs.pd.title": "Focus", "fs.pd.week": "Last 7 days: {m} min observed work · {n} completed blocks", "fs.pd.start": "Start Focus for this project", "as.ctxTodayV": "{n} sessions · {m} min (read-only)",
  "errors.activity.invalid": "Invalid input.", "errors.activity.notFound": "Record not found.", "errors.activity.confirmInvalid": "The confirmation is invalid or expired; preview again.",
  "errors.activity.noDatabase": "The database is unavailable.", "errors.activity.db": "Activity data could not be read.", "errors.activity.unsupported": "Not supported on this system.",
  "errors.focus.busy": "A Focus block is already running.", "errors.focus.state": "This is not possible in the current Focus state.", "errors.focus.unavailable": "The Focus engine could not be reached.",
});
