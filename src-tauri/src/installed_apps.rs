//! Installed applications for Linux split tunneling.
//!
//! Xray matches excluded programs by absolute executable path, so the picker
//! has to offer real paths instead of display names. On Linux the catalog is
//! assembled from freedesktop `.desktop` entries in the system, local and
//! Flatpak export directories: their `Exec=` line names the program that the
//! launcher actually starts.

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
}

/// Executables that never belong in a bypass list: installers, updaters and
/// crash handlers only run while an app is being maintained.
const SKIPPED_EXECUTABLES: [&str; 12] = [
    "unins",
    "uninstall",
    "setup",
    "install",
    "update",
    "updater",
    "crashpad",
    "crashhandler",
    "elevate",
    "helper",
    "vc_redist",
    "dotnet",
];

const MAX_APPS: usize = 4000;

/// Application directories scanned for `.desktop` entries, most specific last
/// so a user override wins.
const APPLICATION_DIRS: [&str; 5] = [
    "/var/lib/flatpak/exports/share/applications",
    "/usr/local/share/applications",
    "/usr/share/applications",
    ".local/share/flatpak/exports/share/applications",
    ".local/share/applications",
];

fn is_candidate_executable(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if name.len() <= 1 || !path.is_absolute() {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    !SKIPPED_EXECUTABLES.iter().any(|skip| lower.contains(skip))
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Application")
        .to_string()
}

/// Stable catalog: one entry per executable path, sorted by display name. Later
/// duplicates are ignored so the first, most specific source wins.
pub fn merge_apps(apps: impl IntoIterator<Item = InstalledApp>) -> Vec<InstalledApp> {
    let mut by_path: BTreeMap<String, InstalledApp> = BTreeMap::new();
    for app in apps {
        let path = app.path.trim();
        if path.len() < 4 || path.len() > 4096 {
            continue;
        }
        if path.chars().any(|c| c.is_control()) {
            continue;
        }
        let key = path.to_string();
        if !key.starts_with('/') || by_path.contains_key(&key) {
            continue;
        }
        let name = if app.name.trim().is_empty() {
            display_name(Path::new(path))
        } else {
            app.name.trim().to_string()
        };
        by_path.insert(
            key,
            InstalledApp {
                name,
                path: path.to_string(),
            },
        );
        if by_path.len() >= MAX_APPS {
            break;
        }
    }
    let mut apps: Vec<InstalledApp> = by_path.into_values().collect();
    apps.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    apps
}

/// Full catalog for the current platform. Only Linux installs have a
/// meaningful list; every other target returns an empty catalog so the UI can
/// still be exercised during development.
pub fn collect_installed_apps() -> Vec<InstalledApp> {
    #[cfg(target_os = "linux")]
    {
        let mut apps = Vec::new();
        collect_from_application_dirs(&mut apps);
        merge_apps(apps)
    }
    #[cfg(not(target_os = "linux"))]
    {
        Vec::new()
    }
}

fn application_roots() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    APPLICATION_DIRS
        .iter()
        .map(|dir| match home.as_ref() {
            Some(home) if dir.starts_with('.') => home.join(dir.trim_start_matches("./")),
            _ => PathBuf::from(dir),
        })
        .collect()
}

/// The first word of an `Exec=` line, without field codes (`%u`, `%F`) and
/// without a shell wrapper: only a literal absolute path can be matched by
/// Xray's process rule.
fn program_from_exec_line(exec: &str) -> Option<String> {
    let trimmed = exec.trim();
    let program = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        trimmed.split_whitespace().next()?
    };
    let program = program.trim();
    if !program.starts_with('/') || program.len() < 4 {
        return None;
    }
    Some(program.to_string())
}

/// Minimal `.desktop` reader: only the `[Desktop Entry]` group is relevant and
/// a localized `Name[xx]` never overrides the plain `Name`.
fn parse_desktop_entry(text: &str) -> (Option<String>, Option<String>, bool) {
    let mut name: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut hidden = false;
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "Name" => {
                if name.is_none() {
                    name = Some(value.trim().to_string());
                }
            }
            "Exec" => {
                if exec.is_none() {
                    exec = Some(value.trim().to_string());
                }
            }
            "NoDisplay" | "Hidden" if value.trim().eq_ignore_ascii_case("true") => {
                hidden = true;
            }
            _ => {}
        }
    }
    (name, exec, hidden)
}

#[cfg(target_os = "linux")]
fn collect_from_application_dirs(apps: &mut Vec<InstalledApp>) {
    let mut seen_desktop_ids: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    // Most specific overrides first so the user's own launcher wins.
    for root in application_roots().into_iter().rev() {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !seen_desktop_ids.insert(file_name.to_string()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let (name, exec, hidden) = parse_desktop_entry(&text);
            if hidden {
                continue;
            }
            let Some(exec) = exec else {
                continue;
            };
            let Some(program) = program_from_exec_line(&exec) else {
                continue;
            };
            let program_path = PathBuf::from(&program);
            if !program_path.is_file() || !is_candidate_executable(&program_path) {
                continue;
            }
            apps.push(InstalledApp {
                name: name
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_default(),
                path: program,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, path: &str) -> InstalledApp {
        InstalledApp {
            name: name.to_string(),
            path: path.to_string(),
        }
    }

    #[test]
    fn merges_duplicates_and_sorts_by_name() {
        let merged = merge_apps(vec![
            app("Zeta", "/opt/zeta/zeta"),
            app("Alpha", "/usr/bin/alpha"),
            app("Duplicate", "/opt/zeta/zeta"),
            app("", "/usr/bin/no-name"),
            app("Broken", "not-a-path"),
            app("Relative", "bin/relative"),
        ]);
        assert_eq!(
            merged,
            vec![
                app("Alpha", "/usr/bin/alpha"),
                app("no-name", "/usr/bin/no-name"),
                app("Zeta", "/opt/zeta/zeta"),
            ]
        );
    }

    #[test]
    fn rejects_installers_and_short_names() {
        assert!(is_candidate_executable(Path::new("/usr/bin/firefox")));
        assert!(!is_candidate_executable(Path::new(
            "/usr/share/app/uninstall-helper"
        )));
        assert!(!is_candidate_executable(Path::new("/usr/bin/Updater")));
        assert!(!is_candidate_executable(Path::new("firefox")));
    }

    #[test]
    fn exec_lines_yield_only_absolute_programs() {
        assert_eq!(
            program_from_exec_line("/usr/bin/firefox %u"),
            Some("/usr/bin/firefox".to_string())
        );
        assert_eq!(
            program_from_exec_line("\"/opt/My App/app\" --flag"),
            Some("/opt/My App/app".to_string())
        );
        assert_eq!(program_from_exec_line("sh -c 'env FOO=1 firefox'"), None);
        assert_eq!(program_from_exec_line("firefox %u"), None);
    }

    #[test]
    fn desktop_entries_expose_name_exec_and_hidden_state() {
        let entry = "[Desktop Entry]\nType=Application\nName=Мой браузер\nName[en]=Browser\nExec=/usr/bin/firefox %u\n";
        let (name, exec, hidden) = parse_desktop_entry(entry);
        assert_eq!(name.as_deref(), Some("Мой браузер"));
        assert_eq!(exec.as_deref(), Some("/usr/bin/firefox %u"));
        assert!(!hidden);

        let hidden_entry =
            "[Desktop Entry]\nType=Application\nName=Hidden\nExec=/usr/bin/hidden\nNoDisplay=true\n";
        assert!(parse_desktop_entry(hidden_entry).2);
    }
}
