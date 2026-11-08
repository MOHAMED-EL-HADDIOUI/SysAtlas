# Functional Test Matrix (summary)

This file summarizes the intended/implemented functional coverage areas for SysAtlas. Source of truth for current automated tests: `tests/*.test.{ts,tsx}` (Vitest + jsdom) and Rust tests in `src-tauri` / `crates/sysatlas-core`.

## Frontend (Vitest)
- **API/service wrappers**: `tests/api.test.ts` (IPC/runtime guards, request shaping as applicable).
- **Utilities/formatting**: `tests/format.test.ts`.
- **Hooks/state behavior**: `tests/hooks.test.tsx` (preferences/snapshot/theme/timer lifecycle patterns).
- **Components**: `tests/components.test.tsx`.
- **Pages/interaction coverage**: `tests/pages.test.tsx`, `pages2.test.tsx`, `pages3.test.tsx` (sidebar pages, states, interactions).
- **Reports/exports/snapshots UI flows**: `tests/reports.test.tsx`.

## Desktop/Rust
- **Core crate tests**: `cargo test --locked` in `crates/sysatlas-core` (collection/model/platform/utility behavior; real-host smoke behavior may be included depending on test set).
- **Tauri app crate tests/build checks**: `cargo test --locked` / `cargo build --locked` in `src-tauri`.

## E2E / smoke (scripts + CI)
- **Desktop E2E (WebDriver)**: `scripts/e2e-webdriver.mjs` (Linux/Windows in CI; macOS not supported by tauri-driver for WKWebView).
- **Packaged app smoke**: `scripts/smoke-test.sh` verifies startup/survival/clean shutdown for packaged artifacts (platform-specific runners in CI).

## Manual acceptance (release-critical)
Use `docs/release-checklist.md` for the authoritative manual matrix. Prioritize:
- Real hardware runs on Windows, macOS Intel, macOS ARM.
- Interactive checks across all 15 pages, monitoring lifecycle, diagnostics, process view, exports, snapshots/compare.
- Privacy toggles/redaction in exports/snapshots.
- Install/launch/update-adjacent behavior as applicable per platform packaging.
