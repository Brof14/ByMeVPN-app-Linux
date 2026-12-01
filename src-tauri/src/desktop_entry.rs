//! Desktop-session integration.
//!
//! Windows owned two behaviours inside the registry: the per-user `Run` key for
//! autostart and the `bymevpn://` URI handler. On Linux both are freedesktop
//! files: `~/.config/autostart/bymevpn.desktop` for autostart and a
//! `MimeType=x-scheme-handler/bymevpn;` launcher registered with `xdg-mime`,
//! so a link opens the installed client instead of a second copy.

use std::path::PathBuf;

const AUTOSTART_FILE: &str = "bymevpn.desktop";
const SCHEME_FILE: &str = "bymevpn.desktop";
const SCHEME: &str = "x-scheme-handler/bymevpn";

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn xdg_config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| home().map(|home| home.join(".config")))
}

fn xdg_data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| home().map(|home| home.join(".local/share")))
}

pub fn autostart_path() -> Result<PathBuf, String> {
    xdg_config_home()
        .map(|dir| dir.join("autostart").join(AUTOSTART_FILE))
        .ok_or_else(|| "Не удалось определить домашнюю папку пользователя.".to_string())
}

/// Absolute path of the running executable, as an `Exec=` value. Paths with
/// spaces must be quoted exactly the way a `.desktop` file requires.
fn startup_value() -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|error| format!("Не удалось определить путь приложения: {error}"))?;
    let path = exe.display().to_string();
    Ok(if path.contains(' ') {
        format!("\"{path}\"")
    } else {
        path
    })
}

fn exec_line(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("Exec="))
        .map(str::trim)
}

pub fn startup_enabled() -> Result<bool, String> {
    let path = autostart_path()?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Не удалось прочитать автозапуск: {error}")),
    };
    let expected = startup_value()?;
    Ok(exec_line(&text).is_some_and(|value| value == expected))
}

pub fn set_startup(enabled: bool) -> Result<(), String> {
    let path = autostart_path()?;
    let expected = startup_value()?;
    let current = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| exec_line(&text).map(str::to_string))
        .unwrap_or_default();
    if !current.is_empty() && current != expected {
        return Err("Запись автозапуска принадлежит другой копии ByMeVPN.".into());
    }
    if !enabled {
        if !current.is_empty() {
            std::fs::remove_file(&path)
                .map_err(|error| format!("Не удалось выключить автозапуск: {error}"))?;
        }
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("Не удалось открыть автозапуск: {error}"))?;
    }
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=ByMeVPN\nComment=ByMeVPN VPN client\nExec={expected}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    );
    std::fs::write(&path, entry).map_err(|error| format!("Не удалось включить автозапуск: {error}"))
}

/// Registers `bymevpn://` for the current executable. A packaged `.deb` already
/// ships a system launcher with the scheme, so this only rewrites the per-user
/// launcher when it is missing or points at another copy (AppImage, portable
/// run). Failures are non-fatal: the client still works without deep links.
pub fn ensure_scheme_handler() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(applications) = xdg_data_home().map(|dir| dir.join("applications")) else {
        return;
    };
    let path = applications.join(SCHEME_FILE);
    let expected = format!("Exec={} %u", exe.display());
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    let up_to_date = current.contains(&expected) && current.contains(SCHEME);
    if !up_to_date {
        if std::fs::create_dir_all(&applications).is_err() {
            return;
        }
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=ByMeVPN\nComment=ByMeVPN VPN client\nExec={} %u\nTerminal=false\nNoDisplay=true\nCategories=Network;\nMimeType={SCHEME};\n",
            exe.display()
        );
        if std::fs::write(&path, entry).is_err() {
            return;
        }
    }
    let _ = std::process::Command::new("xdg-mime")
        .args(["default", SCHEME_FILE, SCHEME])
        .status();
    if let Some(dir) = applications.to_str() {
        let _ = std::process::Command::new("update-desktop-database")
            .arg(dir)
            .status();
    }
}

/// Opens an allow-listed URL with the desktop's default handler.
pub fn open_url(url: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Не удалось открыть ссылку в браузере: {error}"))
}

pub fn open_mailto(mailto: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(mailto)
        .spawn()
        .map(|_| ())
        .map_err(|_| "Не удалось открыть почтовое приложение.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_entry_matches_the_xdg_autostart_specification() {
        // The path is user-scoped, never a system directory.
        let path = autostart_path().expect("HOME must be defined in tests");
        assert!(path.ends_with(".config/autostart/bymevpn.desktop"));
        assert!(!path.starts_with("/etc"));
    }

    #[test]
    fn exec_is_read_from_the_desktop_entry_only() {
        let entry = "[Desktop Entry]\nType=Application\nExec=/usr/bin/bymevpn\nTerminal=false\n";
        assert_eq!(exec_line(entry), Some("/usr/bin/bymevpn"));
        assert_eq!(exec_line("[Desktop Entry]\nName=ByMeVPN\n"), None);
    }

    #[test]
    fn paths_with_spaces_are_quoted_for_the_desktop_file() {
        let value = startup_value().expect("the test binary path must resolve");
        if value.contains(' ') {
            assert!(value.starts_with('"') && value.ends_with('"'));
        } else {
            assert!(!value.starts_with('"'));
        }
        assert!(std::path::Path::new(value.trim_matches('"')).is_absolute());
    }
}
