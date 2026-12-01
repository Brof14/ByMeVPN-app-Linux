//! XDG base directories for the Linux client.
//!
//! Windows kept everything under `%APPDATA%\space.parahin.bymevpn.desktop`.
//! Linux follows the XDG Base Directory specification:
//! `$XDG_DATA_HOME/ByMeVPN` (default `~/.local/share/ByMeVPN`) for tunnel state,
//! settings and logs, and `$XDG_CONFIG_HOME/ByMeVPN` (default
//! `~/.config/ByMeVPN`) for configuration, with `~/.config/autostart/` owned by
//! the desktop session.

use std::path::{Path, PathBuf};

fn xdg_dir(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(fallback)))
        .unwrap_or_else(std::env::temp_dir)
        .join("ByMeVPN")
}

/// Persistent application data (settings, install id, tunnel state, logs).
pub fn data_dir() -> PathBuf {
    xdg_dir("XDG_DATA_HOME", ".local/share")
}

/// User configuration directory, created on demand.
pub fn config_dir() -> PathBuf {
    xdg_dir("XDG_CONFIG_HOME", ".config")
}

pub fn ensure(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("Не удалось создать папку данных: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_and_config_directories_live_under_the_xdg_roots() {
        std::env::set_var("HOME", "/home/tester");
        std::env::remove_var("XDG_DATA_HOME");
        std::env::remove_var("XDG_CONFIG_HOME");
        assert_eq!(data_dir(), Path::new("/home/tester/.local/share/ByMeVPN"));
        assert_eq!(config_dir(), Path::new("/home/tester/.config/ByMeVPN"));

        std::env::set_var("XDG_DATA_HOME", "/srv/data");
        assert_eq!(data_dir(), Path::new("/srv/data/ByMeVPN"));
        std::env::remove_var("XDG_DATA_HOME");
    }
}
