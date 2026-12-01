#!/usr/bin/env bash
# Download and verify the official Xray Linux runtime used by every build.
#
# Mirrors scripts/setup-runtime.ps1 from the Windows client: the archive and the
# extracted executable are both pinned to the upstream published SHA-256, and a
# mismatch aborts the build instead of shipping a different binary.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUNTIME_DIR="$ROOT/vendor/runtime/linux-x64"
DOWNLOAD_DIR="$ROOT/vendor/downloads"

XRAY_VERSION="26.10.31"
ARCHIVE_SHA256="e4bd9119f50ae7c41658b1abd0679ae06f98bd864a2907ff33f2f2cf7081b214"
BINARY_SHA256="cc4b84d3069569f297a61f04b914f2bb37e9d202fd7b84cb50def1fc30fd40e1"
ARCHIVE_URL="https://github.com/XTLS/Xray-core/releases/download/v${XRAY_VERSION}/Xray-linux-64.zip"

mkdir -p "$RUNTIME_DIR" "$DOWNLOAD_DIR"
archive="$DOWNLOAD_DIR/Xray-linux-64-${XRAY_VERSION}.zip"

if [[ ! -f "$archive" ]] || ! printf '%s  %s\n' "$ARCHIVE_SHA256" "$archive" | sha256sum --check --status; then
  echo "Downloading Xray-core v${XRAY_VERSION} (linux-64)..."
  curl --fail --location --retry 3 --proto '=https' --tlsv1.2 \
    "$ARCHIVE_URL" --output "$archive"
fi

printf '%s  %s\n' "$ARCHIVE_SHA256" "$archive" | sha256sum --check

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
unzip -q "$archive" -d "$tmp"

for file in xray geoip.dat geosite.dat LICENSE; do
  if [[ ! -f "$tmp/$file" ]]; then
    echo "ERROR: official Xray archive did not contain $file" >&2
    exit 1
  fi
  cp -f "$tmp/$file" "$RUNTIME_DIR/$file"
done

chmod 0755 "$RUNTIME_DIR/xray"
printf '%s  %s\n' "$BINARY_SHA256" "$RUNTIME_DIR/xray" | sha256sum --check
echo "Runtime verification passed: $RUNTIME_DIR"
