# Port record — ByMeVPN for Linux

The Linux repository carries the complete desktop client: the same interface and
the same tunnel/account behaviour, with the platform layer rewritten for Linux.

## What was carried over

- `ui/` — every screen, modal, animation, state and text of the desktop client
  (`index.html`, `app.js`, `styles.css`, `desktop-layout.css`,
  `mobile-parity.css`, `reference.css`, fonts, shield and globe artwork).
- `src-tauri/src/service.rs` — account, subscription, trial, plans, payments,
  renewal, devices, Telegram, Google login, settings, tunnel lifecycle,
  watchdog, reconnect and cancellation.
- `egress.rs`, `api_transport.rs`, `google_desktop.rs`, `window_layout.rs`,
  `tun_config.rs` — traffic proof model, encrypted API transport, native OAuth,
  window geometry, node parsing and routing rules.
- `tests/` — the Node contract suite, retargeted to the Linux implementation.
- `qa-preview/` — the design harness used to compare the interface.

## What was rewritten

`child_guard.rs`, `desktop_entry.rs`, `paths.rs`, `net_watch.rs`,
`tun_health.rs`, `installed_apps.rs`, `updater.rs`, `build.rs`,
`runtime_integrity.rs`, `tunnel_runtime.rs`, `tauri.conf.json`, the workflows
and the packaging scripts. `docs/LINUX_PORT.md` lists each Windows mechanism and
its replacement.

## Engine

Xray-core 26.10.31, `linux-64`, pinned by archive and executable SHA-256 in
`scripts/setup-runtime.sh`, re-verified by `build.rs` and again before every
launch. The generated TUN and preflight configurations are validated in CI by
the real binary (`xray run -test`).

## Verification performed

- `node --check ui/app.js` and the full Node suite.
- `cargo fmt --check`, `cargo check`, `cargo test`.
- `.deb`/`.AppImage` build, install, engine hash, uninstall (CI).
- GitHub Actions publishes the packages and `SHA256SUMS.txt` to Releases.

Live tunnelling against a real account, leak testing and suspend/resume remain
unverified; `docs/LINUX_RELEASE_GATE.md` is the checklist.
