# Status

The Linux client is a full port of the desktop application: same interface,
same flows, same tunnel engine, Linux-native platform layer.

| Area | State |
| --- | --- |
| UI parity | Ported unchanged apart from OS names in copy |
| Account / billing UI | Ported; backend operations behave as the server implements them |
| Tunnel | Xray TUN, VLESS (REALITY/TLS/none) and Hysteria 2, split tunneling, RU bypass, ad-block |
| Engine integrity | Pinned Xray 26.10.31 (linux-64), verified at build and at launch |
| Process supervision | Process group per engine, killed on exit and on failure |
| Autostart / tray / deep links | XDG autostart, AppIndicator tray, `bymevpn://` handler |
| Updates | In-app, from this repository's Releases, checksum verified |
| Packaging | `.deb` and `.AppImage` with `SHA256SUMS.txt` |
| Live VPN acceptance | Not performed in CI — see `LINUX_RELEASE_GATE.md` |

Verification commands:

```bash
node --test tests/*.test.mjs
cargo test --manifest-path src-tauri/Cargo.toml
bash scripts/smoke-package.sh
```
