# Contributing to S

Thanks for your interest! S is an early **alpha**; the maintainer reviews every change by hand, so small, focused pull
requests work best. By contributing you agree that your contribution is licensed under the
[Apache License 2.0](LICENSE) (Apache-2.0 §5) and that you follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Most design documents and phase reports in `docs/` are written in Turkish; code, comments, commit messages and
public documentation are in English. Issues and pull requests may be written in English or Turkish.

## Development environment (Windows)

| Tool | Version / note |
|---|---|
| Windows | 10 or 11, x64 (S is Windows-only) |
| Rust | stable, MSVC toolchain (`rustup default stable-x86_64-pc-windows-msvc`), edition 2024 |
| Visual Studio 2022 Build Tools | "Desktop development with C++" + Windows SDK |
| WebView2 Runtime | preinstalled on Windows 11 |
| Node.js | 22 or newer |
| pnpm | pinned in `apps/desktop/package.json` (`packageManager`); run `corepack enable` |
| Graphify | **optional** — maintainer's code-graph tool (`docs/GRAPHIFY.md`); not needed to build or test |

Known environment issues (Smart App Control blocking fresh Rust builds, PowerShell writing UTF-8 BOMs, …) are listed
in [docs/ENVIRONMENT.md](docs/ENVIRONMENT.md). Never disable Windows security features to build S; if Smart App
Control blocks the build, see that document.

## Build

```powershell
cd apps\desktop
pnpm install
pnpm tauri build --no-bundle          # release S.exe in target\release\
pnpm app:dev                          # development with hot reload
```

If the build runs out of memory, limit Cargo's parallelism: `$env:CARGO_BUILD_JOBS="4"`.

## Tests

| Command | What it covers | Needs |
|---|---|---|
| `cargo fmt --all --check` · `cargo clippy --workspace --all-targets` | formatting, lints | Rust |
| `cargo test --workspace` | unit tests + a few tests that read **this** Windows machine (process list, services, a local listener) | Windows |
| `cd apps\desktop; pnpm typecheck; pnpm test:unit; pnpm build` | TypeScript, frontend unit tests, production bundle | Node |
| `node scripts/check-version.mjs` | version consistency | Node |
| `node apps/desktop/tests/qa-system.mjs` · `qa-native.mjs` | native end-to-end QA on the **release** `S.exe` (real WebView2, real hardware, compares with Windows tools) | a built `S.exe`, a desktop session; optional NVIDIA GPU, Docker Desktop, WSL |
| `design/experience/tests/qa*.mjs` | approved-prototype regression in headless Edge | Vite dev server on `127.0.0.1:5174` |

Native suites never touch your real S data: every S they start uses `S_TEST_DATA_DIR`, a throw-away
`%TEMP%\s-test-*` folder (S ignores any other value), and they verify with SHA-256 that `%APPDATA%\app.s.desktop`
is unchanged. GitHub Actions runs the deterministic checks only; hardware-dependent suites are run locally.

## Code standards

- **Honest data (ADR-0007):** a value S cannot read is shown as unavailable/unsupported — never as 0, never invented.
  Demo data must carry the visible "Demo data" label.
- **Security (docs/SECURITY_MODEL.md):** no free shell commands (only the `SafeCommand` allowlist), no `cmd /c`,
  no `powershell -Command`; every IPC input is validated in Rust; never add Tauri `shell`/`fs`/`sql`/`http` plugin
  permissions; no administrator rights; destructive actions follow plan → confirmation token → execute.
- **IPC:** command names `<module>_<action>`; each new command needs a risk label, Rust input validation and at
  least one negative test. `apps/desktop/src/ipc/bindings.ts` is generated (`cargo test -p s-desktop export_bindings`).
- **Layering:** engines live in `crates/s-*` and may depend only on lower layers (docs/MODULE_CATALOG.md); the Tauri
  shell contains no business logic.
- **Text:** every UI string goes through i18n keys, Turkish and English added together.
- **Dependencies:** a new dependency needs a reason, license and maintenance note in the PR; licenses must be
  compatible with Apache-2.0 (copyleft such as GPL/AGPL is not accepted). Regenerate `THIRD_PARTY_NOTICES.md` with
  `python scripts/third-party-notices.py`.
- **Rust:** `cargo fmt`; no `unwrap()` on user/OS input; `unsafe` only around Windows FFI with a short reason.
- **New files** may start with `// SPDX-License-Identifier: Apache-2.0`.

## Design and UI changes

The 14 screens were designed and approved as a whole (Signal Orange `#FF6A3D` only for focus, selection, the single
primary action and live dots; colours, type and spacing only from `design/tokens/tokens.json`). Bug fixes are welcome;
**visual redesigns need an issue and the maintainer's agreement first.** Include before/after screenshots in both
themes for any UI change. Never commit screenshots that contain your personal data (process lists, paths, network
names) — use the isolated test profile.

## Commits and pull requests

- Commit messages: imperative summary line (`S: add …`, `system: fix …`), body explaining *why*.
- Keep pull requests focused; describe testing honestly (what you ran, what you could not run).
- Large changes: open an issue first and work on a feature branch.

## How the project is developed (phase workflow)

S grows in phases (`docs/ROADMAP.md`). Each phase follows the same order, and **nothing reaches `main` on GitHub
before the maintainer accepts it**:

1. development → 2. targeted tests → 3. phase report (`docs/reports/PHASE_NN_REPORT.md`) → 4. maintainer acceptance
→ 5. security check (secrets, personal data, licenses) → 6. local commit → 7. push to GitHub → 8. release when
appropriate.
