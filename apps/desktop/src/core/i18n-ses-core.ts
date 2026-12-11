// Phase 26 — S Session Studio strings other surfaces need (navigation, S Command, Home, Projects, Activity Center, Atlas,
// Assistant, Timeline, Backup). The Studio's own strings are in i18n-ses.ts. tr + en together.
import { addDict } from "./i18n";

const TR: Record<string, string> = {
  "nav.sessions": "Session Studio", "mod.n.sessions": "S Session Studio", "cmd.group.sessions": "Çalışma oturumları",
  "sesc.home.k": "Kaldığın yerden", "sesc.home.last": "Son oturum: {t}", "sesc.home.active": "Oturum hazırlanıyor: {t}", "sesc.home.interrupted": "Yarıda kalan oturum hazırlığı var", "sesc.home.remind": "Oturum hazırlandıktan sonra kaydedilmedi: {t}",
  "sesc.cmd.studio": "Session Studio'yu aç", "sesc.cmd.last": "Son oturumu göster", "sesc.cmd.open": "Kayıtlı oturumlar", "sesc.cmd.new": "Yeni oturum kaydet",
  "sesc.proj.title": "Çalışma oturumları", "sesc.proj.none": "Bu proje için kayıtlı oturum yok.", "sesc.proj.new": "Bu proje için oturum kaydet", "sesc.proj.prepare": "Hazırla",
  "uni.ev.session.restored": "Çalışma oturumu hazırlandı", "uni.ev.session.partial": "Çalışma oturumu kısmen hazırlandı", "uni.ev.session.failed": "Çalışma oturumu hazırlanamadı",
  "tlv.ev.sessionRestored": "Çalışma oturumu hazırlandı (S)",
};
const EN: Record<string, string> = {
  "nav.sessions": "Session Studio", "mod.n.sessions": "S Session Studio", "cmd.group.sessions": "Work sessions",
  "sesc.home.k": "Where you left off", "sesc.home.last": "Last session: {t}", "sesc.home.active": "Preparing session: {t}", "sesc.home.interrupted": "A session restore was interrupted", "sesc.home.remind": "Not saved since it was prepared: {t}",
  "sesc.cmd.studio": "Open Session Studio", "sesc.cmd.last": "Show the last session", "sesc.cmd.open": "Saved sessions", "sesc.cmd.new": "Save a new session",
  "sesc.proj.title": "Work sessions", "sesc.proj.none": "No session is saved for this project.", "sesc.proj.new": "Save a session for this project", "sesc.proj.prepare": "Prepare",
  "uni.ev.session.restored": "Work session prepared", "uni.ev.session.partial": "Work session partly prepared", "uni.ev.session.failed": "Work session could not be prepared",
  "tlv.ev.sessionRestored": "Work session prepared (S)",
};
addDict(TR, EN);
