#!/usr/bin/env bash
# Install the built package, prove the bundled engine is really there, then
# remove it again.
#
# This is the Linux counterpart of the Windows installer smoke test: a package
# that merely builds is not evidence that it installs, that the hash-verified
# engine ships at its app-relative path, or that removal is clean.
#
# BYMEVPN_PACKAGE_DIR points at the directory holding the built .deb and
# .AppImage (default: the Tauri bundle output).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PACKAGES="${BYMEVPN_PACKAGE_DIR:-$ROOT/src-tauri/target/release/bundle}"

mapfile -t debs < <(find "$PACKAGES" -maxdepth 2 -type f -name '*.deb' 2>/dev/null | sort)
mapfile -t appimages < <(find "$PACKAGES" -maxdepth 2 -type f -name '*.AppImage' 2>/dev/null | sort)

if [[ ${#debs[@]} -eq 0 || ${#appimages[@]} -eq 0 ]]; then
  echo "ERROR: expected a .deb and a .AppImage under $PACKAGES" >&2
  find "$PACKAGES" -maxdepth 2 -type f >&2 || true
  exit 1
fi

deb="${debs[0]}"
package_name="$(dpkg-deb --field "$deb" Package)"
contents="$(dpkg-deb --contents "$deb")"

runtime_path="$(printf '%s\n' "$contents" | awk '{print $6}' | grep -E '/vendor/runtime/linux-x64/xray$' | head -n1)"
runtime_path="${runtime_path#./}"
if [[ -z "$runtime_path" ]]; then
  echo "ERROR: the package does not ship vendor/runtime/linux-x64/xray" >&2
  exit 1
fi
for asset in geoip.dat geosite.dat; do
  if ! printf '%s\n' "$contents" | grep -q "/vendor/runtime/linux-x64/${asset}$"; then
    echo "ERROR: the package does not ship vendor/runtime/linux-x64/${asset}" >&2
    exit 1
  fi
done

echo "Package: $deb"
echo "Declared dependencies: $(dpkg-deb --field "$deb" Depends)"

# apt (not raw dpkg) so a missing runtime dependency is reported as the reason
# instead of an opaque half-configured package. A mirror that lags behind the
# archive answers with 404 for a package the index still lists, so retry once
# after refreshing the lists.
if ! sudo apt-get install -y --fix-missing "$deb"; then
  echo "Retrying the install after refreshing the package lists" >&2
  sudo apt-get update || true
  if ! sudo apt-get install -y --fix-missing "$deb"; then
    echo "ERROR: $package_name did not install" >&2
    dpkg-deb --field "$deb" Depends >&2
    exit 1
  fi
fi
trap 'sudo apt-get purge -y "$package_name" || true' EXIT

if [[ ! -x "/$runtime_path" ]]; then
  echo "ERROR: installed engine is missing or not executable at /$runtime_path" >&2
  ls -l "/$runtime_path" >&2 || true
  dpkg -L "$package_name" | grep -E 'vendor/runtime' >&2 || true
  exit 1
fi
expected="$(sha256sum "$ROOT/vendor/runtime/linux-x64/xray" | cut -d' ' -f1)"
actual="$(sha256sum "/$runtime_path" | cut -d' ' -f1)"
if [[ "$expected" != "$actual" ]]; then
  echo "ERROR: installed engine hash $actual does not match source $expected" >&2
  exit 1
fi

# The AppImage carries the same engine tree; extract it (no FUSE needed) and check.
# A freshly downloaded artifact has lost its executable bit, so restore it first.
chmod +x "${appimages[0]}"
extract_dir="$(mktemp -d)"
cleanup_extract() { rm -rf "$extract_dir"; }
trap 'cleanup_extract; sudo apt-get purge -y "$package_name" || true' EXIT
(cd "$extract_dir" && "${appimages[0]}" --appimage-extract >/dev/null)
appimage_engine="$(find "$extract_dir/squashfs-root" -path '*/vendor/runtime/linux-x64/xray' -type f | head -n1)"
if [[ -z "$appimage_engine" ]]; then
  echo "ERROR: the AppImage does not ship the VPN engine" >&2
  exit 1
fi

sudo apt-get purge -y "$package_name"
trap - EXIT
cleanup_extract
if [[ -e "/$runtime_path" ]]; then
  echo "ERROR: $package_name left the engine behind after removal" >&2
  exit 1
fi

echo "Package smoke test passed: $package_name installs, ships the verified engine, and uninstalls cleanly."
