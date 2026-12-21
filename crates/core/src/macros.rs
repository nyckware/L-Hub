use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroTrigger {
    MouseSideBack,
    MouseSideForward,
    MouseMiddle,
    KeyF13,
    KeyF14,
    KeyF15,
    KeyF16,
    KeyPause,
    KeyScrollLock,
}

impl MacroTrigger {
    pub const ALL: &'static [MacroTrigger] = &[
        Self::MouseSideForward,
        Self::MouseSideBack,
        Self::MouseMiddle,
        Self::KeyF13,
        Self::KeyF14,
        Self::KeyF15,
        Self::KeyF16,
        Self::KeyPause,
        Self::KeyScrollLock,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MouseSideForward => "Mouse Side Forward (BTN_EXTRA)",
            Self::MouseSideBack => "Mouse Side Back (BTN_SIDE)",
            Self::MouseMiddle => "Mouse Middle Click (BTN_MIDDLE)",
            Self::KeyF13 => "Keyboard F13",
            Self::KeyF14 => "Keyboard F14",
            Self::KeyF15 => "Keyboard F15",
            Self::KeyF16 => "Keyboard F16",
            Self::KeyPause => "Keyboard Pause",
            Self::KeyScrollLock => "Keyboard ScrollLock",
        }
    }

    pub fn evdev_code(self) -> u16 {
        match self {
            Self::MouseSideBack => 0x113,    // BTN_SIDE (275)
            Self::MouseSideForward => 0x114, // BTN_EXTRA (276)
            Self::MouseMiddle => 0x112,      // BTN_MIDDLE (274)
            Self::KeyF13 => 183,             // KEY_F13
            Self::KeyF14 => 184,             // KEY_F14
            Self::KeyF15 => 185,             // KEY_F15
            Self::KeyF16 => 186,             // KEY_F16
            Self::KeyPause => 119,           // KEY_PAUSE
            Self::KeyScrollLock => 70,       // KEY_SCROLLLOCK
        }
    }
}

impl std::fmt::Display for MacroTrigger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    Once,
    WhileHeld,
    Toggle,
}

impl RepeatMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Once",
            Self::WhileHeld => "While Held",
            Self::Toggle => "Toggle",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MacroStep {
    KeyTap { key: String },
    KeyCombo { keys: Vec<String> },
    MouseClick { button: String },
    DelayMs { ms: u32 },
}

impl MacroStep {
    pub fn summary(&self) -> String {
        match self {
            Self::KeyTap { key } => format!("Key: {key}"),
            Self::KeyCombo { keys } => format!("Combo: {}", keys.join(" + ")),
            Self::MouseClick { button } => format!("Click: {button}"),
            Self::DelayMs { ms } => format!("Delay: {ms} ms"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroDefinition {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub trigger: MacroTrigger,
    #[serde(default = "default_repeat")]
    pub repeat_mode: RepeatMode,
    #[serde(default)]
    pub steps: Vec<MacroStep>,
}

fn default_true() -> bool {
    true
}

fn default_repeat() -> RepeatMode {
    RepeatMode::Once
}

/// Persistent store for user macros saved in `~/.config/l-hub/macros.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MacroStore {
    #[serde(default)]
    pub macros: Vec<MacroDefinition>,
}

impl MacroStore {
    pub fn config_path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("l-hub").join("macros.toml"))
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
        fs::write(path, body).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_store_roundtrip() {
        let store = MacroStore {
            macros: vec![MacroDefinition {
                id: "m1".into(),
                name: "Copy".into(),
                enabled: true,
                trigger: MacroTrigger::MouseSideForward,
                repeat_mode: RepeatMode::Once,
                steps: vec![
                    MacroStep::KeyCombo {
                        keys: vec!["KEY_LEFTCTRL".into(), "KEY_C".into()],
                    },
                    MacroStep::DelayMs { ms: 20 },
                ],
            }],
        };
        let toml_str = toml::to_string_pretty(&store).unwrap();
        let parsed: MacroStore = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.macros.len(), 1);
        assert_eq!(parsed.macros[0].trigger, MacroTrigger::MouseSideForward);
        assert_eq!(parsed.macros[0].steps.len(), 2);
    }
}
