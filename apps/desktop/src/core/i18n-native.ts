// Phase 02 — native shell strings (tr + en together). Loaded eagerly with the shell.
import { addDict, addOverrides } from "./i18n";
import { isNative } from "../platform/native";
addDict({
  "win.min": "Simge durumuna küçült", "win.max": "Ekranı kapla", "win.restore": "Önceki boyut", "win.close": "Kapat", "win.controls": "Pencere denetimleri",
  "close.title": "S kapatılsın mı?", "close.body": "S tepside çalışmaya devam edebilir; ana pencere kapanır ve görüntü işleme durur. Ya da tamamen kapanır.",
  "close.tray": "Tepside çalışmaya devam et", "close.quit": "S'den çık", "close.cancel": "Vazgeç", "close.remember": "Bu seçimi hatırla (Ayarlar › Genel'den değiştirilebilir)",
  "nat.g.window": "Pencere ve arka plan", "nat.close": "Pencereyi kapatınca", "nat.close.d": "Tepside çalışırken ana pencere ve görüntü işleme tamamen kapanır.",
  "nat.close.ask": "Her seferinde sor", "nat.close.tray": "Tepside çalış", "nat.close.quit": "Uygulamadan çık", "nat.desktopOnly": "Masaüstü uygulamasında",
  "nat.local": "Bu bilgisayarda saklanır",
  "nat.g.storage": "Yerel veri tabanı", "nat.db": "Konum", "nat.db.schema": "Şema", "nat.db.off": "Kalıcılık kullanılamıyor; değişiklikler S kapanana kadar geçerli. Veri dosyasına dokunulmadı.",
  "nat.g.sources": "Veri kaynakları", "nat.sources.d": "Bütün ekranlar bu bilgisayarın gerçek verisini gösterir. Okunamayan bir değer tahmin edilmez, “kullanılamıyor” olarak yazılır.",
  "nat.col.source": "Kaynak", "nat.col.mode": "Durum",
  "nat.mode.native": "Gerçek (bu bilgisayar)", "nat.mode.fixture": "Demo verisi", "nat.mode.unavailable": "Kullanılamıyor",
  "nat.src.preferences": "Tercihler", "nat.src.system": "Sistem", "nat.src.project": "Projeler", "nat.src.workspace": "Çalışma alanları", "nat.src.storage": "Depolama",
  "nat.src.ai": "AI araçları", "nat.src.knowledge": "Bilgi", "nat.src.automation": "Otomasyonlar", "nat.src.activity": "Etkinlik", "nat.src.assistant": "S Assistant", "nat.src.atlas": "Sistem Atlası",
  "nat.persistErr": "Değişiklik kaydedilemedi. Uygulama çalışmaya devam ediyor.",
}, {
  "win.min": "Minimise", "win.max": "Maximise", "win.restore": "Restore down", "win.close": "Close", "win.controls": "Window controls",
  "close.title": "Close S?", "close.body": "S can keep running in the tray: the main window closes and rendering stops. Or it can quit completely.",
  "close.tray": "Keep running in the tray", "close.quit": "Quit S", "close.cancel": "Cancel", "close.remember": "Remember this choice (change it in Settings › General)",
  "nat.g.window": "Window and background", "nat.close": "When closing the window", "nat.close.d": "While in the tray the main window and all rendering are shut down.",
  "nat.close.ask": "Ask every time", "nat.close.tray": "Keep running in the tray", "nat.close.quit": "Quit the app", "nat.desktopOnly": "In the desktop app",
  "nat.local": "Stored on this computer",
  "nat.g.storage": "Local database", "nat.db": "Location", "nat.db.schema": "Schema", "nat.db.off": "Persistence is unavailable; changes last until S exits. The data file was not touched.",
  "nat.g.sources": "Data sources", "nat.sources.d": "Every screen shows real data of this computer. A value that cannot be read is shown as unavailable, never estimated.",
  "nat.col.source": "Source", "nat.col.mode": "State",
  "nat.mode.native": "Real (this computer)", "nat.mode.fixture": "Demo data", "nat.mode.unavailable": "Unavailable",
  "nat.src.preferences": "Preferences", "nat.src.system": "System", "nat.src.project": "Projects", "nat.src.workspace": "Workspaces", "nat.src.storage": "Storage",
  "nat.src.ai": "AI tools", "nat.src.knowledge": "Knowledge", "nat.src.automation": "Automations", "nat.src.activity": "Activity", "nat.src.assistant": "S Assistant", "nat.src.atlas": "System Atlas",
  "nat.persistErr": "A change could not be saved. The app keeps running.",
});

// Desktop app only: statements about where data lives / what "prototype" means must be true here.
if (isNative) addOverrides({
  "as.noLlm": "Yerel Zekâ veya seçtiğin model",
  "se.globalKey.d": "S'yi her uygulamadan açar. Tuş birleşimi S Island ayarlarında seçilir.", "se.perfNote": "Ölçülen değerler S'nin performans belgelerindedir; burada tahmin gösterilmez.",
  "se.notifyNote": "Bildirimler S içinde ve S Island'da görünür; Windows bildirim merkezi kullanılmaz.", "se.autostart.d": "Windows oturumu açılınca S başlar. Yönetici yetkisi gerektirmez.",
  "home.state.hint": "Ana ekranın hangi bilgileri öne çıkaracağını seçer", "cmd.nlNote": "Yerel ve kural tabanlıdır. AI değildir; hiçbir veri gönderilmez.", "set.reset": "Tercihleri sıfırla",
  "se.3dNote": "Görünmeyen 3B sahneler çizilmez.", "se.confirmRisky.d": "S önce planı gösterir, yalnız onayından sonra uygular. Kapatılamaz.", "se.localNote": "Gizli bilgiler yalnız Windows Credential Manager'da tutulur.",
  "fo.soundTip": "S ses dosyası içermez; ortamlar yalnız görseldir.",
  "se.sub": "Tercihler bu bilgisayarda yerel veri tabanında (SQLite) sürümlü ve doğrulanmış olarak saklanır. Değişiklikler hemen uygulanır.",
  "se.futureTip": "Native S özelliği. Tercih kaydedilir ama bu sürümde henüz uygulanmaz; işletim sistemi ayarı değiştirilmez.",
  "se.local.d": "Bu bilgisayarda yerel veri tabanında saklanan S verisi. Kimlik bilgisi, API anahtarı veya kişisel dosya yazılmaz.",
  "se.wipe": "Bütün yerel S verisini sil", "se.wipe.d": "Tercihler, notlar ve Focus geçmişi S'nin yerel veri tabanından silinir. Bilgisayardaki diğer dosyalar etkilenmez.", "se.wiped": "Yerel S verisi silindi",
  "se.version": "Sürüm", "au.savedToast": "Akış kaydedildi (demo, bu bilgisayarda)", "project.noteSaved": "Not bu bilgisayarda saklandı (demo proje).", "set.resetDone": "Tercihler sıfırlandı",
}, {
  "as.noLlm": "Local Intelligence or your chosen model",
  "se.globalKey.d": "Opens S from any app. The key combination is chosen in the S Island settings.", "se.perfNote": "Measured values are in S's performance documents; nothing is estimated here.",
  "se.notifyNote": "Notifications appear inside S and in the S Island; the Windows notification centre is not used.", "se.autostart.d": "S starts when you sign in to Windows. Needs no administrator rights.",
  "home.state.hint": "Chooses what Home puts first", "cmd.nlNote": "Local and rule-based. Not AI; nothing is sent anywhere.", "set.reset": "Reset preferences",
  "se.3dNote": "3D scenes that are not visible are not rendered.", "se.confirmRisky.d": "S shows the plan first and acts only after your approval. Cannot be turned off.", "se.localNote": "Secrets are kept only in Windows Credential Manager.",
  "fo.soundTip": "S contains no sound files; ambiences are visual only.",
  "se.sub": "Preferences are stored on this computer in a local database (SQLite), versioned and validated. Changes take effect at once.",
  "se.futureTip": "Native S feature. The preference is saved but not applied in this version yet; no operating-system setting is changed.",
  "se.local.d": "S data stored on this computer in the local database. No credentials, API keys or personal files are written.",
  "se.wipe": "Delete all local S data", "se.wipe.d": "Preferences, notes and Focus history are removed from S's local database. Other files on the computer are not affected.", "se.wiped": "Local S data deleted",
  "se.version": "Version", "au.savedToast": "Flow saved (demo, on this computer)", "project.noteSaved": "Note saved on this computer (demo project).", "set.resetDone": "Preferences reset",
});
// Phase 04 — live project strings used by always-loaded surfaces (Home strip, S Command)
addDict({
  "hp.add": "Projelerini ekle", "hp.add.d": "S yalnız seçtiğin klasörleri okur", "hp.never": "S'de açılmadı", "hp.unknown": "Tür bilinmiyor",
  "cmd.pj.folder": "{name} · klasörü aç", "cmd.pj.git": "{name} · Git durumu", "cmd.pj.rt": "{name} · doğrulanmış süreçler", "cmd.pj.ide": "{name} · kurulu IDE'de aç",
  "cmd.pj.noIde": "Kurulu bir IDE bulunamadı (VS Code, Visual Studio, JetBrains, Unity)", "cmd.pj.opened": "{tool} açıldı", "cmd.pj.failed": "Açılamadı",
  "hp.git.clean": "Git temiz", "hp.git.modified": "Git: {n} değişiklik", "hp.git.unknown": "Git bilinmiyor", "hp.git.unavailable": "Git kullanılamıyor", "hp.git.tip": "Son tarama veya ayrıntılar ekranındaki okuma",
  "pl.rt.running": "Çalışıyor", "pl.rt.noVerified": "Doğrulanmış bileşen yok", "pl.rt.partial": "Kısmen algılandı", "pl.rt.unknown": "Bilinmiyor",
}, {
  "hp.add": "Add your projects", "hp.add.d": "S only reads the folders you choose", "hp.never": "Not opened in S", "hp.unknown": "Type unknown",
  "cmd.pj.folder": "{name} · open folder", "cmd.pj.git": "{name} · Git status", "cmd.pj.rt": "{name} · verified processes", "cmd.pj.ide": "{name} · open in installed IDE",
  "cmd.pj.noIde": "No installed IDE found (VS Code, Visual Studio, JetBrains, Unity)", "cmd.pj.opened": "{tool} opened", "cmd.pj.failed": "Could not open",
  "hp.git.clean": "Git clean", "hp.git.modified": "Git: {n} changes", "hp.git.unknown": "Git unknown", "hp.git.unavailable": "Git unavailable", "hp.git.tip": "Read at the last scan or in details",
  "pl.rt.running": "Running", "pl.rt.noVerified": "No verified components", "pl.rt.partial": "Partially detected", "pl.rt.unknown": "Unknown",
});

// Phase 12F — Assistant shortcuts on live screens (the question is only prefilled; nothing is sent automatically)
addDict({
  "ask.assistant": "Asistana sor", "ask.assistantTip": "Asistan bu ekranın yerel bağlamıyla açılır; soru yalnız sen gönderince gider (dış sağlayıcıda ayrıca onay istenir).",
  "home.live.chip": "Canlı · bu bilgisayar", "home.live.tip": "Ana ekrandaki bilgiler S'nin bu bilgisayarda okuduğu ve kaydettiği gerçek verilerdir.",
  "home.today.empty": "Bugün için plan yok.", "home.today.plan": "Focus'ta plan ekle", "home.today.unavailable": "Günlük plan okunamadı.",
  "home.hero.kicker": "Son çalıştığın proje", "home.hero.none": "Henüz S'de açılmış bir proje yok.", "home.hero.open": "Projeye devam et",
  "home.focus.noTask": "Bağlı görev yok", "home.focus.project": "Proje: {name}",
  "home.plan.title": "Bugünün planı", "se.prov.native": "AI araçlarının (Claude Code, Codex) gerçek kurulum ve bağlantı durumu AI Center → Sağlayıcılar'da; asistan sağlayıcıları (Yerel, Ollama, bulut) Asistan ayarlarındadır. Burada sabit veya örnek bir liste gösterilmez.", "se.prov.toAi": "AI Center · Sağlayıcılar", "se.prov.toAsst": "Asistan ayarları", "home.ctx.studyLive": "Study görünümü · bugünün planı ve notların", "home.ctx.noProject": "{room} görünümü · henüz açılmış proje yok", "home.ctx.recent": "{room} görünümü · son proje: {project}", "home.plan.min": "dk", "home.plan.notes": "Notlar", "home.plan.docs": "Belgeler",
}, {
  "ask.assistant": "Ask the Assistant", "ask.assistantTip": "The Assistant opens with this screen's local context; the question is only sent when you send it (an external provider also asks for consent).",
  "home.live.chip": "Live · this computer", "home.live.tip": "What Home shows is real data S read or recorded on this computer.",
  "home.today.empty": "No plan for today.", "home.today.plan": "Add a plan in Focus", "home.today.unavailable": "The daily plan could not be read.",
  "home.hero.kicker": "Your most recent project", "home.hero.none": "No project opened in S yet.", "home.hero.open": "Continue the project",
  "home.focus.noTask": "No linked task", "home.focus.project": "Project: {name}",
  "home.plan.title": "Today's plan", "se.prov.native": "The real install and connection state of AI tools (Claude Code, Codex) is in AI Center → Providers; assistant providers (Local, Ollama, cloud) are in the Assistant settings. No fixed or sample list is shown here.", "se.prov.toAi": "AI Center · Providers", "se.prov.toAsst": "Assistant settings", "home.ctx.studyLive": "Study view · today's plan and your notes", "home.ctx.noProject": "{room} view · no project opened yet", "home.ctx.recent": "{room} view · most recent project: {project}", "home.plan.min": "min", "home.plan.notes": "Notes", "home.plan.docs": "Documents",
});
