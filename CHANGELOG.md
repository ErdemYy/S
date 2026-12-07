# Changelog

All notable changes to S are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/) (pre-1.0: anything may change).

## [Unreleased]

## [0.9.0-beta.4] — 2026-12-07

Source-only pre-release for Phase 16 (no binaries; no signed installer yet).

Phase 16 — S Voice Intelligence & Natural Language Control (accepted 2026-12-07 with its current scope).

### Added
- `s-voice` (ADR-0026): push-to-talk voice commands for the Assistant (off by default), WASAPI capture only on explicit user action, review panel for action words and wake-word sessions, spoken replies through Windows OneCore TTS, limited conversation mode, optional "Hey S" wake word, microphone test, S Island voice capsule and tab, Settings › Voice with a model manager.
- `s-voice-worker.exe`: isolated helper (Job Object, clean environment) that loads the sherpa-onnx runtime only from S's own runtime folder; it exits when idle.
- Model and runtime installs only with a separate approval: fixed catalog, HTTPS only, SHA-256 / git-blob verification, two-step removal.
- Optional Timeline entries for voice sessions (duration and outcome only); global push-to-talk shortcut via RegisterHotKey (unassigned by default).

### Security
- Raw audio stays in memory; it is never written to SQLite, logs, audit, Timeline or Graphify. No approvals by voice. The voice engine runs no actions itself: transcripts reach the Assistant as text.

### Known limitations
- Real microphone, Whisper/VAD/KWS models, speaker output and "Hey S" detection are not verified (VOI-01…13). No partial transcripts, ducking or cloud voice providers yet.

## [0.9.0-beta.3] — 2026-12-06

Source-only pre-release for Phase 15 (no binaries; no signed installer yet).

Phase 15 — AI Task Orchestration & Multi-Agent Intelligence (accepted 2026-12-06).

### Added
- `s-orchestrator` (ADR-0025): AI Task Studio in the AI Center (board/list, task form, exact-prompt execution plans with single-use approvals, dependencies and gates, queue and limits, review center, agent profiles and teams), Claude Code headless dispatch through its official interface only, isolated `s-task/*` worktrees for write tasks (never merged or pushed by S), graceful cancel with a separately approved Stop, restart recovery, Intelligence Office bound to real task state, S Island task states, Assistant drafts (creation and execution are separate approvals), `aiTaskEvent` automation trigger, optional Timeline events, Atlas task nodes, schema v11.
- Fail-closed access verification: every Claude Code run is checked against the client's own `init` report (tools, permission mode, working folder, MCP servers); any mismatch or unapproved tool call stops that task's process tree as `PolicyViolation`.

### Changed
- Codex automatic tasks are disabled (fail-closed): its output does not report whether its sandbox is in effect. Tasks can be copied into Codex's own interactive session instead.

### Fixed
- Task processes inherited S's "ignore Ctrl+C" attribute after the first cancel, so later cancels and exits fell back to the timeout; S now clears it around each spawn (exit with a running task ≈3.4 s → ≈0.5 s).
- Scheduler lost wake-ups; tasks drafted in the same millisecond could start out of order.
- qa-ai expectations moved to the current Timeline and Atlas screens.

## [0.9.0-beta.2] — 2026-12-06

Source-only pre-release for Phase 14 (no binaries; no signed installer yet).

Phase 14 — Windows Control Engine (accepted 2026-12-06).

### Added
- `s-control` (ADR-0024): capability registry, closed typed actions with backend risk classes, single-use plan-bound approvals with stale-target refusal, display changes that revert after 15 s unless kept, power actions through Windows' own timer (no force) or S's cancellable countdown, file actions inside authorised folders (opaque ids, no overwrite, no delete, executables never opened), Smart Profiles, test-mode synthetic adapter. Research: `docs/WINDOWS_CONTROL_CAPABILITIES.md`.
- Control Center (`#/control`, 12 views): Quick Controls, audio mixer (per-app sessions), displays and brightness (WMI / DDC/CI), network / Wi-Fi / radios, devices, power, apps and windows, files, capture and clipboard snippets, profiles, Windows Settings links, history.
- Island quick cards: brightness, Wi-Fi, Bluetooth (in-Island approval), audio device, screenshot; live activities for brightness, screenshot, pending power, network and display revert.
- Assistant: 10 Windows-control tools and Turkish / English Local Intelligence intents (approval cards redeem the engine's own token).
- Automation: `desktopEvent` trigger (charger, battery, audio device, display layout) and `setVolume`, `pauseMedia`, `setBrightness`, `lockComputer` actions.
- Atlas (computer → monitor / audio output / device), optional Timeline events, S Command entries, Home status line.

### Fixed
- A display change's revert timer could take a newer change made after "Keep" and revert it early; the timer now only reverts its own change.
- A sleep / hibernate cancel that arrived right as S's countdown ended could still suspend the computer; check and take now happen under one lock.
- A display change not yet kept is reverted when S exits, and S's own sleep countdown is cancelled; a failed abort keeps the pending shutdown visible.

## [0.9.0-beta.1] — 2026-12-05

Source-only pre-release for Phase 12 + Phase 13 (no binaries; no signed installer yet).

Phase 13 — Native S Island & Desktop Integration (accepted 2026-12-05).

### Added
- `s-island` (pure desktop rules) and `s-desk` (Windows desktop services) — ADR-0023.
- Native S Island: a separate frameless, top-centre, always-on-top window outside the taskbar and Alt+Tab. It is small by default and grows on hover without taking focus; click opens tabbed panels (Focus, Media, Controls, Assistant, approvals, alerts).
- Deterministic activity priority: approval > alert > pinned > user order (Focus / Automation / AI / Media).
- Media sessions (Windows media controls), system volume / mute / output device, battery, optional loopback visualizer (opt-in, output only — never the microphone, nothing recorded).
- Global shortcuts via `RegisterHotKey` with honest conflict reporting (including AltGr).
- Optional S Dock (off by default), multi-monitor / DPI placement with fallback, per-monitor fullscreen suppression.
- In-Island notifications with per-type switches, quiet hours, duplicate suppression, rate limit and redaction.
- Opt-in start with Windows (HKCU Run, S's own value only).
- Settings → S Island: Desktop Integration settings.
- Assistant: `launch_application`, `control_media`, `set_system_volume` tools (approval cards only, TR/EN).

### Changed
- With the Island shown, the shared WebView2 browser stays alive while the main window is in the tray. With the Island off, the tray still has no WebView.
- Default global shortcuts are Ctrl+Alt+Space and Ctrl+Alt+Shift+A / I / S (Ctrl+Alt+letter is AltGr on many layouts).
- The roadmap was revised: Phase 14–19 add Windows control, AI task orchestration, voice, remote access, personal intelligence and unified experience; installer, signing and stable `v1.0.0` move to Phase 20.

Phase 12 — Unified System Atlas & Spatial Experiences (accepted 2026-12-05).

### Added
- `s-atlas` (ADR-0022): a pure unified graph core fed by the existing engine readers through `AtlasSource`, with no new collector. It provides:
  - canonical ids and duplicate suppression;
  - evidence, confidence and basis on every relation, plus stale runtime marking;
  - bounded queries (layers, search, neighbourhood, project mission view, 20–600 nodes with counted groups).
- Two new READ_ONLY commands: `atlas_get_graph` and `atlas_get_node`.
- Live System Atlas screen on the approved design. It offers:
  - layers, search, idle filter, zoom/pan/reset, focus on a node and neighbourhood depth;
  - relation and evidence details;
  - an accessible list view;
  - navigation to the owning S screen.
- Project Mission Atlas on Project Details.
- All six Workspaces rooms are real three.js scenes (shared kit and runtime). Their selectable objects are bound to existing capabilities; decor objects are labelled as decor. Each room has a 2D alternative.
- Hardware Lab and AI Office links into the Atlas. AI Office shows a pending-reply indicator (real hook state only).
- Living Home on the desktop shows real data only:
  - the most recent project;
  - today's Focus plan;
  - honest context;
  - Assistant quick access.
- "Ask the Assistant" from Storage, Automations and Timeline. The question is only prefilled; nothing is sent automatically.

### Changed
- Reality audit:
  - every desktop data source is reported as native in Settings → About (the `fixture` mode was removed);
  - the "demo data" brandline chip is no longer shown on live screens;
  - Settings → Providers points to the real AI Center and Assistant states instead of a static list.
- The Knowledge graph layout moved to a shared module (`components/forceLayout.ts`) that the Atlas reuses. Behaviour is unchanged.

## [0.8.0-alpha.1] — 2026-12-04

**Personal Intelligence & Assistant** pre-release (Phase 11). Alpha — not for production use. Source only (no binaries).

### Added
- `s-assistant` engine (ADR-0021), schema v10. Includes:
  - **Local Intelligence:** deterministic TR/EN intents answered from S's real data, with no model.
  - **Providers:** optional Ollama (loopback) and OpenAI / Anthropic / Gemini / OpenAI-compatible (WinHTTP, SSRF-checked endpoint).
  - **Tools:** 27 typed tools with schemas and risk labels.
  - **Approval cards:** single-use, plan-bound, re-validated against live state.
  - **Turns:** streaming with stop and retry.
  - **History controls:** conversation history with "don't save", retention and two-step clear.
- API keys are stored only in Windows Credential Manager. Every external send shows a preview first: what will be sent, what is withheld, and that it may cost money.
- Live Assistant screen (React) on the approved layout:
  - conversation list, context selection, sources and tool activity;
  - provider and privacy panels;
  - safe Markdown: no HTML, code is never run.
- "Ask the Assistant" from Project Details and Knowledge documents. Pending approval count on the in-app Island.

### Security
- An external-send consent is bound to the sharing policy and endpoint shown in its preview: if either changes before confirmation, the consent is void. During a turn, the consented policy is narrowed by the live setting, so turning sharing off takes effect immediately for later tool results.

### Known limitations
- Real OpenAI / Anthropic / Gemini accounts and a real Ollama model have not been verified end to end. Verification used synthetic servers and streams. OpenAI-compatible tool calls are unverified.


## [0.7.0-alpha.1] — 2026-12-04

**Timeline & Focus Intelligence** pre-release (Phase 10). Alpha — not for production use. Source only (no binaries).

### Added
- `s-activity` engine (ADR-0020), schema v9.
- Native Focus engine: Pomodoro 25/5, Deep 50/10, Extended 90/15, Custom, Open; pause, resume, complete, extend, break and skip. Durations are monotonic; sleep and clock changes are not counted; a crash or exit marks the block interrupted.
- Live Timeline (React): day, week and month views from S's own records, with filters, search, detail and coverage. "Not observed" is never shown as zero.
- Explainable summaries with no score: interval unions; human Focus, AI and automation are reported separately.
- Daily goals and day plans (Focus Studio). Focus summaries in Project Details and in the Atlas live layer.
- Settings › Privacy: optional app observer (off by default; preview + one-time consent), retention, and two-step history clear.

### Changed
- Automation Focus triggers and steps use the native Focus engine; `automation_focus_state` was removed.
- Revoking the app observer now waits for the sampling thread to close its last interval, so nothing is written after the revocation returns.

## [0.6.0-alpha.1] — 2026-12-03

**Automation Engine & Visual Workflow Studio** pre-release (Phase 09). Alpha — not for production use. Source only (no binaries).

### Added
- `s-automation` crate: closed set of 32 node types, validation, Kleene conditions, dry run, event-driven scheduler, single-use per-run approvals, cancellation, history and revisions (schema v8).
- 22 `automation_*` IPC commands; live Automation Studio (canvas + keyboard list, undo/redo, zoom/pan, validation, dry run, run, approval, cancel, templates, history).
- Integrations: Home, Project Details, S Command, Atlas, S Island indicator, Focus triggers, AI hook events (verified only).
- SQLite schema v8 (`automation_*` tables).

### Not included (by design)
- No shell, path, URL, deletion, process termination, service, registry, git write, docker or AI prompt actions.

### Fixed
- Knowledge helper time limit now covers spawn; a result that arrives after the deadline counts as a timeout (flaky CI test).
- Workspace activation: the end of a run is published only after its history row is written and the engine is free again (a new activation right after a finished one could briefly be refused as busy; flaky CI test).

## [0.5.0-alpha.1] — 2026-12-03

**Knowledge Engine & Local Knowledge Graph** pre-release (Phase 08). Alpha — not for production use. Source only (no binaries).

### Added
- **Knowledge engine (`s-knowledge`):** documents become searchable only after you grant a folder, a file or a
  registered project. Every grant starts with a metadata-only preview and a single-use confirmation; registering
  a project grants nothing by itself (README + docs folders by default, or the whole folder without code and
  dependencies). Drive roots, the profile root, Windows, program folders and AppData can never be a source.
- Markdown and text are read directly. PDF, DOCX, PPTX and XLSX are parsed by an isolated helper
  (`s-knowledge-parse.exe`) under a Windows Job Object (memory cap, no child processes, timeout, output cap).
  Macros, external relationships, embedded objects and PDF JavaScript are never run or followed. Zip bombs,
  corrupt and encrypted files are reported as such.
- Secrets are excluded by file name **and** by content (private keys, token formats, credential assignments).
  Reparse points, junctions and symlinks are not followed; cloud placeholders are never downloaded.
- Local SQLite FTS5 search with Turkish-aware folding (`ı/İ/ş/ğ/ç/ö/ü`), incremental and cancellable indexing,
  bounded text cache in a separate derived `knowledge-index.db`. Removing a source deletes its index content.
- Personal notes (safe Markdown without HTML, tags, favourites, `[[wiki links]]`, links to documents), Project
  Knowledge, and a knowledge graph of stated relationships only (≤ 600 nodes).
- Live **Knowledge** screen (approved design) and integrations: Home, Project Details, S Command, Atlas, Settings
  (permission centre) and a local retrieval adapter in Assistant (no model, nothing leaves the computer).
- SQLite schema v7 (`knowledge_*` tables).

### Not included (by design)
- No external embeddings or LLM, no OCR, no cloud sync, no source-code indexing, no document editing or deletion.

## [0.4.0-alpha.1] — 2026-12-03

**AI Center & Intelligence Office** pre-release (Phase 07). Alpha — not for production use. Source only (no binaries).

### Added
- **AI engine (`s-ai`):** detects installed AI tools and shows what each one can honestly report. Claude Code and
  Codex are observed through their **official hooks**, which S adds only after you preview the exact change and
  confirm it (single-use token; your existing hooks and settings are preserved, a backup is written, no BOM).
- `s-ai-hook.exe` helper: reads the hook input, keeps **metadata only** (event type, session id, tool name, working
  folder) and hands it to S over a user-only local named pipe. It never prints, never blocks the AI tool and always
  exits 0.
- Live **AI Center** (React, approved design): 3D/2D office with departments, sessions, paged activity, providers,
  privacy and permission centre (pause observation, retention 14 days by default, clear). Integrations: Home,
  S Command, Atlas (hook-matched session → project), Project Details, Timeline, in-window Island capsule.
- SQLite schema v6 (`ai_provider_prefs`, `ai_sessions`, `ai_events`, `ai_settings`) with bounded retention.

### Provider limitations (honest status)
- **Claude Code:** works end to end in local QA with the real helper and real pipe (synthetic hook input); a real
  Claude session has not been verified by automated tests (AI-01, manual).
- **Codex:** the same bridge is prepared, but it is **not verified**: Codex hooks require `/hooks` trust and the
  desktop (Store) app was not confirmed to run them (AI-02).
- **Antigravity:** process presence only (CPU/memory) — not evidence of AI activity. **Gemini CLI:** not supported.
- **Ollama:** read-only `127.0.0.1:11434` probe only after you press *Connect*; not verified against a real server
  (AI-05). No model downloads, no inference.
- **No usage or quota data** for any provider; S never estimates it (AI-07).

### Security
- No prompts, responses, tool inputs, messages or transcripts are read, sent or stored; no paid API calls; no
  reverse engineering, browser automation or private endpoints; no network listener.
- The pipe is user-only (SID DACL, remote clients rejected, first instance only) with no shared secret: both ends
  verify each other's executable image. The peer check is pinned to one process handle and rejects reused PIDs
  (process must be alive and created before the connection). Same-user malicious code can still forge *status*
  events (it cannot start any action); see SECURITY_MODEL §19 (AI-12). ADR-0017 accepted.

### Known limitations
- AI Center idle private working set ≈ 234 MB (process tree incl. WebView2) — optimisation candidate (AI-11).
- Light theme / English visual check of the AI Center is manual (AI-08). The native S Island is Phase 13.
- Knowledge, Automations and other screens remain prototypes with labelled demo data.

## [0.3.0-alpha.1] — 2026-12-02

**Storage Intelligence** pre-release (Phase 06). Alpha — not for production use. Source only (no binaries).

### Added
- **Storage Engine (`s-storage`):** scans only roots you grant (folder picker, a chosen local drive, or a registered
  project), only when you start them, after the scope is shown; progress, cancel, rescan. Metadata only — file
  contents are never opened.
- Logical size and on-disk (allocated) size side by side; hard links counted once; unscanned drive space shown
  explicitly. Bounded memory (folder/file node limits, collapsed deep folders keep exact totals).
- Live **File Universe** (React, approved design): treemap, sunburst, folder tree, paged file list with search and
  filters, "Show in Explorer", project sizes, scan history and comparison, drive-usage history.
- Developer artefact classification by evidence (Node, Rust, Python, Unity, Unreal) with category, risk, rebuild
  cost and reasons; protected source, `.git`, engine source and Windows folders.
- Cleanup **preview**: server-side plan → single-use confirmation (120 s) → re-verification of path, identity and
  content fingerprint. Integrations: Home, S Command, Atlas, Assistant, Settings, Project Details.
- SQLite schema v5 (storage roots, scan summaries, drive samples) with bounded, clearable retention.

### Security
- Junctions, symlinks and mount points are never followed; cloud-only files are not downloaded; network, optical
  and RAM drives are refused; no administrator rights. The frontend never sends paths.
- **Nothing is moved or deleted:** cleanup execution is a verified dry run because Recycle-Bin-only behaviour cannot be
  guaranteed by the Windows API; there is no permanent-delete fallback and the Recycle Bin is never emptied.
- Audit entries carry counts and ids only (no paths); no per-file index is stored. CSP unchanged. ADR-0016 accepted.
- Native QA now refuses to start while another S instance is running (single-instance routing could otherwise reach
  real user data).

### Known limitations
- Real Recycle Bin moves are not implemented (STO-01). Full-drive scans, OneDrive placeholders, "Show in Explorer",
  light theme/English and peak scan memory are manual/open (STO-02…08).
- AI Center, Knowledge, Automations and other screens remain prototypes with labelled demo data.

## [0.2.0-alpha.1] — 2026-12-02

**Projects & Workspaces** pre-release (Phase 04 + Phase 05). Alpha — not for production use. Source only (no binaries).

### Added
- **Projects Engine:** projects inside folders you grant (native folder picker, scoped paths); discovery and tech
  detection (Node, Rust, Python, Unity, Unreal, .NET, …); git state from file reads plus a vetted, fixed-argument
  `git.exe`; process → project links; audited open/launch with typed launchers (editor, terminal, Explorer, web).
  Live Projects gallery, Project Details and mission view (React).
- **Workspaces Engine:** saved app sets bound to projects, six room templates (installed apps only), known-app
  registry plus user-chosen programs behind a vetting gate and explicit approval.
- **Native window management:** monitor topology with DPI and negative coordinates, eight preset layouts, title-less
  window inventory, identity-validated placement (`HWND + PID + process start time`), layout snapshots and restore.
- Activation is plan → single-use server-side confirmation (120 s) → launch with back-off wait → place → per-step
  report; cancellation; one activation at a time; stale plans rejected. Layout Studio (drag, resize, keyboard).
- Integrations: Home quick switch, Project Details workspaces, S Command actions, in-window Island progress, Atlas
  relations (declared vs. observed), Timeline activation block, optional Focus start.
- SQLite schema v4 (projects, workspaces, custom apps, snapshots, activations) with automatic pre-migration backup.

### Security
- The frontend never sends paths, executables, command lines or window handles; windows are session tokens.
- Window titles, contents and screenshots are never read or stored; S never closes or minimises windows; elevated,
  system and UAC windows are reported as "no permission" and left alone. Still no administrator rights.
- Every new IPC command carries a risk label, Rust-side validation and negative tests; capability permissions remain
  typed S commands only (no shell/fs/sql/http/opener plugins); CSP unchanged.
- ADR-0014 (projects, git, launch) and ADR-0015 (workspaces, window management) accepted.

### Known limitations
- Multi-monitor / mixed DPI verified with synthetic tests only (WS-01); real-app launching and the native program
  picker need manual checks (WS-02/03); console tools are launched but not placed (WS-04); elevated windows are not
  supported (WS-06). Large real project roots not yet measured (PRJ-03).
- Storage, AI Center, Knowledge, Automations and other screens remain prototypes with labelled demo data.

## [0.1.0-alpha.2] — 2026-12-02

Security hardening pre-release. Alpha — not for production use. Source only (no binaries).

### Security
- Frontend: values rendered into HTML are encoded for their context (text/attribute, CSS selector, link); identifiers,
  enum values and URL parameters are validated against allow-lists; links accept in-app routes only.
- Saved automations are re-validated when loaded (strict ids, known node types, clipped text, numeric coordinates).
- Native navigation restrictions: the main window stays on the bundled frontend and `window.open` opens nothing.
  No new permissions; the Content-Security-Policy is unchanged and verified on the release build.
- Rust memory-safety improvements in the network and port readers (owned table with a non-null type, row counts
  bounded by the buffer).
- Security regression tests: unit tests, a native security QA suite on the release build (isolated test data), Rust
  tests for the navigation guard and buffer bounds, prototype URL-parameter QA.
- GitHub CodeQL review: all 55 initial alerts triaged; 44 closed by fixes, 13 dismissed individually with technical
  justification (test-only code or non-security heuristics); 0 open.

### Unchanged
- Features, approved screens and visuals (before/after visual comparison within run-to-run noise).

## [0.1.0-alpha.1] — 2026-12-01

First public pre-release: **Native Foundation & System Intelligence**. Alpha — not for production use.

### Added
- Native Windows desktop app (Tauri 2 + Rust): custom title bar, window geometry restore with multi-monitor safety,
  single instance, system tray with "keep running in tray / quit", typed IPC (23 commands) with Rust-side validation.
- SQLite persistence (bundled SQLite, versioned migrations with automatic backup), validated preferences.
- **System Engine (read-only):** live CPU, RAM, GPU (DXGI/PDH, NVIDIA via NVML), disks (capacity, activity, NVMe
  health), network; processes, Windows services, local ports; Docker (local engine, GET only) and WSL.
- One adaptive sampler shared by all screens; minimised windows stop UI sampling; the tray destroys the WebView.
- Metric history (15 min / 24 h in memory, optional 5-minute averages on disk) and rule-based health alerts.
- Permission Center: every data source with reason and mechanism, individually switchable; bounded security log.
- Live React-based System screen (Hardware Laboratory, Processes, Services, Network, Ports, Docker, WSL); live system
  line on Home; S Command system navigation; live relations layer in System Atlas.
- 14 interactive screens from the approved design, Floating S Dock, S Command palette, Focus timer, light/dark
  theme, Turkish/English.

### Changed
- Version scheme reset to `0.1.0-alpha.1` for the public release; the Cargo workspace version is the single source
  (`scripts/check-version.mjs`).
- Project licensed under Apache-2.0.

### Fixed
- Projects and Project Details screens leaked event listeners into later screens (could redraw Projects while
  typing in the System search, or misroute Atlas links).
- Telemetry switched off and on again could leave the System screen stuck in the "off" state.
- Date-dependent timeline test (failed on the first day of a month) and a timing-dependent theme/language test.

### Security
- Runs as a standard user; no administrator rights, no shell, no Tauri shell/fs/sql/http plugins.
- Read-only system access; command lines, environment variables, process memory, packet contents and remote
  addresses are not collected.
- Automated tests run S against an isolated `%TEMP%\s-test-*` data directory and verify the user's data is unchanged.

### Known limitations
- Source-only release: no signed installer or binary download.
- Many screens (Projects, Workspaces, Storage, AI Center, Knowledge, Automations, Timeline, Assistant) are prototypes
  with labelled demo data; their engines are planned.
- CPU temperature, fan speed and power-supply load are not available (no safe source without drivers/admin rights).
- Docker container resource usage and volume sizes are not read.
- Process termination and any other write action are intentionally absent.
- A few demo storage labels stay Turkish in the English UI.
- Screen-reader, real high-contrast theme, 125/150 % scaling and second-monitor checks are still manual/open
  (`docs/QA_OPEN_ITEMS.md`).

[0.7.0-alpha.1]: https://github.com/ErdemYy/S/releases/tag/v0.7.0-alpha.1
[0.6.0-alpha.1]: https://github.com/ErdemYy/S/releases/tag/v0.6.0-alpha.1
[0.5.0-alpha.1]: https://github.com/ErdemYy/S/releases/tag/v0.5.0-alpha.1
[0.4.0-alpha.1]: https://github.com/ErdemYy/S/releases/tag/v0.4.0-alpha.1
[0.3.0-alpha.1]: https://github.com/ErdemYy/S/releases/tag/v0.3.0-alpha.1
[0.2.0-alpha.1]: https://github.com/ErdemYy/S/releases/tag/v0.2.0-alpha.1
[0.1.0-alpha.2]: https://github.com/ErdemYy/S/releases/tag/v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/ErdemYy/S/releases/tag/v0.1.0-alpha.1
