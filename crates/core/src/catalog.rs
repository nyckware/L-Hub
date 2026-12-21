use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Brand, ConnectionType, DeviceKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceStatus {
    Verified,
    Community,
    Experimental,
}

impl DeviceStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Verified => "Verified",
            Self::Community => "Community",
            Self::Experimental => "Experimental",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolFamily {
    AsusRogHid,
    AsusAuraMobo,
    CorsairBragi,
    NzxtHue2,
    LogitechAlsaAudio,
    EneSmbusRam,
    LogitechHidpp,
    RazerHid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsbMatch {
    pub vid: u16,
    pub pid: u16,
    #[serde(default = "default_connection")]
    pub connection: ConnectionType,
    pub usage_page: Option<u16>,
}

fn default_connection() -> ConnectionType {
    ConnectionType::Wired
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSpec {
    pub name: String,
    pub brand: Brand,
    pub kind: DeviceKind,
    pub protocol: ProtocolFamily,
    #[serde(default = "default_status")]
    pub status: DeviceStatus,
    #[serde(default = "default_true")]
    pub supports_dpi: bool,
    #[serde(default = "default_true")]
    pub supports_polling_rate: bool,
    #[serde(default = "default_true")]
    pub supports_rgb: bool,
    #[serde(default = "default_true")]
    pub has_side_buttons: bool,
    #[serde(default)]
    pub usb: Vec<UsbMatch>,
}

fn default_true() -> bool {
    true
}

fn default_status() -> DeviceStatus {
    DeviceStatus::Experimental
}

include!(concat!(env!("OUT_DIR"), "/builtin_catalog.rs"));

/// Declarative device catalog (embedded `.toml` files + user overrides in `~/.config/l-hub/devices/`).
pub struct DeviceCatalog {
    specs: Vec<DeviceSpec>,
}

impl DeviceCatalog {
    /// Loads the built-in catalog and merges any custom `.toml` files from the user's config directory.
    pub fn load() -> Self {
        let mut specs = Vec::new();

        // 1. User overrides first (take priority so new devices can be tested without recompiling)
        if let Some(dir) = user_devices_dir() {
            load_dir_recursive(&dir, &mut specs);
        }

        // 2. Built-in official catalog
        for (_name, content) in BUILTIN_TOMLS {
            if let Ok(spec) = toml::from_str::<DeviceSpec>(content) {
                specs.push(spec);
            }
        }

        Self { specs }
    }

    pub fn specs(&self) -> &[DeviceSpec] {
        &self.specs
    }

    pub fn find_by_usb(&self, vid: u16, pid: u16) -> Option<(&DeviceSpec, &UsbMatch)> {
        for spec in &self.specs {
            if let Some(m) = spec.usb.iter().find(|u| u.vid == vid && u.pid == pid) {
                return Some((spec, m));
            }
        }
        None
    }
}

pub fn user_devices_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("l-hub").join("devices"))
}

fn load_dir_recursive(dir: &Path, out: &mut Vec<DeviceSpec>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_dir_recursive(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("toml") {
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(spec) = toml::from_str::<DeviceSpec>(&text) {
                    out.push(spec);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_tomls_parse_cleanly() {
        for (name, content) in BUILTIN_TOMLS {
            let parsed: Result<DeviceSpec, _> = toml::from_str(content);
            assert!(parsed.is_ok(), "failed to parse {name}: {:?}", parsed.err());
        }
    }

    #[test]
    fn catalog_resolves_known_usb_ids() {
        let cat = DeviceCatalog::load();
        let (mouse, m) = cat.find_by_usb(0x0b05, 0x197f).expect("Gladius III dongle");
        assert_eq!(mouse.status, DeviceStatus::Verified);
        assert_eq!(m.connection, ConnectionType::WirelessDongle);

        let (kb, _) = cat.find_by_usb(0x1b1c, 0x1b73).expect("K70 RGB TKL");
        assert_eq!(kb.protocol, ProtocolFamily::CorsairBragi);

        let (nzxt, _) = cat.find_by_usb(0x1e71, 0x200d).expect("NZXT Smart Device V2");
        assert_eq!(nzxt.protocol, ProtocolFamily::NzxtHue2);
    }
}
