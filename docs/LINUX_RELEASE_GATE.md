# ByMeVPN for Linux — release acceptance

Status: **preview**. Packaging, engine integrity and the UI contracts are
verified automatically; live tunnelling is not.

## Verified by CI

- `node --check ui/app.js` and the full Node contract suite.
- `cargo fmt --check`, `cargo check`, `cargo test` (unit, routing, updater,
  config acceptance against the pinned Xray binary).
- Generated TUN and preflight configurations are parsed by the real
  Xray 26.10.31 Linux binary (`xray run -test`).
- `.deb` and `.AppImage` build, install on a clean runner, ship the
  hash-verified engine and routing databases, and uninstall cleanly.
- `SHA256SUMS.txt` matches the published packages.

## Implemented in source

- Windows-parity UI: screens, navigation, modals, texts, settings, states.
- Account, subscription, trial, plans, payments, renewal, devices, Telegram,
  Google desktop OAuth.
- TUN tunnel through Xray with baseline egress capture, no-TUN preflight,
  attestation probe, connect cancellation and watchdog reconnect.
- Split tunneling by absolute executable path, RU direct routing, ad-block
  lists, DNS provider choice.
- XDG data/config paths, autostart entry, `bymevpn://` scheme, tray menu,
  `xdg-open` links, in-app updates from this repository's Releases.

## Not verified here

1. A live tunnel against a real ByMeVPN account and node.
2. IPv4/IPv6/DNS/WebRTC leak behaviour across NetworkManager,
   systemd-resolved, Wi-Fi/Ethernet switches and suspend/resume.
3. Crash-safe route cleanup when the engine is killed while privileged
   through `pkexec` (the process group is signalled, but the privileged child
   is not reparented to a supervisor).
4. Kill switch: the client does not claim one.
5. Billing, subscription and device-management acceptance against the live
   backend.
6. GNOME, KDE, X11, Wayland, Fedora, Arch and high-DPI rendering.
7. Code signing / reproducible builds of the published packages.

## Gate before a production release

- [ ] Complete login, registration, Telegram, Google and trial flows on a real account
- [ ] Real TUN device with a verified public IP change
- [ ] IPv4/IPv6 and DNS leak tests on two different networks
- [ ] Connection cancellation, engine crash, sleep/resume and cleanup
- [ ] Split tunneling and RU/ad-block behaviour matches the stated capability
- [ ] Privilege lifecycle: `setcap` grant, `pkexec` fallback, reapply after upgrade
- [ ] Update path from the previous published version
- [ ] Independent security review

Passing CI or seeing a changed public IP does not prove leak-free routing.
