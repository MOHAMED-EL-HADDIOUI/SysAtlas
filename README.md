<div align="center">

<img src="src-tauri/icons/icon.png" alt="SysAtlas" width="132" />

# SysAtlas

### Know your machine — beautifully, locally, honestly.

A local-first desktop system atlas for **Windows, macOS, and Linux**.  
Real OS data. No fabrication. No telemetry. No accounts.

[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-1f2937?style=for-the-badge)](#-platforms)
[![Stack](https://img.shields.io/badge/stack-Tauri%202%20%7C%20Rust%20%7C%20React%2019-2563eb?style=for-the-badge)](#-architecture)
[![Privacy](https://img.shields.io/badge/privacy-local--first-059669?style=for-the-badge)](#-privacy--security)
[![License](https://img.shields.io/badge/license-MIT-7c3aed?style=for-the-badge)](#-license)

</div>

---

## ✦ What is SysAtlas?

**SysAtlas** is a cross-platform desktop app that turns raw system information into a clear, trustworthy dashboard. It collects real hardware and OS data through a Rust core, exposes it through a minimal Tauri command surface, and presents it in a modern React interface.

> If SysAtlas can’t confirm a value, it shows that it’s **unsupported/unavailable** — it never guesses.

## ⚡ Highlights

| | |
|---|---|
| **15 focused views** | Overview, OS, CPU, GPU, Memory, Storage, Battery & Power, Network, Motherboard, Peripherals, Processes, Monitoring, Diagnostics, Reports, Settings |
| **Live monitoring** | Hand-rolled SVG charts for CPU, memory, GPU utilization/temperature, network throughput, temperatures, and per-process CPU |
| **Process insight** | Read-only process viewer with explicit limits and no fabricated fields |
| **Diagnostics** | Safe, read-only health checks (SMART, battery, thermals, memory pressure, update signals, and more) with status + data source context |
| **Reports & snapshots** | Export full snapshots as **JSON / CSV / HTML**, save local snapshots, and compare two snapshots |
| **Privacy controls** | Serial numbers, MAC/IP addresses, and usernames can be redacted before export |
| **Desktop polish** | Light/dark theme, local persistence, single-instance behavior |

## 🖥 Platforms

- **Windows 10/11**
- **macOS** (Intel + Apple Silicon)
- **Linux** (desktop distributions supported by Tauri/WebKitGTK stack)

## 🧭 Architecture

```mermaid
flowchart LR
  UI[React 19 + TypeScript UI\nsrc/] -->|typed wrappers| API[src/services/api.ts]
  API -->|Tauri IPC| CMD[src-tauri/src/commands.rs]
  CMD -->|spawn_blocking + validation| CORE[crates/sysatlas-core]
  CORE --> SNAP[Normalized SystemSnapshot\navailable/source or unsupported/reason]
  CORE --> PLAT[Platform adapters\nlinux / macos / windows / nvml]
  SNAP --> UI
```

**Design rule:** the frontend never touches the OS directly. OS access lives in `sysatlas-core`; the Tauri shell validates inputs, enforces capabilities, and keeps heavy work off the UI thread.

## 🚀 Quick start

### Prerequisites
- **Node.js 20+**
- **Rust 1.90+** (`rustup`)
- **Tauri system dependencies** for your platform

<details>
<summary><strong>Linux (Debian/Ubuntu) dependencies</strong></summary>

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev patchelf
```
</details>

### Run in development

```bash
npm ci
npm run dev          # Vite dev server (http://localhost:1420)
npx tauri dev        # desktop app against the dev server
```

## ✅ Verification

```bash
# Frontend
npm run lint         # strict TypeScript check (tsc --noEmit)
npm run test         # Vitest + jsdom
npm run build        # typecheck + production bundle

# Rust workspace
cargo test --workspace --locked
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --locked

# Desktop / release helpers
scripts/check-version.sh
npx tauri build
scripts/checksums.sh
scripts/audit-bundle.sh
scripts/smoke-test.sh <artifact> [seconds]
```

## 📁 Repository map

```text
.
├─ src/                     React frontend (pages, components, hooks, services)
├─ src-tauri/               Tauri 2 shell, commands, state, capabilities, icons
├─ crates/sysatlas-core/    Rust core: collection, models, platform adapters
├─ tests/                   Vitest suites + fixtures
├─ scripts/                 version/checksum/audit/smoke/E2E helpers
└─ docs/                    architecture, security/privacy, packaging, release
```

## 🔒 Privacy & security

- **Local-first by design**: no telemetry, no accounts, no network egress assumptions.
- **Minimal capabilities**: Tauri permissions are scoped (`src-tauri/capabilities/default.json`).
- **Defense in depth**: inputs are validated/clamped on the frontend and in Rust commands.
- **Redaction-aware exports**: sensitive identifiers can be excluded before files leave the machine.
- **Honest data model**: metrics carry source/availability semantics instead of fabricated values.

Read more: [`docs/architecture.md`](docs/architecture.md) · [`docs/security-and-privacy.md`](docs/security-and-privacy.md)

## 📦 Project status

SysAtlas is in **release-candidate** shape: the 15-page UI, Tauri shell, Rust core, platform adapters, CI/release workflows, packaging scripts, and local verification gates are in place. Desktop E2E and smoke coverage are wired in CI (with platform-specific constraints documented).

Before calling a public release fully complete, finish the maintainer checklist: real-hardware manual acceptance across Windows/macOS Intel/macOS Apple Silicon/Linux, optional signing/notarization secrets, and an intentional `v*` release tag.  
See: [`docs/release-checklist.md`](docs/release-checklist.md) · [`docs/known-limitations.md`](docs/known-limitations.md)

## 📚 Docs

- [Architecture](docs/architecture.md)
- [Security & Privacy](docs/security-and-privacy.md)
- [Functional test matrix](docs/functional-test-matrix.md)
- [Packaging & signing](docs/packaging-and-signing.md)
- [Release checklist](docs/release-checklist.md)
- [Known limitations](docs/known-limitations.md)

## License

MIT — see [LICENSE](LICENSE) if present in your distribution.
