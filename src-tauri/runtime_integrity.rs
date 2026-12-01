// SHA-256 of `xray` from the verified Xray 26.10.31 Linux x64 archive
// (Xray-linux-64.zip, archive SHA-256
// e4bd9119f50ae7c41658b1abd0679ae06f98bd864a2907ff33f2f2cf7081b214).
pub const XRAY_SHA256: &str = "cc4b84d3069569f297a61f04b914f2bb37e9d202fd7b84cb50def1fc30fd40e1";

pub fn is_official_xray_hash(hash: &str) -> bool {
    hash == XRAY_SHA256
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_changed_runtime_and_accept_pinned_official_executable() {
        assert!(is_official_xray_hash(XRAY_SHA256));
        assert!(!is_official_xray_hash(&"0".repeat(64)));
    }
}
