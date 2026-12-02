# Changelog

All notable changes to S are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/) (pre-1.0: anything may change).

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

[0.1.0-alpha.2]: https://github.com/ErdemYy/S/releases/tag/v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/ErdemYy/S/releases/tag/v0.1.0-alpha.1
