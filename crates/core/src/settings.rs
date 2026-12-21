use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub start_minimized: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub show_experimental: bool,
    #[serde(default = "default_true")]
    pub show_offline_devices: bool,
    #[serde(default)]
    pub hide_donate_button: bool,
    #[serde(default = "default_true")]
    pub restore_profiles_on_start: bool,
    #[serde(default = "default_profile")]
    pub active_profile: String,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_repo")]
    pub update_repo: String,
}

fn default_lang() -> String {
    "en".to_string()
}

fn default_true() -> bool {
    true
}

fn default_profile() -> String {
    "Desktop".to_string()
}

fn default_repo() -> String {
    "nyckware/L-Hub".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: default_lang(),
            autostart: false,
            start_minimized: false,
            minimize_to_tray: true,
            show_experimental: true,
            show_offline_devices: true,
            hide_donate_button: false,
            restore_profiles_on_start: true,
            active_profile: default_profile(),
            auto_check_updates: true,
            update_repo: default_repo(),
        }
    }
}

impl AppSettings {
    pub fn config_path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("l-hub").join("settings.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        toml::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path().ok_or("could not determine ~/.config path")?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, body).map_err(|e| e.to_string())
    }

    /// Creates or removes `~/.config/autostart/l-hub.desktop` based on `autostart` and `start_minimized`.
    pub fn sync_autostart(&self) -> Result<(), String> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or("could not determine ~/.config path")?;
        let autostart_dir = base.join("autostart");
        let desktop_file = autostart_dir.join("l-hub.desktop");
        let legacy_file = autostart_dir.join("peripherals-hub.desktop");
        if legacy_file.exists() {
            let _ = fs::remove_file(&legacy_file);
        }

        if !self.autostart {
            if desktop_file.exists() {
                fs::remove_file(&desktop_file).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }

        fs::create_dir_all(&autostart_dir).map_err(|e| e.to_string())?;
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.to_str().map(str::to_string))
            .unwrap_or_else(|| "/usr/bin/l-hub".to_string());
        let args = if self.start_minimized {
            " --minimized"
        } else {
            ""
        };

        let content = format!(
            "[Desktop Entry]\nType=Application\nName=L-Hub\nExec=\"{exe}\"{args}\nIcon=l-hub\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        fs::write(&desktop_file, content).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateErrorKind {
    ConnectionFailed,
    NoVersionFound,
    ServerError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    Rpm,
    Deb,
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    UpToDate {
        current: String,
    },
    UpdateAvailable {
        current: String,
        latest: String,
        url: String,
        rpm_url: Option<String>,
        deb_url: Option<String>,
    },
    Error(UpdateErrorKind),
}

/// Queries the release server via `curl` (avoiding heavy TLS crate dependencies).
pub fn check_github_update(repo: &str, current_version: &str) -> UpdateStatus {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let output = Command::new("curl")
        .args([
            "-sSL",
            "--max-time",
            "8",
            "-w",
            "\n%{http_code}",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: l-hub",
            &url,
        ])
        .output();

    let Ok(out) = output else {
        return UpdateStatus::Error(UpdateErrorKind::ConnectionFailed);
    };

    if !out.status.success() {
        return UpdateStatus::Error(UpdateErrorKind::ConnectionFailed);
    }

    let raw = String::from_utf8_lossy(&out.stdout);
    let (body, status_line) = match raw.rsplit_once('\n') {
        Some((b, code)) => (b, code.trim()),
        None => ("", raw.trim()),
    };

    if status_line == "404" {
        return UpdateStatus::Error(UpdateErrorKind::NoVersionFound);
    }
    if status_line != "200" {
        return UpdateStatus::Error(UpdateErrorKind::ServerError);
    }

    let tag = extract_json_string(body, "tag_name");
    let html_url = extract_json_string(body, "html_url")
        .unwrap_or_else(|| format!("https://github.com/{repo}/releases"));
    let rpm_url = extract_asset_url(body, ".rpm");
    let deb_url = extract_asset_url(body, ".deb");

    let Some(latest_tag) = tag else {
        return UpdateStatus::Error(UpdateErrorKind::ServerError);
    };

    let clean_latest = latest_tag.trim_start_matches('v');
    let clean_current = current_version.trim_start_matches('v');

    if is_newer_version(clean_latest, clean_current) {
        UpdateStatus::UpdateAvailable {
            current: clean_current.to_string(),
            latest: clean_latest.to_string(),
            url: html_url,
            rpm_url,
            deb_url,
        }
    } else {
        UpdateStatus::UpToDate {
            current: clean_current.to_string(),
        }
    }
}

/// Detects whether the current Linux distribution uses RPM (`dnf`) or DEB (`apt-get`).
pub fn detect_system_package_kind() -> Option<PackageKind> {
    if std::path::Path::new("/usr/bin/dnf").exists() || std::path::Path::new("/bin/dnf").exists() {
        Some(PackageKind::Rpm)
    } else if std::path::Path::new("/usr/bin/apt-get").exists()
        || std::path::Path::new("/bin/apt-get").exists()
    {
        Some(PackageKind::Deb)
    } else {
        None
    }
}

/// Downloads the matching `.rpm` or `.deb` package and installs it via native PolicyKit (`pkexec`).
pub fn download_and_install_update(
    rpm_url: Option<&str>,
    deb_url: Option<&str>,
) -> Result<(), String> {
    let kind = detect_system_package_kind()
        .ok_or_else(|| "Automatic package install is only supported on RPM (dnf) and DEB (apt) systems.".to_string())?;

    let (download_url, tmp_path, installer_args): (&str, &str, Vec<&str>) = match kind {
        PackageKind::Rpm => {
            let url = rpm_url.ok_or_else(|| "No .rpm package found in this release.".to_string())?;
            let path = "/tmp/l-hub-update.rpm";
            (url, path, vec!["dnf", "install", "-y", path])
        }
        PackageKind::Deb => {
            let url = deb_url.ok_or_else(|| "No .deb package found in this release.".to_string())?;
            let path = "/tmp/l-hub-update.deb";
            (url, path, vec!["apt-get", "install", "-y", path])
        }
    };

    let dl = Command::new("curl")
        .args(["-fsSL", "--max-time", "120", "-o", tmp_path, download_url])
        .output()
        .map_err(|e| format!("Failed to download update package: {e}"))?;

    if !dl.status.success() {
        let _ = fs::remove_file(tmp_path);
        return Err("Failed to download update package from server.".to_string());
    }

    let install = Command::new("pkexec")
        .args(&installer_args)
        .output()
        .map_err(|e| format!("Failed to launch pkexec installer: {e}"))?;

    let _ = fs::remove_file(tmp_path);

    if install.status.success() {
        Ok(())
    } else if matches!(install.status.code(), Some(126) | Some(127)) {
        Err("Installation cancelled by user.".to_string())
    } else {
        let stderr = String::from_utf8_lossy(&install.stderr).trim().to_string();
        if stderr.is_empty() {
            Err("Package installation failed.".to_string())
        } else {
            Err(format!("Package installation failed: {stderr}"))
        }
    }
}

fn extract_asset_url(json: &str, suffix: &str) -> Option<String> {
    let needle = "\"browser_download_url\"";
    let mut search_from = 0;
    while let Some(rel_idx) = json[search_from..].find(needle) {
        let start = search_from + rel_idx + needle.len();
        let rest = &json[start..];
        if let Some(colon) = rest.find(':') {
            let after_colon = rest[colon + 1..].trim_start();
            if let Some(stripped) = after_colon.strip_prefix('"') {
                if let Some(end) = stripped.find('"') {
                    let candidate = &stripped[..end];
                    if candidate.ends_with(suffix) {
                        return Some(candidate.to_string());
                    }
                    search_from = start + colon + 1 + end + 1;
                    continue;
                }
            }
        }
        search_from = start;
    }
    None
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = &json[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    let stripped = after_colon.strip_prefix('"')?;
    let end = stripped.find('"')?;
    Some(stripped[..end].to_string())
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut parts = s.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(latest) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("0.2.0", "0.1.0"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.2.0"));
    }

    #[test]
    fn extracts_rpm_and_deb_asset_urls() {
        let sample = r#"{"assets":[{"browser_download_url":"https://example.com/l-hub_0.1.1-1_amd64.deb"},{"browser_download_url":"https://example.com/l-hub-0.1.1-1.x86_64.rpm"}]}"#;
        assert_eq!(
            extract_asset_url(sample, ".deb").as_deref(),
            Some("https://example.com/l-hub_0.1.1-1_amd64.deb")
        );
        assert_eq!(
            extract_asset_url(sample, ".rpm").as_deref(),
            Some("https://example.com/l-hub-0.1.1-1.x86_64.rpm")
        );
    }
}
