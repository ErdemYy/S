// ═══════════════════════════════════════════════════════════════════════════
// PROTOTYPE FIXTURE WORLD — one typed source of demo truth for System, Storage, AI Center,
// Knowledge and System Atlas. Nothing here is measured on this computer.
// Architectural rule: screens read demo data only through this module (and projects.ts), so the
// native data layer (Phase 03+) can replace it behind the same shapes without touching UI code.
// Cross-screen consistency is enforced here and checked by consistency() (QA).
// ═══════════════════════════════════════════════════════════════════════════
import { projects } from "./projects";

export type L = { tr: string; en: string };
/** Availability (ADR-0007). `why` explains non-available states to the user. */
export type Av<T> =
  | { s: "available"; v: T }
  | { s: "unknown"; why: L }
  | { s: "unavailable"; why: L }
  | { s: "permission"; why: L };
const ok = <T,>(v: T): Av<T> => ({ s: "available", v });
const unk = (tr: string, en: string): Av<never> => ({ s: "unknown", why: { tr, en } });
const na = (tr: string, en: string): Av<never> => ({ s: "unavailable", why: { tr, en } });
/** Screen-level load state used by the demo state switcher. */
export type LoadState = "available" | "loading" | "empty" | "unknown" | "unavailable" | "error";

// ── Hardware (sample configuration, NOT this computer) ──────────────────────
export type PartId = "board" | "cpu" | "cooler" | "gpu" | "ram" | "ssd" | "psu" | "io";
export interface Metric { k: string; label: L; value: Av<string>; bar?: number }
export interface Part { id: PartId; name: L; spec: L; metrics: Metric[]; apps?: string[] }
const pct = (n: number) => ({ v: `%${n}`, bar: n / 100 });
export const RAM_TOTAL_MB = 32 * 1024;
export const RAM_USED_MB = 14438; // 44 % — matches Home (development state)
export const CPU_UTIL = 12; // matches Home
export const parts: Part[] = [
  { id: "cpu", name: { tr: "İşlemci", en: "Processor" }, spec: { tr: "8 çekirdek · 16 iş parçacığı · örnek", en: "8 cores · 16 threads · sample" },
    metrics: [
      { k: "util", label: { tr: "Kullanım", en: "Utilisation" }, value: ok(pct(CPU_UTIL).v), bar: pct(CPU_UTIL).bar },
      { k: "freq", label: { tr: "Frekans", en: "Frequency" }, value: ok("4,2 GHz") },
      { k: "temp", label: { tr: "Sıcaklık", en: "Temperature" }, value: na("Sensör sürücüsü gerekir; S yönetici yetkisi istemez", "Needs a sensor driver; S never asks for admin rights") },
      { k: "power", label: { tr: "Güç", en: "Power" }, value: unk("Bu platform paket gücünü bildirmiyor", "This platform does not report package power") },
    ], apps: ["VS Code", "Microsoft Edge", "Node.js"] },
  { id: "gpu", name: { tr: "Ekran kartı", en: "Graphics card" }, spec: { tr: "12 GB VRAM · PCIe 4.0 x16 · örnek", en: "12 GB VRAM · PCIe 4.0 x16 · sample" },
    metrics: [
      { k: "util", label: { tr: "Kullanım", en: "Utilisation" }, value: ok("%9"), bar: 0.09 },
      { k: "vram", label: { tr: "VRAM", en: "VRAM" }, value: ok("3,1 / 12 GB"), bar: 3.1 / 12 },
      { k: "temp", label: { tr: "Sıcaklık", en: "Temperature" }, value: ok("46 °C") },
      { k: "power", label: { tr: "Güç tüketimi", en: "Power draw" }, value: ok("38 W") },
      { k: "freq", label: { tr: "Çekirdek frekansı", en: "Core clock" }, value: ok("1.410 MHz") },
    ], apps: ["Godot Editor", "Microsoft Edge", "S Core Experience"] },
  { id: "ram", name: { tr: "Bellek", en: "Memory" }, spec: { tr: "2 × 16 GB DDR5 · 2 yuva boş · örnek", en: "2 × 16 GB DDR5 · 2 slots free · sample" },
    metrics: [
      { k: "used", label: { tr: "Kullanılan", en: "In use" }, value: ok("14,1 / 32 GB"), bar: RAM_USED_MB / RAM_TOTAL_MB },
      { k: "speed", label: { tr: "Hız", en: "Speed" }, value: ok("5600 MT/s") },
      { k: "commit", label: { tr: "Ayrılmış", en: "Committed" }, value: ok("19,8 GB") },
    ] },
  { id: "ssd", name: { tr: "NVMe SSD (C:)", en: "NVMe SSD (C:)" }, spec: { tr: "953,9 GB · M.2 2280 · örnek", en: "953.9 GB · M.2 2280 · sample" },
    metrics: [
      { k: "free", label: { tr: "Boş", en: "Free" }, value: ok("312 GB"), bar: 1 - 312 / 953.9 },
      { k: "health", label: { tr: "Sağlık", en: "Health" }, value: ok("%97") },
      { k: "temp", label: { tr: "Sıcaklık", en: "Temperature" }, value: ok("41 °C") },
    ] },
  { id: "cooler", name: { tr: "Soğutma", en: "Cooling" }, spec: { tr: "Kule hava soğutucu · 2 fan · örnek", en: "Tower air cooler · 2 fans · sample" },
    metrics: [{ k: "rpm", label: { tr: "Fan hızı", en: "Fan speed" }, value: unk("Anakart fan sensörünü açığa çıkarmıyor", "The board does not expose its fan sensor") }] },
  { id: "psu", name: { tr: "Güç kaynağı", en: "Power supply" }, spec: { tr: "750 W · 80+ Gold · modüler · örnek", en: "750 W · 80+ Gold · modular · sample" },
    metrics: [{ k: "load", label: { tr: "Yük", en: "Load" }, value: na("Güç kaynağı telemetri sağlamıyor", "The power supply provides no telemetry") }] },
  { id: "board", name: { tr: "Anakart", en: "Motherboard" }, spec: { tr: "ATX · 4 DIMM · 2 × M.2 · örnek", en: "ATX · 4 DIMM · 2 × M.2 · sample" },
    metrics: [{ k: "bios", label: { tr: "Ürün yazılımı", en: "Firmware" }, value: ok("UEFI · 2025-09") }, { k: "chipset", label: { tr: "Yonga seti sıcaklığı", en: "Chipset temp" }, value: na("Sensör sürücüsü gerekir", "Needs a sensor driver") }] },
  { id: "io", name: { tr: "Bağlantı noktaları", en: "Ports" }, spec: { tr: "6 × USB · 2.5 GbE · 2 × DP · HDMI · örnek", en: "6 × USB · 2.5 GbE · 2 × DP · HDMI · sample" },
    metrics: [{ k: "usb", label: { tr: "USB aygıtları", en: "USB devices" }, value: ok("Klavye · Fare · Kulaklık") }, { k: "eth", label: { tr: "Ethernet bağlantısı", en: "Ethernet link" }, value: ok("1 Gb/s") }] },
];

// ── Processes / services / ports / network / docker / wsl ──────────────────
export interface Proc { pid: number; name: string; app: string; cpu: number; memMB: number; project?: string; protected?: boolean }
// CPU values sum to CPU_UTIL; memory sums to RAM_USED_MB together with the kernel remainder.
const P_RAW: Omit<Proc, "pid">[] = [
  { name: "msedge.exe", app: "Microsoft Edge", cpu: 1.1, memMB: 610 }, { name: "msedge.exe", app: "Microsoft Edge", cpu: 0.9, memMB: 420 },
  { name: "msedge.exe", app: "Microsoft Edge", cpu: 0.4, memMB: 260 }, { name: "msedge.exe", app: "Microsoft Edge", cpu: 0.2, memMB: 190 },
  { name: "Code.exe", app: "VS Code", cpu: 1.4, memMB: 720 }, { name: "Code.exe", app: "VS Code", cpu: 0.8, memMB: 480 }, { name: "Code.exe", app: "VS Code", cpu: 0.3, memMB: 310 },
  { name: "node.exe", app: "Node.js", cpu: 0.7, memMB: 260, project: "s" }, // vite :5174
  { name: "python.exe", app: "Python", cpu: 0.1, memMB: 38, project: "s" }, // brand studio :5173
  { name: "node.exe", app: "Node.js", cpu: 0.3, memMB: 190, project: "afet360" }, // functions :5001
  { name: "claude.exe", app: "Claude CLI", cpu: 0.6, memMB: 240, project: "s" },
  { name: "Godot.exe", app: "Godot Editor", cpu: 1.9, memMB: 1180, project: "wrong-floor" },
  { name: "Docker Desktop.exe", app: "Docker Desktop", cpu: 0.2, memMB: 340 }, { name: "com.docker.backend.exe", app: "Docker Desktop", cpu: 0.3, memMB: 160 },
  { name: "vmmemWSL", app: "WSL", cpu: 1.1, memMB: 3900 },
  { name: "WindowsTerminal.exe", app: "Windows Terminal", cpu: 0.1, memMB: 120 }, { name: "explorer.exe", app: "Windows", cpu: 0.3, memMB: 210 },
  { name: "dwm.exe", app: "Windows", cpu: 0.6, memMB: 180, protected: true }, { name: "csrss.exe", app: "Windows", cpu: 0.1, memMB: 6, protected: true },
  { name: "svchost.exe", app: "Windows", cpu: 0.2, memMB: 64, protected: true }, { name: "svchost.exe", app: "Windows", cpu: 0.1, memMB: 42, protected: true },
  { name: "MsMpEng.exe", app: "Windows", cpu: 0.2, memMB: 230, protected: true }, { name: "System", app: "Windows", cpu: 0.1, memMB: 2, protected: true },
];
export const processes: Proc[] = P_RAW.map((p, i) => ({ ...p, pid: 1000 + ((i * 7919) % 30000) + i * 3 }));
export const KERNEL_MB = RAM_USED_MB - processes.reduce((a, p) => a + p.memMB, 0); // kernel, drivers, cache

export type SvcState = "running" | "stopped";
export interface Service { id: string; name: string; kind: "dev" | "windows" | "container"; state: SvcState; port?: number; project?: string; pid?: number; protected?: boolean }
const pidOf = (name: string, project?: string) => processes.find((p) => p.name === name && p.project === project)?.pid;
export const services: Service[] = [
  // dev services mirror projects.ts exactly (same names, ports and running state)
  ...projects.flatMap((p) => p.services.filter((s) => !/Editor/.test(s.name)).map((s): Service => ({
    id: `${p.id}:${s.name}`, name: s.name, kind: s.name === "postgres" || s.name === "emulator" ? "container" : "dev", state: s.running ? "running" : "stopped", port: s.port, project: p.id,
    pid: s.running ? (s.name === "brand studio" ? pidOf("python.exe", p.id) : pidOf("node.exe", p.id)) : undefined,
  }))),
  { id: "win:docker", name: "Docker Desktop Service", kind: "windows", state: "running" },
  { id: "win:wsl", name: "WSL Service", kind: "windows", state: "running", protected: true },
  { id: "win:spooler", name: "Print Spooler", kind: "windows", state: "running" },
  { id: "win:wuauserv", name: "Windows Update", kind: "windows", state: "stopped", protected: true },
  { id: "win:sshagent", name: "OpenSSH Authentication Agent", kind: "windows", state: "stopped" },
];
export interface Port { port: number; proto: "TCP" | "UDP"; addr: string; owner: string; pid?: number; service?: string; container?: string; protected?: boolean }
export const ports: Port[] = [
  ...services.filter((s) => s.state === "running" && s.port).map((s): Port => ({ port: s.port!, proto: "TCP", addr: "127.0.0.1", owner: s.name, pid: s.pid, service: s.id })),
  { port: 11434, proto: "TCP", addr: "127.0.0.1", owner: "ollama", container: "ollama" },
  { port: 135, proto: "TCP", addr: "0.0.0.0", owner: "svchost.exe", protected: true },
  { port: 445, proto: "TCP", addr: "0.0.0.0", owner: "System", protected: true },
];
export interface NetIf { id: string; name: string; state: Av<string>; down?: string; up?: string }
export const network: NetIf[] = [
  { id: "eth", name: "Ethernet", state: ok("1 Gb/s"), down: "2,4 Mb/s", up: "0,3 Mb/s" },
  { id: "wifi", name: "Wi-Fi", state: na("Bağdaştırıcı kapalı", "Adapter disabled") },
  { id: "wsl", name: "vEthernet (WSL)", state: ok("sanal / virtual"), down: "0,1 Mb/s", up: "0,1 Mb/s" },
];
export interface Image { name: string; sizeMB: number }
export const dockerImages: Image[] = [
  { name: "ollama/ollama", sizeMB: 3480 }, { name: "postgres:16", sizeMB: 438 }, { name: "firebase-emulator", sizeMB: 1240 },
  { name: "node:22", sizeMB: 1120 }, { name: "python:3.12", sizeMB: 1020 }, { name: "unityci/editor", sizeMB: 9800 }, { name: "<none> (dangling)", sizeMB: 9302 },
];
export const DOCKER_VOLUMES_MB = { "ollama-models": 4100, pgdata: 700 } as const;
export const DOCKER_BUILD_CACHE_MB = 6800;
export interface Container { id: string; name: string; image: string; state: "running" | "exited"; port?: number; project?: string; provides?: string }
export const containers: Container[] = [
  { id: "ollama", name: "ollama", image: "ollama/ollama", state: "running", port: 11434, provides: "local-ai" },
  { id: "agnobet-postgres", name: "agnobet-postgres", image: "postgres:16", state: "exited", port: 5432, project: "agnobet" },
  { id: "afet360-emulator", name: "afet360-emulator", image: "firebase-emulator", state: "exited", project: "afet360" },
];
export interface Distro { name: string; state: "running" | "stopped"; version: 2; sizeMB: number }
export const wsl: Distro[] = [
  { name: "Ubuntu-24.04", state: "running", version: 2, sizeMB: 22000 },
  { name: "docker-desktop", state: "running", version: 2, sizeMB: dockerImages.reduce((a, i) => a + i.sizeMB, 0) + DOCKER_VOLUMES_MB["ollama-models"] + DOCKER_VOLUMES_MB.pgdata + DOCKER_BUILD_CACHE_MB },
  { name: "Debian", state: "stopped", version: 2, sizeMB: 2900 },
];

// ── Storage: hierarchical tree (MB). Folder sizes are always sums of children. ─────────────
export type FileKind = "deps" | "build" | "cache" | "media" | "archive" | "doc" | "code" | "vm" | "app" | "system";
export type Cat = "rebuild" | "personal" | "system";
export const CAT_OF: Record<FileKind, Cat> = { deps: "rebuild", build: "rebuild", cache: "rebuild", vm: "system", app: "system", system: "system", media: "personal", archive: "personal", doc: "personal", code: "personal" };
export interface FNode { id: string; name: string; kind?: FileKind; size: number; children?: FNode[]; project?: string; modified?: number /* days ago */; parent?: FNode }
type Spec = [string, number | Spec[], FileKind?, string?, number?];
// [name, sizeMB | children, kind, project, modifiedDaysAgo]
const TREE_C: Spec[] = [
  ["Proje", [
    ["S", [["spikes\\tauri-smoke\\src-tauri\\target", 4915, "build", "s", 41], ["node_modules", 1240, "deps", "s", 0], ["design", 410, "code", "s", 0], ["docs", 18, "doc", "s", 0], [".git", 96, "code", "s", 0]]],
    ["AFET360", [["build", 1946, "build", "afet360", 2], ["android\\.gradle", 2300, "cache", "afet360", 9], ["assets", 820, "media", "afet360", 30], ["lib", 60, "code", "afet360", 2]]],
    ["AğNöbet", [["node_modules", 980, "deps", "agnobet", 3], [".next", 640, "build", "agnobet", 3], ["db", 12, "code", "agnobet", 3]]],
    ["Nöbetçi", [["app\\build", 1100, "build", "nobetci", 8], [".gradle", 900, "cache", "nobetci", 8], ["app\\src", 22, "code", "nobetci", 8]]],
    ["Cloud Comber", [["Library", 14438, "cache", "cloud-comber", 2], ["Builds", 6200, "build", "cloud-comber", 14], ["Assets", 9800, "media", "cloud-comber", 2]]],
    ["Wrong Floor", [[".godot", 1450, "cache", "wrong-floor", 0], ["builds", 2100, "build", "wrong-floor", 6], ["assets", 3300, "media", "wrong-floor", 0]]],
    ["_arsiv", [["2024-projeler.zip", 5200, "archive", undefined, 400], ["eski-unity.7z", 2500, "archive", undefined, 610]]],
  ]],
  ["Users\\%USERNAME%", [
    ["Downloads", [["installers", 18400, "app", undefined, 60], ["archives", 12600, "archive", undefined, 120], ["videos", 9100, "media", undefined, 200]]],
    ["Documents", [["Ders", 4200, "doc", undefined, 5], ["Raporlar", 2600, "doc", undefined, 20], ["ml-deneyler\\.venv", 3400, "deps", undefined, 33]]],
    ["Pictures", 24000, "media", undefined, 10], ["Videos", 41000, "media", undefined, 45],
    ["AppData\\Local", [
      ["pnpm-cache", 614, "cache", undefined, 0], ["pip\\cache", 2300, "cache", undefined, 33], ["Temp", 4200, "cache", undefined, 0], ["Unity\\cache", 3100, "cache", undefined, 14],
      ["Docker\\wsl", [["images", dockerImages.reduce((a, i) => a + i.sizeMB, 0), "vm", undefined, 1], ["volumes", DOCKER_VOLUMES_MB["ollama-models"] + DOCKER_VOLUMES_MB.pgdata, "vm", undefined, 1], ["build-cache", DOCKER_BUILD_CACHE_MB, "cache", undefined, 12]]],
      ["Packages\\Ubuntu-24.04", 22000, "vm", undefined, 0], ["Packages\\Debian", 2900, "vm", undefined, 180],
    ]],
  ]],
  ["Program Files", [["Unity\\Editor 6000", 11800, "app", undefined, 90], ["Docker", 3900, "app", undefined, 30], ["Blender", 1100, "app", undefined, 70], ["Godot", 210, "app", undefined, 40], ["Diğer uygulamalar", 31000, "app", undefined, 30]]],
];
export const DISK = { C: { capacityMB: 976794, freeMB: 312 * 1024, label: "C:", name: { tr: "Sistem · NVMe", en: "System · NVMe" } }, D: { capacityMB: 476 * 1024, freeMB: 38 * 1024, label: "D:", name: { tr: "Arşiv · SATA", en: "Archive · SATA" } } };
const build = (s: Spec, parent: FNode | undefined, path: string): FNode => {
  const [name, body, kind, project, modified] = s; const id = `${path}\\${name}`;
  const n: FNode = { id, name, kind, project, modified, size: 0, parent };
  if (Array.isArray(body)) { n.children = body.map((c) => build(c, n, id)); n.size = n.children.reduce((a, c) => a + c.size, 0); } else n.size = body;
  return n;
};
export function makeTree(): FNode {
  const root: FNode = { id: "C:", name: "C:", size: 0, children: [] };
  root.children = TREE_C.map((s) => build(s, root, "C:"));
  const scanned = root.children.reduce((a, c) => a + c.size, 0);
  const used = DISK.C.capacityMB - DISK.C.freeMB;
  // honest remainder: space the demo scan did not attribute (Windows, pagefile, hibernation, restore points)
  root.children.push({ id: "C:\\<system>", name: "Windows + sistem (taranmadı)", kind: "system", size: used - scanned, parent: root, modified: 0 });
  root.size = used; return root;
}
export const sumOk = (n: FNode): boolean => !n.children || (n.size === n.children.reduce((a, c) => a + c.size, 0) && n.children.every(sumOk));
export const leaves = (n: FNode): FNode[] => (n.children ? n.children.flatMap(leaves) : [n]);
export const findNode = (n: FNode, id: string): FNode | null => (n.id === id ? n : n.children?.map((c) => findNode(c, id)).find(Boolean) ?? null);

export type CleanId = "unity-library" | "unity-builds" | "node-modules" | "py-venv" | "rust-target" | "docker-images" | "docker-volumes" | "archives" | "downloads";
export interface CleanCat { id: CleanId; name: L; match: (n: FNode) => boolean; risk: "low" | "medium" | "high"; rebuild: L; effect: L }
export const CLEAN: CleanCat[] = [
  { id: "unity-library", name: { tr: "Unity Library", en: "Unity Library" }, match: (n) => n.name === "Library" && n.project === "cloud-comber", risk: "low", rebuild: { tr: "Evet · Unity açılışta yeniden içe aktarır (uzun sürebilir)", en: "Yes · Unity re-imports on open (can take long)" }, effect: { tr: "İlk açılış yavaşlar.", en: "First open is slower." } },
  { id: "unity-builds", name: { tr: "Unity build çıktıları", en: "Unity build outputs" }, match: (n) => n.name === "Builds" && n.project === "cloud-comber", risk: "medium", rebuild: { tr: "Evet · yeniden derlenir", en: "Yes · rebuild required" }, effect: { tr: "Paylaşılmış eski build'ler kaybolur.", en: "Previously shared builds are lost." } },
  { id: "node-modules", name: { tr: "node_modules", en: "node_modules" }, match: (n) => n.name === "node_modules", risk: "low", rebuild: { tr: "Evet · pnpm install", en: "Yes · pnpm install" }, effect: { tr: "Sonraki kurulum ağ kullanır.", en: "Next install uses the network." } },
  { id: "py-venv", name: { tr: "Python sanal ortamları", en: "Python virtual environments" }, match: (n) => /\.venv$/.test(n.name), risk: "medium", rebuild: { tr: "Kısmen · requirements dosyası gerekir", en: "Partly · needs a requirements file" }, effect: { tr: "Sabitlenmemiş paket sürümleri değişebilir.", en: "Unpinned package versions may change." } },
  { id: "rust-target", name: { tr: "Rust target", en: "Rust target" }, match: (n) => /target$/.test(n.name), risk: "low", rebuild: { tr: "Evet · cargo build", en: "Yes · cargo build" }, effect: { tr: "İlk derleme uzar.", en: "First build takes longer." } },
  { id: "docker-images", name: { tr: "Docker imajları", en: "Docker images" }, match: (n) => n.name === "images" && /Docker/.test(n.parent?.name ?? ""), risk: "medium", rebuild: { tr: "Evet · yeniden indirilir", en: "Yes · pulled again" }, effect: { tr: "Kapsayıcılar yeniden indirme gerektirir.", en: "Containers need a re-pull." } },
  { id: "docker-volumes", name: { tr: "Docker birimleri", en: "Docker volumes" }, match: (n) => n.name === "volumes" && /Docker/.test(n.parent?.name ?? ""), risk: "high", rebuild: { tr: "Hayır · veritabanı ve model verisi kaybolur", en: "No · database and model data are lost" }, effect: { tr: "agnobet-postgres verisi ve ollama modelleri silinir.", en: "agnobet-postgres data and ollama models are deleted." } },
  { id: "archives", name: { tr: "Proje arşivleri", en: "Project archives" }, match: (n) => n.kind === "archive" && /_arsiv/.test(n.id), risk: "high", rebuild: { tr: "Hayır · tek kopya olabilir", en: "No · may be the only copy" }, effect: { tr: "Yedeğiniz yoksa geri alınamaz.", en: "Irreversible without a backup." } },
  { id: "downloads", name: { tr: "İndirilen dosyalar", en: "Downloads" }, match: (n) => /Downloads$/.test(n.parent?.name ?? "") && n.name === "installers", risk: "medium", rebuild: { tr: "Çoğunlukla · yeniden indirilebilir", en: "Mostly · can be re-downloaded" }, effect: { tr: "Çevrimdışı kurulum dosyaları kaybolur.", en: "Offline installers are lost." } },
];
// 30-day usage history of C: (GB used, demo). Ends at today's value.
export const HISTORY: number[] = (() => { const end = (DISK.C.capacityMB - DISK.C.freeMB) / 1024; const out: number[] = []; let v = end - 34; for (let i = 0; i < 30; i++) { v += [1.8, -0.4, 0.9, 2.6, -1.2, 0.7][i % 6] + (i === 18 ? 6.5 : 0); out.push(+v.toFixed(1)); } const k = end - out[29]; return out.map((x) => +(x + k).toFixed(1)); })();

// ── AI Center ───────────────────────────────────────────────────────────────
export type Tool = "claude" | "codex" | "chatgpt" | "gemini" | "deepseek" | "local";
export type TaskState = "idle" | "working" | "waiting" | "reviewing" | "blocked" | "completed" | "unknown" | "unavailable";
export type Dept = "design" | "frontend" | "backend" | "qa" | "research" | "docs" | "infra" | "planning";
export const TOOLS: Record<Tool, { name: string; source: Av<string> }> = {
  claude: { name: "Claude", source: ok("CLI · demo") }, codex: { name: "Codex", source: ok("CLI · demo") },
  chatgpt: { name: "ChatGPT", source: unk("Web oturumu; yerel kayıt yok", "Web session; no local record") }, gemini: { name: "Gemini", source: ok("CLI · demo") },
  deepseek: { name: "DeepSeek", source: na("Bağlı değil", "Not connected") }, local: { name: "Local AI", source: ok("ollama :11434 · demo") },
};
export interface Session { id: string; tool: Tool; dept: Dept; station: string; project?: string; state: TaskState; task: L; minutes?: number; files?: number; note?: L }
export const DEPTS: Dept[] = ["design", "frontend", "backend", "qa", "research", "docs", "infra", "planning"];
// Two stations per department; each station hosts at most one demo session.
export const sessions: Session[] = [
  { id: "s1", tool: "claude", dept: "qa", station: "qa-1", project: "s", state: "working", task: { tr: "Test yazıyor · Phase 01B.2 QA", en: "Writing tests · Phase 01B.2 QA" }, minutes: 14, files: 3 }, // = S Island "AI task"
  { id: "s2", tool: "codex", dept: "qa", station: "qa-2", project: "afet360", state: "reviewing", task: { tr: "Harita testlerini gözden geçiriyor", en: "Reviewing map tests" }, minutes: 22, files: 5 },
  { id: "s3", tool: "claude", dept: "design", station: "design-1", project: "s", state: "completed", task: { tr: "Workspaces 3D sahnesi", en: "Workspaces 3D scene" }, minutes: 95, files: 12 },
  { id: "s4", tool: "gemini", dept: "planning", station: "planning-1", project: "nobetci", state: "completed", task: { tr: "Kapsam taslağı", en: "Scope draft" }, minutes: 18 },
  { id: "s5", tool: "claude", dept: "backend", station: "backend-1", project: "afet360", state: "waiting", task: { tr: "Çevrimdışı senkron planı · onay bekliyor", en: "Offline sync plan · awaiting approval" }, minutes: 31, files: 2 },
  { id: "s6", tool: "codex", dept: "backend", station: "backend-2", project: "agnobet", state: "blocked", task: { tr: "Rota kuralları · postgres kapalı", en: "Rota rules · postgres is down" }, minutes: 7, note: { tr: "agnobet-postgres kapsayıcısı durmuş (System › Docker).", en: "agnobet-postgres container is stopped (System › Docker)." } },
  { id: "s7", tool: "local", dept: "research", station: "research-1", state: "idle", task: { tr: "Boşta · model yüklü", en: "Idle · model loaded" } },
  { id: "s8", tool: "chatgpt", dept: "research", station: "research-2", project: "agnobet", state: "unknown", task: { tr: "Web oturumu · durum bilinmiyor", en: "Web session · state unknown" } },
  { id: "s9", tool: "claude", dept: "frontend", station: "frontend-1", project: "wrong-floor", state: "working", task: { tr: "Bölüm 4 bulmaca dengesi", en: "Level 4 puzzle balance" }, minutes: 41, files: 4 },
  { id: "s10", tool: "deepseek", dept: "docs", station: "docs-1", state: "unavailable", task: { tr: "Sağlayıcı bağlı değil", en: "Provider not connected" } },
  { id: "s11", tool: "gemini", dept: "docs", station: "docs-2", project: "s", state: "reviewing", task: { tr: "Rapor dilini gözden geçiriyor", en: "Reviewing report wording" }, minutes: 9 },
  { id: "s12", tool: "claude", dept: "infra", station: "infra-1", project: "s", state: "idle", task: { tr: "Boşta", en: "Idle" } },
];
export interface Prompt { id: string; title: L; body: string; cat: "code" | "review" | "test" | "docs" | "design" | "research"; tools: Tool[] }
export const prompts: Prompt[] = [
  { id: "p1", cat: "review", tools: ["claude", "codex"], title: { tr: "Değişikliği güvenlik açısından incele", en: "Security-review a change" }, body: "Review the diff for injection, path traversal and secret leaks. List findings by severity with file:line." },
  { id: "p2", cat: "test", tools: ["claude", "codex"], title: { tr: "Negatif test yaz", en: "Write a negative test" }, body: "For the IPC command {name}, write at least one negative test that proves invalid input is rejected in Rust." },
  { id: "p3", cat: "docs", tools: ["claude", "gemini"], title: { tr: "Faz raporu özeti", en: "Phase report summary" }, body: "Summarise the phase report in 5 bullets. Mark NOT_RUN and BLOCKED items explicitly; never call them PASS." },
  { id: "p4", cat: "code", tools: ["claude", "codex", "local"], title: { tr: "Fonksiyonu sadeleştir", en: "Simplify a function" }, body: "Simplify this function without changing behaviour. Keep names, add no dependencies, explain each change in one line." },
  { id: "p5", cat: "design", tools: ["claude", "chatgpt"], title: { tr: "Boş durum metni", en: "Empty-state copy" }, body: "Write empty-state copy (TR and EN) for {screen}: one sentence what is missing, one action. No exclamation marks." },
  { id: "p6", cat: "research", tools: ["gemini", "chatgpt", "deepseek"], title: { tr: "Kütüphane karşılaştırması", en: "Library comparison" }, body: "Compare {a} and {b} on licence, maintenance, bundle size and Windows support. Cite sources with dates." },
  { id: "p7", cat: "test", tools: ["codex"], title: { tr: "Görsel QA kontrol listesi", en: "Visual QA checklist" }, body: "Create a visual QA checklist for {screen} at 1280, 1920 and 2560 px, light/dark, TR/EN and reduced motion." },
  { id: "p8", cat: "code", tools: ["claude", "local"], title: { tr: "Three.js kaynaklarını temizle", en: "Dispose Three.js resources" }, body: "Audit this Three.js module for undisposed geometries, materials and textures; propose a destroy() that frees them." },
  { id: "p9", cat: "docs", tools: ["claude", "gemini", "chatgpt"], title: { tr: "ADR taslağı", en: "Draft an ADR" }, body: "Draft an ADR: context, decision, consequences, rejected options. Max one page. Turkish." },
  { id: "p10", cat: "review", tools: ["claude"], title: { tr: "Erişilebilirlik incelemesi", en: "Accessibility review" }, body: "Review this component for keyboard access, focus order, ARIA roles and colour-only meaning. WCAG 2.1 AA." },
  { id: "p11", cat: "research", tools: ["local"], title: { tr: "Çevrimdışı özet", en: "Offline summary" }, body: "Summarise the attached notes locally. Do not use the network." },
  { id: "p12", cat: "design", tools: ["claude"], title: { tr: "Mikro etkileşim önerisi", en: "Micro-interaction idea" }, body: "Propose one micro-interaction for {component} that uses the S motion tokens and respects reduced motion." },
];
export interface Handoff { id: string; from: Tool; to: Tool; project: string; when: number; summary: L; files: string[]; open: L[] }
export const handoffs: Handoff[] = [
  { id: "h1", from: "claude", to: "codex", project: "afet360", when: 140, summary: { tr: "Senkron çakışma çözümü yazıldı; harita testleri gözden geçirilmeli.", en: "Sync conflict resolution written; map tests need review." }, files: ["lib/sync/queue.dart", "test/map_layer_test.dart"], open: [{ tr: "Çevrimdışı kuyruk sınırı kaç olmalı?", en: "What should the offline queue limit be?" }] },
  { id: "h2", from: "gemini", to: "claude", project: "nobetci", when: 900, summary: { tr: "Kapsam taslağı hazır; konum izni akışı tasarlanacak.", en: "Scope draft ready; location permission flow next." }, files: ["kapsam.md"], open: [{ tr: "Arka plan konumu gerekli mi?", en: "Is background location required?" }] },
];

// ── Knowledge (documents and relations; demo corpus only) ─────────────────────
export type KType = "project" | "document" | "note" | "code" | "report" | "concept" | "reference";
export type Rel = "contains" | "references" | "implements" | "about" | "derived" | "related";
export interface KNode { id: string; type: KType; title: string; project?: string; tags: string[]; summary: L }
export interface KEdge { a: string; b: string; rel: Rel }
const K = (id: string, type: KType, title: string, tags: string, tr: string, en: string, project?: string): KNode => ({ id, type, title, tags: tags.split(" "), summary: { tr, en }, project });
export const kNodes: KNode[] = [
  ...projects.map((p) => K(`p:${p.id}`, "project", p.name, `${p.kind} ${p.stack.join(" ").toLowerCase()}`, p.tagline.tr, p.tagline.en, p.id)),
  K("d:arch", "document", "ARCHITECTURE.md", "mimari architecture tauri rust", "Modüler monolit, pencere ve veri akışı.", "Modular monolith, windows and data flow.", "s"),
  K("d:sec", "document", "SECURITY_MODEL.md", "güvenlik security shell", "Yasaklar ve risk seviyeleri.", "Prohibitions and risk tiers.", "s"),
  K("d:perf", "document", "PERFORMANCE_BUDGET.md", "performans performance", "Bellek ve CPU bütçeleri.", "Memory and CPU budgets.", "s"),
  K("d:adr8", "document", "ADR-0008 3D on demand", "3d threejs render", "3D isteğe bağlı, talep üzerine render.", "Optional 3D, on-demand rendering.", "s"),
  K("d:adr11", "document", "ADR-0011 S Island", "island native window", "Island bağımsız native penceredir.", "Island is an independent native window.", "s"),
  K("d:gdd", "document", "GDD.md", "unity oyun game design", "Cloud Comber oyun tasarım belgesi.", "Cloud Comber game design document.", "cloud-comber"),
  K("d:levels", "document", "levels.md", "godot level oyun game", "Wrong Floor bölüm tasarımı.", "Wrong Floor level design.", "wrong-floor"),
  K("d:docker-dev", "document", "docker-gelistirme.md", "docker container postgres", "Geliştirme kapsayıcıları kurulumu.", "Development container setup.", "agnobet"),
  K("r:saha", "report", "saha-raporu.pdf", "afet360 rapor report saha", "AFET360 saha testi bulguları.", "AFET360 field test findings.", "afet360"),
  K("r:afet-q3", "report", "AFET360 Q3 değerlendirme", "afet360 rapor report", "Çeyrek değerlendirmesi ve riskler.", "Quarterly review and risks.", "afet360"),
  K("r:p01b1", "report", "PHASE_01B_1_REPORT.md", "rapor report s qa", "Core Experience faz raporu.", "Core Experience phase report.", "s"),
  K("r:playtest", "report", "playtest-03.md", "oyun game playtest godot", "Üçüncü oyun testi notları.", "Third playtest notes.", "wrong-floor"),
  K("n:ml-reg", "note", "ML · Doğrusal regresyon", "ml makine öğrenmesi machine learning regresyon", "En küçük kareler, düzenlileştirme.", "Least squares, regularisation."),
  K("n:ml-gd", "note", "ML · Gradyan inişi", "ml makine öğrenmesi machine learning optimizasyon", "Öğrenme oranı ve yakınsama.", "Learning rate and convergence."),
  K("n:ml-tr", "note", "ML · Transformer notları", "ml makine öğrenmesi machine learning dikkat attention", "Dikkat mekanizması özetleri.", "Attention mechanism summaries."),
  K("n:ml-venv", "note", "ml-deneyler kurulumu", "ml python venv", "Deney ortamı ve bağımlılıklar.", "Experiment environment and deps."),
  K("n:docker-net", "note", "Docker ağ notları", "docker network ağ", "Köprü ağları ve port yayınlama.", "Bridge networks and port publishing."),
  K("n:shader", "note", "Unity shader notları", "unity shader oyun game", "Rüzgâr shader'ı denemeleri.", "Wind shader experiments.", "cloud-comber"),
  K("n:bfs", "note", "BFS / DFS özet", "algoritma algorithm graf graph ders", "Graf gezinme algoritmaları.", "Graph traversal algorithms."),
  K("n:island", "note", "Dock odakta gizlenmeli", "ux dock focus", "Odak sırasında Dock davranışı.", "Dock behaviour during focus.", "s"),
  K("c:devScene", "code", "devScene.ts", "threejs 3d render typescript", "Talep üzerine render eden sahne.", "On-demand rendering scene.", "s"),
  K("c:world", "code", "world.ts", "fixture veri data typescript", "Ortak prototip veri katmanı.", "Shared prototype data layer.", "s"),
  K("c:sync", "code", "lib/sync/queue.dart", "flutter dart sync offline", "Çevrimdışı senkron kuyruğu.", "Offline sync queue.", "afet360"),
  K("c:compose", "code", "docker-compose.yml", "docker compose postgres", "Postgres geliştirme kapsayıcısı.", "Postgres dev container.", "agnobet"),
  K("k:ondemand", "concept", "Talep üzerine render", "3d render performans performance", "Yalnız değişiklikte kare çiz.", "Draw only on change."),
  K("k:avail", "concept", "Veri dürüstlüğü", "availability unknown veri data", "Bilinmeyen değer 0 değildir.", "Unknown is not zero."),
  K("k:offline", "concept", "Çevrimdışı öncelik", "offline sync senkron", "Bağlantı yokken çalışma.", "Working without a connection."),
  K("k:ml", "concept", "Makine öğrenmesi", "ml makine öğrenmesi machine learning", "Veriden öğrenen modeller.", "Models that learn from data."),
  K("k:containers", "concept", "Kapsayıcılar", "docker container", "İzole çalışma ortamları.", "Isolated runtime environments."),
  K("k:graph", "concept", "Graf algoritmaları", "graf graph algoritma algorithm", "Düğüm ve kenar üzerinde arama.", "Search over nodes and edges."),
  K("f:three", "reference", "three.js docs", "threejs 3d", "Resmi three.js belgeleri.", "Official three.js documentation."),
  K("f:docker", "reference", "Docker docs", "docker container", "Resmi Docker belgeleri.", "Official Docker documentation."),
  K("f:unity", "reference", "Unity Manual", "unity oyun game", "Resmi Unity kılavuzu.", "Official Unity manual."),
  K("f:godot", "reference", "Godot docs", "godot oyun game", "Resmi Godot belgeleri.", "Official Godot documentation."),
  K("f:sklearn", "reference", "scikit-learn guide", "ml makine öğrenmesi python", "scikit-learn kullanıcı kılavuzu.", "scikit-learn user guide."),
];
export const kEdges: KEdge[] = [
  ...["d:arch", "d:sec", "d:perf", "d:adr8", "d:adr11", "r:p01b1", "c:devScene", "c:world", "n:island"].map((b) => ({ a: "p:s", b, rel: "contains" as Rel })),
  { a: "p:afet360", b: "r:saha", rel: "contains" }, { a: "p:afet360", b: "r:afet-q3", rel: "contains" }, { a: "p:afet360", b: "c:sync", rel: "contains" },
  { a: "p:cloud-comber", b: "d:gdd", rel: "contains" }, { a: "p:cloud-comber", b: "n:shader", rel: "contains" },
  { a: "p:wrong-floor", b: "d:levels", rel: "contains" }, { a: "p:wrong-floor", b: "r:playtest", rel: "contains" },
  { a: "p:agnobet", b: "d:docker-dev", rel: "contains" }, { a: "p:agnobet", b: "c:compose", rel: "contains" },
  { a: "c:devScene", b: "k:ondemand", rel: "implements" }, { a: "d:adr8", b: "k:ondemand", rel: "about" }, { a: "c:world", b: "k:avail", rel: "implements" }, { a: "d:arch", b: "k:avail", rel: "references" },
  { a: "c:sync", b: "k:offline", rel: "implements" }, { a: "r:saha", b: "k:offline", rel: "about" }, { a: "r:afet-q3", b: "r:saha", rel: "derived" },
  { a: "n:ml-reg", b: "k:ml", rel: "about" }, { a: "n:ml-gd", b: "k:ml", rel: "about" }, { a: "n:ml-tr", b: "k:ml", rel: "about" }, { a: "n:ml-venv", b: "n:ml-reg", rel: "related" },
  { a: "n:ml-gd", b: "n:ml-reg", rel: "related" }, { a: "n:ml-reg", b: "f:sklearn", rel: "references" }, { a: "n:ml-venv", b: "f:sklearn", rel: "references" },
  { a: "n:docker-net", b: "k:containers", rel: "about" }, { a: "d:docker-dev", b: "k:containers", rel: "about" }, { a: "c:compose", b: "k:containers", rel: "implements" }, { a: "d:docker-dev", b: "n:docker-net", rel: "references" },
  { a: "n:docker-net", b: "f:docker", rel: "references" }, { a: "d:docker-dev", b: "f:docker", rel: "references" },
  { a: "c:devScene", b: "f:three", rel: "references" }, { a: "d:gdd", b: "f:unity", rel: "references" }, { a: "n:shader", b: "f:unity", rel: "references" }, { a: "d:levels", b: "f:godot", rel: "references" },
  { a: "r:playtest", b: "d:levels", rel: "derived" }, { a: "n:bfs", b: "k:graph", rel: "about" }, { a: "k:graph", b: "k:ml", rel: "related" }, { a: "r:p01b1", b: "d:perf", rel: "references" },
  { a: "d:adr11", b: "d:arch", rel: "references" }, { a: "n:island", b: "d:adr11", rel: "related" },
];

// ── System Atlas (operational ecosystem; every relation carries its evidence) ──
export type AType = "computer" | "workspace" | "project" | "application" | "process" | "service" | "container" | "port" | "ai" | "storage";
export type Evidence = "declared" | "observed" | "inferred";
export interface AEntity { id: string; type: AType; name: string; active: boolean; ref?: string }
export interface ARel { a: string; b: string; verb: "runs" | "uses" | "belongs" | "supports" | "works" | "in" | "stores" | "listens"; ev: Evidence }
export const WS_OF: Record<string, string> = { s: "development", afet360: "development", agnobet: "development", nobetci: "development", "cloud-comber": "gamedev", "wrong-floor": "gamedev" };
export function atlas() {
  const E: AEntity[] = [{ id: "pc", type: "computer", name: "Bu bilgisayar", active: true }];
  const R: ARel[] = [];
  ["development", "gamedev", "study"].forEach((w) => { E.push({ id: `w:${w}`, type: "workspace", name: w, active: w !== "study", ref: w }); R.push({ a: "pc", b: `w:${w}`, verb: "in", ev: "declared" }); });
  projects.forEach((p) => { E.push({ id: `p:${p.id}`, type: "project", name: p.name, active: p.status === "active", ref: p.id }); R.push({ a: `p:${p.id}`, b: `w:${WS_OF[p.id]}`, verb: "belongs", ev: "declared" }); });
  services.filter((s) => s.kind !== "windows" && s.kind !== "container").forEach((s) => { E.push({ id: `s:${s.id}`, type: "service", name: s.name, active: s.state === "running", ref: s.id }); R.push({ a: `p:${s.project}`, b: `s:${s.id}`, verb: "runs", ev: "declared" }); });
  ports.filter((p) => !p.protected).forEach((p) => { E.push({ id: `o:${p.port}`, type: "port", name: `:${p.port}`, active: true, ref: String(p.port) }); if (p.service) R.push({ a: `s:${p.service}`, b: `o:${p.port}`, verb: "listens", ev: "observed" }); if (p.container) R.push({ a: `c:${p.container}`, b: `o:${p.port}`, verb: "listens", ev: "observed" }); });
  containers.forEach((c) => { E.push({ id: `c:${c.id}`, type: "container", name: c.name, active: c.state === "running", ref: c.id }); if (c.project) R.push({ a: `c:${c.id}`, b: `p:${c.project}`, verb: "supports", ev: "declared" }); });
  const apps = ["VS Code", "Microsoft Edge", "Godot Editor", "Docker Desktop", "Claude CLI"];
  apps.forEach((a) => { E.push({ id: `a:${a}`, type: "application", name: a, active: true, ref: a }); R.push({ a: "pc", b: `a:${a}`, verb: "runs", ev: "observed" }); });
  processes.filter((p) => p.project || p.app === "Docker Desktop").forEach((p) => {
    E.push({ id: `x:${p.pid}`, type: "process", name: `${p.name} · ${p.pid}`, active: true, ref: String(p.pid) });
    if (apps.includes(p.app)) R.push({ a: `x:${p.pid}`, b: `a:${p.app}`, verb: "belongs", ev: "observed" });
    const svc = services.find((s) => s.pid === p.pid); if (svc) R.push({ a: `s:${svc.id}`, b: `x:${p.pid}`, verb: "runs", ev: "observed" });
    else if (p.project) R.push({ a: `x:${p.pid}`, b: `p:${p.project}`, verb: "works", ev: "inferred" });
  });
  containers.forEach((c) => R.push({ a: "a:Docker Desktop", b: `c:${c.id}`, verb: "runs", ev: "observed" }));
  sessions.filter((s) => s.project && s.state !== "unavailable").forEach((s) => { E.push({ id: `ai:${s.id}`, type: "ai", name: `${TOOLS[s.tool].name} · ${s.dept}`, active: ["working", "reviewing", "waiting"].includes(s.state), ref: s.id }); R.push({ a: `ai:${s.id}`, b: `p:${s.project}`, verb: "works", ev: s.tool === "chatgpt" ? "inferred" : "observed" }); });
  E.push({ id: "st:C", type: "storage", name: "C:", active: true, ref: "C:" }, { id: "st:D", type: "storage", name: "D:", active: true, ref: "D:" });
  R.push({ a: "pc", b: "st:C", verb: "stores", ev: "observed" }, { a: "pc", b: "st:D", verb: "stores", ev: "observed" });
  projects.forEach((p) => R.push({ a: `p:${p.id}`, b: "st:C", verb: "uses", ev: "inferred" }));
  return { E, R };
}

// ── Cross-screen consistency (QA) ───────────────────────────────────────────
export function consistency() {
  const issues: string[] = [];
  const t = makeTree();
  if (!sumOk(t)) issues.push("storage: folder size != sum(children)");
  if (t.size !== DISK.C.capacityMB - DISK.C.freeMB) issues.push("storage: used != capacity - free");
  if ((t.children ?? []).some((c) => c.size < 0)) issues.push("storage: negative remainder");
  const cpu = +processes.reduce((a, p) => a + p.cpu, 0).toFixed(1); if (cpu !== CPU_UTIL) issues.push(`cpu sum ${cpu} != ${CPU_UTIL}`);
  if (KERNEL_MB <= 0) issues.push("ram: processes exceed used memory");
  const dockerTree = findNode(t, "C:\\Users\\%USERNAME%\\AppData\\Local\\Docker\\wsl"); if (dockerTree?.size !== wsl[1].sizeMB) issues.push("docker: wsl size mismatch");
  projects.forEach((p) => p.services.filter((s) => !/Editor/.test(s.name)).forEach((s) => { const w = services.find((x) => x.id === `${p.id}:${s.name}`); if (!w || (w.state === "running") !== s.running || w.port !== s.port) issues.push(`service mismatch ${p.id}:${s.name}`); }));
  containers.forEach((c) => { if (c.project) { const s = services.find((x) => x.project === c.project && x.kind === "container"); if (s && (s.state === "running") !== (c.state === "running")) issues.push(`container/service state mismatch ${c.id}`); } });
  const cmdItems = ["Cloud Comber\\Library", "spikes\\tauri-smoke\\src-tauri\\target", "AFET360\\build", "pnpm-cache"].map((n) => leaves(t).find((l) => l.id.endsWith(n))?.size ?? 0);
  const total = cmdItems.reduce((a, b) => a + b, 0) / 1024; if (Math.abs(total - 21.4) > 0.05) issues.push(`command cleanup total ${total.toFixed(2)} != 21.4 GB`);
  const { E, R } = atlas(); const ids = new Set(E.map((e) => e.id)); R.forEach((r) => { if (!ids.has(r.a) || !ids.has(r.b)) issues.push(`atlas dangling ${r.a}->${r.b}`); });
  const kids = new Set(kNodes.map((n) => n.id)); kEdges.forEach((e) => { if (!kids.has(e.a) || !kids.has(e.b)) issues.push(`knowledge dangling ${e.a}->${e.b}`); });
  sessions.forEach((s) => { if (s.project && !projects.some((p) => p.id === s.project)) issues.push(`session project ${s.id}`); });
  return issues;
}
