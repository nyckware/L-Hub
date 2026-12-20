//! Native 5-band PipeWire biquad equalizer + Bass Boost + Spatial Audio for Linux headsets.
//!
//! Spawns a lightweight standalone `pipewire -c <filter-chain.conf>` client that exposes
//! an `L-Hub Audio DSP` virtual audio sink routed straight to the user's audio output—no
//! PipeWire daemon restarts, no external LADSPA plugins, and 100% open-source MIT DSP.

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};

pub const EQ_BANDS: [(&str, f32); 5] = [
    ("60 Hz", 60.0),
    ("230 Hz", 230.0),
    ("910 Hz", 910.0),
    ("3.6 kHz", 3600.0),
    ("14 kHz", 14000.0),
];

pub const EQ_PRESETS: &[(&str, [f32; 5])] = &[
    ("Flat", [0.0, 0.0, 0.0, 0.0, 0.0]),
    ("FPS", [-2.0, -1.0, 2.0, 5.0, 3.0]),
    ("Bass Boost", [6.0, 4.0, 0.0, 1.0, 1.0]),
    ("Cinema", [4.0, 2.0, 0.0, 2.0, 4.0]),
    ("Voice", [-3.0, -1.0, 4.0, 4.0, 1.0]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialMode {
    Off,
    Gaming,
    Cinema,
}

impl SpatialMode {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Gaming => "gaming",
            Self::Cinema => "cinema",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "gaming" => Self::Gaming,
            "cinema" => Self::Cinema,
            _ => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Gaming => "Gaming / FPS",
            Self::Cinema => "Cinema",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioDspSettings {
    pub enabled: bool,
    pub bands_db: [f32; 5],
    pub bass_boost_percent: u8,
    pub spatial_mode: SpatialMode,
}

impl Default for AudioDspSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            bands_db: [0.0; 5],
            bass_boost_percent: 0,
            spatial_mode: SpatialMode::Off,
        }
    }
}

pub struct PipewireEqualizer {
    child: Mutex<Option<Child>>,
}

impl PipewireEqualizer {
    pub fn global() -> &'static Self {
        static EQ: OnceLock<PipewireEqualizer> = OnceLock::new();
        EQ.get_or_init(|| PipewireEqualizer {
            child: Mutex::new(None),
        })
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    pub fn apply(&self, dsp: AudioDspSettings) -> Result<String, String> {
        self.stop();

        let active = dsp.enabled || dsp.bass_boost_percent > 0 || dsp.spatial_mode != SpatialMode::Off;
        let conf_path = eq_config_path().ok_or("could not determine ~/.config path")?;
        if !active {
            let _ = fs::remove_file(&conf_path);
            return Ok("Audio DSP disabled".to_string());
        }

        if let Some(parent) = conf_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("failed to create config dir: {e}"))?;
        }

        let config_text = build_pipewire_dsp_config(dsp);
        fs::write(&conf_path, config_text)
            .map_err(|e| format!("failed to write PipeWire DSP config: {e}"))?;

        let child = Command::new("pipewire")
            .arg("-c")
            .arg(&conf_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                format!("PipeWire is required for live EQ/DSP (failed to launch `pipewire`: {e})")
            })?;

        if let Ok(mut guard) = self.child.lock() {
            *guard = Some(child);
        }

        Ok("Audio DSP active — select 'L-Hub EQ' as output device".to_string())
    }
}

impl Drop for PipewireEqualizer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn eq_config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("l-hub").join("eq-filter-chain.conf"))
}

pub fn build_pipewire_dsp_config(dsp: AudioDspSettings) -> String {
    let bass_ratio = (dsp.bass_boost_percent.min(100) as f32) / 100.0;
    let bass_60_extra = bass_ratio * 8.0;
    let bass_120_extra = bass_ratio * 2.5;

    let (spatial_low, spatial_mid, spatial_high, allpass_freq) = match dsp.spatial_mode {
        SpatialMode::Off => (0.0f32, 0.0f32, 0.0f32, 0.0f32),
        SpatialMode::Gaming => (-0.5, 3.0, 2.5, 1200.0),
        SpatialMode::Cinema => (2.0, 0.5, 2.0, 750.0),
    };

    let b = if dsp.enabled { dsp.bands_db } else { [0.0; 5] };
    let g0 = (b[0] + bass_60_extra + spatial_low).clamp(-12.0, 14.0);
    let g1 = (b[1] + bass_120_extra).clamp(-12.0, 14.0);
    let g2 = b[2].clamp(-12.0, 12.0);
    let g3 = (b[3] + spatial_mid).clamp(-12.0, 14.0);
    let g4 = (b[4] + spatial_high).clamp(-12.0, 14.0);

    let (extra_node, extra_link) = if allpass_freq > 0.0 {
        (
            format!(
                r#"                    {{
                        type  = builtin
                        name  = spatial_stage
                        label = bq_allpass
                        control = {{ "Freq" = {allpass_freq:.1} "Q" = 0.707 }}
                    }}"#
            ),
            r#"                    { output = "eq_band_5:Out" input = "spatial_stage:In" }"#.to_string(),
        )
    } else {
        (String::new(), String::new())
    };

    format!(
        r#"# Generated automatically by L-Hub Audio DSP (5-band EQ + Bass Boost + Spatial Audio)
context.properties = {{
    log.level = 0
}}

context.spa-libs = {{
    audio.convert.* = audioconvert/libspa-audioconvert
    support.*       = support/libspa-support
}}

context.modules = [
    {{ name = libpipewire-module-rt
        flags = [ ifexists nofail ]
    }}
    {{ name = libpipewire-module-protocol-native }}
    {{ name = libpipewire-module-client-node }}
    {{ name = libpipewire-module-adapter }}
    {{ name = libpipewire-module-filter-chain
        args = {{
            node.description = "L-Hub EQ"
            media.name       = "L-Hub EQ"
            filter.graph = {{
                nodes = [
                    {{
                        type  = builtin
                        name  = eq_band_1
                        label = bq_lowshelf
                        control = {{ "Freq" = 60.0 "Q" = 0.707 "Gain" = {g0:.1} }}
                    }}
                    {{
                        type  = builtin
                        name  = eq_band_2
                        label = bq_peaking
                        control = {{ "Freq" = 230.0 "Q" = 1.0 "Gain" = {g1:.1} }}
                    }}
                    {{
                        type  = builtin
                        name  = eq_band_3
                        label = bq_peaking
                        control = {{ "Freq" = 910.0 "Q" = 1.0 "Gain" = {g2:.1} }}
                    }}
                    {{
                        type  = builtin
                        name  = eq_band_4
                        label = bq_peaking
                        control = {{ "Freq" = 3600.0 "Q" = 1.0 "Gain" = {g3:.1} }}
                    }}
                    {{
                        type  = builtin
                        name  = eq_band_5
                        label = bq_highshelf
                        control = {{ "Freq" = 14000.0 "Q" = 0.707 "Gain" = {g4:.1} }}
                    }}
{extra_node}
                ]
                links = [
                    {{ output = "eq_band_1:Out" input = "eq_band_2:In" }}
                    {{ output = "eq_band_2:Out" input = "eq_band_3:In" }}
                    {{ output = "eq_band_3:Out" input = "eq_band_4:In" }}
                    {{ output = "eq_band_4:Out" input = "eq_band_5:In" }}
{extra_link}
                ]
            }}
            audio.channels = 2
            audio.position = [ FL FR ]
            capture.props = {{
                node.name   = "l_hub_eq_sink"
                media.class = Audio/Sink
            }}
            playback.props = {{
                node.name    = "l_hub_eq_out"
                node.passive = true
            }}
        }}
    }}
]
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_five_band_pipewire_config_with_bass_and_spatial() {
        let cfg = build_pipewire_dsp_config(AudioDspSettings {
            enabled: true,
            bands_db: [2.0, 0.0, 0.0, -1.0, 1.0],
            bass_boost_percent: 50,
            spatial_mode: SpatialMode::Gaming,
        });
        assert!(cfg.contains("L-Hub EQ"));
        assert!(cfg.contains("bq_lowshelf"));
        assert!(cfg.contains("bq_peaking"));
        assert!(cfg.contains("bq_highshelf"));
        assert!(cfg.contains("bq_allpass"));
        assert!(cfg.contains("spatial_stage"));
    }
}
