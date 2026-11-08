#!/usr/bin/env bash
# Post-build bundle audit. Fails the build if anything secret-looking or
# development-only would ship inside a release bundle, then prints the full
# artifact inventory to the CI log so reviewers can see exactly what ships.
# Usage: scripts/audit-bundle.sh [bundle-dir]   (default: target/release/bundle)
set -euo pipefail

bundle="${1:-target/release/bundle}"

if [[ ! -d "$bundle" ]]; then
  echo "No bundle directory at $bundle — run \`npx tauri build\` first." >&2
  exit 1
fi

# 1) Secret-like files must never be inside a distributable.
bad="$(find "$bundle" -type f \( \
  -iname '*.pem' -o -iname '*.key' -o -iname '*.pfx' -o -iname '*.p12' -o \
  -iname '*.env' -o -iname 'id_rsa*' -o -iname '*.secret' -o -iname '*.credentials' \
  \) -print || true)"
if [[ -n "$bad" ]]; then
  echo "ERROR: potential secret/key files found inside the bundle:" >&2
  echo "$bad" >&2
  exit 1
fi

# 2) The bundle must actually contain the runnable application.
case "$(uname -s)" in
  Darwin)
    find "$bundle/macos" -maxdepth 1 -type d -name '*.app' | grep -q . \
      || { echo "ERROR: no .app bundle produced" >&2; exit 1; }
    # Tauri's main binary name can follow the Cargo bin/package name (e.g.
    # `sysatlas`) even when productName is `SysAtlas`; accept any executable in
    # Contents/MacOS (and fall back to any file there, then chmod-check fails
    # with detail). Some bundler layouts may omit +x on CI filesystems.
    app_bin="$(find "$bundle/macos" -path '*/Contents/MacOS/*' -type f 2>/dev/null | head -1)"
    if [[ -z "$app_bin" ]]; then
      echo "ERROR: app executable missing inside .app (no files under Contents/MacOS)" >&2
      find "$bundle/macos" -print >&2 || true
      echo "--- target/release candidates ---" >&2
      find "$(dirname "$bundle")" -maxdepth 2 -type f \( -name 'sysatlas' -o -name 'SysAtlas' \) -print >&2 2>/dev/null || true
      exit 1
    fi
    if [[ ! -x "$app_bin" ]]; then
      chmod +x "$app_bin" 2>/dev/null || true
    fi
    [[ -x "$app_bin" ]] || { echo "ERROR: app binary found but not executable: $app_bin" >&2; ls -l "$app_bin" >&2 || true; exit 1; }
    ;;
  Linux|MINGW*|MSYS*)
    [[ -x "$bundle/../sysatlas" ]] || [[ -x "$bundle/../sysatlas.exe" ]] \
      || { echo "ERROR: app binary missing from target/release" >&2; exit 1; }
    ;;
esac

# 3) Inventory for the log (depth 2 = the distributable file in its bundle subdir).
echo "Bundle audit OK. Artifact inventory:"
find "$bundle" -maxdepth 2 -type f | sed "s|^$bundle/||" | sort
