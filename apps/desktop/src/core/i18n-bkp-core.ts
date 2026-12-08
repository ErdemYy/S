// Phase 21 — the few S Backup / module strings the main chunk needs (navigation, Home, S Command,
// "module is off"). The screens' own strings are in i18n-bkp.ts and load with them. tr + en together.
import { addDict } from "./i18n";

const TR: Record<string, string> = {
  "errors.module.busy": "Önce çalışan terminalleri ve işlemleri kapatın.",
  "nav.backup": "S Backup", "se.s.modules": "Modüller", "se.s.backup": "Yedekleme", "cmd.group.backup": "Yedekleme",
  "bkc.home.last": "Son yedek: {t}", "bkc.home.none": "Henüz yedek yok", "bkc.home.failed": "Son yedekleme başarısız", "bkc.home.missed": "Kaçırılan yedek: {n}",
  "bkc.home.recovery": "Geri yükleme kararınızı bekliyor", "bkc.home.running": "Yedekleme işlemi sürüyor",
  "bkc.cmd.create": "Yedek oluştur", "bkc.cmd.library": "Yedeklerim", "bkc.cmd.restore": "Yedekten geri yükle", "bkc.cmd.schedule": "Yedekleme zamanlaması", "bkc.cmd.modules": "Modül yönetimi",
  "bkc.off.t": "Bu modül kapalı", "bkc.off.d": "{m} modülünü siz kapattınız. Verileri duruyor; modülü açınca kaldığı yerden devam eder.", "bkc.off.b": "Modül yönetimini aç",
  "errors.module.off": "Bu modül kapalı.", "errors.module.unknown": "Böyle bir modül yok.", "errors.module.noSwitch": "Bu modülün açma/kapama anahtarı yok.",
  "errors.module.neededBy": "Açık olan başka bir modül buna bağlı.", "errors.module.needs": "Önce bağlı olduğu modülü açın.", "errors.module.state": "Modül durumu değiştirilemedi.", "errors.module.save": "Seçim kaydedilemedi.",
  "tlv.ev.backupCreated": "Yedek oluşturuldu (S)",
  "uni.ev.backup.created": "S yedeği oluşturuldu ve doğrulandı", "uni.ev.backup.failed": "S yedeklemesi tamamlanamadı", "uni.ev.backup.missed": "Zamanlanmış S yedeği kaçırıldı",
  "uni.ev.backup.restored": "S verileri yedekten geri yüklendi", "uni.ev.backup.restoreFailed": "Geri yükleme uygulanmadı", "uni.ev.backup.recovery": "Geri yükleme yarıda kesildi; kararınızı bekliyor",
  "bkc.se.open": "Aç", "bkc.se.create": "Yedek oluştur", "bkc.se.createD": "Kapsam, klasör ve koruma seçimi.", "bkc.se.library": "Yedekler", "bkc.se.libraryD": "Doğrulama, konum ve kaldırma.", "bkc.se.restore": "Geri yükle", "bkc.se.restoreD": "Önce farkları gösterir; onayınız olmadan veri değişmez.",
  "bkc.se.schedule": "Zamanlama", "bkc.se.scheduleD": "Yalnız S açıkken çalışır; varsayılan kapalı.", "bkc.se.settings": "Saklama, bildirim ve gizlilik", "bkc.se.settingsD": "Kaç yedek saklanacağı, Island bildirimi ve Timeline kaydı.",
};
const EN: Record<string, string> = {
  "errors.module.busy": "Close the running terminals and runs first.",
  "nav.backup": "S Backup", "se.s.modules": "Modules", "se.s.backup": "Backup", "cmd.group.backup": "Backup",
  "bkc.home.last": "Last backup: {t}", "bkc.home.none": "No backup yet", "bkc.home.failed": "The last backup failed", "bkc.home.missed": "Missed backups: {n}",
  "bkc.home.recovery": "A restore needs your decision", "bkc.home.running": "A backup operation is running",
  "bkc.cmd.create": "Create a backup", "bkc.cmd.library": "My backups", "bkc.cmd.restore": "Restore from a backup", "bkc.cmd.schedule": "Backup schedule", "bkc.cmd.modules": "Module management",
  "bkc.off.t": "This module is off", "bkc.off.d": "You turned the {m} module off. Its data is kept; it continues where it was when you turn it on.", "bkc.off.b": "Open module management",
  "errors.module.off": "This module is off.", "errors.module.unknown": "There is no such module.", "errors.module.noSwitch": "This module has no on/off switch.",
  "errors.module.neededBy": "Another module that is on depends on it.", "errors.module.needs": "Turn on the module it depends on first.", "errors.module.state": "The module state could not be changed.", "errors.module.save": "Your choice could not be saved.",
  "tlv.ev.backupCreated": "Backup created (S)",
  "uni.ev.backup.created": "S backup created and verified", "uni.ev.backup.failed": "The S backup did not complete", "uni.ev.backup.missed": "A scheduled S backup was missed",
  "uni.ev.backup.restored": "S data restored from a backup", "uni.ev.backup.restoreFailed": "The restore was not applied", "uni.ev.backup.recovery": "A restore was interrupted and needs your decision",
  "bkc.se.open": "Open", "bkc.se.create": "Create backup", "bkc.se.createD": "Choose the scope, folder and protection.", "bkc.se.library": "Backups", "bkc.se.libraryD": "Verify, locate and remove.", "bkc.se.restore": "Restore", "bkc.se.restoreD": "Shows the differences first; no data changes without your confirmation.",
  "bkc.se.schedule": "Schedule", "bkc.se.scheduleD": "Runs only while S is open; off by default.", "bkc.se.settings": "Retention, notices and privacy", "bkc.se.settingsD": "How many backups are kept, Island notice and Timeline entry.",
};
addDict(TR, EN);
