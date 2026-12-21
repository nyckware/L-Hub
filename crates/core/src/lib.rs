pub mod catalog;
pub mod i18n;
pub mod macros;
pub mod profiles;
pub mod settings;

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const VID_ASUS: u16 = 0x0b05;
pub const VID_LOGITECH: u16 = 0x046d;
pub const VID_BLUE_MICROPHONES: u16 = 0xb58e;
pub const VID_CORSAIR: u16 = 0x1b1c;
pub const VID_NZXT: u16 = 0x1e71;
pub const VID_RAZER: u16 = 0x1532;

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("device not found: {0}")]
    NotFound(String),
    #[error("permission denied opening device {0} (check udev rules)")]
    PermissionDenied(String),
    #[error("I/O error communicating with device: {0}")]
    Io(String),
    #[error("unsupported operation: {0}")]
    Unsupported(String),
    #[error("invalid protocol response: {0}")]
    Protocol(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Brand {
    Asus,
    Logitech,
    Blue,
    Corsair,
    Nzxt,
    Razer,
    Unknown,
}

impl Brand {
    pub fn from_vid(vid: u16) -> Self {
        match vid {
            VID_ASUS => Self::Asus,
            VID_LOGITECH => Self::Logitech,
            VID_BLUE_MICROPHONES => Self::Blue,
            VID_CORSAIR => Self::Corsair,
            VID_NZXT => Self::Nzxt,
            VID_RAZER => Self::Razer,
            _ => Self::Unknown,
        }
    }

    pub fn is_supported_target(self) -> bool {
        matches!(
            self,
            Self::Asus | Self::Logitech | Self::Blue | Self::Corsair | Self::Nzxt | Self::Razer
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    Mouse,
    Keyboard,
    Headset,
    Microphone,
    Motherboard,
    CaseController,
    Memory,
    Receiver,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionType {
    Wired,
    WirelessDongle,
    Bluetooth,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceIdentity {
    pub id: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub brand: Brand,
    pub name: String,
    pub kind: DeviceKind,
    pub connection: ConnectionType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightingEffect {
    Off,
    Static(RgbColor),
    Breathing { color: RgbColor, speed: u8 },
    ColorCycle { speed: u8 },
    RainbowWave { speed: u8 },
    DualPulse { color: RgbColor, speed: u8 },
}

/// Brand-agnostic RGB effect engine: computes the color per LED at time `t_secs`.
pub fn render_effect_frame(effect: &LightingEffect, t_secs: f32, out: &mut [RgbColor]) {
    match effect {
        LightingEffect::Off => {
            for led in out.iter_mut() {
                *led = RgbColor { r: 0, g: 0, b: 0 };
            }
        }
        LightingEffect::Static(c) => {
            for led in out.iter_mut() {
                *led = c.clone();
            }
        }
        LightingEffect::Breathing { color, speed } => {
            let hz = 0.25 + ((*speed).min(5) as f32) * 0.22;
            let factor = 0.5 + 0.5 * (t_secs * hz * std::f32::consts::TAU).sin();
            let c = RgbColor {
                r: (color.r as f32 * factor).round() as u8,
                g: (color.g as f32 * factor).round() as u8,
                b: (color.b as f32 * factor).round() as u8,
            };
            for led in out.iter_mut() {
                *led = c.clone();
            }
        }
        LightingEffect::ColorCycle { speed } => {
            let deg_per_sec = 25.0 + ((*speed).min(5) as f32) * 28.0;
            let hue = (t_secs * deg_per_sec) % 360.0;
            let c = hsv_to_rgb(hue, 1.0, 1.0);
            for led in out.iter_mut() {
                *led = c.clone();
            }
        }
        LightingEffect::RainbowWave { speed } => {
            let deg_per_sec = 40.0 + ((*speed).min(5) as f32) * 45.0;
            let base = t_secs * deg_per_sec;
            let step = if out.len() <= 8 { 65.0 } else { 4.5 };
            for (i, led) in out.iter_mut().enumerate() {
                let hue = (base + (i as f32) * step) % 360.0;
                *led = hsv_to_rgb(hue, 1.0, 1.0);
            }
        }
        LightingEffect::DualPulse { color, speed } => {
            let hz = 0.30 + ((*speed).min(5) as f32) * 0.25;
            let secondary = RgbColor {
                r: 255u8.saturating_sub(color.r),
                g: 255u8.saturating_sub(color.g),
                b: color.b.max(180),
            };
            let phase_step = if out.len() <= 8 { 1.2 } else { 0.14 };
            for (i, led) in out.iter_mut().enumerate() {
                let phase = (t_secs * hz * std::f32::consts::TAU) + (i as f32) * phase_step;
                let mix = 0.5 + 0.5 * phase.sin();
                *led = RgbColor {
                    r: (color.r as f32 * mix + secondary.r as f32 * (1.0 - mix)).round() as u8,
                    g: (color.g as f32 * mix + secondary.g as f32 * (1.0 - mix)).round() as u8,
                    b: (color.b as f32 * mix + secondary.b as f32 * (1.0 - mix)).round() as u8,
                };
            }
        }
    }
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> RgbColor {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    RgbColor {
        r: ((r1 + m) * 255.0).round() as u8,
        g: ((g1 + m) * 255.0).round() as u8,
        b: ((b1 + m) * 255.0).round() as u8,
    }
}

/// Generic background RGB animator usable by any driver (Corsair, ASUS, NZXT, Razer, etc.).
pub struct RgbAnimator {
    state: Mutex<Option<(Arc<AtomicBool>, JoinHandle<()>)>>,
}

impl Default for RgbAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl RgbAnimator {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(None),
        }
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.state.lock() {
            if let Some((running, handle)) = guard.take() {
                running.store(false, Ordering::SeqCst);
                let _ = handle.join();
            }
        }
    }

    /// Starts a dedicated background animation loop calling `on_frame` on each tick
    /// and `on_stop` when cleanly terminated.
    pub fn start_loop<F, C>(
        &self,
        led_count: usize,
        frame_interval: Duration,
        effect: LightingEffect,
        mut on_frame: F,
        on_stop: C,
    ) where
        F: FnMut(&[RgbColor]) -> Result<(), DeviceError> + Send + 'static,
        C: FnOnce() + Send + 'static,
    {
        self.stop();

        let running = Arc::new(AtomicBool::new(true));
        let flag = Arc::clone(&running);

        let handle = thread::spawn(move || {
            let start = Instant::now();
            let mut frame = vec![RgbColor { r: 0, g: 0, b: 0 }; led_count.max(1)];

            while flag.load(Ordering::Relaxed) {
                let t = start.elapsed().as_secs_f32();
                render_effect_frame(&effect, t, &mut frame);
                if on_frame(&frame).is_err() {
                    break;
                }
                thread::sleep(frame_interval);
            }

            on_stop();
        });

        if let Ok(mut guard) = self.state.lock() {
            *guard = Some((running, handle));
        }
    }
}

impl Drop for RgbAnimator {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightingZone {
    pub id: String,
    pub name: String,
}

pub trait BatteryCapability {
    fn battery_level(&self) -> Result<u8, DeviceError>;
    fn is_charging(&self) -> Result<bool, DeviceError>;
}

pub trait PointerCapability {
    fn dpi_range(&self) -> (u16, u16, u16);
    fn get_dpi_stages(&self) -> Result<Vec<u16>, DeviceError>;
    fn set_dpi_stages(&mut self, stages: &[u16], active_index: usize) -> Result<(), DeviceError>;
    fn get_polling_rate(&self) -> Result<u16, DeviceError>;
    fn set_polling_rate(&mut self, hz: u16) -> Result<(), DeviceError>;
}

pub trait LightingCapability {
    fn zones(&self) -> Vec<LightingZone>;
    fn set_effect(&mut self, zone_id: &str, effect: LightingEffect) -> Result<(), DeviceError>;
}

pub trait AudioCapability {
    fn get_volume(&self) -> Result<u8, DeviceError>;
    fn set_volume(&mut self, percent: u8) -> Result<(), DeviceError>;
    fn get_mic_gain(&self) -> Result<u8, DeviceError>;
    fn set_mic_gain(&mut self, percent: u8) -> Result<(), DeviceError>;
    fn get_sidetone(&self) -> Result<u8, DeviceError>;
    fn set_sidetone(&mut self, percent: u8) -> Result<(), DeviceError>;
    fn set_eq_bands(&mut self, bands_db: &[f32]) -> Result<(), DeviceError>;
}
