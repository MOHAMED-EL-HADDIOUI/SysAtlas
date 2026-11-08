# Known Limitations

## Platform/runtime verification
- Cross-platform support is implemented in code, but **real-hardware acceptance** is required before claiming full production readiness on Windows and macOS (Intel/ARM). Linux has stronger local/CI packaging and E2E coverage in this repo’s workflows.
- **macOS desktop WebDriver E2E** is not supported by `tauri-driver` for WKWebView; macOS interactive coverage relies on smoke tests and manual acceptance.

## Checkout/script assumptions
- Some scripts and workflows assume a conventional root layout (`package.json`, workspace `Cargo.toml`, `docs/*`). If these files are absent in a checkout, restore them before relying on `scripts/check-version.sh` or workspace-style Cargo commands.
- `node_modules/` and `dist/` may or may not be present; `dist/` is generated output and should not be treated as source.

## Data collection
- Hardware/OS APIs vary by platform and permissions. Some metrics may be unavailable and should appear as unsupported with a reason/source rather than fabricated values.
- GPU/sensor/SMART/battery/network details can differ by vendor, driver, virtualization, or container environment.

## Security/privacy
- SysAtlas aims for local-first, no telemetry/network egress. Any future feature that introduces network access, update checks, or remote diagnostics must be reviewed against `src-tauri` capabilities, CSP, and privacy controls.
- Redaction reduces exposure but does not replace user review of exported files before sharing.
