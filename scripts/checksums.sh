#!/usr/bin/env bash
# Generate SHA-256 checksums for every bundle artifact Tauri produced.
# Usage: scripts/checksums.sh [bundle-dir]   (default: target/release/bundle — the
# Cargo workspace shares one target dir, so Tauri writes bundles there)
set -euo pipefail

BUNDLE_DIR="${1:-target/release/bundle}"

if [[ ! -d "$BUNDLE_DIR" ]]; then
  echo "No bundle directory at $BUNDLE_DIR — run \`npx tauri build\` first." >&2
  exit 1
fi

OUT="$(cd "$BUNDLE_DIR" && pwd)/SHA256SUMS"
cd "$BUNDLE_DIR"
# Only real distributable files (AppImage, deb, rpm, exe, msi, dmg, app, zip, tar.gz).
# Depth 2 = the artifact directly inside its bundle subdir (appimage/, deb/, …);
# deeper files belong to unpacked staging dirs and must not be checksummed.
find . -maxdepth 2 -type f \( \
  -name '*.AppImage' -o -name '*.deb' -o -name '*.rpm' -o \
  -name '*.exe' -o -name '*.msi' -o -name '*.dmg' -o \
  -name '*.zip' -o -name '*.tar.gz' \
\) -not -name 'SHA256SUMS' -print0 \
  | sort -z \
  | xargs -0 sha256sum > "$OUT"

echo "Wrote $OUT:"
cat "$OUT"
