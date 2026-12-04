# Roadmap

S is built in phases. Each phase ends with a report and the maintainer's acceptance before it reaches `main`.
The detailed plan (Turkish) is in [docs/ROADMAP.md](docs/ROADMAP.md); phase reports are in [docs/reports/](docs/reports/).

| Phase | Scope | Status |
|---|---|---|
| 00 | Product foundation, architecture, security model, ADRs | ✅ Done |
| 01 | Brand identity (logo, tokens) and the approved interactive prototype of all 14 screens | ✅ Done |
| 02 | Native Windows shell: window, tray, lifecycle, SQLite settings, typed IPC | ✅ Done |
| 03 | Native System Engine: live hardware, processes, services, ports, Docker, WSL, history, alerts, Permission Center | ✅ Done — `v0.1.0-alpha.1` |
| 04 | Projects Engine: project discovery in allowed folders, tech detection, git, process/port → project links | ✅ Done — `v0.2.0-alpha.1` |
| 05 | Workspaces & native window management | ✅ Done — `v0.2.0-alpha.1` |
| 06 | Storage intelligence: permitted scans, large/duplicate files, cleanup to the Recycle Bin | ✅ Done — `v0.3.0-alpha.1` |
| 07 | AI Center: provider adapters, sessions (permission-based) | ✅ Done — `v0.4.0-alpha.1` |
| 08 | Knowledge engine: local indexing and search | ✅ Done — `v0.5.0-alpha.1` |
| 09 | Automation engine (typed, dry-run first) | ✅ Done — `v0.6.0-alpha.1` |
| 10 | Timeline & Focus with opt-in activity | ✅ Done — `v0.7.0-alpha.1` |
| 11 | S Assistant (LLM, tool calls through the permission system) | ✅ Done — `v0.8.0-alpha.1` |
| 12 | System Atlas & 3D experiences | Next |
| 13 | S Command, stand-alone native S Island, desktop integration | Planned |
| 14 | Security hardening, performance, signed release & installer | Planned |

Plans can change; nothing listed as planned is promised for a specific date.
