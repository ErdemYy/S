// Phase 06 — the few live storage strings needed outside the lazy Storage screen (Home line, S Command, Atlas).
// The full dictionary (i18n-storage.ts) loads with the Storage screen, Settings and Project Details.
import { addDict } from "./i18n";

addDict({
  "sl.ago.min": "{n} dk önce", "sl.ago.h": "{n} sa önce", "sl.ago.d": "{n} gün önce", "sl.na": "ölçülemedi",
  "sl.home.title": "Depolama", "sl.home.low": "{v} üzerinde yalnız {free} boş", "sl.home.last": "Son tarama: {label} · {size} · {when}", "sl.home.none": "Henüz tarama yok",
  "sl.cmd.dryRun": "Önizleme · dosyalara dokunulmaz", "sl.cmd.mapSub": "Taradığın kökler · canlı", "sl.cmd.files": "Depolama: en büyük dosyalar", "sl.cmd.projects": "Depolama: proje boyutları", "sl.cmd.history": "Depolama: disk kullanım geçmişi",
  "at.live.g.storage": "Depolama → sürücü, taranan kök", "sl.at.onVolume": "sürücüde", "sl.at.scanned": "taranan boyut",
}, {
  "sl.ago.min": "{n} min ago", "sl.ago.h": "{n} h ago", "sl.ago.d": "{n} days ago", "sl.na": "not measured",
  "sl.home.title": "Storage", "sl.home.low": "only {free} free on {v}", "sl.home.last": "Last scan: {label} · {size} · {when}", "sl.home.none": "No scan yet",
  "sl.cmd.dryRun": "Preview · files are not touched", "sl.cmd.mapSub": "Roots you scanned · live", "sl.cmd.files": "Storage: largest files", "sl.cmd.projects": "Storage: project sizes", "sl.cmd.history": "Storage: disk usage history",
  "at.live.g.storage": "Storage → drive, scanned root", "sl.at.onVolume": "on drive", "sl.at.scanned": "scanned size",
});
