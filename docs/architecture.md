# Architecture

## Overview
SysAtlas is a local-first desktop app with a strict boundary between UI and OS access.

- **Frontend (`src/`)**: React 19 + TypeScript + Vite + Tailwind CSS v4. Renders 15 pages and never touches the OS directly.
- **Desktop shell (`src-tauri/`)**: Tauri 2 app. Exposes typed IPC commands, validates/clamps inputs, runs heavy work in `spawn_blocking`, and holds app state (`AppState`).
- **Core (`crates/sysatlas-core/`)**: UI-independent Rust crate for collection, normalization, monitoring, process sampling, diagnostics, export/redaction, and snapshot storage.

## Data flow
1. UI calls wrappers in `src/services/api.ts` (validates runtime/IDs/limits; invokes Tauri IPC).
2. `src-tauri/src/commands.rs` re-validates inputs (defense in depth), schedules blocking work, and delegates to `sysatlas-core`.
3. `sysatlas-core` collects/normalizes data into a `SystemSnapshot` model. Metrics are represented as available-with-source or unsupported-with-reason so the UI does not guess.
4. Results return to the UI for display, export, diagnostics, or snapshot compare.

## Key modules
- **Collectors/orchestration**: `crates/sysatlas-core/src/collectors/*`, `collect_snapshot(...)`.
- **Platform adapters**: `crates/sysatlas-core/src/platform/{linux,macos,windows}/` and `nvml.rs`.
- **Monitoring/processes**: `crates/sysatlas-core/src/monitor/*`, `processes/*` (lazy engines in `AppState`).
- **Diagnostics/export/snapshots**: `crates/sysatlas-core/src/diagnostics/*`, `export/*`, `snapshots/*`.
- **Tauri state/commands**: `src-tauri/src/state.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`.
- **Frontend routing/features**: `src/app/*`, `src/features/*`, `src/components/*`, `src/hooks/*`.

## Constraints
- No telemetry/network egress by design assumptions in this app.
- Commands must validate input and avoid UI-thread blocking.
- OS-specific behavior belongs in `sysatlas-core` platform adapters, not the UI.
