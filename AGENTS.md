# AGENTS.md

## Project shape
- Desktop app: React 19 + TypeScript + Vite frontend in `src/`, Tauri 2 shell in `src-tauri/`, Rust core in `crates/sysatlas-core/`.
- Frontend calls Tauri IPC wrappers in `src/services/api.ts` → commands in `src-tauri/src/commands.rs` → `sysatlas-core` collectors/monitor/process/diagnostics/export/snapshot logic.
- Platform-specific collection lives in `crates/sysatlas-core/src/platform/{linux,macos,windows}/` plus `nvml.rs`.
- Frontend tests are Vitest (`tests/`, `vite.config.ts` uses `jsdom` + `tests/setup.ts`). E2E/smoke/audit helpers are in `scripts/`.

## Commands (verified)
- `npm ci` installs frontend deps (root `package.json` restored to match `package-lock.json`).
- Frontend: `npm run lint` (strict `tsc --noEmit`), `npm run test` (Vitest), `npm run build` (typecheck + production bundle), `npm run dev` (Vite dev server, port 1420, `strictPort`).
- Desktop: `npx tauri dev` (runs app against dev server), `npx tauri build` (bundles for current platform; CI uses `npx tauri build --no-bundle` for E2E binaries).
- Rust: root `Cargo.toml` workspace (members `crates/sysatlas-core`, `src-tauri`) restored; workspace-level `cargo test/build/clippy --locked` works from repo root. Crate-level commands also work from `src-tauri` or `crates/sysatlas-core`.
- Release/meta scripts (bash): `scripts/check-version.sh` (requires `Cargo.toml`, `package.json`, `src-tauri/tauri.conf.json`; enforces `src-tauri/Cargo.toml` uses `version.workspace = true` and bundle identity in Tauri config), `scripts/checksums.sh`, `scripts/audit-bundle.sh`, `scripts/smoke-test.sh <artifact> [seconds]`, `scripts/e2e-webdriver.mjs <app-or-AppImage> [--appimage]`.

## Repo-specific quirks/gotchas
- Tauri app id/version: `com.sysatlas.app`, version `1.0.0` in `src-tauri/tauri.conf.json` and `package-lock.json`.
- UI must not touch OS directly; keep OS collection in `sysatlas-core` and expose via Tauri commands. Heavy commands run in `spawn_blocking` (`src-tauri/src/commands.rs`).
- Security/privacy constraints: local-first/no telemetry assumptions; serial/MAC/IP/username redaction behavior exists; Tauri capability is minimal (`src-tauri/capabilities/default.json`) with scoped FS/dialog/autostart; validate/clamp inputs (e.g., process limits, snapshot IDs/labels) on frontend and Rust sides.
- CI (`.github/workflows/ci.yml`) pins actions to commit SHAs, runs frontend/rust on Linux/Windows/macOS Intel/ARM, bundles per OS, audits bundles, runs smoke tests, and desktop E2E (Linux+Windows only; tauri-driver does not support macOS WKWebView). Release workflow runs on `v*` tags and publishes bundles/checksums/signing markers.
- `dist/` is present in the working tree (generated output). `docs/` referenced by README is not present in this checkout. No existing `AGENTS.md`/`CLAUDE.md`/Cursor/Copilot instruction files were found.
