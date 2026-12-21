use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{LightingEffect, RgbColor};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedRgb {
    pub mode: String, // "static" | "breathing" | "cycle" | "wave" | "pulse" | "off"
    pub zone: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub speed: u8,
}

impl SavedRgb {
    pub fn to_lighting_effect(&self) -> LightingEffect {
        let color = RgbColor {
            r: self.r,
            g: self.g,
            b: self.b,
        };
        match self.mode.as_str() {
            "off" => LightingEffect::Off,
            "breathing" => LightingEffect::Breathing {
                color,
                speed: self.speed,
            },
            "cycle" => LightingEffect::ColorCycle { speed: self.speed },
            "wave" => LightingEffect::RainbowWave { speed: self.speed },
            "pulse" => LightingEffect::DualPulse {
                color,
                speed: self.speed,
            },
            _ => LightingEffect::Static(color),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MouseProfile {
    #[serde(default)]
    pub use_onboard_memory: bool,
    pub dpi_stages: Option<Vec<u16>>,
    pub polling_rate_hz: Option<u16>,
    pub rgb: Option<SavedRgb>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KeyboardProfile {
    #[serde(default)]
    pub use_onboard_memory: bool,
    pub brightness_percent: Option<u8>,
    pub polling_rate_hz: Option<u16>,
    pub software_mode: Option<bool>,
    pub rgb: Option<SavedRgb>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LightingProfile {
    #[serde(default)]
    pub use_onboard_memory: bool,
    pub rgb: Option<SavedRgb>,
    #[serde(default)]
    pub fan_duty_percent: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioProfile {
    pub volume_percent: Option<u8>,
    pub playback_muted: Option<bool>,
    pub mic_gain_percent: Option<u8>,
    pub mic_muted: Option<bool>,
    pub agc_enabled: Option<bool>,
    #[serde(default)]
    pub eq_enabled: Option<bool>,
    #[serde(default)]
    pub eq_bands_db: Option<[f32; 5]>,
    #[serde(default)]
    pub bass_boost_percent: Option<u8>,
    #[serde(default)]
    pub spatial_mode: Option<String>,
}

/// Persistent per-device state stored in `~/.config/l-hub/profiles/default.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceProfileStore {
    pub mouse: Option<MouseProfile>,
    pub keyboard: Option<KeyboardProfile>,
    pub motherboard: Option<LightingProfile>,
    pub case_controller: Option<LightingProfile>,
    pub ram: Option<LightingProfile>,
    #[serde(default)]
    pub audio: BTreeMap<String, AudioProfile>,
}

impl DeviceProfileStore {
    pub fn profile_path(name: &str) -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        let slug = sanitize_profile_slug(name);
        Some(
            base.join("l-hub")
                .join("profiles")
                .join(format!("{slug}.toml")),
        )
    }

    pub const MAX_PROFILES: usize = 5;

    pub fn builtin_profile_names() -> Vec<String> {
        vec![
            "Desktop".to_string(),
            "Gaming".to_string(),
            "Night".to_string(),
        ]
    }

    pub fn is_builtin_profile(name: &str) -> bool {
        Self::builtin_profile_names()
            .iter()
            .any(|b| b.eq_ignore_ascii_case(name))
    }

    pub fn list_profiles() -> Vec<String> {
        let mut names = Self::builtin_profile_names();
        if let Some(dir) = Self::profile_path("Desktop").and_then(|p| p.parent().map(PathBuf::from)) {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("toml") {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            if stem != "default" && !names.iter().any(|n| n.eq_ignore_ascii_case(stem)) {
                                names.push(stem.to_string());
                            }
                        }
                    }
                }
            }
        }
        names.truncate(Self::MAX_PROFILES);
        names
    }

    /// Creates a new custom profile (up to `MAX_PROFILES` total), initialized from `initial`.
    pub fn create_profile(name: &str, initial: &Self) -> Result<String, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Profile name cannot be empty.".to_string());
        }
        if trimmed.chars().count() > 24 {
            return Err("Profile name must be 24 characters or fewer.".to_string());
        }
        let existing = Self::list_profiles();
        if existing.len() >= Self::MAX_PROFILES {
            return Err(format!(
                "Maximum of {} profiles reached.",
                Self::MAX_PROFILES
            ));
        }
        let slug = sanitize_profile_slug(trimmed);
        if slug == "default"
            || existing
                .iter()
                .any(|e| sanitize_profile_slug(e) == slug || e.eq_ignore_ascii_case(trimmed))
        {
            return Err(format!("Profile '{trimmed}' already exists."));
        }
        initial.save_named(&slug)?;
        Ok(slug)
    }

    /// Deletes a custom profile (built-in profiles cannot be deleted).
    pub fn delete_profile(name: &str) -> Result<(), String> {
        if Self::is_builtin_profile(name) {
            return Err("Built-in profiles cannot be deleted.".to_string());
        }
        let path = Self::profile_path(name).ok_or("could not determine ~/.config path")?;
        if path.exists() {
            fs::remove_file(path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn load_named(name: &str) -> Self {
        if let Some(path) = Self::profile_path(name) {
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(parsed) = toml::from_str(&text) {
                    return parsed;
                }
            }
        }
        // Fallback to legacy default.toml when loading "Desktop" for the first time
        if name.eq_ignore_ascii_case("Desktop") {
            return Self::load_default();
        }
        Self::default()
    }

    pub fn save_named(&self, name: &str) -> Result<(), String> {
        let path = Self::profile_path(name).ok_or("could not determine ~/.config path")?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, body).map_err(|e| e.to_string())
    }

    pub fn load_default() -> Self {
        let Some(path) = Self::profile_path("default") else {
            return Self::default();
        };
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        toml::from_str(&text).unwrap_or_default()
    }

    pub fn save_default(&self) -> Result<(), String> {
        self.save_named("default")
    }
}

fn sanitize_profile_slug(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        "default".to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_store_toml_roundtrip() {
        let mut store = DeviceProfileStore::default();
        store.mouse = Some(MouseProfile {
            use_onboard_memory: true,
            dpi_stages: Some(vec![400, 800, 1600, 3200]),
            polling_rate_hz: Some(1000),
            rgb: Some(SavedRgb {
                mode: "static".into(),
                zone: "all".into(),
                r: 34,
                g: 211,
                b: 238,
                speed: 3,
            }),
        });
        store.audio.insert(
            "PRO X".into(),
            AudioProfile {
                volume_percent: Some(75),
                playback_muted: Some(false),
                mic_gain_percent: Some(80),
                mic_muted: Some(false),
                agc_enabled: Some(false),
                ..Default::default()
            },
        );

        let serialized = toml::to_string_pretty(&store).unwrap();
        let parsed: DeviceProfileStore = toml::from_str(&serialized).unwrap();
        let mouse = parsed.mouse.unwrap();
        assert!(mouse.use_onboard_memory);
        assert_eq!(mouse.polling_rate_hz, Some(1000));
        assert_eq!(parsed.audio["PRO X"].volume_percent, Some(75));
    }
}
