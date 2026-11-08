# Security and Privacy

## Principles
- **Local-first**: SysAtlas collects and displays system data locally. The app is designed without telemetry/accounts/network egress.
- **Read-only diagnostics**: diagnostics/reporting features are read-only from the user’s perspective.
- **No fabricated data**: unsupported values must be surfaced as unsupported with reason/source semantics (core model), not guessed.

## Tauri security posture
- Minimal capability set in `src-tauri/capabilities/default.json` (core window/path, dialog, autostart, scoped FS read/write).
- File system scope is limited to user-writable/common locations configured in capabilities.
- CSP is configured in `src-tauri/tauri.conf.json` (review changes carefully).
- Single-instance plugin focuses the existing window on relaunch.

## Privacy controls
- Sensitive identifiers (serial numbers, MAC addresses, IP addresses, usernames) are redacted by default in relevant flows and only included when explicitly opted in.
- Export and snapshot paths should preserve privacy options; frontend and Rust both validate inputs (defense in depth).

## Input validation / safety
- Snapshot IDs/labels and process query limits are clamped/validated in both `src/services/api.ts` and `src-tauri/src/commands.rs`.
- Heavy collection/sampling runs in `spawn_blocking` to avoid UI-thread abuse.

## Release hygiene (repo tooling)
- `scripts/audit-bundle.sh` checks bundles for secret-like files and expected app binaries.
- CI/release workflows pin actions to commit SHAs and use least-privilege permissions where configured.
- Signing is optional/secrets-based; unsigned artifacts must be labeled as such (see packaging/signing docs).
