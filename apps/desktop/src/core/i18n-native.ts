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
  "se.sub": "Tercihler bu bilgisayarda yerel veri tabanında (SQLite) sürümlü ve doğrulanmış olarak saklanır. “Uygulanıyor” etiketi bu sürümde gerçekten etkili olan ayarları gösterir; “gelecek” etiketliler ilgili fazda uygulanana kadar yalnız kaydedilir.",
  "se.futureTip": "Native S özelliği. Tercih kaydedilir ama bu sürümde henüz uygulanmaz; işletim sistemi ayarı değiştirilmez.",
  "se.local.d": "Bu bilgisayarda yerel veri tabanında saklanan S verisi. Kimlik bilgisi, API anahtarı veya kişisel dosya yazılmaz.",
  "se.wipe": "Bütün yerel S verisini sil", "se.wipe.d": "Tercihler, demo akışları, notlar ve Focus geçmişi S'nin yerel veri tabanından silinir. Bilgisayardaki diğer dosyalar etkilenmez.", "se.wiped": "Yerel S verisi silindi",
  "se.version": "Sürüm", "au.savedToast": "Akış kaydedildi (demo, bu bilgisayarda)", "project.noteSaved": "Not bu bilgisayarda saklandı (demo proje).", "set.resetDone": "Tercihler sıfırlandı",
}, {
  "se.sub": "Preferences are stored on this computer in a local database (SQLite), versioned and validated. “Applied” marks settings that take effect in this version; “future” ones are only saved until their phase applies them.",
  "se.futureTip": "Native S feature. The preference is saved but not applied in this version yet; no operating-system setting is changed.",
  "se.local.d": "S data stored on this computer in the local database. No credentials, API keys or personal files are written.",
  "se.wipe": "Delete all local S data", "se.wipe.d": "Preferences, demo flows, notes and Focus history are removed from S's local database. Other files on the computer are not affected.", "se.wiped": "Local S data deleted",
  "se.version": "Version", "au.savedToast": "Flow saved (demo, on this computer)", "project.noteSaved": "Note saved on this computer (demo project).", "set.resetDone": "Preferences reset",
});
