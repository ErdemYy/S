# Roadmap

S is built in phases. Each phase ends with a report and the maintainer's acceptance before it reaches `main`.
The detailed plan (Turkish) is in [docs/ROADMAP.md](docs/ROADMAP.md); phase reports are in [docs/reports/](docs/reports/).

| Phase | Scope | Status |
|---|---|---|
| 00 | Product foundation, architecture, security model, ADRs | ✅ Done |
| 01 | Brand identity (logo, tokens) and the approved interactive prototype of all 14 screens | ✅ Done |
| 02 | Native Windows shell: window, tray, lifecycle, SQLite settings, typed IPC | ✅ Done |
| 03 | Native System Engine: live hardware, processes, services, ports, Docker, WSL, history, alerts, Permission Center | ✅ Done — `v0.1.0-alpha.1` |
| 04 | Projects Engine: project discovery in allowed folders, tech detection, git, process/port → project links | Next |
| 05 | Workspaces & native window management | Planned |
| 06 | Storage intelligence: permitted scans, large/duplicate files, cleanup to the Recycle Bin | Planned |
| 07 | AI Center: provider adapters, sessions (permission-based) | Planned |
| 08 | Knowledge engine: local indexing and search | Planned |
| 09 | Automation engine (typed, dry-run first) | Planned |
| 10 | Timeline & Focus with opt-in activity | Planned |
| 11 | S Assistant (LLM, tool calls through the permission system) | Planned |
| 12 | System Atlas & 3D experiences | Planned |
| 13 | S Command, stand-alone native S Island, desktop integration | Planned |
| 14 | Security hardening, performance, signed release & installer | Planned |

Plans can change; nothing listed as planned is promised for a specific date.
