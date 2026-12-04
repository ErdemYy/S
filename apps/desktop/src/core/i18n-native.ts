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
  "nat.g.sources": "Veri kaynakları", "nat.sources.d": "Tercihler ve sistem verileri (donanım, işlemler, servisler, portlar, Docker, WSL) bu bilgisayardan gerçek olarak okunur. Diğer ekranlar etiketli demo verisi gösterir; gerçek motorlar ilgili fazlarda gelir.",
  "nat.col.source": "Kaynak", "nat.col.mode": "Durum", "nat.col.phase": "Gerçek veri",
  "nat.mode.native": "Gerçek (bu bilgisayar)", "nat.mode.fixture": "Demo verisi", "nat.mode.unavailable": "Kullanılamıyor",
  "nat.src.preferences": "Tercihler", "nat.src.system": "Sistem", "nat.src.project": "Projeler", "nat.src.workspace": "Çalışma alanları", "nat.src.storage": "Depolama",
  "nat.src.ai": "AI araçları", "nat.src.knowledge": "Bilgi", "nat.src.automation": "Otomasyonlar", "nat.src.activity": "Etkinlik",
  "nat.persistErr": "Değişiklik kaydedilemedi. Uygulama çalışmaya devam ediyor.", "nat.phase": "Phase 03 · Native System Engine",
}, {
  "win.min": "Minimise", "win.max": "Maximise", "win.restore": "Restore down", "win.close": "Close", "win.controls": "Window controls",
  "close.title": "Close S?", "close.body": "S can keep running in the tray: the main window closes and rendering stops. Or it can quit completely.",
  "close.tray": "Keep running in the tray", "close.quit": "Quit S", "close.cancel": "Cancel", "close.remember": "Remember this choice (change it in Settings › General)",
  "nat.g.window": "Window and background", "nat.close": "When closing the window", "nat.close.d": "While in the tray the main window and all rendering are shut down.",
  "nat.close.ask": "Ask every time", "nat.close.tray": "Keep running in the tray", "nat.close.quit": "Quit the app", "nat.desktopOnly": "In the desktop app",
  "nat.local": "Stored on this computer",
  "nat.g.storage": "Local database", "nat.db": "Location", "nat.db.schema": "Schema", "nat.db.off": "Persistence is unavailable; changes last until S exits. The data file was not touched.",
  "nat.g.sources": "Data sources", "nat.sources.d": "Preferences and system data (hardware, processes, services, ports, Docker, WSL) are really read from this computer. Other screens show labelled demo data; their engines arrive in later phases.",
  "nat.col.source": "Source", "nat.col.mode": "State", "nat.col.phase": "Real data",
  "nat.mode.native": "Real (this computer)", "nat.mode.fixture": "Demo data", "nat.mode.unavailable": "Unavailable",
  "nat.src.preferences": "Preferences", "nat.src.system": "System", "nat.src.project": "Projects", "nat.src.workspace": "Workspaces", "nat.src.storage": "Storage",
  "nat.src.ai": "AI tools", "nat.src.knowledge": "Knowledge", "nat.src.automation": "Automations", "nat.src.activity": "Activity",
  "nat.persistErr": "A change could not be saved. The app keeps running.", "nat.phase": "Phase 03 · Native System Engine",
});

// Desktop app only: statements about where data lives / what "prototype" means must be true here.
if (isNative) addOverrides({
  "as.noLlm": "Yerel Zekâ veya seçtiğin model",
  "se.sub": "Tercihler bu bilgisayarda yerel veri tabanında (SQLite) sürümlü ve doğrulanmış olarak saklanır. “Uygulanıyor” etiketi bu sürümde gerçekten etkili olan ayarları gösterir; “gelecek” etiketliler ilgili fazda uygulanana kadar yalnız kaydedilir.",
  "se.futureTip": "Native S özelliği. Tercih kaydedilir ama bu sürümde henüz uygulanmaz; işletim sistemi ayarı değiştirilmez.",
  "se.local.d": "Bu bilgisayarda yerel veri tabanında saklanan S verisi. Kimlik bilgisi, API anahtarı veya kişisel dosya yazılmaz.",
  "se.wipe": "Bütün yerel S verisini sil", "se.wipe.d": "Tercihler, demo akışları, notlar ve Focus geçmişi S'nin yerel veri tabanından silinir. Bilgisayardaki diğer dosyalar etkilenmez.", "se.wiped": "Yerel S verisi silindi",
  "se.version": "Sürüm", "au.savedToast": "Akış kaydedildi (demo, bu bilgisayarda)", "project.noteSaved": "Not bu bilgisayarda saklandı (demo proje).", "set.resetDone": "Tercihler sıfırlandı",
}, {
  "as.noLlm": "Local Intelligence or your chosen model",
  "se.sub": "Preferences are stored on this computer in a local database (SQLite), versioned and validated. “Applied” marks settings that take effect in this version; “future” ones are only saved until their phase applies them.",
  "se.futureTip": "Native S feature. The preference is saved but not applied in this version yet; no operating-system setting is changed.",
  "se.local.d": "S data stored on this computer in the local database. No credentials, API keys or personal files are written.",
  "se.wipe": "Delete all local S data", "se.wipe.d": "Preferences, demo flows, notes and Focus history are removed from S's local database. Other files on the computer are not affected.", "se.wiped": "Local S data deleted",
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
