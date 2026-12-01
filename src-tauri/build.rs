use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::PathBuf};

mod runtime_integrity;

/// Linux runtime layout, mirrored by `bundle.resources` in tauri.conf.json and
/// by `scripts/setup-runtime.sh`.
const RUNTIME_DIR: &str = "../vendor/runtime/linux-x64";

fn verified_build_runtime_hash() -> String {
    let path = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("Manifest dir"))
        .join(RUNTIME_DIR)
        .join("xray");
    let Ok(mut file) = File::open(&path) else {
        if std::env::var("PROFILE").ok().as_deref() == Some("release") {
            panic!("Official, SHA256-verified Xray runtime is required before release builds");
        }
        return "missing-runtime".into();
    };
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65_536];
    loop {
        let bytes = file.read(&mut buffer).expect("Read Xray release binary");
        if bytes == 0 {
            break;
        }
        digest.update(&buffer[..bytes]);
    }
    let actual = format!("{:x}", digest.finalize());
    assert!(
        runtime_integrity::is_official_xray_hash(&actual),
        "Xray runtime does not match the pinned official executable; run scripts/setup-runtime.sh"
    );
    actual
}

fn main() {
    println!("cargo:rerun-if-changed=runtime_integrity.rs");
    println!("cargo:rerun-if-changed={RUNTIME_DIR}/xray");
    println!(
        "cargo:rustc-env=BYMEVPN_XRAY_SHA256={}",
        verified_build_runtime_hash()
    );
    // The Linux build has no executable manifest: privileged network access is
    // granted per binary with file capabilities (see scripts/enable-tun.sh).
    tauri_build::try_build(tauri_build::Attributes::new()).expect("build failed");
}
