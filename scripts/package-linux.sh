#!/usr/bin/env bash
# Collect the built Linux packages into dist/ with one checksum file.
#
# Exactly the two artefacts the client ships: the .deb package and the
# .AppImage, plus SHA256SUMS.txt that the in-app updater verifies before it
# installs anything.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUNDLE="$ROOT/src-tauri/target/release/bundle"
DIST="${BYMEVPN_DIST_DIR:-$ROOT/dist}"

if [[ -d "$DIST" && -n "$(ls -A "$DIST" 2>/dev/null)" ]]; then
  echo "Refusing to overwrite non-empty output directory: $DIST" >&2
  exit 1
fi
mkdir -p "$DIST"

shopt -s nullglob
debs=("$BUNDLE"/deb/*.deb)
appimages=("$BUNDLE"/appimage/*.AppImage)
shopt -u nullglob

if [[ ${#debs[@]} -eq 0 || ${#appimages[@]} -eq 0 ]]; then
  echo "ERROR: expected both a .deb and an .AppImage under $BUNDLE" >&2
  exit 1
fi

for package in "${debs[@]}" "${appimages[@]}"; do
  cp -f "$package" "$DIST/"
done

(
  cd "$DIST"
  sha256sum ./*.deb ./*.AppImage | sed 's|  \./|  |' > SHA256SUMS.txt
  cat SHA256SUMS.txt
  ls -l
)
