import { store, type Lang } from "./store";
import { trIntel, enIntel } from "./i18n-intel";
import { trProd, enProd } from "./i18n-prod";

type Dict = Record<string, string>;
const tr: Dict = {
  "app.name": "S", "app.studio": "Personal Command Center", "app.prototype": "Demo verisi", "app.demoData": "Demo verisi",
  "app.demoNote": "Bu ekrandaki bilgiler demo verisidir. Bu sürümde gerçek olanlar: ayarlar, pencere ve Focus zamanlayıcısı. Hiçbir klasör, süreç veya hesap okunmadı.",
  "app.skip": "İçeriğe geç",
  "nav.home": "Ana alan", "nav.projects": "Projeler", "nav.workspaces": "Çalışma alanları", "nav.command": "S Command", "nav.settings": "Ayarlar", "nav.island": "S Island",

  "home.state.label": "Çalışma durumu", "home.state.hint": "Prototip: gerçek üründe etkin çalışma alanından gelir",
  "home.state.neutral": "Nötr", "home.state.development": "Geliştirme", "home.state.gamedev": "Oyun geliştirme", "home.state.study": "Ders", "home.state.focus": "Odak",
  "home.greet.morning": "Günaydın", "home.greet.day": "İyi günler", "home.greet.evening": "İyi akşamlar", "home.greet.night": "İyi geceler",
  "home.ctx.neutral": "Henüz bir çalışma alanı seçilmedi.", "home.ctx.development": "Development alanı açık · {project} üzerinde",
  "home.ctx.gamedev": "Game Development alanı açık · {project} üzerinde", "home.ctx.study": "Study alanı açık · bugün 2 oturum planlı",
  "home.ctx.focus": "Odak oturumu · bildirimler sessiz",
  "home.continue": "Çalışmaya devam et", "home.lastSession": "Son oturum {time} · {phase}",
  "home.today": "Bugün", "home.inProgress": "Devam edenler", "home.quick": "Ne yapmak istersin? Ctrl K",
  "home.pick.title": "Nereden başlayalım?", "home.pick.lede": "Bir çalışma alanı seçtiğinde S, uygulamaları, klasörleri ve projeyi birlikte hazırlar.",
  "home.pick.open": "{room} alanını hazırla",
  "home.study.title": "Algoritmalar ve veri yapıları", "home.study.sub": "Bugünkü plan · 2 × 50 dk", "home.study.next": "Sıradaki: Graf algoritmaları, BFS/DFS",
  "home.study.notes": "Not defteri", "home.study.deck": "Tekrar kartları · 34",
  "home.focus.task": "Şu an", "home.focus.start": "Başlat", "home.focus.pause": "Duraklat", "home.focus.resume": "Devam", "home.focus.reset": "Sıfırla",
  "home.focus.end": "Odağı bitir", "home.focus.hint": "Dock odak sırasında gizlenir; ekranın alt kenarına gelince görünür.",
  "home.sys.label": "Sistem", "home.sys.cpu": "CPU", "home.sys.ram": "Bellek", "home.sys.disk": "C: boş", "home.sys.temp": "Sıcaklık", "home.sys.unavailable": "erişilemez",
  "home.sys.services": "{n} servis çalışıyor", "home.sys.gpu": "GPU",

  "projects.title": "Projeler", "projects.count": "{n} proje", "projects.search": "Proje ara…", "projects.searchLabel": "Projelerde ara",
  "projects.tech": "Teknoloji", "projects.status": "Durum", "projects.sort": "Sırala", "projects.all": "Tümü",
  "projects.sort.recent": "Son çalışılan", "projects.sort.name": "Ad", "projects.view.gallery": "Galeri", "projects.view.list": "Liste",
  "projects.featured": "Şu an aktif", "projects.favorites": "Favoriler", "projects.collection.games": "Oyunlar", "projects.allProjects": "Tüm projeler",
  "projects.empty": "Bu filtrelerle eşleşen proje yok.", "projects.clear": "Filtreleri temizle",
  "projects.fav.add": "Favorilere ekle", "projects.fav.remove": "Favorilerden çıkar", "projects.open": "Aç", "projects.more": "Diğer eylemler",
  "projects.ctx.reveal": "Klasörü göster", "projects.ctx.terminal": "Terminalde aç", "projects.ctx.ide": "Editörde aç", "projects.ctx.protoOnly": "prototip · çalıştırılmaz",
  "projects.lastWorked": "Son çalışma", "projects.col.name": "Ad", "projects.col.status": "Durum", "projects.col.stack": "Teknoloji", "projects.col.last": "Son çalışma",
  "projects.keyboardHint": "Ok tuşları: gez · Enter: aç · F: favori · Shift+F10: menü",

  "status.active": "Aktif", "status.paused": "Beklemede", "status.planning": "Planlama", "status.prototype": "Prototip", "status.shipped": "Yayında",

  "project.back": "Projeler", "project.prev": "Önceki proje", "project.next": "Sonraki proje", "project.switch": "Proje değiştir",
  "project.continue": "Çalışmaya devam et", "project.continueNote": "Prototip: gerçek editör, terminal veya servis başlatılmaz.",
  "project.phase": "Faz", "project.phases": "Faz ilerlemesi",
  "project.tab.overview": "Genel bakış", "project.tab.tasks": "Görevler", "project.tab.notes": "Notlar", "project.tab.activity": "Aktivite", "project.tab.files": "Dosyalar",
  "project.next3": "Sıradaki", "project.issues": "Açık sorunlar", "project.recent": "Son aktivite", "project.git": "Git", "project.stack": "Teknoloji yığını",
  "project.services": "Servisler", "project.ai": "AI oturumları", "project.files": "Dosya ve rapor kısayolları",
  "project.git.branch": "Dal", "project.git.changes": "{n} değişiklik", "project.git.clean": "temiz", "project.git.ahead": "{n} ileride", "project.git.behind": "{n} geride",
  "project.svc.running": "çalışıyor", "project.svc.stopped": "durdu", "project.noIssues": "Açık sorun yok.", "project.noServices": "Tanımlı servis yok.",
  "project.addNote": "Not ekle…", "project.noteSaved": "Not bu tarayıcıda saklandı (prototip).",
  "project.done": "tamamlandı", "project.current": "şu an",

  "ws.title": "Çalışma alanları", "ws.lede": "Her çalışma alanı bir odadır: uygulamalar, klasörler, siteler ve servisler birlikte açılır.",
  "ws.development": "Development", "ws.gamedev": "Game Development", "ws.study": "Study", "ws.creative": "Creative", "ws.gaming": "Gaming", "ws.personal": "Personal",
  "ws.d.development": "Çok monitörlü geliştirme masası", "ws.d.gamedev": "Oyun ve 3D tasarım stüdyosu", "ws.d.study": "Kitaplar, notlar, masa lambası",
  "ws.d.creative": "Tasarım araçlarıyla yaratıcı masa", "ws.d.gaming": "Oyuncu kurulumu, kontrollü ışık", "ws.d.personal": "Sade ve rahat kişisel alan",
  "ws.interactive": "Etkileşimli 3D", "ws.concept": "Görsel konsept · etkileşimli değil",
  "ws.view3d": "3D", "ws.view2d": "2D liste", "ws.reset": "Kamerayı sıfırla", "ws.zoomIn": "Yakınlaştır", "ws.zoomOut": "Uzaklaştır",
  "ws.objects": "Nesneler", "ws.selectHint": "Bir nesne seç: sahnede tıkla veya listeden seç.",
  "ws.focusObj": "Odaklan", "ws.opens": "Bu alan açılınca", "ws.prepare": "Alanı hazırla", "ws.prepareNote": "Prototip: hiçbir uygulama başlatılmaz.",
  "ws.loading": "3D sahne yükleniyor…", "ws.webglMissing": "WebGL kullanılamıyor. 2D liste görünümü gösteriliyor.",
  "ws.controls": "Sürükle: döndür · Tekerlek: yakınlaştır · Çift tık: odaklan",
  "ws.obj.monitorMain": "Ana monitör", "ws.obj.monitorSide": "Yan monitör", "ws.obj.keyboard": "Klavye", "ws.obj.pc": "Bilgisayar", "ws.obj.lamp": "Masa lambası", "ws.obj.mug": "Kupa", "ws.obj.chair": "Sandalye",
  "ws.obj.d.monitorMain": "Editör ve terminal düzeni", "ws.obj.d.monitorSide": "Dokümantasyon ve tarayıcı", "ws.obj.d.keyboard": "Kısayollar: S Command Ctrl K",
  "ws.obj.d.pc": "Yerel servisler (örnek): vite :5174, tauri dev", "ws.obj.d.lamp": "Masa ışığı", "ws.obj.d.mug": "Mola hatırlatması: 50 dk sonra", "ws.obj.d.chair": "Ergonomi hatırlatmaları kapalı",
  "ws.screen.code": "Kod", "ws.screen.terminal": "Terminal", "ws.screen.docs": "Doküman", "ws.lamp.on": "Lambayı kapat", "ws.lamp.off": "Lambayı aç",

  "ws.kind.app": "Uygulama", "ws.kind.folder": "Klasör", "ws.kind.site": "Site", "ws.kind.service": "Servis",
  "ws.sceneLabel": "Development çalışma alanı, etkileşimli 3D sahne. Ok tuşları döndürür, artı ve eksi yakınlaştırır, 0 sıfırlar, Enter seçili nesneye odaklanır.",
  "ws.keys": "Ok tuşları: döndür · + / −: yakınlaştır · 0: sıfırla", "ws.screen": "Ekran", "ws.none": "Nesne seçilmedi",
  "ws.conceptNote": "Bu oda şimdilik görsel konsept; sahne etkileşimi yalnız Development odasında.", "ws.viewMode": "Görünüm", "ws.camera": "Kamera",
  "cmd.placeholder": "Komut, proje, çalışma alanı veya dosya ara…", "cmd.nl": "Doğal dil", "cmd.nlPlaceholder": "Ne yapmak istediğini yaz, örn. \"AFET360'ı aç\"…",
  "cmd.nlNote": "Yerel, kural tabanlı prototip. AI değildir; hiçbir veri gönderilmez.",
  "cmd.group.recent": "Son kullanılanlar", "cmd.group.nav": "Gezinme", "cmd.group.workspaces": "Çalışma alanları", "cmd.group.projects": "Projeler",
  "cmd.group.files": "Dosyalar", "cmd.group.actions": "Eylemler", "cmd.group.nl": "Anlaşılan komut",
  "cmd.empty": "\"{q}\" için sonuç yok.", "cmd.emptyHint": "Doğal dil modunu dene: Tab", "cmd.hint.nav": "gez", "cmd.hint.run": "çalıştır", "cmd.hint.close": "kapat", "cmd.hint.mode": "mod",
  "cmd.proto": "prototip", "cmd.protoToast": "Prototip: \"{label}\" gerçek bilgisayarda çalıştırılmadı.",
  "cmd.risk.title": "Önizleme · onay gerekir", "cmd.risk.body": "{n} öğe · {size} · Geri Dönüşüm Kutusu'na taşınır (geri alınabilir)",
  "cmd.risk.note": "Prototip: hiçbir dosya silinmez veya taşınmaz.", "cmd.risk.cancel": "İptal", "cmd.risk.confirm": "Onayla (prototip)",
  "cmd.a.theme": "Temayı değiştir", "cmd.a.lang": "Switch language to English", "cmd.a.motion": "Hareketi azalt / aç", "cmd.a.focus": "Odak oturumu başlat",
  "cmd.a.cleanup": "Geliştirme önbelleklerini temizle…", "cmd.a.dock": "Dock konumunu değiştir", "cmd.a.island": "Island senaryosunu değiştir",
  "cmd.nl.unknown": "Bu komutu anlayamadım. Örnek: \"projeleri aç\", \"odak başlat\", \"temayı açık yap\".",

  "isl.label": "S Island", "isl.asst": "Asistan: {n} onay kartı bekliyor", "isl.scenario": "Senaryo", "isl.demo": "demo senaryosu",
  "isl.idle": "Boşta", "isl.workspace": "Aktif çalışma alanı", "isl.focus": "Odak", "isl.ai": "AI görevi", "isl.background": "Arka plan görevi", "isl.warning": "Sistem uyarısı",
  "isl.idle.v": "Sakin", "isl.workspace.v": "Development · S", "isl.ai.v": "Claude CLI · test yazıyor", "isl.background.v": "Depolama taraması %{p}",
  "isl.warning.v": "D: %92 dolu", "isl.ai.d": "Oturum 14 dk · 3 dosya değişti · onay bekleyen eylem yok", "isl.background.d": "C:\\Proje · 18.420 dosya · iptal edilebilir",
  "isl.warning.d": "Arşiv sürücüsünde 38 GB boş. C: üzerindeki geliştirme önbellekleri 21,4 GB (öneri).", "isl.workspace.d": "4 uygulama · 2 servis · Odak kapalı",
  "isl.idle.d": "Etkin görev yok.", "isl.focus.d": "Bildirimler sessiz · bitince 5 dk mola", "isl.expand": "Ayrıntıları göster", "isl.collapse": "Daralt",
  "isl.cancel": "İptal et", "isl.review": "İncele", "isl.open": "Aç",

  "set.title": "Ayarlar", "set.theme": "Tema", "set.lang": "Dil", "set.motion": "Hareket", "set.dock": "Dock",
  "set.system": "Sistem", "set.dark": "Koyu", "set.light": "Açık", "set.full": "Tam", "set.reduced": "Azaltılmış",
  "set.bottom": "Alt", "set.left": "Sol", "set.compact": "Kompakt", "set.autohide": "Odakta otomatik gizle", "set.reset": "Prototip verisini sıfırla",
  "dock.label": "S Dock", "dock.pin": "Dock'a sabitle", "dock.unpin": "Dock'tan kaldır", "dock.moveLeft": "Sola taşı", "dock.moveRight": "Sağa taşı",
  "dock.moveUp": "Yukarı taşı", "dock.moveDown": "Aşağı taşı", "dock.customize": "Dock'u düzenle", "dock.reorderHint": "Alt + ok: yeniden sırala",
  "dock.pinned": "Sabitlenmiş", "dock.available": "Eklenebilir",

  "time.min": "{n} dk önce", "time.hour": "{n} sa önce", "time.day": "{n} gün önce", "time.now": "şimdi",
};

const en: Dict = {
  "app.name": "S", "app.studio": "Personal Command Center", "app.prototype": "Demo data", "app.demoData": "Demo data",
  "app.demoNote": "This screen shows demo data. Real in this version: settings, the window and the Focus timer. No folders, processes or accounts were read.",
  "app.skip": "Skip to content",
  "nav.home": "Home", "nav.projects": "Projects", "nav.workspaces": "Workspaces", "nav.command": "S Command", "nav.settings": "Settings", "nav.island": "S Island",

  "home.state.label": "Work state", "home.state.hint": "Prototype: in the product this follows the active workspace",
  "home.state.neutral": "Neutral", "home.state.development": "Development", "home.state.gamedev": "Game dev", "home.state.study": "Study", "home.state.focus": "Focus",
  "home.greet.morning": "Good morning", "home.greet.day": "Good afternoon", "home.greet.evening": "Good evening", "home.greet.night": "Good night",
  "home.ctx.neutral": "No workspace selected yet.", "home.ctx.development": "Development workspace · working on {project}",
  "home.ctx.gamedev": "Game Development workspace · working on {project}", "home.ctx.study": "Study workspace · 2 sessions planned today",
  "home.ctx.focus": "Focus session · notifications muted",
  "home.continue": "Continue working", "home.lastSession": "Last session {time} · {phase}",
  "home.today": "Today", "home.inProgress": "In progress", "home.quick": "What would you like to do? Ctrl K",
  "home.pick.title": "Where shall we start?", "home.pick.lede": "Pick a workspace and S prepares its apps, folders and project together.",
  "home.pick.open": "Prepare {room}",
  "home.study.title": "Algorithms and data structures", "home.study.sub": "Today's plan · 2 × 50 min", "home.study.next": "Next: graph algorithms, BFS/DFS",
  "home.study.notes": "Notebook", "home.study.deck": "Review cards · 34",
  "home.focus.task": "Now", "home.focus.start": "Start", "home.focus.pause": "Pause", "home.focus.resume": "Resume", "home.focus.reset": "Reset",
  "home.focus.end": "End focus", "home.focus.hint": "The dock hides during focus; move to the bottom edge to reveal it.",
  "home.sys.label": "System", "home.sys.cpu": "CPU", "home.sys.ram": "Memory", "home.sys.disk": "C: free", "home.sys.temp": "Temperature", "home.sys.unavailable": "unavailable",
  "home.sys.services": "{n} services running", "home.sys.gpu": "GPU",

  "projects.title": "Projects", "projects.count": "{n} projects", "projects.search": "Search projects…", "projects.searchLabel": "Search projects",
  "projects.tech": "Technology", "projects.status": "Status", "projects.sort": "Sort", "projects.all": "All",
  "projects.sort.recent": "Recently worked", "projects.sort.name": "Name", "projects.view.gallery": "Gallery", "projects.view.list": "List",
  "projects.featured": "Active now", "projects.favorites": "Favourites", "projects.collection.games": "Games", "projects.allProjects": "All projects",
  "projects.empty": "No project matches these filters.", "projects.clear": "Clear filters",
  "projects.fav.add": "Add to favourites", "projects.fav.remove": "Remove from favourites", "projects.open": "Open", "projects.more": "More actions",
  "projects.ctx.reveal": "Reveal folder", "projects.ctx.terminal": "Open in terminal", "projects.ctx.ide": "Open in editor", "projects.ctx.protoOnly": "prototype · not executed",
  "projects.lastWorked": "Last worked", "projects.col.name": "Name", "projects.col.status": "Status", "projects.col.stack": "Stack", "projects.col.last": "Last worked",
  "projects.keyboardHint": "Arrows: move · Enter: open · F: favourite · Shift+F10: menu",

  "status.active": "Active", "status.paused": "Paused", "status.planning": "Planning", "status.prototype": "Prototype", "status.shipped": "Shipped",

  "project.back": "Projects", "project.prev": "Previous project", "project.next": "Next project", "project.switch": "Switch project",
  "project.continue": "Continue working", "project.continueNote": "Prototype: no real editor, terminal or service is started.",
  "project.phase": "Phase", "project.phases": "Phase progress",
  "project.tab.overview": "Overview", "project.tab.tasks": "Tasks", "project.tab.notes": "Notes", "project.tab.activity": "Activity", "project.tab.files": "Files",
  "project.next3": "Up next", "project.issues": "Open issues", "project.recent": "Recent activity", "project.git": "Git", "project.stack": "Tech stack",
  "project.services": "Services", "project.ai": "AI sessions", "project.files": "File and report shortcuts",
  "project.git.branch": "Branch", "project.git.changes": "{n} changes", "project.git.clean": "clean", "project.git.ahead": "{n} ahead", "project.git.behind": "{n} behind",
  "project.svc.running": "running", "project.svc.stopped": "stopped", "project.noIssues": "No open issues.", "project.noServices": "No services defined.",
  "project.addNote": "Add a note…", "project.noteSaved": "Note stored in this browser (prototype).",
  "project.done": "done", "project.current": "now",

  "ws.title": "Workspaces", "ws.lede": "Each workspace is a room: apps, folders, sites and services open together.",
  "ws.development": "Development", "ws.gamedev": "Game Development", "ws.study": "Study", "ws.creative": "Creative", "ws.gaming": "Gaming", "ws.personal": "Personal",
  "ws.d.development": "Multi-monitor development desk", "ws.d.gamedev": "Game and 3D design studio", "ws.d.study": "Books, notes, desk lamp",
  "ws.d.creative": "Creative desk with design tools", "ws.d.gaming": "Gaming setup, controlled light", "ws.d.personal": "Calm, simple personal space",
  "ws.interactive": "Interactive 3D", "ws.concept": "Visual concept · not interactive",
  "ws.view3d": "3D", "ws.view2d": "2D list", "ws.reset": "Reset camera", "ws.zoomIn": "Zoom in", "ws.zoomOut": "Zoom out",
  "ws.objects": "Objects", "ws.selectHint": "Select an object: click it in the scene or pick it from the list.",
  "ws.focusObj": "Focus", "ws.opens": "Opens with this room", "ws.prepare": "Prepare room", "ws.prepareNote": "Prototype: no application is launched.",
  "ws.loading": "Loading 3D scene…", "ws.webglMissing": "WebGL is not available. Showing the 2D list view.",
  "ws.controls": "Drag: orbit · Wheel: zoom · Double-click: focus",
  "ws.obj.monitorMain": "Main monitor", "ws.obj.monitorSide": "Side monitor", "ws.obj.keyboard": "Keyboard", "ws.obj.pc": "Computer", "ws.obj.lamp": "Desk lamp", "ws.obj.mug": "Mug", "ws.obj.chair": "Chair",
  "ws.obj.d.monitorMain": "Editor and terminal layout", "ws.obj.d.monitorSide": "Docs and browser", "ws.obj.d.keyboard": "Shortcuts: S Command Ctrl K",
  "ws.obj.d.pc": "Local services (sample): vite :5174, tauri dev", "ws.obj.d.lamp": "Desk light", "ws.obj.d.mug": "Break reminder in 50 min", "ws.obj.d.chair": "Ergonomic reminders off",
  "ws.screen.code": "Code", "ws.screen.terminal": "Terminal", "ws.screen.docs": "Docs", "ws.lamp.on": "Turn lamp off", "ws.lamp.off": "Turn lamp on",

  "ws.kind.app": "App", "ws.kind.folder": "Folder", "ws.kind.site": "Site", "ws.kind.service": "Service",
  "ws.sceneLabel": "Development workspace, interactive 3D scene. Arrow keys orbit, plus and minus zoom, 0 resets, Enter focuses the selected object.",
  "ws.keys": "Arrows: orbit · + / −: zoom · 0: reset", "ws.screen": "Screen", "ws.none": "No object selected",
  "ws.conceptNote": "This room is a visual concept for now; scene interaction exists only in the Development room.", "ws.viewMode": "View", "ws.camera": "Camera",
  "cmd.placeholder": "Search commands, projects, workspaces or files…", "cmd.nl": "Natural language", "cmd.nlPlaceholder": "Describe what you want, e.g. \"open AFET360\"…",
  "cmd.nlNote": "Local rule-based prototype. Not AI; nothing is sent anywhere.",
  "cmd.group.recent": "Recent", "cmd.group.nav": "Navigate", "cmd.group.workspaces": "Workspaces", "cmd.group.projects": "Projects",
  "cmd.group.files": "Files", "cmd.group.actions": "Actions", "cmd.group.nl": "Understood command",
  "cmd.empty": "No results for \"{q}\".", "cmd.emptyHint": "Try natural language mode: Tab", "cmd.hint.nav": "move", "cmd.hint.run": "run", "cmd.hint.close": "close", "cmd.hint.mode": "mode",
  "cmd.proto": "prototype", "cmd.protoToast": "Prototype: \"{label}\" was not executed on the real computer.",
  "cmd.risk.title": "Preview · needs confirmation", "cmd.risk.body": "{n} items · {size} · moved to Recycle Bin (undoable)",
  "cmd.risk.note": "Prototype: no file is deleted or moved.", "cmd.risk.cancel": "Cancel", "cmd.risk.confirm": "Confirm (prototype)",
  "cmd.a.theme": "Toggle theme", "cmd.a.lang": "Dili Türkçe yap", "cmd.a.motion": "Toggle reduced motion", "cmd.a.focus": "Start a focus session",
  "cmd.a.cleanup": "Clean development caches…", "cmd.a.dock": "Change dock position", "cmd.a.island": "Change Island scenario",
  "cmd.nl.unknown": "I could not understand that. Try: \"open projects\", \"start focus\", \"light theme\".",

  "isl.label": "S Island", "isl.asst": "Assistant: {n} approval cards waiting", "isl.scenario": "Scenario", "isl.demo": "demo scenario",
  "isl.idle": "Idle", "isl.workspace": "Active workspace", "isl.focus": "Focus", "isl.ai": "AI task", "isl.background": "Background task", "isl.warning": "System warning",
  "isl.idle.v": "Calm", "isl.workspace.v": "Development · S", "isl.ai.v": "Claude CLI · writing tests", "isl.background.v": "Storage scan {p}%",
  "isl.warning.v": "D: 92% full", "isl.ai.d": "Session 14 min · 3 files changed · no pending action", "isl.background.d": "C:\\Proje · 18,420 files · cancellable",
  "isl.warning.d": "38 GB free on the archive drive. Development caches on C: use 21.4 GB (suggestion).", "isl.workspace.d": "4 apps · 2 services · Focus off",
  "isl.idle.d": "No active task.", "isl.focus.d": "Notifications muted · 5 min break afterwards", "isl.expand": "Show details", "isl.collapse": "Collapse",
  "isl.cancel": "Cancel", "isl.review": "Review", "isl.open": "Open",

  "set.title": "Settings", "set.theme": "Theme", "set.lang": "Language", "set.motion": "Motion", "set.dock": "Dock",
  "set.system": "System", "set.dark": "Dark", "set.light": "Light", "set.full": "Full", "set.reduced": "Reduced",
  "set.bottom": "Bottom", "set.left": "Left", "set.compact": "Compact", "set.autohide": "Auto-hide in focus", "set.reset": "Reset prototype data",
  "dock.label": "S Dock", "dock.pin": "Pin to dock", "dock.unpin": "Remove from dock", "dock.moveLeft": "Move left", "dock.moveRight": "Move right",
  "dock.moveUp": "Move up", "dock.moveDown": "Move down", "dock.customize": "Customise dock", "dock.reorderHint": "Alt + arrows: reorder",
  "dock.pinned": "Pinned", "dock.available": "Available",

  "time.min": "{n} min ago", "time.hour": "{n} h ago", "time.day": "{n} d ago", "time.now": "now",
};

const DICTS: Record<Lang, Dict> = { tr: { ...tr, ...trIntel, ...trProd }, en: { ...en, ...enIntel, ...enProd } };
/** Lazy screens register their own strings when their chunk loads (keeps the shell bundle small). */
export function addDict(trD: Dict, enD: Dict) { Object.assign(DICTS.tr, trD); Object.assign(DICTS.en, enD); }
export const missing = new Set<string>();
/** Phase 02: product-mode wording that must win over any dictionary, even one registered later by a lazy
 *  screen (e.g. "stored in this browser" is false in the desktop app). Only the native shell registers these. */
const OVERRIDES: Record<Lang, Dict> = { tr: {}, en: {} };
export function addOverrides(trD: Dict, enD: Dict) { Object.assign(OVERRIDES.tr, trD); Object.assign(OVERRIDES.en, enD); }

export function t(key: string, vars: Record<string, string | number> = {}): string {
  const lang = store.get().lang;
  let s = OVERRIDES[lang][key] ?? DICTS[lang][key];
  if (s === undefined) { missing.add(`${lang}:${key}`); s = DICTS.tr[key] ?? key; }
  return s.replace(/\{(\w+)\}/g, (_, k) => String(vars[k] ?? `{${k}}`));
}
export const lang = () => store.get().lang;
/** Whether a key exists (for keys an engine sends: translate ours, fall back for anything else). */
export const hasKey = (key: string) => key in DICTS.tr || key in OVERRIDES[store.get().lang];
export const locale = () => (lang() === "tr" ? "tr-TR" : "en-GB");
export const fmtNum = (n: number, d = 0) => n.toLocaleString(locale(), { minimumFractionDigits: d, maximumFractionDigits: d });
export function ago(min: number) {
  if (min < 1) return t("time.now");
  if (min < 60) return t("time.min", { n: Math.round(min) });
  if (min < 60 * 24) return t("time.hour", { n: Math.round(min / 60) });
  return t("time.day", { n: Math.round(min / 1440) });
}
/** Key parity check for QA: keys present in one dictionary but not the other. */
export const parity = () => ({ onlyTr: Object.keys(DICTS.tr).filter((k) => !(k in DICTS.en)), onlyEn: Object.keys(DICTS.en).filter((k) => !(k in DICTS.tr)) });
