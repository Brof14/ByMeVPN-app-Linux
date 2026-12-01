# Linux port: what was adapted and why

The client is a one-to-one port: the same screens, states, texts, settings,
account flows, tunnel lifecycle, watchdog and update UX. Only the platform
layer was replaced. This file is the record of every replacement.

## Unchanged

- `ui/` — `index.html`, `app.js`, `styles.css`, `desktop-layout.css`,
  `mobile-parity.css`, `reference.css`, fonts and artwork. Only OS names in
  user-facing copy changed (`Windows` → `Linux`); layout, spacing, colours,
  animations, navigation and behaviour are untouched.
- Account, subscription, trial, plans, payments, renewal, devices, Telegram and
  Google login flows; API transport and error mapping.
- `service.rs` tunnel lifecycle: baseline egress capture, no-TUN preflight,
  attestation listener, connect budget, cancellation, watchdog health probes,
  reconnect backoff, session revoke.
- `egress.rs` proof model (traffic observed / unverified / bypass).
- `tun_config.rs` node parsing and rule ordering (VLESS, Hysteria 2, RU bypass,
  ad-block, DNS, split tunneling, anti-loop).
- The whole Node contract suite, adapted only where it asserted a Windows
  mechanism.

## Replaced

| Module | Windows mechanism | Linux implementation |
| --- | --- | --- |
| `windows_job.rs` → `child_guard.rs` | Job Object with kill-on-close | one process group per engine (`process_group(0)`), `killpg` on drop, fail-closed `attach` when the child is not a group leader |
| `build.rs` | Win32 manifest, `requireAdministrator` | no manifest; pins the official Linux `xray` hash at build time |
| `runtime_integrity.rs` | Xray 26.10.31 `xray.exe` hash | Xray 26.10.31 `xray` (linux-64) hash |
| `tunnel_runtime.rs` | verifies `xray.exe` + `wintun.dll` | verifies `xray` + presence of `geoip.dat`/`geosite.dat` |
| `net_watch.rs` | `GetBestInterface` (iphlpapi) | `ip route get 1.1.1.1` + `if_nametoindex`, same event classification |
| `tun_health.rs` | PowerShell `Get-NetAdapter`/`Find-NetRoute`/`Remove-NetRoute` | `ip link`, `ip -4/-6 route`, `ip route get`; cleanup removes the TUN device so the kernel drops its routes |
| `installed_apps.rs` | uninstall/`App Paths` registry + program folders | freedesktop `.desktop` entries from system, local and Flatpak export dirs |
| `desktop_entry.rs` (new) | `HKCU\...\Run` + `rundll32` | `~/.config/autostart/bymevpn.desktop`, `xdg-open`, `bymevpn://` via `.desktop` + `xdg-mime` |
| `paths.rs` (new) | `%APPDATA%\space.parahin.bymevpn.desktop` | `$XDG_DATA_HOME/ByMeVPN`, `$XDG_CONFIG_HOME/ByMeVPN` |
| `updater.rs` | GitHub `ByMeVPN-app-windows`, NSIS `/S` | GitHub `ByMeVPN-app-Linux`, `.AppImage` self-replace, `.deb` through `pkexec dpkg -i` |
| `tun_config.rs` | `system: windows` sockopt (65535/4098), `autoSystemWfpBlockLeak` | `system: linux` sockopt (1/8), no WFP field; TUN device, gateway, routing table and DNS hijack unchanged |
| split tunneling paths | drive-letter `*.exe` paths | absolute Linux paths, validated as `/…` |
| `api_transport.rs` | `X-Device-OS: Windows` | `X-Device-OS: Linux` |
| `keyring` | Windows Credential Manager | Secret Service (`sync-secret-service`) |
| `google_desktop.rs` | `rundll32 url.dll` | `xdg-open` |
| `tauri.conf.json` | `nsis`, `windows-x64` resource, `.ico` | `deb` + `appimage`, `linux-x64` resource, PNG icons |
| workflows | Windows runner, NSIS build/smoke | Ubuntu runner, `.deb`/`.AppImage` build, install/uninstall smoke, release publication |

## Deliberate differences

- **No system-wide HTTP proxy setting.** The desktop client never configured a
  system proxy: it is a TUN VPN, and its only HTTP proxy is a loopback
  attestation listener with a per-session password. Adding a
  `gsettings`/`kwriteconfig` proxy toggle would change the product's UX and
  weaken the tunnel, so it was not added. Everything the platform layer did
  through Windows networking (default route, DNS interception, loop
  prevention, rollback) is implemented natively with TUN, `ip` and the core's
  own netlink handling.
- **Privilege model.** The original requested administrator rights for the
  whole executable. Here the GUI stays unprivileged and only the engine gets
  `CAP_NET_ADMIN`, either by `setcap` or through `pkexec`.
- **Engine.** The pinned Xray-core build is kept instead of switching cores, so
  node parsing, protocols and routing rules stay identical.
- **`X-Device-OS`.** The session request now reports `Linux`. The protocol
  capability list is sent explicitly, so the backend does not have to infer
  node compatibility from the OS name. Confirm this with the backend before a
  production rollout.
