// Phase 01B.3 — strings the always-loaded shell needs (Dock, S Command, S Island, Home, titles).
// Screen-only strings live in i18n-{au,tl,fo,as,se}.ts and are registered when their lazy screen loads.
type Dict = Record<string, string>;
export const trProd: Dict = {
  "nav.automations": "Otomasyonlar", "au.title": "Automation Studio", "au.risk.read": "Salt okunur", "au.risk.low": "Düşük risk", "au.risk.confirm": "Onay gerekir", "au.risk.privileged": "Yetkili",
  "au.risk.read.d": "Yalnız okur; hiçbir şeyi değiştirmez.", "au.risk.low.d": "Geri alınabilir, yerel bir değişiklik yapar (uygulama açmak gibi).",
  "au.risk.confirm.d": "Dosya yazar, servis durdurur veya tarama ister: her çalıştırmada önizleme ve onay gerekir.",
  "au.risk.privileged.d": "Yönetici yetkisi gerektirir. S yönetici yetkisi istemez; bu düğüm içeren akış çalıştırılamaz.", "au.step.pending": "Sırada", "au.step.running": "Çalışıyor",
  "au.step.ok": "Tamam", "au.step.skipped": "Atlandı", "au.step.failed": "Başarısız", "au.step.blocked": "Engellendi", "au.step.stopped": "Durduruldu", "au.done": "Bitti", "au.rs.running": "Çalışıyor",
  "au.rs.succeeded": "Başarılı", "au.rs.failed": "Hatalı", "au.rs.stopped": "Durduruldu", "au.rs.blocked": "Engellendi",
  "au.confirmNote": "Prototip: hiçbir dosya yazılmaz, servis durdurulmaz, tarama yapılmaz.", "au.cancelled": "Çalıştırma iptal edildi", "isl.automation": "Otomasyon",
  "isl.automation.v": "{s}/{n} adım", "isl.automation.d": "Bir otomasyon simülasyonu çalışıyor.", "isl.automation.idle": "Çalışan otomasyon yok", "nav.timeline": "Zaman çizelgesi", "nav.focus": "Odak",
  "nav.assistant": "Asistan", "dock.more": "Diğer modüller ({n})", "cmd.group.prod": "Üretkenlik", "cmd.p.focus25": "Focus 25/5 başlat", "cmd.p.focus50": "Focus 50/10 başlat",
  "cmd.p.focusPause": "Focus'u duraklat", "cmd.p.focusResume": "Focus'a devam et", "cmd.p.focusEnd": "Focus oturumunu bitir", "cmd.p.sharedTimer": "Ortak zamanlayıcı · Home, Island, Timeline",
  "cmd.p.autoTpl": "Otomasyon şablonunu aç: Geliştirme başlangıcı", "cmd.p.autoRuns": "Otomasyon çalıştırma geçmişi", "cmd.p.tlToday": "Bugünkü zaman çizelgesi",
  "cmd.p.tlWeek": "Haftalık değerlendirme", "cmd.p.asRam": "Bilgisayarım neden fazla RAM kullanıyor?", "cmd.p.seIsland": "S Island tercihleri", "set.all": "Tüm ayarlar",
  "set.resetDone": "Prototip verisi sıfırlandı", "tl.title": "Digital History", "tl.project": "Proje", "fo.kicker": "Deep Work Space", "fo.ph.work": "Çalışma", "fo.ph.break": "Mola",
  "fo.st.idle": "Hazır", "fo.st.running": "{phase} sürüyor", "fo.st.paused": "{phase} duraklatıldı", "fo.st.workDone": "Çalışma bloğu tamamlandı", "fo.st.breakDone": "Mola bitti",
  "fo.chip.running": "Odak · {phase}", "fo.chip.paused": "Odak duraklatıldı", "fo.chip.workDone": "Odak bloğu tamamlandı", "fo.chip.breakDone": "Mola bitti", "as.title": "S Intelligence",
  "as.noLlm": "Dil modeli bağlı değil", "se.kicker": "Control Preferences", "se.s.keyboard": "Klavye ve kısayollar",
};
export const enProd: Dict = {
  "nav.automations": "Automations", "au.title": "Automation Studio", "au.risk.read": "Read-only", "au.risk.low": "Low risk", "au.risk.confirm": "Confirmation required",
  "au.risk.privileged": "Privileged", "au.risk.read.d": "Only reads; changes nothing.", "au.risk.low.d": "Makes a local, reversible change (such as opening an app).",
  "au.risk.confirm.d": "Writes a file, stops a service or requests a scan: every run needs a preview and your approval.",
  "au.risk.privileged.d": "Needs administrator rights. S never asks for them; a flow containing this node cannot run.", "au.step.pending": "Queued", "au.step.running": "Running", "au.step.ok": "Done",
  "au.step.skipped": "Skipped", "au.step.failed": "Failed", "au.step.blocked": "Blocked", "au.step.stopped": "Stopped", "au.done": "Done", "au.rs.running": "Running", "au.rs.succeeded": "Succeeded",
  "au.rs.failed": "Failed", "au.rs.stopped": "Stopped", "au.rs.blocked": "Blocked", "au.confirmNote": "Prototype: no file is written, no service stopped, no scan run.", "au.cancelled": "Run cancelled",
  "isl.automation": "Automation", "isl.automation.v": "step {s}/{n}", "isl.automation.d": "An automation simulation is running.", "isl.automation.idle": "No automation running",
  "nav.timeline": "Timeline", "nav.focus": "Focus", "nav.assistant": "Assistant", "dock.more": "More modules ({n})", "cmd.group.prod": "Productivity", "cmd.p.focus25": "Start Focus 25/5",
  "cmd.p.focus50": "Start Focus 50/10", "cmd.p.focusPause": "Pause Focus", "cmd.p.focusResume": "Resume Focus", "cmd.p.focusEnd": "End the Focus session",
  "cmd.p.sharedTimer": "Shared timer · Home, Island, Timeline", "cmd.p.autoTpl": "Open automation template: Development Startup", "cmd.p.autoRuns": "Automation run history",
  "cmd.p.tlToday": "Today's timeline", "cmd.p.tlWeek": "Weekly review", "cmd.p.asRam": "Why is my computer using so much RAM?", "cmd.p.seIsland": "S Island preferences", "set.all": "All settings",
  "set.resetDone": "Prototype data reset", "tl.title": "Digital History", "tl.project": "Project", "fo.kicker": "Deep Work Space", "fo.ph.work": "Work", "fo.ph.break": "Break", "fo.st.idle": "Ready",
  "fo.st.running": "{phase} in progress", "fo.st.paused": "{phase} paused", "fo.st.workDone": "Work block complete", "fo.st.breakDone": "Break over", "fo.chip.running": "Focus · {phase}",
  "fo.chip.paused": "Focus paused", "fo.chip.workDone": "Focus block complete", "fo.chip.breakDone": "Break over", "as.title": "S Intelligence", "as.noLlm": "No language model connected",
  "se.kicker": "Control Preferences", "se.s.keyboard": "Keyboard & shortcuts",
};
