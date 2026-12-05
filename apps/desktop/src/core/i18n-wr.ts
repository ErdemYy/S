// Phase 12D — Workspaces room objects (tr + en together). Registered with the native Workspaces chunk.
import { addDict } from "./i18n";

const TR: Record<string, string> = {
  "ws.sceneLabel3d": "{room} odası, etkileşimli 3D sahne. Ok tuşları ile nesne seç, Enter ile odakla.",
  "wr.o.engine": "Oyun motoru ekranı", "wr.o.editor": "Klavye · kod editörü", "wr.o.modeling": "Çizim tableti · 3D modelleme", "wr.o.folder": "Varlık rafı · proje klasörü",
  "wr.o.activate": "Oyun kumandası", "wr.o.layout": "Pencere düzeni ekranı", "wr.o.chair": "Sandalye", "wr.o.library": "Kitaplık · belgeler", "wr.o.notes": "Defter · notlar",
  "wr.o.plan": "Dizüstü · günlük plan", "wr.o.focus": "Kupa · Focus", "wr.o.lamp": "Lamba", "wr.o.armchair": "Okuma koltuğu", "wr.o.design": "Tasarım ekranı",
  "wr.o.relations": "Galeri duvarı · proje ilişkileri", "wr.o.references": "Eskiz defteri · referans belgeler", "wr.o.swatches": "Renk kartelası", "wr.o.apps": "Uygulamalar",
  "wr.o.system": "Bilgisayar · sistem göstergeleri", "wr.o.keyboard": "Klavye", "wr.o.headset": "Kulaklık standı",
  "wr.f.layout": "Çalışma alanının pencere düzenini açar.", "wr.f.engine": "Unity Hub kurulum durumu; bağlı projeyi Unity ile açar.",
  "wr.f.editor": "Bağlı projeyi VS Code ile açar.", "wr.f.modeling": "Blender kurulum durumunu gösterir; çalışma alanı uygulamalarını düzenlemeye götürür.",
  "wr.f.folder": "Bağlı projenin klasörünü açar.", "wr.f.activate": "Seçili çalışma alanını mevcut etkinleştirme akışıyla başlatır (ilerleme ve iptal ile).",
  "wr.f.documents": "Knowledge belgelerine gider (yalnız izin verilmiş kaynaklar).", "wr.f.notes": "Knowledge notlarına gider.", "wr.f.plan": "Focus'taki günlük plana gider.",
  "wr.f.focus": "Focus ekranına gider.", "wr.f.lamp": "Sahnedeki lambayı açar/kapatır (yalnız görsel).", "wr.f.design": "Figma ve Blender kurulum durumu; çalışma alanı uygulamalarını düzenlemeye götürür.",
  "wr.f.relations": "Bağlı projenin Görev Atlası'nı açar.", "wr.f.references": "İzin verilmiş referans belgelere (Knowledge) gider.",
  "wr.f.apps": "Bu odanın kayıtlı uygulamaları ve S'nin kurulum doğrulaması. Seçim hiçbir şey başlatmaz.", "wr.f.sysread": "Salt okunur sistem göstergeleri. S hız aşırtma, otomatik optimizasyon veya arka plan süreci kapatma yapmaz.",
  "wr.noApps": "Bu oda için kayıtlı uygulama yok.", "wr.app.found": "kurulu (doğrulandı)",
  "wr.sysNote": "Yalnız okuma. Ayar değiştirilmez, süreç sonlandırılmaz.",
  "wr.open.plan": "Günlük planı aç", "wr.open.documents": "Belgeleri aç", "wr.open.notes": "Notları aç", "wr.open.references": "Referans belgeleri aç", "wr.open.relations": "Görev Atlası'nı aç",
};

const EN: Record<string, string> = {
  "ws.sceneLabel3d": "{room} room, interactive 3D scene. Arrow keys select an object, Enter focuses it.",
  "wr.o.engine": "Game engine display", "wr.o.editor": "Keyboard · code editor", "wr.o.modeling": "Drawing tablet · 3D modelling", "wr.o.folder": "Asset shelf · project folder",
  "wr.o.activate": "Game controller", "wr.o.layout": "Window layout display", "wr.o.chair": "Chair", "wr.o.library": "Bookcase · documents", "wr.o.notes": "Notebook · notes",
  "wr.o.plan": "Laptop · daily plan", "wr.o.focus": "Mug · Focus", "wr.o.lamp": "Lamp", "wr.o.armchair": "Reading armchair", "wr.o.design": "Design display",
  "wr.o.relations": "Gallery wall · project relations", "wr.o.references": "Sketchbook · reference documents", "wr.o.swatches": "Colour swatches", "wr.o.apps": "Apps",
  "wr.o.system": "Computer · system indicators", "wr.o.keyboard": "Keyboard", "wr.o.headset": "Headset stand",
  "wr.f.layout": "Opens the workspace's window layout.", "wr.f.engine": "Unity Hub install status; opens the linked project in Unity.",
  "wr.f.editor": "Opens the linked project in VS Code.", "wr.f.modeling": "Shows Blender's install status; leads to editing the workspace apps.",
  "wr.f.folder": "Opens the linked project's folder.", "wr.f.activate": "Starts the selected workspace through the existing activation flow (with progress and cancel).",
  "wr.f.documents": "Goes to Knowledge documents (granted sources only).", "wr.f.notes": "Goes to Knowledge notes.", "wr.f.plan": "Goes to the daily plan in Focus.",
  "wr.f.focus": "Goes to the Focus screen.", "wr.f.lamp": "Turns the scene's lamp on/off (visual only).", "wr.f.design": "Figma and Blender install status; leads to editing the workspace apps.",
  "wr.f.relations": "Opens the linked project's Mission Atlas.", "wr.f.references": "Goes to granted reference documents (Knowledge).",
  "wr.f.apps": "This room's registered apps and S's install check. Selecting starts nothing.", "wr.f.sysread": "Read-only system indicators. S does not overclock, auto-optimise or kill background processes.",
  "wr.noApps": "No registered apps for this room.", "wr.app.found": "installed (verified)",
  "wr.sysNote": "Read-only. No setting is changed, no process is ended.",
  "wr.open.plan": "Open the daily plan", "wr.open.documents": "Open documents", "wr.open.notes": "Open notes", "wr.open.references": "Open reference documents", "wr.open.relations": "Open the Mission Atlas",
};

addDict(TR, EN);
export const WR_KEYS = { tr: Object.keys(TR), en: Object.keys(EN) };
