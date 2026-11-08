# Release Checklist

## Local verification (2026-11-08, Windows checkout)
- [x] `scripts/check-version.sh` passed (`1.0.0` consistent; verified via bash).
- [x] `npm run lint`, `npm run test` (8 files / 78 tests), `npm run build` passed.
- [x] `cargo fmt --all --check`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets -- -D warnings` passed.
- [x] `npx tauri build --no-bundle` produced `target/release/sysatlas.exe`.
- [x] `scripts/smoke-test.sh target/release/sysatlas.exe 12` passed (startup/shutdown evidence only).
- [ ] Local WebDriver desktop E2E (`scripts/e2e-webdriver.mjs`) — blocked in this session: `tauri-driver` installed, but matching `msedgedriver` for Edge/WebView2 was not present; CI still covers Linux/Windows E2E.

## Pre-tag gates
- [x] Version is consistent across `src-tauri/tauri.conf.json`, frontend package metadata, and Rust workspace/crates (`scripts/check-version.sh`) — verified locally 2026-11-08.
- [x] Frontend passes: `npm run lint`, `npm run test`, `npm run build` — verified locally 2026-11-08.
- [x] Rust passes (crate manifests/workspace): `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` — verified locally 2026-11-08.
- [ ] Desktop E2E/smoke scripts behave on target platforms (CI covers Linux/Windows E2E; smoke runs on native runners; local packaged smoke passed on Windows 2026-11-08).
- [ ] `scripts/audit-bundle.sh` finds no secret-like files and confirms expected binaries.
- [ ] `SHA256SUMS` generated and verified for produced bundles.

## Manual acceptance (hardware)
Perform on **Windows**, **macOS Intel**, **macOS Apple Silicon**, and **Linux** (as applicable):
- [ ] App launches, shows real data, and shuts down cleanly.
- [ ] All 15 pages render correctly; navigation works.
- [ ] Live monitoring updates and does not leak resources across start/stop/navigation patterns.
- [ ] Processes view loads, search/sort/limit behave; no unsafe process-control actions exposed.
- [ ] Diagnostics run and present read-only results with statuses/sources.
- [ ] Export JSON/CSV/HTML works; redaction/privacy toggles behave as expected.
- [ ] Snapshot save/list/load/delete/compare works; labels/IDs validated.
- [ ] Theme/persistence settings behave as designed.

## Signing and publication
- [ ] Signing secrets configured only if signing is intended; unsigned artifacts explicitly labeled.
- [ ] Tag `v*` pushed intentionally; `.github/workflows/release.yml` completes successfully.
- [ ] GitHub Release contains expected bundles, checksums, and signing-status markers.
- [ ] Release notes reflect verified status and known limitations.
