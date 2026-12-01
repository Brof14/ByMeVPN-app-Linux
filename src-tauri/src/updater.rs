//! In-app updates.
//!
//! One narrow interface: [`check`] says whether a newer published build exists,
//! [`install`] replaces this installation with it. Everything else — GitHub's
//! release shape, asset naming, checksum parsing, silent install flags — is
//! hidden here so the commands and the UI never see release details.
//!
//! Linux publishes an AppImage and a `.deb`. The running form decides which one
//! is installed: an AppImage replaces its own file, while a package-managed
//! install runs the package manager behind the desktop authentication dialog.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::AppHandle;

/// Public latest release. Only HTTPS is used; the manifest is read with the
/// same TLS stack (Rustls) as the account API.
const RELEASE_API: &str = "https://api.github.com/repos/Brof14/ByMeVPN-app-Linux/releases/latest";
/// Both published Linux packages; the suffix decides how it is installed.
const APPIMAGE_SUFFIX: &str = ".appimage";
const DEB_SUFFIX: &str = ".deb";
/// Checksums published beside the packages in the same release.
const CHECKSUMS_NAME: &str = "SHA256SUMS.txt";
/// The compressed payload is far smaller than this; the bound stops a wrong or
/// hostile asset from filling the disk.
const MAX_PACKAGE_BYTES: u64 = 300 * 1024 * 1024;

/// What the UI needs to offer an update. Deliberately small: no URLs, no
/// asset names, nothing the frontend could get wrong.
#[derive(serde::Serialize)]
pub struct UpdateInfo {
    version: String,
    size: u64,
    notes: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackageKind {
    AppImage,
    Deb,
}

impl PackageKind {
    fn extension(self) -> &'static str {
        match self {
            Self::AppImage => "AppImage",
            Self::Deb => "deb",
        }
    }

    fn temporary_name(self, version: &str) -> String {
        format!("ByMeVPN-{version}.{}", self.extension())
    }
}

fn http_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .https_only(true)
        .user_agent(concat!("ByMeVPN-Linux/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|_| "Не удалось подготовить проверку обновлений.".to_string())
}

/// The latest published release, as GitHub returns it.
async fn latest_release(timeout_secs: u64) -> Result<Value, String> {
    let response = http_client(timeout_secs)?
        .get(RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| {
            "Не удалось проверить обновления. Проверьте подключение к интернету.".to_string()
        })?;
    if !response.status().is_success() {
        return Err("Не удалось проверить обновления.".to_string());
    }
    response
        .json()
        .await
        .map_err(|_| "Сервис обновлений вернул неожиданный ответ.".to_string())
}

fn release_version(release: &Value) -> Option<String> {
    let tag = release.get("tag_name")?.as_str()?;
    let version = tag.trim_start_matches('v').trim();
    parse_version(version).map(|_| version.to_string())
}

fn asset_url<'a>(release: &'a Value, matches: impl Fn(&str) -> bool) -> Option<(&'a str, &'a str)> {
    release
        .get("assets")?
        .as_array()?
        .iter()
        .filter_map(|asset| {
            let name = asset.get("name")?.as_str()?;
            let url = asset.get("browser_download_url")?.as_str()?;
            matches(name).then_some((name, url))
        })
        .next()
}

fn asset_kind(name: &str) -> Option<PackageKind> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(APPIMAGE_SUFFIX) {
        Some(PackageKind::AppImage)
    } else if lower.ends_with(DEB_SUFFIX) {
        Some(PackageKind::Deb)
    } else {
        None
    }
}

fn package_asset(release: &Value, kind: PackageKind) -> Option<(&str, &str)> {
    asset_url(release, |name| asset_kind(name) == Some(kind))
}

fn checksums_asset(release: &Value) -> Option<(&str, &str)> {
    asset_url(release, |name| name.eq_ignore_ascii_case(CHECKSUMS_NAME))
}

fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn is_newer(candidate: &str, running: &str) -> bool {
    match (parse_version(candidate), parse_version(running)) {
        (Some(new), Some(current)) => new > current,
        _ => false,
    }
}

fn running_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// A newer published build, or `None` when this one is current.
pub async fn check() -> Result<Option<UpdateInfo>, String> {
    let release = latest_release(15).await?;
    let Some(version) = release_version(&release) else {
        return Ok(None);
    };
    if !is_newer(&version, running_version()) {
        return Ok(None);
    }
    let size = package_asset(&release, preferred_package_kind(&release))
        .and_then(|(name, _)| {
            release
                .get("assets")?
                .as_array()?
                .iter()
                .find(|asset| asset.get("name").and_then(Value::as_str) == Some(name))?
                .get("size")?
                .as_u64()
        })
        .unwrap_or(0);
    let notes = release
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    Ok(Some(UpdateInfo {
        version,
        size,
        notes,
    }))
}

fn expected_digest(checksums: &str, package_name: &str) -> Option<String> {
    checksums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let digest = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == package_name).then(|| digest.to_ascii_lowercase())
    })
}

async fn download(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let response = http_client(120)?.get(url).send().await.map_err(|_| {
        "Не удалось скачать обновление. Проверьте подключение к интернету.".to_string()
    })?;
    if !response.status().is_success() {
        return Err("Не удалось скачать обновление.".to_string());
    }
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err("Обновление оказалось слишком большим и было отменено.".to_string());
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "Не удалось скачать обновление.".to_string())?;
    if bytes.len() as u64 > limit {
        return Err("Обновление оказалось слишком большим и было отменено.".to_string());
    }
    Ok(bytes.to_vec())
}

/// An AppImage owns its own file, so it is replaced in place. Any other install
/// came from the `.deb` and is updated by the package manager.
fn running_package_kind() -> PackageKind {
    if std::env::var_os("APPIMAGE").is_some() {
        PackageKind::AppImage
    } else {
        PackageKind::Deb
    }
}

fn preferred_package_kind(release: &Value) -> PackageKind {
    let running = running_package_kind();
    if package_asset(release, running).is_some() {
        running
    } else if package_asset(release, PackageKind::AppImage).is_some() {
        PackageKind::AppImage
    } else {
        PackageKind::Deb
    }
}

/// Download the published package for `version`, verify it against the checksum
/// from the same release, and start the install.
///
/// The application exits only after the installer process is running, so the
/// route/DNS cleanup on exit still happens normally.
pub async fn install(app: &AppHandle, version: &str) -> Result<(), String> {
    let release = latest_release(30).await?;
    let published = release_version(&release).ok_or("В обновлении не указана версия.")?;
    if published != version {
        return Err("Опубликовано другое обновление. Попробуйте ещё раз.".to_string());
    }
    let kind = preferred_package_kind(&release);
    let (package_name, package_url) =
        package_asset(&release, kind).ok_or("В обновлении нет пакета для Linux.")?;
    let (_, checksums_url) =
        checksums_asset(&release).ok_or("В обновлении нет контрольной суммы.")?;

    let checksums = download(checksums_url, 1024 * 1024).await?;
    let checksums = String::from_utf8_lossy(&checksums);
    let expected = expected_digest(&checksums, package_name)
        .ok_or("В обновлении нет контрольной суммы для пакета.")?;

    let bytes = download(package_url, MAX_PACKAGE_BYTES).await?;
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if actual != expected {
        return Err("Обновление скачалось с ошибкой и было отменено.".to_string());
    }

    let path: PathBuf = std::env::temp_dir().join(kind.temporary_name(version));
    std::fs::write(&path, &bytes)
        .map_err(|_| "Не удалось сохранить обновление на диск.".to_string())?;

    match kind {
        PackageKind::AppImage => install_appimage(&path)?,
        PackageKind::Deb => install_deb(&path)?,
    }
    app.exit(0);
    Ok(())
}

/// Replace the running AppImage after this process exits, then start it again.
/// The helper waits for our PID, so the file is never overwritten while the
/// kernel is still mapping it.
fn install_appimage(download: &Path) -> Result<(), String> {
    let target = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .ok_or("Не удалось определить файл приложения для обновления.")?;
    let directory = target
        .parent()
        .ok_or("Не удалось определить папку приложения.")?;
    let probe = directory.join(format!(".bymevpn-update-probe-{}", std::process::id()));
    std::fs::write(&probe, b"").map_err(|_| {
        "Нет прав на замену файла приложения. Скачайте обновление вручную.".to_string()
    })?;
    let _ = std::fs::remove_file(&probe);

    const HELPER: &str = r#"while kill -0 "$3" 2>/dev/null; do sleep 0.2; done
chmod +x "$1" || exit 1
mv -f "$1" "$2" || exit 1
exec "$2" >/dev/null 2>&1"#;
    let pid = std::process::id().to_string();
    let mut command = std::process::Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(HELPER)
        .arg("bymevpn-update")
        .arg(download)
        .arg(&target)
        .arg(pid)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|_| "Не удалось запустить установку обновления.".to_string())
}

/// A package-managed install needs administrator rights; `pkexec` shows the
/// desktop's authentication dialog, the Linux counterpart of the elevation
/// administrator prompt a desktop package install expects.
fn install_deb(download: &Path) -> Result<(), String> {
    std::process::Command::new("pkexec")
        .args(["dpkg", "-i"])
        .arg(download)
        .stdin(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|_| "Не удалось запустить установку обновления.".to_string())
}

#[tauri::command]
pub async fn update_check() -> Result<Option<UpdateInfo>, String> {
    check().await
}

#[tauri::command]
pub async fn update_install(app: AppHandle, version: String) -> Result<(), String> {
    install(&app, &version).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number_not_by_string() {
        assert!(is_newer("1.2.36", "1.2.35"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("1.2.35", "1.2.35"));
        assert!(!is_newer("1.2.34", "1.2.35"));
        assert!(!is_newer("nightly", "1.2.35"));
    }

    #[test]
    fn checksum_lines_are_matched_by_exact_file_name() {
        let sums =
            "\naaaa1111  ByMeVPN_1.2.38_amd64.AppImage\nbbbb2222  ByMeVPN_1.2.38_amd64.deb\n";
        assert_eq!(
            expected_digest(sums, "ByMeVPN_1.2.38_amd64.AppImage").as_deref(),
            Some("aaaa1111")
        );
        assert_eq!(expected_digest(sums, "missing.deb"), None);
    }

    #[test]
    fn the_linux_packages_and_checksums_are_picked_from_a_release() {
        let release: Value = serde_json::json!({
            "tag_name": "v1.2.38",
            "body": "Заметки",
            "assets": [
                {"name": "ByMeVPN_1.2.38_amd64.deb", "browser_download_url": "https://example.invalid/bymevpn.deb", "size": 123},
                {"name": "ByMeVPN_1.2.38_amd64.AppImage", "browser_download_url": "https://example.invalid/bymevpn.AppImage", "size": 456},
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.invalid/SHA256SUMS.txt"}
            ]
        });
        assert_eq!(release_version(&release).as_deref(), Some("1.2.38"));
        assert_eq!(
            package_asset(&release, PackageKind::Deb).map(|(_, url)| url),
            Some("https://example.invalid/bymevpn.deb")
        );
        assert_eq!(
            package_asset(&release, PackageKind::AppImage).map(|(_, url)| url),
            Some("https://example.invalid/bymevpn.AppImage")
        );
        assert!(checksums_asset(&release).is_some());
    }

    #[test]
    fn the_update_source_is_the_linux_repository() {
        assert_eq!(
            RELEASE_API,
            "https://api.github.com/repos/Brof14/ByMeVPN-app-Linux/releases/latest"
        );
    }
}
