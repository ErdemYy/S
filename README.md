<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/brand/final/s-logo-on-dark.svg">
    <img src="design/brand/final/s-logo-on-light.svg" alt="S logo" width="96" height="96">
  </picture>
</p>

<h1 align="center">S — Personal Command Center</h1>

<p align="center"><strong>Your whole digital workspace, in one calm place.</strong></p>

<p align="center">
  A local-first, spatial personal command center for Windows. Manage your projects, hardware, workspaces, AI tools,
  and digital workflows from one unified desktop experience.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: Apache 2.0" src="https://img.shields.io/badge/license-Apache_2.0-blue"></a>
  <img alt="Platform: Windows 11" src="https://img.shields.io/badge/platform-Windows_11-0078D4">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024_edition-B7410E">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB">
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-6-3178C6">
  <img alt="React 19" src="https://img.shields.io/badge/React-19-61DAFB">
  <img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-orange">
  <a href="https://github.com/ErdemYy/S/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ErdemYy/S/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/ErdemYy/S/releases"><img alt="Latest pre-release" src="https://img.shields.io/github/v/release/ErdemYy/S?include_prereleases&label=pre-release"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.tr.md">Türkçe</a></p>

<p align="center"><img src="docs/assets/screenshots/system-hardware.webp" alt="S Hardware Laboratory showing live CPU data of the computer it runs on" width="900"></p>

> [!WARNING]
> **S is beta software (`v0.9.0-beta.2`).** The native shell, the System Engine, Projects, Workspaces, Storage, the AI Center, Knowledge, the Automation engine, Timeline & Focus, the S Assistant, the System Atlas, the native S Island and the Windows Control Center are real; many other screens are
> **interactive prototypes with clearly labelled demo data**. Expect breaking changes. Not ready for production use.

## What S is

S brings the things you juggle every day — projects, development environments, system health, storage, knowledge,
automations and AI tools — into one keyboard-fast desktop app with a calm, spatial design: a floating dock, a command
palette, and 3D "rooms" that you can also use as plain 2D lists.

Principles: **real data or an honest "unavailable" (never invented numbers)** · local-first · permission before access
· read-only before write · light on your machine · original design.

## Features

### Working today (native, real data)

| Area | What works |
|---|---|
| Native Windows app | Tauri 2 + Rust; custom title bar, window geometry restore (multi-monitor safe), single instance, system tray, "keep running in tray / quit" choice |
| System Engine (read-only) | Live **CPU** (Task Manager counter, per logical processor, clock), **RAM** (in use, available, commit, cache, modules), **GPU** (any vendor via DXGI/PDH; NVIDIA temperature/power/clocks via the driver's NVML), **disks** (capacity per volume, live activity per physical disk, NVMe health), **network** (adapters, link speed, throughput) |
| Processes · Services · Ports | Read-only process list (search, sort, group, details on demand), Windows services, local listening TCP/UDP endpoints with owning process |
| Docker · WSL | Docker Engine status, containers, images, volumes (local engine only, GET requests only); WSL distributions and running state |
| History & alerts | 15-minute and 24-hour history in memory, optional 5-minute averages on disk (7 days by default); rule-based alerts with duration, hysteresis and cooldown |
| Permission Center | Every system data source listed with what, why and which Windows mechanism; each can be switched off; bounded security log |
| Projects Engine | Projects in folders you grant: discovery, tech detection, git state (file reads + a vetted fixed-argument `git.exe`), process → project links, audited open/launch with typed launchers |
| Workspaces | Saved app sets with real window layouts across monitors (DPI aware), layout snapshots, Layout Studio; launching/arranging only after a single-use confirmation; window titles and contents are never read |
| Everyday shell | SQLite-backed settings, Focus timer, floating **S Dock**, in-app **S Command** palette (Ctrl+K), light/dark theme, Turkish/English |

Values S cannot read safely are shown as **Not supported / Unavailable / Permission required** — for example CPU
temperature and fan speed, which Windows does not expose without a kernel driver or administrator rights.

### Preview, prototype and planned

All 14 screens exist and are interactive, but **having a screen does not mean it is backed by a native engine yet**.
Screens without an engine show a "Demo data" label.

| Feature | Status |
|---|---|
| Storage analysis and cleanup | **Real** — granted roots, metadata-only scans, developer artefacts; cleanup is a verified preview (nothing is deleted) |
| AI tool sessions and integrations | **Real, with limits** — Claude Code via official hooks (opt-in, previewed); Codex hooks prepared but **not verified**; Antigravity process-only; Gemini CLI not supported; Ollama only if you connect a local server. Metadata only — no prompts, transcripts or usage quotas |
| Knowledge indexing | **Real** — only folders, files or projects you grant (metadata preview + confirmation); local FTS5 search with Turkish folding, notes, graph of stated links; PDF/Office parsed in an isolated helper. No OCR, no embeddings, nothing leaves the computer |
| Automation engine | **Real** — closed set of typed triggers, conditions and actions (no shell, paths, URLs or deletion), dry run, per-run single-use approval for anything that opens something, cancellation, run history. Event-driven scheduler; nothing re-runs after a crash |
| Timeline & Focus | **Real** — native Focus sessions (monotonic time; sleep and clock changes not counted), day/week/month timeline from S's own records, explainable summaries with no score; "not observed" is never shown as zero. Optional foreground-app observer is off by default (previewed consent; app name only — never titles, keys, screens, URLs or content) |
| S Assistant | **Real** — Local Intelligence (deterministic TR/EN intents over S's own data, no model needed); optional Ollama (loopback only) or OpenAI / Anthropic / Gemini / OpenAI-compatible with your own key (Windows Credential Manager only). Every external send is previewed and consented; nothing is shared by default. Actions only through single-use approval cards. Real cloud providers are not yet verified end to end (manual) |
| Stand-alone native S Island | In-window prototype · planned (Phase 13) |

<details>
<summary><strong>More screenshots</strong></summary>

| | |
|---|---|
| <img src="docs/assets/screenshots/home.webp" alt="Home with live system line"> Home — the system line is live; projects and tasks are demo data | <img src="docs/assets/screenshots/command.webp" alt="S Command palette"> S Command (Ctrl+K) |
| <img src="docs/assets/screenshots/projects.webp" alt="Projects gallery (demo data)"> Projects (prototype, demo data) | <img src="docs/assets/screenshots/workspaces.webp" alt="Workspaces 3D room (demo data)"> Workspaces (prototype) |
| <img src="docs/assets/screenshots/ai-center.webp" alt="AI Center office (demo scenario)"> AI Center (prototype, demo scenario) | <img src="docs/assets/screenshots/storage.webp" alt="Storage map (demo tree)"> Storage (prototype, demo tree) |
| <img src="docs/assets/screenshots/automations.webp" alt="Automation studio (prototype)"> Automations (prototype editor; the live Studio replaces it in the native app) | |

All screenshots come from the real application (release build, English, dark theme, 1920×1080, isolated test profile).
</details>

## Install and run

There is **no signed installer or binary download yet**; `v0.9.0-beta.2` is a source release. Build it yourself:

**Requirements:** Windows 10/11 x64 · [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)
(preinstalled on Windows 11) · Rust stable with the MSVC toolchain · Visual Studio 2022 Build Tools (C++ workload,
Windows SDK) · Node.js 22+ · pnpm (version pinned by `packageManager` in `apps/desktop/package.json`; `corepack enable` installs it).

```powershell
git clone https://github.com/ErdemYy/S.git
cd S\apps\desktop
pnpm install
pnpm tauri build --no-bundle      # release build → ..\..\target\release\S.exe
..\..\target\release\S.exe
```

Development mode with hot reload: `pnpm app:dev`. More detail: [CONTRIBUTING.md](CONTRIBUTING.md) and
[docs/ENVIRONMENT.md](docs/ENVIRONMENT.md).

S stores its data in `%APPDATA%\app.s.desktop\s.db` (SQLite) and never needs administrator rights.

## Architecture

```
apps/desktop/            Tauri 2 app: typed IPC shell (Rust) + frontend (TypeScript; React for the live System screen)
crates/s-core            shared types: errors, Metric/Availability, preference schema (no I/O)
crates/s-persistence     SQLite (bundled), versioned migrations, history and audit tables
crates/s-security        SafeCommand allowlist, data-source permission policy, audit, redaction
crates/s-system          read-only telemetry: one adaptive sampler, Windows collectors, history, health rules
crates/s-projects        project discovery, tech detection, git state, typed launchers
crates/s-window          monitor topology, title-less window inventory, identity-checked placement
crates/s-workspaces      workspace records, plan → confirm → launch/arrange, layout snapshots
crates/s-storage         granted metadata-only scans, size tree, developer artefacts, verified cleanup preview
crates/s-ai              AI tool detection, consented hook setup, user-only local event pipe, observed session metadata
design/                  design tokens, brand assets, fonts (OFL), the approved interactive prototype
docs/                    architecture, security, IPC contracts, ADRs, phase reports (mostly Turkish)
```

- Typed IPC only (tauri-specta generates `bindings.ts`); no shell/fs/sql/http plugins are exposed to the UI.
- One sampler for all screens; a screen that is not visible costs nothing; minimised → UI sampling stops;
  tray → the WebView is destroyed.
- Windows data comes from documented APIs (PDH with English counter paths, IP Helper, SCM, DXGI, SMBIOS, storage
  IOCTLs) — no WMI polling, no PowerShell, no drivers. See [docs/SYSTEM_DATA_SOURCES.md](docs/SYSTEM_DATA_SOURCES.md).

Deep dives: [ARCHITECTURE](docs/ARCHITECTURE.md) · [IPC contracts](docs/IPC_CONTRACTS.md) · [ADRs](docs/adr/README.md).

## Security and privacy

- **Local-first.** No account, no cloud, no telemetry sent anywhere.
- **Least privilege.** Runs as the normal user (`asInvoker`); never asks for administrator rights or changes Windows
  security settings.
- **Minimal, confirmed actions.** System data is read-only. S does not end processes, change services, start Docker or
  WSL, or write anywhere except its own data folder. It only opens projects with typed launchers and starts/arranges
  workspace apps after an explicit single-use confirmation; it never closes or minimises your windows.
- **Not collected:** command lines, environment variables, process memory, window titles, packet contents, remote
  IP addresses, Docker volume contents.
- **Frontend is untrusted.** Every IPC input is validated in Rust; the frontend never sends paths, executables, command
  lines or window handles. External programs come only from an allow-list with typed arguments (no `cmd /c`, no
  PowerShell); user-chosen programs must pass a vetting gate and an explicit approval.

Details: [SECURITY_MODEL](docs/SECURITY_MODEL.md) · reporting a vulnerability: [SECURITY.md](SECURITY.md).

## Performance

Measured on the development machine (Ryzen 7 7735HS, RTX 4050 Laptop GPU, 16 GB, Windows 11) with the release build:

| Scenario | CPU (whole process tree) | Memory (private working set) |
|---|---|---|
| Home, live system line | ~0.08 % | ~114 MB |
| System Hardware view (3D + 1 s telemetry) | ~0.2 % | ~159 MB |
| Minimised | ~0.08 %, 0 frames rendered | — |
| In the tray (WebView destroyed) | 0 % | ~26 MB commit |

Warm start to first screen ≈ 0.85 s. Methods and budgets: [PERFORMANCE_BUDGET](docs/PERFORMANCE_BUDGET.md).
Your numbers will differ.

## Roadmap

Phases 00–11 (foundation, brand, approved prototype, native shell, System Engine, Projects Engine, Workspaces,
Storage Intelligence, AI Center, Knowledge Engine, Automation Engine, Timeline & Focus, S Assistant) are complete. Next: **Phase 12 — Unified System Atlas & Spatial Experiences**. Full plan: [ROADMAP](ROADMAP.md).

## Contributing

Issues and pull requests are welcome — please read [CONTRIBUTING.md](CONTRIBUTING.md) and the
[Code of Conduct](CODE_OF_CONDUCT.md) first. Most design and phase documents are written in Turkish; code, comments
and public-facing docs are in English.

## License

Licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
for third-party components (fonts are under the SIL Open Font License 1.1).

The Apache License does not grant rights to the **S name or logo** as trademarks. S is an independent project and is
not affiliated with or endorsed by the Apache Software Foundation, Microsoft, NVIDIA, Docker or Tauri.
