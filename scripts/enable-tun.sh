#!/usr/bin/env bash
# Grant the bundled Xray engine the network capabilities a TUN device needs.
#
# The Windows client asked for administrator rights through its executable
# manifest. On Linux the GUI must not run as root: the engine (and only the
# engine) receives CAP_NET_ADMIN/CAP_NET_RAW, so it can create the tun device
# and install routes while the interface keeps running as the user.
#
#   sudo scripts/enable-tun.sh                  # packaged installation
#   sudo scripts/enable-tun.sh /path/to/xray    # explicit engine path
#
# Without this grant the client falls back to `pkexec`, which shows the
# desktop's authentication dialog on every connection.
set -euo pipefail

RUNTIME_DIR="${BYMEVPN_RUNTIME_DIR:-/usr/lib/ByMeVPN/vendor/runtime/linux-x64}"
ENGINE="${1:-$RUNTIME_DIR/xray}"

if [[ $EUID -ne 0 ]]; then
  echo "Run this script with sudo: it changes file capabilities on the engine." >&2
  exit 1
fi

if [[ ! -x "$ENGINE" ]]; then
  echo "Engine not found at $ENGINE" >&2
  echo "Pass the path to the bundled xray binary as the first argument." >&2
  exit 1
fi

command -v setcap >/dev/null 2>&1 || {
  echo "Install libcap2-bin first: apt-get install -y libcap2-bin" >&2
  exit 1
}

# Reapply after a package update replaces the file.
setcap cap_net_admin,cap_net_raw+ep "$ENGINE"
getcap "$ENGINE"
echo "ByMeVPN can now create its tunnel without running the interface as root."
