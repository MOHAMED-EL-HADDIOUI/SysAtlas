#!/usr/bin/env bash
# Assert the application version is identical across every place it is declared:
#   - Cargo workspace            (Cargo.toml, inherited by src-tauri via version.workspace)
#   - frontend package metadata  (package.json)
#   - Tauri bundle configuration (src-tauri/tauri.conf.json)
# Release artifacts, the About page, and docs all derive from these, so drift
# here means inconsistent release naming. Runs in CI (meta job) and in the
# release quality gate. No node/python needed — pure sed/grep.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cargo_ver="$(grep -m1 '^version = ' "$root/Cargo.toml" | sed 's/.*"\([^"]*\)".*/\1/')"
pkg_ver="$(grep -m1 '"version":' "$root/package.json" | sed 's/.*: *"\([^"]*\)".*/\1/')"
tauri_ver="$(grep -m1 '"version":' "$root/src-tauri/tauri.conf.json" | sed 's/.*: *"\([^"]*\)".*/\1/')"

echo "Cargo workspace version : $cargo_ver"
echo "package.json version    : $pkg_ver"
echo "tauri.conf.json version : $tauri_ver"

# src-tauri must inherit the workspace version instead of declaring its own.
if ! grep -q 'version.workspace = true' "$root/src-tauri/Cargo.toml"; then
  echo "FAIL: src-tauri/Cargo.toml does not use 'version.workspace = true'" >&2
  exit 1
fi

# Bundle identity must be present so release artifacts are attributable.
grep -q '"productName": "SysAtlas"' "$root/src-tauri/tauri.conf.json"
grep -q '"identifier": "com.sysatlas.app"' "$root/src-tauri/tauri.conf.json"

if [[ "$cargo_ver" == "$pkg_ver" && "$pkg_ver" == "$tauri_ver" && -n "$cargo_ver" ]]; then
  echo "PASS: all version declarations agree on $cargo_ver"
else
  echo "FAIL: version mismatch — Cargo=$cargo_ver package.json=$pkg_ver tauri.conf.json=$tauri_ver" >&2
  exit 1
fi
