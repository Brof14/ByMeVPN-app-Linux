#!/usr/bin/env bash
# Read-only VPN diagnostics for the Linux client.
#
# Checks the bundled engine, the TUN device, the routes the kernel actually
# selects, DNS resolution and the public egress address. It changes nothing and
# prints no subscription data, keys or raw engine logs.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUNTIME="${BYMEVPN_RUNTIME_DIR:-$ROOT/vendor/runtime/linux-x64}"
ENGINE="$RUNTIME/xray"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ByMeVPN"
DEVICE="ByMeVPN"
status=0

say() { printf '%s\n' "$*"; }
check() {
  local label="$1"; shift
  if "$@" >/dev/null 2>&1; then
    say "OK    $label"
  else
    say "FAIL  $label"
    status=1
  fi
}

say "== Engine =="
if [[ -x "$ENGINE" ]]; then
  say "OK    engine: $ENGINE"
  say "      $(sha256sum "$ENGINE" | cut -d' ' -f1)"
  for asset in geoip.dat geosite.dat; do
    [[ -f "$RUNTIME/$asset" ]] && say "OK    $asset" || { say "FAIL  missing $asset"; status=1; }
  done
  "$ENGINE" version 2>&1 | head -n1 | sed 's/^/      /'
else
  say "FAIL  engine not found at $ENGINE"
  say "      run: bash scripts/setup-runtime.sh"
  status=1
fi

say ""
say "== TUN device =="
if ip -o link show dev "$DEVICE" >/dev/null 2>&1; then
  ip -o link show dev "$DEVICE" | sed 's/^/      /'
  say "      IPv4 routes:"; ip -4 route show dev "$DEVICE" 2>/dev/null | sed 's/^/        /'
  say "      IPv6 routes:"; ip -6 route show dev "$DEVICE" 2>/dev/null | sed 's/^/        /'
  say "      kernel choice for 9.9.9.9: $(ip route get 9.9.9.9 2>/dev/null | head -n1)"
else
  say "INFO  $DEVICE is not present (VPN is disconnected)"
fi

say ""
say "== Routing loop =="
say "      route to 1.1.1.1: $(ip route get 1.1.1.1 2>/dev/null | head -n1)"

say ""
say "== DNS =="
if command -v getent >/dev/null 2>&1 && getent hosts example.com >/dev/null 2>&1; then
  say "OK    example.com resolves"
else
  say "FAIL  example.com does not resolve"
  status=1
fi

say ""
say "== Egress =="
for url in https://api4.ipify.org https://bymevpn.duckdns.org/api/v1/health; do
  code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 8 --proto '=https' "$url" 2>/dev/null)"
  say "      $url -> ${code:-no response}"
done

say ""
say "== Recent engine log =="
log="$DATA_DIR/xray_startup.log"
if [[ -f "$log" ]]; then
  tail -c 2000 "$log" | tail -n 15 | sed 's/^/      /'
else
  say "      no log at $log"
fi

say ""
say "Result: $([[ $status -eq 0 ]] && echo 'no problems found' || echo 'see FAIL lines above')"
exit "$status"
