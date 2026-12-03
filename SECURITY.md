# Security policy

## Supported versions

S is alpha software. Only the latest pre-release receives security fixes.

| Version | Supported |
|---|---|
| `0.4.0-alpha.x` (latest) | ✅ |
| `0.3.0-alpha.x` | ❌ |
| `0.2.0-alpha.x` | ❌ |
| `0.1.0-alpha.x` | ❌ |
| older | ❌ |

## Reporting a vulnerability

**Please do not open a public issue for security problems and do not post exploit details publicly.**

Report privately through GitHub: **Security → Report a vulnerability** on
[github.com/ErdemYy/S](https://github.com/ErdemYy/S/security/advisories/new) (GitHub private vulnerability reporting).
Include the affected version/commit, steps to reproduce, and the impact you expect.

S is maintained by one person in their own time. Reports are read and answered as soon as practically possible, but
there is no guaranteed response time. Please allow a reasonable period to fix and release before public disclosure;
credit is given in the advisory unless you prefer otherwise.

## Scope

In scope: the S application in this repository — IPC validation, privilege boundaries, the `SafeCommand` allowlist,
data-source permissions, local data storage, the Docker/WSL/NVML integrations, and anything that lets a web page,
another program or a crafted file make S read, change or leak data it should not.

Out of scope: issues that require an already compromised account or administrator access; Windows SmartScreen /
Smart App Control warnings for unsigned self-built binaries; vulnerabilities in third-party dependencies that are
not reachable from S (report those upstream).

## Security design

S runs without administrator rights, exposes only typed IPC commands validated in Rust, starts no shell, reads system
data **read-only**, and performs actions (opening projects, launching/arranging workspace apps) only through typed
launchers and, for workspaces, a single-use server-side confirmation. See [docs/SECURITY_MODEL.md](docs/SECURITY_MODEL.md).

The webview runs under a strict Content-Security-Policy (no inline scripts, no `eval`, IPC-only network access) and a
native navigation guard keeps the window on the bundled frontend; values rendered into HTML are context-encoded and
stored data is re-validated on load. Static analysis: GitHub CodeQL (default setup) on every push.
