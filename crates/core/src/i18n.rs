use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

include!(concat!(env!("OUT_DIR"), "/builtin_locales.rs"));

#[derive(Debug, Clone, Deserialize)]
pub struct LocalePack {
    pub code: String,
    pub name: String,
    pub strings: BTreeMap<String, String>,
}

/// Localization manager backed by `.toml` files (embedded `locales/` + overrides in `~/.config/l-hub/locales/`).
pub struct I18n {
    packs: BTreeMap<String, LocalePack>,
    active: String,
}

impl I18n {
    pub fn load(initial_lang: &str) -> Self {
        let mut packs = BTreeMap::new();

        for (_name, content) in BUILTIN_LOCALES {
            if let Ok(pack) = toml::from_str::<LocalePack>(content) {
                packs.insert(pack.code.clone(), pack);
            }
        }

        // Allow additional community locales in ~/.config/l-hub/locales/*.toml
        if let Some(dir) = user_locales_dir() {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("toml") {
                        if let Ok(text) = fs::read_to_string(&path) {
                            if let Ok(pack) = toml::from_str::<LocalePack>(&text) {
                                packs.insert(pack.code.clone(), pack);
                            }
                        }
                    }
                }
            }
        }

        let active = if packs.contains_key(initial_lang) {
            initial_lang.to_string()
        } else {
            "en".to_string()
        };

        Self { packs, active }
    }

    pub fn set_language(&mut self, code: &str) {
        if self.packs.contains_key(code) {
            self.active = code.to_string();
        }
    }

    pub fn active_code(&self) -> &str {
        &self.active
    }

    pub fn available(&self) -> Vec<(&str, &str)> {
        self.packs
            .values()
            .map(|p| (p.code.as_str(), p.name.as_str()))
            .collect()
    }

    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.packs
            .get(&self.active)
            .and_then(|p| p.strings.get(key))
            .or_else(|| self.packs.get("en").and_then(|p| p.strings.get(key)))
            .map(String::as_str)
            .unwrap_or(key)
    }
}

pub fn user_locales_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("l-hub").join("locales"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_locales_parse_and_switch() {
        let mut i18n = I18n::load("es");
        assert_eq!(i18n.t("settings"), "Configuración");
        i18n.set_language("en");
        assert_eq!(i18n.t("settings"), "Settings");
    }
}
