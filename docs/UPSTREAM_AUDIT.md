# Upstream audit — Linux TUN through Xray-core

The client keeps the engine it was ported with (Xray-core 26.10.31) and uses its
TUN inbound on Linux. The official documentation states that the TUN inbound
creates a system interface, can own the system routing table and can hijack DNS
for the interface; on Linux it needs `CAP_NET_ADMIN` (or root) to create the
device and write routes.

- [Xray TUN inbound documentation](https://xtls.github.io/en/config/inbounds/tun.html)
- [Xray TUN implementation](https://github.com/XTLS/Xray-core/tree/main/transport/internet/tun)
- [Xray-core release v26.10.31](https://github.com/XTLS/Xray-core/releases/tag/v26.10.31)

## What the client configures

- `settings.name` — the `ByMeVPN` device, matched by `tun_health.rs` and by the
  cleanup path.
- `gateway` — `172.31.255.1/30` and `fd30:31:255::1/64`, so both families are
  carried by the tunnel instead of leaking IPv6.
- `autoSystemRoutingTable` — `0.0.0.0/0` and `::/0`; the core installs and later
  removes these routes through netlink.
- `autoOutboundsInterface` — `auto`, so the core's own dial to the server uses
  the physical interface instead of looping through the tunnel.
- `dns` — the selected provider, with a Russian resolver for `category-ru`
  names when direct RU routing is on.
- No `autoSystemWfpBlockLeak`: that field is a Windows Filtering Platform
  feature and has no Linux equivalent. Leak protection therefore relies on the
  routing table, the IPv6 gateway and the proof checks, not on a kernel filter.

## Pinning

`scripts/setup-runtime.sh` downloads the official `Xray-linux-64.zip`, verifies
the archive SHA-256 and the extracted `xray` SHA-256, and only then copies it
into `vendor/runtime/linux-x64/`. `build.rs` re-verifies the executable at build
time and `tunnel_runtime::verify_runtime` re-verifies it before every launch.
