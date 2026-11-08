# SysAtlas

**Know your machine.** A local-first, cross-platform desktop application for system
information and hardware monitoring. Real OS data only — nothing is fabricated,
estimated, or sent anywhere.

- **Windows 10/11**, **macOS** (Intel + Apple Silicon), **Linux**
- **Tauri 2** shell + **Rust** backend (`crates/sysatlas-core`) + **React 19** with
  strict **TypeScript**, **Vite**, and **Tailwind CSS v4**
- **Local-first & private**: no telemetry, no network calls, no accounts. Serial
  numbers, MAC addresses, IP addresses, and usernames are redacted by default and only
  included when you explicitly opt in. Diagnostics are read-only.

## Features

15 sidebar pages, all driven by real OS data through a normalized model:

Overview · OS · CPU · GPU · Memory · Storage · Battery & Power · Network ·
Motherboard · Peripherals · Processes · Monitoring · Diagnostics · Reports · Settings

- **Live monitoring** with hand-rolled SVG charts (no chart dependency): CPU, memory,
  per-GPU utilization/temperature, network throughput, temperatures, per-process CPU.
- **Process viewer**: read-only, with an explicit limit and no fabricated fields.
- **Diagnostics**: read-only health checks (SMART, battery, thermals, memory pressure,
  update status, …) with a status per check and a data source for every value.
- **Reports**: export the full snapshot as **JSON, CSV, or HTML**, or save **local
  snapshots** and **compare** two of them. Exports can be privacy-redacted
  (serials/MAC/IP/username removed) before they ever leave the machine.
- **Theming**: light/dark, persisted locally.
- **Single instance**: launching SysAtlas again focuses the existing window.

## Quick start

Prerequisites: Node.js 20+, Rust 1.90+ (with `rustup`), and the Tauri system
dependencies for your platform (on Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev`).

```bash
npm ci                 # install frontend dependencies
npm run dev            # start the Vite dev server (port 1420)
npx tauri dev          # launch the desktop app against the dev server
```

### Tests & verification

```bash
cargo test --workspace --locked                 # Rust: unit + real-host integration tests
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --locked                # full workspace incl. the app binary
npm run lint                                    # strict TypeScript typecheck (tsc --noEmit)
npm run test                                    # frontend tests (vitest + jsdom, 78 tests)
npm run build                                   # typecheck + production frontend bundle
scripts/check-version.sh                        # version consistency across manifests
npx tauri build                                 # bundle the desktop app for this platform
scripts/checksums.sh && scripts/audit-bundle.sh # checksums + bundle secret audit
scripts/smoke-test.sh <artifact> [seconds]      # launch packaged app, require stay-alive, clean shutdown
# Real desktop E2E on Linux (needs tauri-driver + WebKitWebDriver + xvfb):
dbus-run-session -- xvfb-run -a node scripts/e2e-webdriver.mjs <app-or-AppImage> [--appimage]
```

## Repository layout

```
├── crates/sysatlas-core/     # platform-agnostic core: models, collectors, platform
│   │                         # adapters, monitor engine, process sampler, diagnostics,
│   │                         # export/redaction, snapshot store
│   └── src/platform/         # linux/, macos/, windows/ adapters + NVML wrapper
├── src-tauri/                # Tauri 2 shell: tauri.conf.json, capabilities, commands,
│                             # app state, plugins (dialog, fs, autostart, single-instance)
├── src/                      # React frontend: 15 pages, hand-rolled SVG charts,
│                             # typed API layer, hooks, i18n, theming
├── tests/                    # vitest suites + fixtures (78 tests)
├── scripts/                  # checksums.sh, check-version.sh, audit-bundle.sh,
│                             # smoke-test.sh, e2e-webdriver.mjs (+ e2e-lib.mjs)
└── docs/                     # architecture, security & privacy, known limitations,
                              # packaging & signing, release checklist,
                              # functional test matrix
```

## How it works (short version)

The React UI never touches the OS directly. It calls typed wrappers in
`src/services/api.ts`, which invoke Tauri commands in `src-tauri/src/commands.rs`.
Those commands run heavy collection in `spawn_blocking` and delegate to
`sysatlas-core`, which normalizes everything into one `SystemSnapshot` model
(`Metric<T>` marks every value as `available` with a source, or `unsupported` with a
reason — the UI never guesses). Heavy state lives in `Arc<Mutex<…>>` inside
`AppState`. See [docs/architecture.md](docs/architecture.md).

## Privacy & security

No telemetry, no accounts, no network egress. The Tauri capability file grants only a
minimal permission set, the webview CSP is restrictive, file-system access is scoped
to user-writable directories, and all command inputs are validated. Serial numbers
are withheld unless explicitly requested. See
[docs/security-and-privacy.md](docs/security-and-privacy.md).

## Status & roadmap

Foundation, the full 15-page frontend, the Tauri shell, and **all three platform
backends** (Linux, macOS, Windows) are implemented. Verified on Linux with
`cargo test --workspace` (59 tests incl. a real-host smoke test),
`cargo build --workspace`, `npm run lint`, `npm run test` (**78 tests** across
8 files — all 15 pages, interactions, states, persistence, timer lifecycle —
see [docs/functional-test-matrix.md](docs/functional-test-matrix.md)), and
`npm run build` — all green; the macOS and Windows adapters additionally pass
cross-target `cargo check` (`aarch64-apple-darwin`, `x86_64-apple-darwin`,
`x86_64-pc-windows-gnu`). Linux bundling is verified (`npx tauri build` →
AppImage/deb/rpm + `SHA256SUMS`).
CI (`.github/workflows/ci.yml`) runs the full Rust + frontend suites **and**
per-OS bundling on native Linux / Windows / macOS-Intel / macOS-ARM runners
(`macos-15-intel` + `macos-latest`), with SHA-pinned actions, least-privilege
tokens, a version-consistency gate (`scripts/check-version.sh`), a bundle
secret audit (`scripts/audit-bundle.sh`), native packaged-app smoke tests
(`scripts/smoke-test.sh`), and a **desktop E2E job** (`scripts/e2e-webdriver.mjs`
drives the real app binary via tauri-driver/WebDriver on ubuntu + windows).
Both workflows pass `actionlint` clean. Pushing a `v*` tag runs
`.github/workflows/release.yml`, which publishes a GitHub Release with all
bundles, checksums, explicit signed/unsigned markers, and optional signing
(secrets-based — see
[docs/packaging-and-signing.md](docs/packaging-and-signing.md)).

**Release status: release candidate committed; no tag/release created yet.**
Linux is runtime-tested end to end: packaged AppImage + DEB binary launched
under Xvfb (window verified, clean shutdown — `scripts/smoke-test.sh`, also in
CI on all native runners) **and** a real WebDriver E2E session on the packaged
AppImage passing 24/24 interactive checks (all 15 pages, process search, theme
switch, live monitoring, diagnostics, snapshot save — 2026-11-04, also wired
into CI for ubuntu/windows; macOS E2E is not possible with tauri-driver).
Performance was measured on the packaged app (60 s monitoring with flat RSS,
fast repeated navigation, 433-row process list in ~0.5 s, no zombie processes).
Remaining before `v1.0.0`: manual acceptance on real Windows / macOS Intel /
macOS ARM hardware and (optionally) signing secrets — see the readiness table
and acceptance matrix in [docs/release-checklist.md](docs/release-checklist.md)
and the verification-level notes in
[docs/known-limitations.md](docs/known-limitations.md).

## License

MIT
