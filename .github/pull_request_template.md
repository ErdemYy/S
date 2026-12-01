## What and why

<!-- What does this change, and why? Link the issue (e.g. "Closes #12"). -->

## How it was tested

<!-- Commands you ran and their results. Say honestly what you could NOT run (e.g. no NVIDIA GPU, no Docker). -->

- [ ] `cargo fmt --all --check` and `cargo clippy --workspace --all-targets`
- [ ] `cargo test --workspace`
- [ ] `pnpm typecheck`, `pnpm test:unit`, `pnpm build` (in `apps/desktop`)

## Checklist

- [ ] No invented values: unreadable data is shown as unavailable/unsupported, demo data stays labelled
- [ ] New IPC commands have a risk label, Rust input validation and a negative test
- [ ] UI strings added in Turkish **and** English; tokens only (no hard-coded colours)
- [ ] No secrets, personal paths or personal data in code, logs or screenshots
- [ ] New dependencies: reason, license (Apache-2.0 compatible) and maintenance noted; `THIRD_PARTY_NOTICES.md` regenerated
- [ ] UI changes: before/after screenshots in both themes (visual redesigns were agreed in an issue first)
