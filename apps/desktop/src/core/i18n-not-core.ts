// Phase 27 — S Note Studio strings other surfaces need (navigation, S Command, Home, Projects, Session Studio, Activity
// Center, Timeline, Atlas, modules). The Studio's own strings are in i18n-not.ts. tr + en together.
import { addDict } from "./i18n";

const R: [string, string, string][] = [
  ["nav.notes", "Note Studio", "Note Studio"], ["mod.n.notes", "S Note Studio", "S Note Studio"], ["cmd.group.notes", "Notlar", "Notes"],
  ["ntc.cmd.studio", "Note Studio'yu aç", "Open Note Studio"], ["ntc.cmd.new", "Yeni not", "New note"], ["ntc.cmd.today", "Bugünün notunu aç", "Open today's note"], ["ntc.cmd.search", "Notlarda ara", "Search notes"],
  ["ntc.home.t", "Notlar", "Notes"], ["ntc.home.today", "Bugünün notu", "Today's note"], ["ntc.home.quick", "Hızlı not", "Quick note"], ["ntc.home.n", "{n} not", "{n} notes"],
  ["ntc.proj.t", "Proje notları", "Project notes"], ["ntc.proj.none", "Bu projeye bağlı not yok.", "No notes are linked to this project."], ["ntc.proj.new", "Bu proje için not yaz", "Write a note for this project"], ["ntc.proj.all", "Tümü", "All"],
  ["ntc.ses.note", "Notlarını Note Studio'ya al", "Take its notes to Note Studio"], ["ntc.ses.done", "Not oluşturuldu.", "Note created."],
  ["ntc.dev.note", "Özeti nota kaydet", "Save summary as a note"], ["ntc.dev.done", "Özet not olarak kaydedildi (çıktı eklenmedi).", "Summary saved as a note (no output added)."],
  ["ntc.kn.open", "Note Studio'da aç", "Open in Note Studio"],
  ["uni.ev.notes.saveFailed", "Not kaydedilemedi", "A note could not be saved"], ["uni.ev.notes.imported", "Notlar içe aktarıldı", "Notes imported"], ["uni.ev.notes.importFailed", "Not içe aktarma başarısız", "Note import failed"],
  ["uni.ev.notes.exported", "Notlar dışa aktarıldı", "Notes exported"], ["uni.ev.notes.exportFailed", "Not dışa aktarma başarısız", "Note export failed"], ["uni.ev.notes.recovered", "Not geri yüklendi", "A note was restored"],
  ["tlv.ev.noteSaved", "Not yazıldı (S)", "Note written (S)"],
];
const TR: Record<string, string> = {}; const EN: Record<string, string> = {};
for (const [k, tr, en] of R) { TR[k] = tr; EN[k] = en; }
addDict(TR, EN);
