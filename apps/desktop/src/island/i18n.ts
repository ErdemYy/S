// Phase 13 — native S Island / Dock strings (tr + en together). The Island page is a separate, lightweight entry:
// it does not load the main window's dictionaries. Keys produced by Rust notices (`isl.n.*`) and the Phase 13
// Assistant plan keys the Island can show are here too; a key missing in one language fails tests/unit.
import { CTL_TR, CTL_EN } from "../core/i18n-ctl-data";
import { ORCH_ASL_TR, ORCH_ASL_EN } from "../core/i18n-orch-asl";
import { VOICE_TR, VOICE_EN } from "../core/i18n-voice-data";

const TR: Record<string, string> = {
  "nisl.asst.new": "Yeni soru", "nisl.asst.continue": "S'de devam et",
  "nisl.pi.label": "Kişisel", "nisl.pi.off": "Personal Intelligence kapalı.", "nisl.pi.none": "Kişisel özet okunamadı.", "nisl.pi.brief": "Bugünün öncelikleri", "nisl.pi.resume": "Devam et",
  "nisl.pi.goals": "Açık hedefler", "nisl.pi.suggestions": "Öneriler", "nisl.pi.ai": "Onay bekleyen AI görevi", "nisl.pi.note": "Yalnız sayılar gösterilir; ayrıntı S'de açılır. Island kişisel katmanını Personal Intelligence › Gizlilik'te kapatabilirsiniz.",
  "nisl.label": "S Island", "nisl.expand": "Island'ı genişlet", "nisl.collapse": "Daralt", "nisl.pin": "Bu etkinliği sabitle", "nisl.unpin": "Sabitlemeyi kaldır",
  "nisl.hide": "Island'ı gizle", "nisl.openS": "S'de aç", "nisl.idle": "S", "nisl.quick": "Kontroller", "nisl.dismiss": "Kapat",
  "nisl.task.n": "{n} AI görevi", "nisl.task.running": "çalışıyor", "nisl.task.starting": "başlıyor", "nisl.task.preparingWorkspace": "hazırlanıyor", "nisl.task.waitingForUser": "seni bekliyor", "nisl.task.queued": "kuyrukta", "nisl.task.waitingForDependency": "bağımlılık bekliyor", "nisl.task.awaitingApproval": "onay bekliyor",
  "nisl.task.cancel": "İptal et", "nisl.task.cancelling": "iptal ediliyor", "nisl.task.title": "S'nin başlattığı AI görevleri", "nisl.task.note": "Başlık, istem ve sonuçlar burada gösterilmez.",
  "nisl.k.vision": "S Vision", "nisl.vis.idle": "Hazır", "nisl.vis.capturing": "Yakalanıyor", "nisl.vis.reviewing": "İnceleniyor", "nisl.vis.ocr": "Metin okunuyor", "nisl.vis.approval": "Onay gerekiyor", "nisl.vis.analyzing": "Analiz ediliyor", "nisl.vis.completed": "Tamamlandı", "nisl.vis.cancelled": "İptal edildi", "nisl.vis.error": "Hata", "nisl.vis.region": "Alan seç", "nisl.vis.approveInS": "Gönderilecek görüntüyü görmek ve onaylamak için S'yi açın.", "vis.cancel.isl": "İptal", "isl.n.visionDone": "Görsel analiz tamamlandı", "isl.n.visionFailed": "S Vision adımı başarısız", "isl.n.browserDownload": "S Browser: indirme tamamlandı", "isl.n.researchDone": "Araştırma bitti", "isl.n.researchFailed": "Araştırma başarısız", "isl.n.noteDone": "Note Studio: işlem tamamlandı", "isl.n.noteFailed": "Note Studio: kaydetme veya aktarma hatası", "isl.n.sessionDone": "Çalışma oturumu hazır", "isl.n.sessionFailed": "Çalışma oturumu hazırlanamadı",
  "nisl.k.approval": "Onay", "nisl.k.alert": "Uyarı", "nisl.k.focus": "Focus", "nisl.k.automation": "Otomasyon", "nisl.k.ai": "AI", "nisl.k.media": "Medya", "nisl.k.voice": "Ses",
  "nisl.approval.v": "{n} onay bekliyor", "nisl.approval.auto": "Otomasyon onayı: {n}", "nisl.approval.asst": "Asistan onay kartı: {n}",
  "nisl.approval.note": "Onaylar S'nin ilgili ekranında, aynı güvenlik kontrolleriyle verilir.",
  "nisl.alert.v": "{n} sistem uyarısı",
  "nisl.focus.run": "Focus", "nisl.focus.paused": "Duraklatıldı", "nisl.focus.break": "Mola", "nisl.focus.left": "kalan", "nisl.focus.elapsed": "geçen",
  "nisl.focus.pause": "Duraklat", "nisl.focus.resume": "Devam", "nisl.focus.breakStart": "Mola ver", "nisl.focus.skip": "Molayı atla", "nisl.focus.complete": "Tamamla",
  "nisl.auto.steps": "{n} adım", "nisl.auto.failed": "{n} adım hatalı", "nisl.auto.cancel": "İptal et", "nisl.auto.more": "+{n} çalışıyor",
  "nisl.ai.working": "çalışıyor", "nisl.ai.waitingForUser": "senin yanıtını bekliyor", "nisl.ai.others": "+{n} oturum", "nisl.ai.observed": "Yalnız gözlemlenen hook olayları",
  "nisl.media.playing": "Çalıyor", "nisl.media.paused": "Duraklatıldı", "nisl.media.stopped": "Durdu", "nisl.media.changing": "Değişiyor", "nisl.media.opened": "Hazır", "nisl.media.closed": "Kapandı",
  "nisl.media.play": "Oynat", "nisl.media.pause": "Duraklat", "nisl.media.next": "Sonraki", "nisl.media.prev": "Önceki", "nisl.media.shuffle": "Karıştır", "nisl.media.repeat": "Tekrarla",
  "nisl.media.seek": "Konum", "nisl.media.session": "Medya oturumu", "nisl.media.none": "Çalan medya yok", "nisl.media.off": "Medya bilgisi kapalı",
  "nisl.media.private": "Gizlilik modu: parça bilgisi gizli", "nisl.media.unknownTitle": "Bilinmeyen parça",
  "nisl.viz.label": "Sistem çıkışı görselleştirici (gerçek ses analizi)", "nisl.viz.decor": "Dekoratif simge — ses analizi kapalı",
  "nisl.vol.label": "Sistem sesi", "nisl.vol.mute": "Sesi kapat", "nisl.vol.unmute": "Sesi aç", "nisl.vol.device": "Çıkış aygıtı", "nisl.vol.unknown": "Ses seviyesi okunamadı",
  "nisl.bat.label": "Pil", "nisl.bat.charging": "Şarj oluyor", "nisl.bat.ac": "Prize takılı", "nisl.bat.battery": "Pilde", "nisl.bat.left": "~{t} kaldı", "nisl.bat.saver": "Pil tasarrufu açık", "nisl.bat.unknown": "bilinmiyor",
  "nisl.sys.cpu": "CPU", "nisl.sys.mem": "Bellek", "nisl.sys.disk": "Disk", "nisl.sys.unknown": "—", "nisl.sys.label": "Sistem",
  "nisl.ws.label": "Çalışma alanı", "nisl.ws.none": "Etkin çalışma alanı yok", "nisl.proj.last": "Son proje",
  "nisl.asst.label": "Asistan", "nisl.asst.ph": "Asistan'a yaz… (ör. Claude'u başlat, sesi yüzde 30 yap)", "nisl.asst.send": "Gönder", "nisl.asst.asked": "Soru:",
  "nisl.asst.thinking": "Yanıt hazırlanıyor…", "nisl.asst.ready": "Yanıt hazır.", "nisl.asst.open": "Asistan'da aç", "nisl.asst.consent": "Bu istek dış bir sağlayıcıya gidecek; önizleme ve onay için Asistan'da aç.",
  "nisl.asst.approve": "Onayla", "nisl.asst.reject": "Reddet", "nisl.asst.done": "Tamamlandı", "nisl.asst.failed": "Yapılamadı", "nisl.asst.err": "İstek gönderilemedi",
  "nisl.notif.label": "Bildirimler", "nisl.notif.note": "Bildirimler yalnız bu Island'da gösterilir; Windows bildirim merkezine gönderilmez.",
  "nisl.err": "İşlem yapılamadı", "nisl.err.stale": "Bu medya oturumu artık yok", "nisl.err.unsupported": "Bu oturum bu kontrolü desteklemiyor",
  "nisl.fallback": "Seçili monitör bulunamadı; birincil monitör kullanılıyor",
  // notices (keys from the Rust hub)
  "dev.runw.projectCode": "Proje klasöründeki kod sizin Windows haklarınızla çalışır. Yalnız güvendiğiniz projelerde onaylayın.",
  "isl.n.devDone": "Geliştirme işlemi bitti", "isl.n.devFailed": "Geliştirme işlemi başarısız", "isl.n.devStopped": "Servis durdu", "asl.plan.open_terminal": "Terminal aç", "asl.plan.run_dev_profile": "Çalıştırma profilini başlat", "asl.w.terminal": "Terminal sizin Windows haklarınızla çalışır; içine yalnız siz yazarsınız.",
  "isl.n.focusDone": "Focus tamamlandı", "isl.n.breakDone": "Mola bitti", "isl.n.autoDone": "Otomasyon tamamlandı", "isl.n.autoFailed": "Otomasyon başarısız",
  "isl.n.approval": "Onay bekleyen işlem var", "isl.n.aiDone": "AI oturumu tamamlandı", "isl.n.aiFailed": "AI oturumu hata bildirdi", "isl.n.aiWaiting": "AI senin yanıtını bekliyor",
  "isl.n.alert": "Sistem uyarısı", "isl.n.charging": "Şarj başladı", "isl.n.unplugged": "Şarj kablosu çıkarıldı", "isl.n.batteryFull": "Pil doldu", "isl.n.batteryLow": "Pil azaldı",
  "isl.n.devConnected": "Ses aygıtı bağlandı", "isl.n.devRemoved": "Ses aygıtı ayrıldı", "isl.n.devDefault": "Varsayılan ses aygıtı değişti", "isl.n.volume": "Ses", "isl.n.brightness": "Parlaklık", "isl.n.screenshot": "Ekran görüntüsü panoda", "isl.n.powerPending": "Bekleyen güç işlemi", "isl.n.network": "Ağ değişti", "isl.n.displayPending": "Ekran ayarı 15 sn içinde geri alınacak", "isl.n.controlDone": "Tamamlandı", "isl.n.remotePairing": "Yeni cihaz eşleştirmek istiyor", "isl.n.remoteConnected": "Uzak cihaz bağlandı", "isl.n.remoteApproval": "Uzak onay istendi", "isl.n.remoteDone": "Uzak komut tamamlandı", "isl.n.remoteRevoked": "Uzak cihaz erişimi kaldırıldı", "isl.n.backupDone": "S Backup tamamlandı", "isl.n.backupFailed": "S Backup başarısız", "isl.n.backupAttention": "S Backup ilginizi bekliyor", "nisl.ctl.brightness": "Parlaklık", "nisl.ctl.wifi": "Wi-Fi", "nisl.ctl.bluetooth": "Bluetooth", "nisl.ctl.screenshot": "Ekran görüntüsü", "nisl.ctl.toClipboard": "Panoya al", "nisl.ctl.on": "Açık", "nisl.ctl.off": "Kapalı", "nisl.ctl.turnOn": "Aç…", "nisl.ctl.turnOff": "Kapat…", "nisl.ctl.reading": "Okunuyor…", "nisl.ctl.noBrightness": "Bu ekranda parlaklık değiştirilemiyor", "nisl.ctl.approve": "Onay", "nisl.ctl.needs": "Bu değişiklik onay istiyor", "nisl.ctl.highRisk": "Yüksek riskli: bağlantılar kesilebilir", "ctl.w.remote": "Etkin uzak bağlantılar ve indirmeler kesilebilir.", "isl.n.muted": "Ses kapalı",
  // health rules (System alerts)
  "nisl.rule.ram": "Bellek kullanımı yüksek", "nisl.rule.cpu": "CPU kullanımı yüksek", "nisl.rule.disk": "Disk alanı azaldı", "nisl.rule.other": "Sistem uyarısı",
  // Dock
  "dock.label": "S Dock", "dock.m.home": "Ana alan", "dock.m.projects": "Projeler", "dock.m.workspaces": "Çalışma alanları", "dock.m.system": "Sistem", "dock.m.ai": "AI Center", "dock.m.control": "Kontrol Merkezi", "dock.m.intelligence": "Kişisel Zekâ", "dock.m.knowledge": "Knowledge", "dock.m.atlas": "Atlas", "dock.m.center": "Merkez",
  "dock.m.assistant": "Asistan", "dock.m.focus": "Focus", "dock.m.settings": "Ayarlar", "dock.launchFailed": "Başlatılamadı",
  // Phase 13 Assistant plan / result keys the Island can show
  "asl.plan.launch_application": "Uygulamayı başlat", "asl.plan.control_media": "Medya kontrolü", "asl.plan.set_system_volume": "Sistem sesi",
  "asl.plan.open_registered_project": "Proje klasörünü aç", "asl.plan.start_focus": "Focus başlat", "asl.plan.pause_focus": "Focus'u duraklat", "asl.plan.resume_focus": "Focus'a devam et", "asl.plan.stop_focus": "Focus'u bitir",
  "asl.r.app": "Uygulama", "asl.r.project": "Proje", "asl.r.action": "Eylem", "asl.r.device": "Aygıt", "asl.r.volume": "Ses", "asl.r.mute": "Sessiz", "asl.r.done": "Sonuç", "asl.r.verify": "Doğrulama",
  "asl.act.launch": "Başlatılacak (S uygulamaya komut veya prompt göndermez)", "asl.act.launched": "Başlatıldı", "asl.act.media": "Medya komutu gönderildi", "asl.act.volume": "Ses ayarlandı",
  "asl.v.running": "Süreç çalışıyor", "asl.v.exited": "Süreç hemen kapandı — uygulamayı kontrol et", "asl.v.on": "açık", "asl.v.off": "kapalı",
  "asl.media.play": "Oynat", "asl.media.pause": "Duraklat", "asl.media.next": "Sonraki parça", "asl.media.previous": "Önceki parça",
  "asl.w.noPrompt": "S yalnız aracı başlatır; ona prompt göndermez.",
};

const EN: Record<string, string> = {
  "nisl.asst.new": "New question", "nisl.asst.continue": "Continue in S",
  "nisl.pi.label": "Personal", "nisl.pi.off": "Personal Intelligence is off.", "nisl.pi.none": "The personal summary cannot be read.", "nisl.pi.brief": "Today's priorities", "nisl.pi.resume": "Resume",
  "nisl.pi.goals": "Open goals", "nisl.pi.suggestions": "Suggestions", "nisl.pi.ai": "AI task awaiting approval", "nisl.pi.note": "Only counts are shown; details open in S. Turn the Island personal layer off in Personal Intelligence › Privacy.",
  "nisl.label": "S Island", "nisl.expand": "Expand Island", "nisl.collapse": "Collapse", "nisl.pin": "Pin this activity", "nisl.unpin": "Unpin",
  "nisl.hide": "Hide Island", "nisl.openS": "Open in S", "nisl.idle": "S", "nisl.quick": "Controls", "nisl.dismiss": "Dismiss",
  "nisl.task.n": "{n} AI tasks", "nisl.task.running": "running", "nisl.task.starting": "starting", "nisl.task.preparingWorkspace": "preparing", "nisl.task.waitingForUser": "waiting for you", "nisl.task.queued": "queued", "nisl.task.waitingForDependency": "waiting for dependency", "nisl.task.awaitingApproval": "awaiting approval",
  "nisl.task.cancel": "Cancel", "nisl.task.cancelling": "cancelling", "nisl.task.title": "AI tasks S started", "nisl.task.note": "Titles, prompts and results are not shown here.",
  "nisl.k.vision": "S Vision", "nisl.vis.idle": "Ready", "nisl.vis.capturing": "Capturing", "nisl.vis.reviewing": "Reviewing", "nisl.vis.ocr": "Reading text", "nisl.vis.approval": "Approval required", "nisl.vis.analyzing": "Analysing", "nisl.vis.completed": "Completed", "nisl.vis.cancelled": "Cancelled", "nisl.vis.error": "Error", "nisl.vis.region": "Select an area", "nisl.vis.approveInS": "Open S to see the image that would be sent and confirm it.", "vis.cancel.isl": "Cancel", "isl.n.visionDone": "Visual analysis finished", "isl.n.visionFailed": "An S Vision step failed", "isl.n.browserDownload": "S Browser: download finished", "isl.n.researchDone": "Research finished", "isl.n.researchFailed": "Research failed", "isl.n.noteDone": "Note Studio: done", "isl.n.noteFailed": "Note Studio: save or transfer error", "isl.n.sessionDone": "Work session ready", "isl.n.sessionFailed": "The work session could not be prepared",
  "nisl.k.approval": "Approval", "nisl.k.alert": "Alert", "nisl.k.focus": "Focus", "nisl.k.automation": "Automation", "nisl.k.ai": "AI", "nisl.k.media": "Media", "nisl.k.voice": "Voice",
  "nisl.approval.v": "{n} waiting for approval", "nisl.approval.auto": "Automation approvals: {n}", "nisl.approval.asst": "Assistant approval cards: {n}",
  "nisl.approval.note": "Approvals are given in the matching S screen, with the same safety checks.",
  "nisl.alert.v": "{n} system alerts",
  "nisl.focus.run": "Focus", "nisl.focus.paused": "Paused", "nisl.focus.break": "Break", "nisl.focus.left": "left", "nisl.focus.elapsed": "elapsed",
  "nisl.focus.pause": "Pause", "nisl.focus.resume": "Resume", "nisl.focus.breakStart": "Take a break", "nisl.focus.skip": "Skip break", "nisl.focus.complete": "Complete",
  "nisl.auto.steps": "{n} steps", "nisl.auto.failed": "{n} steps failed", "nisl.auto.cancel": "Cancel", "nisl.auto.more": "+{n} running",
  "nisl.ai.working": "working", "nisl.ai.waitingForUser": "waiting for you", "nisl.ai.others": "+{n} sessions", "nisl.ai.observed": "Observed hook events only",
  "nisl.media.playing": "Playing", "nisl.media.paused": "Paused", "nisl.media.stopped": "Stopped", "nisl.media.changing": "Changing", "nisl.media.opened": "Ready", "nisl.media.closed": "Closed",
  "nisl.media.play": "Play", "nisl.media.pause": "Pause", "nisl.media.next": "Next", "nisl.media.prev": "Previous", "nisl.media.shuffle": "Shuffle", "nisl.media.repeat": "Repeat",
  "nisl.media.seek": "Position", "nisl.media.session": "Media session", "nisl.media.none": "Nothing playing", "nisl.media.off": "Media info is off",
  "nisl.media.private": "Privacy mode: track details hidden", "nisl.media.unknownTitle": "Unknown track",
  "nisl.viz.label": "System output visualizer (real audio analysis)", "nisl.viz.decor": "Decorative icon — audio analysis is off",
  "nisl.vol.label": "System volume", "nisl.vol.mute": "Mute", "nisl.vol.unmute": "Unmute", "nisl.vol.device": "Output device", "nisl.vol.unknown": "Volume could not be read",
  "nisl.bat.label": "Battery", "nisl.bat.charging": "Charging", "nisl.bat.ac": "Plugged in", "nisl.bat.battery": "On battery", "nisl.bat.left": "~{t} left", "nisl.bat.saver": "Battery saver on", "nisl.bat.unknown": "unknown",
  "nisl.sys.cpu": "CPU", "nisl.sys.mem": "Memory", "nisl.sys.disk": "Disk", "nisl.sys.unknown": "—", "nisl.sys.label": "System",
  "nisl.ws.label": "Workspace", "nisl.ws.none": "No active workspace", "nisl.proj.last": "Last project",
  "nisl.asst.label": "Assistant", "nisl.asst.ph": "Ask the Assistant… (e.g. start Claude, set volume to 30)", "nisl.asst.send": "Send", "nisl.asst.asked": "You asked:",
  "nisl.asst.thinking": "Preparing a reply…", "nisl.asst.ready": "Reply ready.", "nisl.asst.open": "Open in Assistant", "nisl.asst.consent": "This request would go to an external provider; open the Assistant to preview and consent.",
  "nisl.asst.approve": "Approve", "nisl.asst.reject": "Reject", "nisl.asst.done": "Done", "nisl.asst.failed": "Could not be done", "nisl.asst.err": "The request could not be sent",
  "nisl.notif.label": "Notifications", "nisl.notif.note": "Notifications appear on this Island only; nothing is sent to the Windows notification center.",
  "nisl.err": "The action failed", "nisl.err.stale": "This media session is gone", "nisl.err.unsupported": "This session does not support that control",
  "nisl.fallback": "The chosen monitor is not available; using the primary monitor",
  "dev.runw.projectCode": "Code in the project folder runs with your Windows rights. Confirm only for projects you trust.",
  "isl.n.devDone": "Development run finished", "isl.n.devFailed": "Development run failed", "isl.n.devStopped": "Service stopped", "asl.plan.open_terminal": "Open a terminal", "asl.plan.run_dev_profile": "Start the run profile", "asl.w.terminal": "A terminal runs with your Windows rights; only you type into it.",
  "isl.n.focusDone": "Focus complete", "isl.n.breakDone": "Break over", "isl.n.autoDone": "Automation completed", "isl.n.autoFailed": "Automation failed",
  "isl.n.approval": "Something is waiting for approval", "isl.n.aiDone": "AI session completed", "isl.n.aiFailed": "AI session reported a failure", "isl.n.aiWaiting": "AI is waiting for you",
  "isl.n.alert": "System alert", "isl.n.charging": "Charging started", "isl.n.unplugged": "Charger unplugged", "isl.n.batteryFull": "Battery full", "isl.n.batteryLow": "Battery low",
  "isl.n.devConnected": "Audio device connected", "isl.n.devRemoved": "Audio device removed", "isl.n.devDefault": "Default audio device changed", "isl.n.volume": "Volume", "isl.n.brightness": "Brightness", "isl.n.screenshot": "Screenshot on the clipboard", "isl.n.powerPending": "Power action pending", "isl.n.network": "Network changed", "isl.n.displayPending": "Display setting reverts in 15 s", "isl.n.controlDone": "Done", "isl.n.remotePairing": "A new device wants to pair", "isl.n.remoteConnected": "Remote device connected", "isl.n.remoteApproval": "Remote approval requested", "isl.n.remoteDone": "Remote command completed", "isl.n.remoteRevoked": "Remote device access removed", "isl.n.backupDone": "S Backup finished", "isl.n.backupFailed": "S Backup failed", "isl.n.backupAttention": "S Backup needs your attention", "nisl.ctl.brightness": "Brightness", "nisl.ctl.wifi": "Wi-Fi", "nisl.ctl.bluetooth": "Bluetooth", "nisl.ctl.screenshot": "Screenshot", "nisl.ctl.toClipboard": "To clipboard", "nisl.ctl.on": "On", "nisl.ctl.off": "Off", "nisl.ctl.turnOn": "Turn on…", "nisl.ctl.turnOff": "Turn off…", "nisl.ctl.reading": "Reading…", "nisl.ctl.noBrightness": "Brightness cannot be changed on this display", "nisl.ctl.approve": "Approval", "nisl.ctl.needs": "This change needs approval", "nisl.ctl.highRisk": "High risk: connections may drop", "ctl.w.remote": "Active remote connections and downloads may be interrupted.", "isl.n.muted": "Muted",
  "nisl.rule.ram": "High memory use", "nisl.rule.cpu": "High CPU use", "nisl.rule.disk": "Low disk space", "nisl.rule.other": "System alert",
  "dock.label": "S Dock", "dock.m.home": "Home", "dock.m.projects": "Projects", "dock.m.workspaces": "Workspaces", "dock.m.system": "System", "dock.m.ai": "AI Center", "dock.m.control": "Control Center", "dock.m.intelligence": "Personal Intelligence", "dock.m.knowledge": "Knowledge", "dock.m.atlas": "Atlas", "dock.m.center": "Center",
  "dock.m.assistant": "Assistant", "dock.m.focus": "Focus", "dock.m.settings": "Settings", "dock.launchFailed": "Could not start",
  "asl.plan.launch_application": "Start application", "asl.plan.control_media": "Media control", "asl.plan.set_system_volume": "System volume",
  "asl.plan.open_registered_project": "Open project folder", "asl.plan.start_focus": "Start Focus", "asl.plan.pause_focus": "Pause Focus", "asl.plan.resume_focus": "Resume Focus", "asl.plan.stop_focus": "End Focus",
  "asl.r.app": "Application", "asl.r.project": "Project", "asl.r.action": "Action", "asl.r.device": "Device", "asl.r.volume": "Volume", "asl.r.mute": "Mute", "asl.r.done": "Result", "asl.r.verify": "Verification",
  "asl.act.launch": "Will be started (S sends no command or prompt to it)", "asl.act.launched": "Started", "asl.act.media": "Media command sent", "asl.act.volume": "Volume set",
  "asl.v.running": "Process is running", "asl.v.exited": "Process exited right away — check the application", "asl.v.on": "on", "asl.v.off": "off",
  "asl.media.play": "Play", "asl.media.pause": "Pause", "asl.media.next": "Next track", "asl.media.previous": "Previous track",
  "asl.w.noPrompt": "S only starts the tool; it sends it no prompt.",
};

let lang: "tr" | "en" = "tr";
export const setLang = (l: string) => { lang = l === "en" ? "en" : "tr"; document.documentElement.lang = lang; };
// Phase 14: Windows-control results / reasons / plan rows the Island can show (data only, no main-bundle code)
// Phase 16: voice states / notices (data only)
const ALL = { tr: { ...CTL_TR, ...ORCH_ASL_TR, ...VOICE_TR, ...TR }, en: { ...CTL_EN, ...ORCH_ASL_EN, ...VOICE_EN, ...EN } };
export const has = (k: string) => k in ALL.tr;
export function t(k: string, p: Record<string, string | number> = {}): string {
  const s = (lang === "en" ? ALL.en : ALL.tr)[k] ?? ALL.tr[k] ?? k;
  return s.replace(/\{(\w+)\}/g, (_, n: string) => String(p[n] ?? ""));
}
export const ISLAND_KEYS = { tr: Object.keys(TR), en: Object.keys(EN) };
