# Linux tunnel runtime provenance

`vendor/runtime/linux-x64/` holds the engine and routing databases that ship
inside the `.deb` and the `.AppImage`. It is not committed: `scripts/setup-runtime.sh`
recreates it from the official release and refuses to continue if either hash
differs.

| Artifact | Source | SHA-256 |
| --- | --- | --- |
| `Xray-linux-64.zip` | https://github.com/XTLS/Xray-core/releases/tag/v26.10.31 | `e4bd9119f50ae7c41658b1abd0679ae06f98bd864a2907ff33f2f2cf7081b214` |
| Extracted `xray` (linux/amd64) | archive above | `cc4b84d3069569f297a61f04b914f2bb37e9d202fd7b84cb50def1fc30fd40e1` |
| `geoip.dat`, `geosite.dat`, `LICENSE` | archive above | not pinned separately; they come from the verified archive |

`xray version` on this build reports `Xray 26.10.31 ... linux/amd64`.

The archive hash is pinned from the upstream release asset; the executable hash
is embedded by `build.rs` into the client, so a swapped or corrupted engine
fails the build and again every launch.

`vendor/test-config.json` and `vendor/test-hysteria-config.json` are
non-functional parsing examples (RFC 5737 documentation address, synthetic
UUID). `xray run -test -config` accepts them; they create no device and connect
nowhere. They exist so the engine's configuration surface can be checked without
a subscription.
