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
    pub show_experimental: bool,
    #[serde(default = "default_true")]
    pub restore_profiles_on_start: bool,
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

fn default_repo() -> String {
    "nyckware/L-Hub".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: default_lang(),
            autostart: false,
            start_minimized: false,
            show_experimental: true,
            restore_profiles_on_start: true,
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

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    UpToDate { current: String },
    UpdateAvailable { current: String, latest: String, url: String },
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
        }
    } else {
        UpdateStatus::UpToDate {
            current: clean_current.to_string(),
        }
    }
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
}
