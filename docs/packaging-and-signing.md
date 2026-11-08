# Packaging and Signing

## Version consistency
All release metadata must agree on the same version:
- `src-tauri/tauri.conf.json` (`version`, product/identifier)
- `package-lock.json` / `package.json` root package metadata (when present)
- Rust crates via workspace versioning (`version.workspace = true`)

Use `scripts/check-version.sh` (bash). It also validates bundle identity (`com.sysatlas.app`, `SysAtlas`) and workspace-version inheritance in `src-tauri/Cargo.toml`.

## Local packaging
- Frontend bundle: `npm run build`
- Desktop bundle: `npx tauri build`
- Generate checksums: `scripts/checksums.sh [bundle-dir]` (default `target/release/bundle`)
- Audit bundle contents: `scripts/audit-bundle.sh [bundle-dir]`
- Smoke test packaged artifact: `scripts/smoke-test.sh <artifact> [seconds]`

## CI / release workflows
- `.github/workflows/ci.yml`: quality gates, per-OS frontend/rust checks, bundling, checksum/audit, smoke tests, desktop E2E (Linux/Windows).
- `.github/workflows/release.yml`: runs on `v*` tags, builds per platform, optionally signs when secrets are configured, emits checksums and signing markers, publishes GitHub Release artifacts.

## Signing (optional, secrets-based)
Signing is performed only when the corresponding secrets are configured; failures must fail the build. Unsigned outputs must be clearly labeled.

Typical secrets (see workflow): Windows Authenticode PFX material/password; macOS Developer ID certificate/identity/notarization credentials; Tauri updater/signing keys if configured. Never commit certificates/keys.

## Integrity
- `SHA256SUMS` is generated for distributable artifacts and should be verified (`sha256sum -c SHA256SUMS`).
- `audit-bundle.sh` helps catch secret-like files and missing app binaries before release.
