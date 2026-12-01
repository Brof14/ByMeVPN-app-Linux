# ByMeVPN for Linux

A Linux desktop client for the ByMeVPN service, built with **Tauri 2**, **Rust**, and the same lightweight HTML/CSS/JavaScript interface as the desktop client it was ported from.

The interface, screens, navigation, texts, animations, settings and account/VPN flows are carried over one-to-one. Only the platform layer differs: the engine, the tunnel device, routing, autostart, the URI scheme, the tray and the updater are Linux-native.

> **Status:** experimental, not certified leak-free. TUN routing, IPv6/DNS leak behaviour, suspend/resume and billing acceptance still require testing on real Linux machines. See [`docs/LINUX_RELEASE_GATE.md`](docs/LINUX_RELEASE_GATE.md).

## Install

Download from [Releases](https://github.com/Brof14/ByMeVPN-app-Linux/releases):

```bash
# Debian / Ubuntu
sudo apt install ./ByMeVPN_<version>_amd64.deb

# Any distribution, no installation
chmod +x ByMeVPN_<version>_amd64.AppImage
./ByMeVPN_<version>_amd64.AppImage
```

Verify with `sha256sum -c SHA256SUMS.txt`.

Both packages ship the pinned, hash-verified Xray-core engine and its routing databases.

## TUN privileges

Creating a TUN device and installing routes needs `CAP_NET_ADMIN`. The interface itself must **not** run as root. Grant the capability to the engine once:

```bash
sudo setcap cap_net_admin,cap_net_raw+ep /usr/lib/ByMeVPN/vendor/runtime/linux-x64/xray
# or, from a checkout:
sudo scripts/enable-tun.sh
```

Without the grant the client launches the engine through `pkexec`, which shows the desktop authentication dialog on every connection. This is a system-level security decision, not a sandbox: keep the engine root-owned, update it, and reapply the capability after a package update replaces it.

Session tokens are stored in the system keyring through Secret Service (GNOME Keyring or KWallet), so an active D-Bus secrets provider is required.

## Supported nodes

VLESS with TCP, gRPC, WebSocket, HTTPUpgrade and XHTTP transports over REALITY, TLS or no encryption (including VLESS Encryption), plus Hysteria 2 with optional Salamander obfuscation. Nodes the pinned core cannot run stay disabled in the server list instead of failing at connect time.

## Build

Ubuntu 24.04 / Debian:

```bash
sudo apt-get update
sudo apt-get install -y build-essential curl wget file unzip libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev \
  libdbus-1-dev libsoup-3.0-dev
```

Install the stable Rust toolchain and Node.js 22+, then:

```bash
bash scripts/setup-runtime.sh          # pinned, SHA256-verified Xray engine
node --check ui/app.js
node --test tests/*.test.mjs
cargo fmt --all --manifest-path src-tauri/Cargo.toml -- --check
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npx --yes @tauri-apps/cli@2 build       # .deb and .AppImage
bash scripts/smoke-package.sh           # install, verify engine, uninstall
bash scripts/package-linux.sh           # dist/ + SHA256SUMS.txt
```

Output: `src-tauri/target/release/bundle/deb/` and `.../appimage/`.

## Linux integration points

| Concern | Implementation |
| --- | --- |
| Data and settings | `$XDG_DATA_HOME/ByMeVPN` (default `~/.local/share/ByMeVPN`) |
| Autostart | `~/.config/autostart/bymevpn.desktop` |
| Deep links | `bymevpn://` via a user `.desktop` entry registered with `xdg-mime` |
| Tray | StatusNotifierItem/AppIndicator through Tauri's tray icon |
| External links, e-mail | `xdg-open` |
| Engine supervision | one process group per engine, killed on exit |
| Routes | TUN device `ByMeVPN`, `ip route`/`ip link`, removed on disconnect |
| Updates | this repository's Releases: `.AppImage` self-replace, `.deb` via `pkexec dpkg -i` |

## Structure

- `ui/` — the interface: `app.js`, `index.html`, `styles.css`, `desktop-layout.css`, `mobile-parity.css`, fonts and artwork.
- `src-tauri/src/` — the native client: account API, tunnel lifecycle, engine supervision, routing health, updater, desktop integration.
- `scripts/` — runtime setup, packaging, package smoke test, diagnostics.
- `tests/` — Node contracts over the UI and the native sources.

## Security

Never commit passwords, API tokens, subscription URLs or VPN keys. Do not disable TLS verification. Report security issues to `support@bymevpn.com`.

## References

- [Xray-core TUN inbound](https://xtls.github.io/en/config/inbounds/tun.html)
- [Xray-core VLESS outbound](https://xtls.github.io/en/config/outbounds/vless.html)
- [XDG Base Directory specification](https://specifications.freedesktop.org/basedir-spec/latest/)
- [XDG autostart specification](https://specifications.freedesktop.org/autostart-spec/latest/)
- [sing-box is not used](docs/LINUX_PORT.md) — the client keeps the same engine as the desktop original.
