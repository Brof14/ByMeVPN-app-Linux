# Agent notes — ByMeVPN Linux client

Tauri 2 + Rust backend (`src-tauri/src`), plain HTML/CSS/module JS frontend
(`ui/`). All user-facing text is Russian, plain language: no error codes, log
paths or internal process names.

This is a one-to-one port of the desktop client: the UI and behaviour must stay
identical. Only the platform layer is Linux-specific (see `docs/LINUX_PORT.md`).

## Verify a change

```sh
node --check ui/app.js
node --test tests/*.test.mjs
bash scripts/setup-runtime.sh          # pinned Xray engine, once per checkout
cargo fmt --all --manifest-path src-tauri/Cargo.toml -- --check
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

A full bundle needs the GTK/WebKit development packages listed in `README.md`;
`npx --yes @tauri-apps/cli@2 build` produces the `.deb` and `.AppImage`.

The contract tests read the native sources directly, so renaming a module or a
command means updating the matching `tests/*.test.mjs` in the same change.

## Structural rules (deslop-please)

https://github.com/deterministic-machines/deslop-please

- Do not create chains of single-use functions with no state of their own and
  nothing hidden behind them ("shallow modules").
- `src-tauri/src/service.rs` and `ui/app.js` are known long-file findings. Do not
  make them longer: put new behaviour in a focused module (`updater.rs`,
  `tunnel_runtime.rs`, `desktop_entry.rs`, `child_guard.rs`) or a new `ui/`
  module. Splitting them requires updating the contract tests that read those
  exact files.
- Keep modules to one job; a module whose behaviour cannot be described in one
  sentence is a candidate for splitting, not for more helpers.
- Platform-specific behaviour belongs in a platform module, never behind
  `cfg(...)` branches scattered through `service.rs`.
