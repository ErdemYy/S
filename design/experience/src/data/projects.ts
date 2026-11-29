// PROTOTYPE DATA. Names come from the user's brief; every other value (descriptions, stacks,
// phases, git, services, AI sessions, tasks) is illustrative and was NOT read from disk.
export type Status = "active" | "paused" | "planning" | "prototype" | "shipped";
export interface Project {
  id: string; name: string; kind: "app" | "game" | "tool";
  tagline: { tr: string; en: string };
  status: Status; stack: string[]; lastWorkedMin: number; accent: string;
  phases: string[]; phase: number;
  git: { branch: string; changes: number; ahead: number; behind: number };
  services: { name: string; port?: number; running: boolean }[];
  ai: { tool: string; sessions: number; last: { tr: string; en: string } }[];
  tasks: { tr: string; en: string; done?: boolean }[];
  issues: { tr: string; en: string; sev: "warning" | "error" | "info" }[];
  activity: { min: number; tr: string; en: string; kind: "commit" | "note" | "ai" | "run" }[];
  files: { name: string; path: string }[];
}

const P: Project[] = [
  {
    id: "s", name: "S", kind: "tool",
    tagline: { tr: "Kişisel komuta merkezi", en: "Personal command center" },
    status: "active", stack: ["Tauri", "Rust", "TypeScript", "Three.js"], lastWorkedMin: 3, accent: "#FF6A3D",
    phases: ["00", "01A", "01B.1", "01B.2", "02", "03", "04"], phase: 2,
    git: { branch: "main", changes: 42, ahead: 0, behind: 0 },
    services: [{ name: "vite", port: 5174, running: true }, { name: "brand studio", port: 5173, running: true }, { name: "tauri dev", running: false }],
    ai: [{ tool: "Claude CLI", sessions: 4, last: { tr: "Workspaces 3D sahnesi", en: "Workspaces 3D scene" } }],
    tasks: [
      { tr: "Home durumlarını gözden geçir", en: "Review Home states" }, { tr: "Development 3D sahnesi QA", en: "QA the Development 3D scene" },
      { tr: "S Island senaryoları", en: "S Island scenarios" }, { tr: "ICO setini doğrula", en: "Verify the ICO set", done: true },
    ],
    issues: [{ tr: "Ekran okuyucu testi yapılmadı", en: "Screen reader test not done", sev: "warning" }, { tr: "Renk körlüğü simülasyonu bekliyor", en: "Colour-blindness simulation pending", sev: "info" }],
    activity: [
      { min: 3, kind: "ai", tr: "AI oturumu: 3D sahne kamera sınırları", en: "AI session: 3D camera limits" },
      { min: 48, kind: "commit", tr: "Logo A final varlıkları", en: "Logo A final assets" },
      { min: 190, kind: "note", tr: "Not: Dock odakta gizlenmeli", en: "Note: dock should hide in focus" },
      { min: 1500, kind: "run", tr: "Brand Review QA 68/68", en: "Brand Review QA 68/68" },
    ],
    files: [{ name: "PHASE_01B_1_REPORT.md", path: "docs/reports" }, { name: "DESIGN_SYSTEM.md", path: "docs" }, { name: "tokens.json", path: "design/tokens" }],
  },
  {
    id: "afet360", name: "AFET360", kind: "app",
    tagline: { tr: "Afet koordinasyonu için tek ekran (örnek açıklama)", en: "One screen for disaster coordination (sample)" },
    status: "active", stack: ["Flutter", "Firebase", "Maps"], lastWorkedMin: 140, accent: "#FF8A3D",
    phases: ["Keşif", "MVP", "Saha testi", "Yayın"], phase: 1,
    git: { branch: "feature/offline-sync", changes: 7, ahead: 3, behind: 1 },
    services: [{ name: "emulator", running: false }, { name: "functions", port: 5001, running: true }],
    ai: [{ tool: "Claude CLI", sessions: 2, last: { tr: "Çevrimdışı senkron planı", en: "Offline sync plan" } }, { tool: "Codex", sessions: 1, last: { tr: "Harita testleri", en: "Map tests" } }],
    tasks: [{ tr: "Çevrimdışı kuyruk", en: "Offline queue" }, { tr: "Toplanma alanı katmanı", en: "Assembly area layer" }, { tr: "Saha formu doğrulama", en: "Field form validation" }],
    issues: [{ tr: "Harita döşemeleri önbelleği büyüyor", en: "Map tile cache keeps growing", sev: "warning" }],
    activity: [{ min: 140, kind: "commit", tr: "Senkron çakışma çözümü", en: "Sync conflict resolution" }, { min: 900, kind: "ai", tr: "AI: test senaryoları", en: "AI: test scenarios" }],
    files: [{ name: "README.md", path: "" }, { name: "saha-raporu.pdf", path: "docs" }],
  },
  {
    id: "agnobet", name: "AğNöbet", kind: "app",
    tagline: { tr: "Nöbet planlama ağı (örnek açıklama)", en: "Duty rota network (sample)" },
    status: "paused", stack: ["Next.js", "PostgreSQL", "TypeScript"], lastWorkedMin: 4300, accent: "#4FD1C5",
    phases: ["Tasarım", "Çekirdek", "Entegrasyon", "Yayın"], phase: 2,
    git: { branch: "main", changes: 0, ahead: 0, behind: 4 },
    services: [{ name: "next dev", port: 3000, running: false }, { name: "postgres", port: 5432, running: false }],
    ai: [{ tool: "ChatGPT", sessions: 0, last: { tr: "Kayıt yok", en: "No record" } }],
    tasks: [{ tr: "Rota çakışma kuralları", en: "Rota conflict rules" }, { tr: "Takas talepleri", en: "Swap requests" }],
    issues: [],
    activity: [{ min: 4300, kind: "commit", tr: "Haftalık görünüm", en: "Weekly view" }],
    files: [{ name: "schema.sql", path: "db" }],
  },
  {
    id: "nobetci", name: "Nöbetçi", kind: "app",
    tagline: { tr: "Gece nöbetini kolaylaştıran yardımcı (örnek açıklama)", en: "A helper for night duty (sample)" },
    status: "planning", stack: ["Kotlin", "Android"], lastWorkedMin: 12000, accent: "#C9D4E8",
    phases: ["Fikir", "Prototip", "Beta"], phase: 0,
    git: { branch: "main", changes: 2, ahead: 0, behind: 0 },
    services: [],
    ai: [{ tool: "Gemini", sessions: 1, last: { tr: "Kapsam taslağı", en: "Scope draft" } }],
    tasks: [{ tr: "Kullanıcı görüşmeleri", en: "User interviews" }, { tr: "Konum izni akışı", en: "Location permission flow" }],
    issues: [],
    activity: [{ min: 12000, kind: "note", tr: "Kapsam notları", en: "Scope notes" }],
    files: [{ name: "kapsam.md", path: "" }],
  },
  {
    id: "cloud-comber", name: "Cloud Comber", kind: "game",
    tagline: { tr: "Bulutları tarayan sakin bir oyun (örnek açıklama)", en: "A calm game about combing clouds (sample)" },
    status: "prototype", stack: ["Unity", "C#"], lastWorkedMin: 2600, accent: "#e9c4b4",
    phases: ["Konsept", "Dikey dilim", "İçerik", "Cila"], phase: 1,
    git: { branch: "vertical-slice", changes: 11, ahead: 2, behind: 0 },
    services: [{ name: "Unity Editor", running: false }],
    ai: [{ tool: "Claude CLI", sessions: 1, last: { tr: "Rüzgâr shader'ı", en: "Wind shader" } }],
    tasks: [{ tr: "Rüzgâr alanı mekaniği", en: "Wind field mechanic" }, { tr: "Ses atmosferi", en: "Ambient audio" }],
    issues: [{ tr: "Library klasörü 14 GB", en: "Library folder is 14 GB", sev: "info" }],
    activity: [{ min: 2600, kind: "commit", tr: "Bulut LOD", en: "Cloud LOD" }],
    files: [{ name: "GDD.md", path: "docs" }],
  },
  {
    id: "wrong-floor", name: "Wrong Floor", kind: "game",
    tagline: { tr: "Asansör hep yanlış kata çıkıyor (örnek açıklama)", en: "The elevator always stops at the wrong floor (sample)" },
    status: "active", stack: ["Godot", "GDScript"], lastWorkedMin: 380, accent: "#F5C84C",
    phases: ["Konsept", "Prototip", "Bölüm tasarımı", "Yayın"], phase: 2,
    git: { branch: "level-4", changes: 5, ahead: 1, behind: 0 },
    services: [{ name: "Godot Editor", running: true }],
    ai: [{ tool: "Claude CLI", sessions: 3, last: { tr: "Bölüm 4 bulmaca dengesi", en: "Level 4 puzzle balance" } }],
    tasks: [{ tr: "4. kat bulmacası", en: "Floor 4 puzzle" }, { tr: "Asansör sesi", en: "Elevator sound" }, { tr: "Oyun içi ipucu sistemi", en: "In-game hint system" }],
    issues: [{ tr: "Kaydetme sırasında takılma", en: "Hitch on save", sev: "error" }],
    activity: [{ min: 380, kind: "commit", tr: "4. kat yerleşimi", en: "Floor 4 layout" }, { min: 1440, kind: "ai", tr: "AI: diyalog metinleri", en: "AI: dialogue lines" }],
    files: [{ name: "levels.md", path: "design" }, { name: "playtest-03.md", path: "notes" }],
  },
];

export const projects = P;
export const byId = (id: string) => P.find((p) => p.id === id);
export const allTech = () => [...new Set(P.flatMap((p) => p.stack))].sort((a, b) => a.localeCompare(b, "tr"));
