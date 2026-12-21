use std::collections::HashSet;
use std::sync::OnceLock;

use alsa::card::Iter as CardIter;
use driver_asus::{AsusAuraMotherboard, AsusMotherboardRgbAnimator, AsusRgbAnimator, AsusRogMouse};
use driver_corsair::{BragiMode, CorsairBragiKeyboard, CorsairRgbAnimator};
use driver_logitech::LogitechAudioDevice;
use driver_logitech::eq::{AudioDspSettings, PipewireEqualizer, SpatialMode};
use driver_logitech::hidpp::LogitechHidppDevice;
use driver_nzxt::{NzxtRgbAnimator, NzxtSmartDevice};
use driver_ram::{EneRamController, RamRgbAnimator};
use driver_razer::RazerHidDevice;
use hidapi::HidApi;
use peripherals_core::catalog::{DeviceCatalog, DeviceStatus, ProtocolFamily};
use peripherals_core::profiles::DeviceProfileStore;
use peripherals_core::{
    AudioCapability, ConnectionType, LightingEffect, PointerCapability, RgbColor,
};

fn mouse_animator() -> &'static AsusRgbAnimator {
    static ANIMATOR: OnceLock<AsusRgbAnimator> = OnceLock::new();
    ANIMATOR.get_or_init(AsusRgbAnimator::new)
}

fn kb_animator() -> &'static CorsairRgbAnimator {
    static ANIMATOR: OnceLock<CorsairRgbAnimator> = OnceLock::new();
    ANIMATOR.get_or_init(CorsairRgbAnimator::new)
}

fn mobo_animator() -> &'static AsusMotherboardRgbAnimator {
    static ANIMATOR: OnceLock<AsusMotherboardRgbAnimator> = OnceLock::new();
    ANIMATOR.get_or_init(AsusMotherboardRgbAnimator::new)
}

fn nzxt_animator() -> &'static NzxtRgbAnimator {
    static ANIMATOR: OnceLock<NzxtRgbAnimator> = OnceLock::new();
    ANIMATOR.get_or_init(NzxtRgbAnimator::new)
}

fn ram_animator() -> &'static RamRgbAnimator {
    static ANIMATOR: OnceLock<RamRgbAnimator> = OnceLock::new();
    ANIMATOR.get_or_init(RamRgbAnimator::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiDeviceKind {
    Mouse,
    Keyboard,
    Headset,
    Microphone,
    Motherboard,
    CaseController,
    Memory,
}

#[derive(Debug, Clone)]
pub struct DetectedDevice {
    pub id: String,
    pub brand: String,
    pub name: String,
    pub kind: UiDeviceKind,
    pub protocol: ProtocolFamily,
    pub status: DeviceStatus,
    pub connection: String,
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub voltage_mv: Option<u16>,
    pub filter_hint: Option<String>,
    pub hid_path: Option<String>,
    pub pid: u16,
    pub supports_dpi: bool,
    pub supports_polling_rate: bool,
    pub supports_rgb: bool,
    pub has_side_buttons: bool,
    pub is_online: bool,
}

#[derive(Debug, Clone)]
pub struct MouseSnapshot {
    pub name: String,
    pub connection: String,
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub voltage_mv: Option<u16>,
    pub dpi_stages: Vec<u16>,
    pub polling_rate_hz: u16,
}

#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub card_index: i32,
    pub card_name: String,
    pub volume_percent: Option<u8>,
    pub playback_muted: Option<bool>,
    pub mic_gain_percent: Option<u8>,
    pub mic_muted: Option<bool>,
    pub agc_enabled: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct KeyboardSnapshot {
    pub name: String,
    pub packet_size: usize,
    pub brightness_percent: u8,
    pub polling_rate_hz: u16,
    pub software_mode: bool,
}

/// Catálogo unificado de efectos RGB aplicable a cualquier periférico compatible (ASUS, Corsair, Razer, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgbEffectKind {
    Static,
    Breathing,
    ColorCycle,
    RainbowWave,
    DualPulse,
    Off,
}

impl RgbEffectKind {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Static => "static",
            Self::Breathing => "breathing",
            Self::ColorCycle => "cycle",
            Self::RainbowWave => "wave",
            Self::DualPulse => "pulse",
            Self::Off => "off",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "off" => Self::Off,
            "breathing" => Self::Breathing,
            "cycle" => Self::ColorCycle,
            "wave" => Self::RainbowWave,
            "pulse" => Self::DualPulse,
            _ => Self::Static,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Static => "Fijo",
            Self::Breathing => "Respiración",
            Self::ColorCycle => "Ciclo de color",
            Self::RainbowWave => "Onda Arcoíris",
            Self::DualPulse => "Pulso Dual",
            Self::Off => "Apagado",
        }
    }

    pub fn needs_color(self) -> bool {
        matches!(self, Self::Static | Self::Breathing | Self::DualPulse)
    }

    pub fn needs_speed(self) -> bool {
        matches!(
            self,
            Self::Breathing | Self::ColorCycle | Self::RainbowWave | Self::DualPulse
        )
    }

    pub fn to_effect(self, r: u8, g: u8, b: u8, speed: u8) -> LightingEffect {
        let color = RgbColor { r, g, b };
        match self {
            Self::Static => LightingEffect::Static(color),
            Self::Breathing => LightingEffect::Breathing { color, speed },
            Self::ColorCycle => LightingEffect::ColorCycle { speed },
            Self::RainbowWave => LightingEffect::RainbowWave { speed },
            Self::DualPulse => LightingEffect::DualPulse { color, speed },
            Self::Off => LightingEffect::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgbZone {
    All,
    Logo,
    Wheel,
    Side,
}

impl RgbZone {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Logo => "logo",
            Self::Wheel => "wheel",
            Self::Side => "side",
        }
    }
}

pub fn scan_devices() -> Vec<DetectedDevice> {
    let mut devices = Vec::new();
    let catalog = DeviceCatalog::load();
    let mut seen_paths = HashSet::new();

    // 1. Escaneo multi-dispositivo HID guiado por el catálogo declarativo `.toml`
    if let Ok(api) = HidApi::new() {
        for info in api.device_list() {
            let vid = info.vendor_id();
            let pid = info.product_id();
            let Some((spec, usb_match)) = catalog.find_by_usb(vid, pid) else {
                continue;
            };

            // Filtrar a la interfaz de control correcta según `usage_page` del catálogo
            // (para Razer, donde no fijamos usage_page, usar interfaz 0)
            if let Some(expected_up) = usb_match.usage_page {
                if info.usage_page() != expected_up {
                    continue;
                }
            } else if spec.protocol == ProtocolFamily::RazerHid {
                if info.interface_number() != 0 {
                    continue;
                }
            } else if spec.protocol == ProtocolFamily::LogitechHidpp {
                // Bluetooth HID++ mice expose usage_page 0xff43, 0xff00, or generic 0x0001 on uhid
                if !matches!(info.usage_page(), 0xff43 | 0xff00 | 0x0001) {
                    continue;
                }
            } else {
                continue;
            }

            let path = info.path().to_string_lossy().to_string();
            if !seen_paths.insert(path.clone()) {
                continue;
            }

            match spec.protocol {
                ProtocolFamily::AsusRogHid => {
                    if let Ok(mouse) = AsusRogMouse::open_path(&path, pid, Some(&spec.name)) {
                        let minfo = mouse.inspect();
                        let connection = match usb_match.connection {
                            ConnectionType::Wired => "USB Cable",
                            ConnectionType::WirelessDongle => "2.4 GHz Dongle",
                            ConnectionType::Bluetooth => "Bluetooth",
                            ConnectionType::Unknown => "HID",
                        };
                        let is_online = usb_match.connection != ConnectionType::WirelessDongle
                            || minfo.battery.is_some();
                        devices.push(DetectedDevice {
                            id: minfo.identity.id,
                            brand: "ASUS ROG".to_string(),
                            name: spec.name.clone(),
                            kind: UiDeviceKind::Mouse,
                            protocol: spec.protocol,
                            status: spec.status,
                            connection: connection.to_string(),
                            battery_percent: minfo.battery.as_ref().map(|b| b.level_percent),
                            charging: minfo.battery.as_ref().map(|b| b.charging).unwrap_or(false),
                            voltage_mv: minfo.battery.as_ref().map(|b| b.voltage_mv),
                            filter_hint: None,
                            hid_path: Some(path),
                            pid,
                            supports_dpi: spec.supports_dpi,
                            supports_polling_rate: spec.supports_polling_rate,
                            supports_rgb: spec.supports_rgb,
                            has_side_buttons: spec.has_side_buttons,
                            is_online,
                        });
                    }
                }
                ProtocolFamily::CorsairBragi => {
                    if let Ok(kb) = CorsairBragiKeyboard::open_path(&path, pid, Some(&spec.name)) {
                        let kinfo = kb.inspect();
                        devices.push(DetectedDevice {
                            id: kinfo.identity.id,
                            brand: "Corsair".to_string(),
                            name: spec.name.clone(),
                            kind: UiDeviceKind::Keyboard,
                            protocol: spec.protocol,
                            status: spec.status,
                            connection: "USB (AXON / Bragi)".to_string(),
                            battery_percent: None,
                            charging: false,
                            voltage_mv: None,
                            filter_hint: None,
                            hid_path: Some(path),
                            pid,
                            supports_dpi: spec.supports_dpi,
                            supports_polling_rate: spec.supports_polling_rate,
                            supports_rgb: spec.supports_rgb,
                            has_side_buttons: spec.has_side_buttons,
                            is_online: true,
                        });
                    }
                }
                ProtocolFamily::AsusAuraMobo => {
                    if let Ok(mobo) = AsusAuraMotherboard::open_path(&path, pid, Some(&spec.name)) {
                        devices.push(DetectedDevice {
                            id: mobo.identity().id.clone(),
                            brand: "ASUS Aura".to_string(),
                            name: spec.name.clone(),
                            kind: UiDeviceKind::Motherboard,
                            protocol: spec.protocol,
                            status: spec.status,
                            connection: "USB Aura (0xEC)".to_string(),
                            battery_percent: None,
                            charging: false,
                            voltage_mv: None,
                            filter_hint: None,
                            hid_path: Some(path),
                            pid,
                            supports_dpi: spec.supports_dpi,
                            supports_polling_rate: spec.supports_polling_rate,
                            supports_rgb: spec.supports_rgb,
                            has_side_buttons: spec.has_side_buttons,
                            is_online: true,
                        });
                    }
                }
                ProtocolFamily::NzxtHue2 => {
                    if let Ok(nzxt) = NzxtSmartDevice::open_path(&path, pid, Some(&spec.name)) {
                        devices.push(DetectedDevice {
                            id: nzxt.identity().id.clone(),
                            brand: "NZXT".to_string(),
                            name: spec.name.clone(),
                            kind: UiDeviceKind::CaseController,
                            protocol: spec.protocol,
                            status: spec.status,
                            connection: "USB Hue 2 (RGB1/RGB2)".to_string(),
                            battery_percent: None,
                            charging: false,
                            voltage_mv: None,
                            filter_hint: None,
                            hid_path: Some(path),
                            pid,
                            supports_dpi: spec.supports_dpi,
                            supports_polling_rate: spec.supports_polling_rate,
                            supports_rgb: spec.supports_rgb,
                            has_side_buttons: spec.has_side_buttons,
                            is_online: true,
                        });
                    }
                }
                ProtocolFamily::LogitechHidpp => {
                    let is_dj_paired_slot = (0x4000..=0x4fff).contains(&pid);
                    let sysfs_power = read_sysfs_hidpp_power(&path);

                    // Determine online state for Logitech Unifying/Nano/Bolt paired slots
                    let is_online = if is_dj_paired_slot {
                        match sysfs_power {
                            Some((online, _, _)) => online,
                            None => {
                                LogitechHidppDevice::open_path(&path, false)
                                    .map(|d| d.is_online())
                                    .unwrap_or(false)
                                    || LogitechHidppDevice::open_path(&path, true)
                                        .map(|d| d.is_online())
                                        .unwrap_or(false)
                            }
                        }
                    } else {
                        sysfs_power.map(|(online, _, _)| online).unwrap_or(true)
                    };

                    let is_raw_receiver =
                        usb_match.connection == ConnectionType::WirelessDongle && !is_dj_paired_slot;
                    if let Ok(dev) = LogitechHidppDevice::open_path(&path, is_raw_receiver) {
                        let (battery_percent, charging) = if !is_online {
                            (None, false)
                        } else {
                            match sysfs_power {
                                Some((_, pct, chg)) if pct.is_some() => (pct, chg),
                                _ => match dev.read_battery() {
                                    Some((pct, chg)) => (Some(pct), chg),
                                    None => (None, false),
                                },
                            }
                        };
                        let conn_label = match usb_match.connection {
                            ConnectionType::Bluetooth => "Bluetooth",
                            ConnectionType::WirelessDongle => "2.4 GHz Receiver",
                            ConnectionType::Wired => "USB (HID++ 2.0)",
                            ConnectionType::Unknown => "HID++ 2.0",
                        };
                        let kind = match spec.kind {
                            peripherals_core::DeviceKind::Keyboard => UiDeviceKind::Keyboard,
                            _ => UiDeviceKind::Mouse,
                        };
                        devices.push(DetectedDevice {
                            id: format!("logitech-hidpp-{pid:04x}-{path}"),
                            brand: if spec.name.contains(" G ") || spec.name.starts_with("Logitech G") {
                                "Logitech G".to_string()
                            } else {
                                "Logitech".to_string()
                            },
                            name: spec.name.clone(),
                            kind,
                            protocol: spec.protocol,
                            status: spec.status,
                            connection: conn_label.to_string(),
                            battery_percent,
                            charging,
                            voltage_mv: None,
                            filter_hint: None,
                            hid_path: Some(path),
                            pid,
                            supports_dpi: spec.supports_dpi,
                            supports_polling_rate: spec.supports_polling_rate,
                            supports_rgb: spec.supports_rgb,
                            has_side_buttons: spec.has_side_buttons,
                            is_online,
                        });
                    }
                }
                ProtocolFamily::RazerHid => {
                    if let Ok(dev) = RazerHidDevice::open_path(&path) {
                        let rinfo = dev.inspect();
                        let kind = match spec.kind {
                            peripherals_core::DeviceKind::Keyboard => UiDeviceKind::Keyboard,
                            _ => UiDeviceKind::Mouse,
                        };
                        let is_online = usb_match.connection != ConnectionType::WirelessDongle
                            || rinfo.battery_percent.is_some()
                            || rinfo.dpi.is_some();
                        devices.push(DetectedDevice {
                            id: format!("razer-{pid:04x}-{path}"),
                            brand: "Razer".to_string(),
                            name: spec.name.clone(),
                            kind,
                            protocol: spec.protocol,
                            status: spec.status,
                            connection: if usb_match.connection == ConnectionType::WirelessDongle {
                                "2.4 GHz HyperSpeed".to_string()
                            } else {
                                "USB (Razer HID)".to_string()
                            },
                            battery_percent: if is_online { rinfo.battery_percent } else { None },
                            charging: is_online && rinfo.charging,
                            voltage_mv: None,
                            filter_hint: None,
                            hid_path: Some(path),
                            pid,
                            supports_dpi: spec.supports_dpi,
                            supports_polling_rate: spec.supports_polling_rate,
                            supports_rgb: spec.supports_rgb,
                            has_side_buttons: spec.has_side_buttons,
                            is_online,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    // 2. Detectar memorias RAM RGB Trident Z (ENE SMBus / I2C)
    let ram_sticks = EneRamController::discover();
    if !ram_sticks.is_empty() {
        let count = ram_sticks.len();
        let bus = ram_sticks[0].bus_index;
        devices.push(DetectedDevice {
            id: format!("ram-ene-i2c-{bus}"),
            brand: "G.Skill / ENE".to_string(),
            name: format!("Trident Z RGB ({count} módulos)"),
            kind: UiDeviceKind::Memory,
            protocol: ProtocolFamily::EneSmbusRam,
            status: DeviceStatus::Community,
            connection: format!("SMBus /dev/i2c-{bus}"),
            battery_percent: None,
            charging: false,
            voltage_mv: None,
            filter_hint: None,
            hid_path: None,
            pid: 0,
            supports_dpi: false,
            supports_polling_rate: false,
            supports_rgb: true,
            has_side_buttons: false,
            is_online: true,
        });
    }

    // 3. Detectar tarjetas de audio USB Logitech / Blue (G PRO X, Blue Yeti)
    for card in CardIter::new().flatten() {
        let index = card.get_index();
        let name = card.get_name().unwrap_or_default();
        let long_name = card.get_longname().unwrap_or_default();
        let lower = format!("{name} {long_name}").to_lowercase();

        if lower.contains("logitech")
            || lower.contains("pro x")
            || lower.contains("g733")
            || lower.contains("g535")
            || lower.contains("g435")
        {
            devices.push(DetectedDevice {
                id: format!("audio-hw-{index}"),
                brand: "Logitech G".to_string(),
                name: if name.is_empty() {
                    "Logitech G PRO X".to_string()
                } else {
                    format!("Logitech {name}")
                },
                kind: UiDeviceKind::Headset,
                protocol: ProtocolFamily::LogitechAlsaAudio,
                status: DeviceStatus::Verified,
                connection: "USB DAC".to_string(),
                battery_percent: None,
                charging: false,
                voltage_mv: None,
                filter_hint: Some(name),
                hid_path: None,
                pid: 0,
                supports_dpi: false,
                supports_polling_rate: false,
                supports_rgb: false,
                has_side_buttons: false,
                is_online: true,
            });
        } else if lower.contains("yeti") || lower.contains("blue") || lower.contains("snowball") {
            devices.push(DetectedDevice {
                id: format!("audio-hw-{index}"),
                brand: "Blue".to_string(),
                name: if name.is_empty() {
                    "Blue Yeti".to_string()
                } else {
                    name.clone()
                },
                kind: UiDeviceKind::Microphone,
                protocol: ProtocolFamily::LogitechAlsaAudio,
                status: DeviceStatus::Verified,
                connection: "USB".to_string(),
                battery_percent: None,
                charging: false,
                voltage_mv: None,
                filter_hint: Some(name),
                hid_path: None,
                pid: 0,
                supports_dpi: false,
                supports_polling_rate: false,
                supports_rgb: false,
                has_side_buttons: false,
                is_online: true,
            });
        }
    }

    devices
}

pub fn read_mouse_snapshot_for(dev: Option<&DetectedDevice>) -> Result<MouseSnapshot, String> {
    if let Some(d) = dev {
        match d.protocol {
            ProtocolFamily::LogitechHidpp => {
                let path = d.hid_path.as_deref().ok_or("sin ruta HID")?;
                let wireless = d.connection.contains("Lightspeed");
                let sysfs_power = read_sysfs_hidpp_power(path);
                let mut battery_percent = sysfs_power.and_then(|(_, pct, _)| pct);
                let mut charging = sysfs_power.map(|(_, _, chg)| chg).unwrap_or(false);
                let mut dpi = 800u16;
                let mut polling_rate_hz = 1000u16;

                if battery_percent.is_none() || d.supports_dpi || d.supports_polling_rate {
                    if let Ok(h) = LogitechHidppDevice::open_path(path, wireless) {
                        if battery_percent.is_none() {
                            if let Some((pct, chg)) = h.read_battery() {
                                battery_percent = Some(pct);
                                charging = chg;
                            }
                        }
                        if d.supports_dpi {
                            if let Some(v) = h.read_dpi() {
                                dpi = v;
                            }
                        }
                        if d.supports_polling_rate {
                            if let Some(v) = h.read_polling_rate() {
                                polling_rate_hz = v;
                            }
                        }
                    }
                }

                return Ok(MouseSnapshot {
                    name: d.name.clone(),
                    connection: d.connection.clone(),
                    battery_percent,
                    charging,
                    voltage_mv: None,
                    dpi_stages: vec![dpi],
                    polling_rate_hz,
                });
            }
            ProtocolFamily::RazerHid => {
                let path = d.hid_path.as_deref().ok_or("sin ruta HID")?;
                let r = RazerHidDevice::open_path(path).map_err(|e| e.to_string())?;
                let info = r.inspect();
                let dpi = info.dpi.unwrap_or(800);
                return Ok(MouseSnapshot {
                    name: d.name.clone(),
                    connection: d.connection.clone(),
                    battery_percent: info.battery_percent,
                    charging: info.charging,
                    voltage_mv: None,
                    dpi_stages: vec![dpi],
                    polling_rate_hz: info.polling_rate_hz.unwrap_or(1000),
                });
            }
            _ => {}
        }
    }
    read_mouse_snapshot()
}

pub fn apply_mouse_dpi_for(dev: Option<&DetectedDevice>, stages: &[u16]) -> Result<(), String> {
    if let Some(d) = dev {
        match d.protocol {
            ProtocolFamily::LogitechHidpp => {
                let path = d.hid_path.as_deref().ok_or("sin ruta HID")?;
                let wireless = d.connection.contains("Lightspeed");
                let h = LogitechHidppDevice::open_path(path, wireless).map_err(|e| e.to_string())?;
                return h.set_dpi(*stages.first().unwrap_or(&800)).map_err(|e| e.to_string());
            }
            ProtocolFamily::RazerHid => {
                let path = d.hid_path.as_deref().ok_or("sin ruta HID")?;
                let r = RazerHidDevice::open_path(path).map_err(|e| e.to_string())?;
                return r.set_dpi(*stages.first().unwrap_or(&800)).map_err(|e| e.to_string());
            }
            _ => {}
        }
    }
    apply_mouse_dpi(stages)
}

pub fn apply_mouse_rate_for(dev: Option<&DetectedDevice>, hz: u16) -> Result<(), String> {
    if let Some(d) = dev {
        match d.protocol {
            ProtocolFamily::LogitechHidpp => {
                let path = d.hid_path.as_deref().ok_or("sin ruta HID")?;
                let wireless = d.connection.contains("Lightspeed");
                let h = LogitechHidppDevice::open_path(path, wireless).map_err(|e| e.to_string())?;
                return h.set_polling_rate(hz).map_err(|e| e.to_string());
            }
            ProtocolFamily::RazerHid => {
                let path = d.hid_path.as_deref().ok_or("sin ruta HID")?;
                let r = RazerHidDevice::open_path(path).map_err(|e| e.to_string())?;
                return r.set_polling_rate(hz).map_err(|e| e.to_string());
            }
            _ => {}
        }
    }
    apply_mouse_rate(hz)
}

pub fn apply_mouse_rgb_for(
    dev: Option<&DetectedDevice>,
    zone: RgbZone,
    kind: RgbEffectKind,
    r: u8,
    g: u8,
    b: u8,
    speed: u8,
) -> Result<(), String> {
    if let Some(d) = dev {
        let effect = kind.to_effect(r, g, b, speed);
        match d.protocol {
            ProtocolFamily::LogitechHidpp => {
                let path = d.hid_path.as_deref().ok_or("sin ruta HID")?;
                let wireless = d.connection.contains("Lightspeed");
                let h = LogitechHidppDevice::open_path(path, wireless).map_err(|e| e.to_string())?;
                return h.set_rgb_effect(effect).map_err(|e| e.to_string());
            }
            ProtocolFamily::RazerHid => {
                let path = d.hid_path.as_deref().ok_or("sin ruta HID")?;
                let rz = RazerHidDevice::open_path(path).map_err(|e| e.to_string())?;
                return rz.set_chroma_effect(effect).map_err(|e| e.to_string());
            }
            _ => {}
        }
    }
    apply_mouse_rgb(zone, kind, r, g, b, speed)
}

pub fn read_mouse_snapshot() -> Result<MouseSnapshot, String> {
    let mouse = AsusRogMouse::open_first().map_err(|e| e.to_string())?;
    let info = mouse.inspect();
    let connection = match info.identity.connection {
        ConnectionType::Wired => "USB Cable",
        ConnectionType::WirelessDongle => "2.4 GHz Dongle",
        ConnectionType::Bluetooth => "Bluetooth",
        ConnectionType::Unknown => "HID",
    };

    Ok(MouseSnapshot {
        name: info.identity.name,
        connection: connection.to_string(),
        battery_percent: info.battery.as_ref().map(|b| b.level_percent),
        charging: info.battery.as_ref().map(|b| b.charging).unwrap_or(false),
        voltage_mv: info.battery.as_ref().map(|b| b.voltage_mv),
        dpi_stages: if info.dpi_stages.is_empty() {
            vec![400, 800, 1200, 3200]
        } else {
            info.dpi_stages
        },
        polling_rate_hz: if info.polling_rate_hz == 0 {
            1000
        } else {
            info.polling_rate_hz
        },
    })
}

pub fn apply_mouse_dpi(stages: &[u16]) -> Result<(), String> {
    mouse_animator().stop();
    let mut mouse = AsusRogMouse::open_first().map_err(|e| e.to_string())?;
    mouse.set_dpi_stages(stages, 0).map_err(|e| e.to_string())
}

pub fn apply_mouse_rate(hz: u16) -> Result<(), String> {
    mouse_animator().stop();
    let mut mouse = AsusRogMouse::open_first().map_err(|e| e.to_string())?;
    mouse.set_polling_rate(hz).map_err(|e| e.to_string())
}

pub fn apply_mouse_rgb(
    zone: RgbZone,
    kind: RgbEffectKind,
    r: u8,
    g: u8,
    b: u8,
    speed: u8,
) -> Result<(), String> {
    let effect = kind.to_effect(r, g, b, speed);
    mouse_animator()
        .start(zone.as_str(), effect)
        .map_err(|e| e.to_string())
}

pub fn read_audio_snapshot(filter: Option<&str>) -> Result<AudioSnapshot, String> {
    let dev = LogitechAudioDevice::open_first(filter).map_err(|e| e.to_string())?;
    let st = dev.status().map_err(|e| e.to_string())?;
    Ok(AudioSnapshot {
        card_index: st.card_index,
        card_name: st.card_name,
        volume_percent: st.volume_percent,
        playback_muted: st.playback_muted,
        mic_gain_percent: st.mic_gain_percent,
        mic_muted: st.mic_muted,
        agc_enabled: st.agc_enabled,
    })
}

pub fn apply_audio_volume(filter: Option<&str>, percent: u8) -> Result<(), String> {
    let mut dev = LogitechAudioDevice::open_first(filter).map_err(|e| e.to_string())?;
    dev.set_volume(percent).map_err(|e| e.to_string())
}

pub fn apply_audio_mic(filter: Option<&str>, percent: u8) -> Result<(), String> {
    let mut dev = LogitechAudioDevice::open_first(filter).map_err(|e| e.to_string())?;
    dev.set_mic_gain(percent).map_err(|e| e.to_string())
}

pub fn apply_audio_mute(filter: Option<&str>, mic: bool, muted: bool) -> Result<(), String> {
    let mut dev = LogitechAudioDevice::open_first(filter).map_err(|e| e.to_string())?;
    if mic {
        dev.set_mic_muted(muted).map_err(|e| e.to_string())
    } else {
        dev.set_playback_muted(muted).map_err(|e| e.to_string())
    }
}

pub fn apply_audio_agc(filter: Option<&str>, enabled: bool) -> Result<(), String> {
    let mut dev = LogitechAudioDevice::open_first(filter).map_err(|e| e.to_string())?;
    dev.set_agc(enabled).map_err(|e| e.to_string())
}

pub fn read_keyboard_snapshot() -> Result<KeyboardSnapshot, String> {
    let kb = CorsairBragiKeyboard::open_first().map_err(|e| e.to_string())?;
    let info = kb.inspect();
    Ok(KeyboardSnapshot {
        name: info.identity.name,
        packet_size: info.packet_size,
        brightness_percent: info.brightness_percent.unwrap_or(100),
        polling_rate_hz: info.polling_rate_hz.unwrap_or(1000),
        software_mode: info.mode == Some(BragiMode::Software),
    })
}

pub fn apply_keyboard_brightness(percent: u8) -> Result<(), String> {
    kb_animator().stop();
    let kb = CorsairBragiKeyboard::open_first().map_err(|e| e.to_string())?;
    kb.set_brightness(percent).map_err(|e| e.to_string())
}

pub fn apply_keyboard_rate(hz: u16) -> Result<(), String> {
    kb_animator().stop();
    let kb = CorsairBragiKeyboard::open_first().map_err(|e| e.to_string())?;
    kb.set_polling_rate(hz).map_err(|e| e.to_string())
}

pub fn apply_keyboard_mode(software: bool) -> Result<(), String> {
    kb_animator().stop();
    let kb = CorsairBragiKeyboard::open_first().map_err(|e| e.to_string())?;
    kb.set_mode(if software {
        BragiMode::Software
    } else {
        BragiMode::Hardware
    })
    .map_err(|e| e.to_string())
}

pub fn apply_keyboard_effect(
    kind: RgbEffectKind,
    r: u8,
    g: u8,
    b: u8,
    speed: u8,
) -> Result<(), String> {
    let effect = kind.to_effect(r, g, b, speed);
    kb_animator().start(effect).map_err(|e| e.to_string())
}

pub fn apply_mobo_effect(
    kind: RgbEffectKind,
    r: u8,
    g: u8,
    b: u8,
    speed: u8,
) -> Result<(), String> {
    let effect = kind.to_effect(r, g, b, speed);
    mobo_animator().start(effect).map_err(|e| e.to_string())
}

pub fn apply_case_effect(
    zone: &str,
    kind: RgbEffectKind,
    r: u8,
    g: u8,
    b: u8,
    speed: u8,
) -> Result<(), String> {
    let effect = kind.to_effect(r, g, b, speed);
    nzxt_animator()
        .start(zone, effect)
        .map_err(|e| e.to_string())
}

pub fn apply_ram_effect(
    kind: RgbEffectKind,
    r: u8,
    g: u8,
    b: u8,
    speed: u8,
) -> Result<(), String> {
    let effect = kind.to_effect(r, g, b, speed);
    ram_animator().start(effect).map_err(|e| e.to_string())
}

pub fn stop_device_animator(kind: UiDeviceKind) {
    match kind {
        UiDeviceKind::Mouse => mouse_animator().stop(),
        UiDeviceKind::Keyboard => kb_animator().stop(),
        UiDeviceKind::Motherboard => mobo_animator().stop(),
        UiDeviceKind::CaseController => nzxt_animator().stop(),
        UiDeviceKind::Memory => ram_animator().stop(),
        UiDeviceKind::Headset | UiDeviceKind::Microphone => {}
    }
}

/// Reaplica el perfil guardado (`default.toml`) a todos los dispositivos detectados actualmente.
/// Respeta `use_onboard_memory = true` en cada dispositivo para no sobrescribir su memoria interna.
pub fn apply_saved_profile(store: &DeviceProfileStore, devices: &[DetectedDevice]) -> usize {
    let mut applied = 0usize;

    for dev in devices {
        match dev.kind {
            UiDeviceKind::Mouse => {
                if let Some(mp) = &store.mouse {
                    if mp.use_onboard_memory {
                        continue;
                    }
                    let mut ok = false;
                    if let Some(stages) = &mp.dpi_stages {
                        if apply_mouse_dpi_for(Some(dev), stages).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(hz) = mp.polling_rate_hz {
                        if apply_mouse_rate_for(Some(dev), hz).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(rgb) = &mp.rgb {
                        let zone = match rgb.zone.as_str() {
                            "logo" => RgbZone::Logo,
                            "wheel" => RgbZone::Wheel,
                            "side" => RgbZone::Side,
                            _ => RgbZone::All,
                        };
                        let kind = RgbEffectKind::from_key(&rgb.mode);
                        if apply_mouse_rgb_for(Some(dev), zone, kind, rgb.r, rgb.g, rgb.b, rgb.speed)
                            .is_ok()
                        {
                            ok = true;
                        }
                    }
                    if ok {
                        applied += 1;
                    }
                }
            }
            UiDeviceKind::Keyboard => {
                if let Some(kp) = &store.keyboard {
                    if kp.use_onboard_memory {
                        continue;
                    }
                    let mut ok = false;
                    if let Some(b) = kp.brightness_percent {
                        if apply_keyboard_brightness(b).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(hz) = kp.polling_rate_hz {
                        if apply_keyboard_rate(hz).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(sw) = kp.software_mode {
                        if !sw && apply_keyboard_mode(false).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(rgb) = &kp.rgb {
                        if kp.software_mode != Some(false) {
                            let kind = RgbEffectKind::from_key(&rgb.mode);
                            if apply_keyboard_effect(kind, rgb.r, rgb.g, rgb.b, rgb.speed).is_ok() {
                                ok = true;
                            }
                        }
                    }
                    if ok {
                        applied += 1;
                    }
                }
            }
            UiDeviceKind::Motherboard => {
                if let Some(lp) = &store.motherboard {
                    if lp.use_onboard_memory {
                        continue;
                    }
                    if let Some(rgb) = &lp.rgb {
                        let kind = RgbEffectKind::from_key(&rgb.mode);
                        if apply_mobo_effect(kind, rgb.r, rgb.g, rgb.b, rgb.speed).is_ok() {
                            applied += 1;
                        }
                    }
                }
            }
            UiDeviceKind::CaseController => {
                if let Some(lp) = &store.case_controller {
                    if lp.use_onboard_memory {
                        continue;
                    }
                    let mut ok = false;
                    if let Some(rgb) = &lp.rgb {
                        let kind = RgbEffectKind::from_key(&rgb.mode);
                        if apply_case_effect(&rgb.zone, kind, rgb.r, rgb.g, rgb.b, rgb.speed)
                            .is_ok()
                        {
                            ok = true;
                        }
                    }
                    if let Some(duty) = lp.fan_duty_percent {
                        if apply_case_fan_duty(duty).is_ok() {
                            ok = true;
                        }
                    }
                    if ok {
                        applied += 1;
                    }
                }
            }
            UiDeviceKind::Memory => {
                if let Some(lp) = &store.ram {
                    if lp.use_onboard_memory {
                        continue;
                    }
                    if let Some(rgb) = &lp.rgb {
                        let kind = RgbEffectKind::from_key(&rgb.mode);
                        if apply_ram_effect(kind, rgb.r, rgb.g, rgb.b, rgb.speed).is_ok() {
                            applied += 1;
                        }
                    }
                }
            }
            UiDeviceKind::Headset | UiDeviceKind::Microphone => {
                let key = dev.filter_hint.as_deref().unwrap_or(&dev.name);
                if let Some(ap) = store.audio.get(key) {
                    let mut ok = false;
                    if let Some(v) = ap.volume_percent {
                        if apply_audio_volume(dev.filter_hint.as_deref(), v).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(m) = ap.playback_muted {
                        if apply_audio_mute(dev.filter_hint.as_deref(), false, m).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(g) = ap.mic_gain_percent {
                        if apply_audio_mic(dev.filter_hint.as_deref(), g).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(mm) = ap.mic_muted {
                        if apply_audio_mute(dev.filter_hint.as_deref(), true, mm).is_ok() {
                            ok = true;
                        }
                    }
                    if let Some(agc) = ap.agc_enabled {
                        if apply_audio_agc(dev.filter_hint.as_deref(), agc).is_ok() {
                            ok = true;
                        }
                    }
                    let bass = ap.bass_boost_percent.unwrap_or(0);
                    let spatial = ap
                        .spatial_mode
                        .as_deref()
                        .map(SpatialMode::from_key)
                        .unwrap_or(SpatialMode::Off);
                    if ap.eq_enabled == Some(true) || bass > 0 || spatial != SpatialMode::Off {
                        let dsp = AudioDspSettings {
                            enabled: ap.eq_enabled.unwrap_or(false),
                            bands_db: ap.eq_bands_db.unwrap_or([0.0; 5]),
                            bass_boost_percent: bass,
                            spatial_mode: spatial,
                        };
                        if apply_headset_eq(dsp).is_ok() {
                            ok = true;
                        }
                    }
                    if ok {
                        applied += 1;
                    }
                }
            }
        }
    }

    applied
}

pub fn apply_case_fan_duty(duty_percent: u8) -> Result<(), String> {
    let dev = NzxtSmartDevice::open_first().map_err(|e| e.to_string())?;
    dev.set_fan_duty(0x07, duty_percent)
        .map_err(|e| e.to_string())
}

pub fn read_case_fan_rpms() -> Vec<u16> {
    NzxtSmartDevice::open_first()
        .ok()
        .and_then(|dev| dev.read_fan_rpms().ok())
        .unwrap_or_else(|| vec![0, 0, 0])
}

/// Returns `(device_name, battery_percent)` for any wireless mouse currently at or below `threshold_pct` and not charging.
pub fn check_low_battery_devices(threshold_pct: u8) -> Vec<(String, u8)> {
    let mut alerts = Vec::new();
    if let Ok(mouse) = AsusRogMouse::open_first() {
        let info = mouse.inspect();
        if let Some(batt) = info.battery {
            if !batt.charging && batt.level_percent > 0 && batt.level_percent <= threshold_pct {
                alerts.push((info.identity.name, batt.level_percent));
            }
        }
    }
    alerts
}

/// Applies the same RGB lighting effect across all connected RGB-capable devices
/// (skipping any device set to On-Board Memory Mode).
pub fn apply_sync_all_rgb(
    devices: &[DetectedDevice],
    store: &mut DeviceProfileStore,
    effect: RgbEffectKind,
    r: u8,
    g: u8,
    b: u8,
    speed: u8,
) -> usize {
    let mut synced = 0usize;
    let saved_rgb = |zone: &str| {
        Some(peripherals_core::profiles::SavedRgb {
            mode: effect.as_key().to_string(),
            zone: zone.to_string(),
            r,
            g,
            b,
            speed,
        })
    };

    for dev in devices {
        match dev.kind {
            UiDeviceKind::Mouse => {
                let onboard = store
                    .mouse
                    .as_ref()
                    .map(|p| p.use_onboard_memory)
                    .unwrap_or(false);
                if !onboard
                    && apply_mouse_rgb_for(Some(dev), RgbZone::All, effect, r, g, b, speed).is_ok()
                {
                    store.mouse.get_or_insert_default().rgb = saved_rgb("all");
                    synced += 1;
                }
            }
            UiDeviceKind::Keyboard => {
                let onboard = store
                    .keyboard
                    .as_ref()
                    .map(|p| p.use_onboard_memory)
                    .unwrap_or(false);
                if !onboard && apply_keyboard_effect(effect, r, g, b, speed).is_ok() {
                    let kp = store.keyboard.get_or_insert_default();
                    kp.software_mode = Some(true);
                    kp.rgb = saved_rgb("all");
                    synced += 1;
                }
            }
            UiDeviceKind::Motherboard => {
                let onboard = store
                    .motherboard
                    .as_ref()
                    .map(|p| p.use_onboard_memory)
                    .unwrap_or(false);
                if !onboard && apply_mobo_effect(effect, r, g, b, speed).is_ok() {
                    store.motherboard.get_or_insert_default().rgb = saved_rgb("all");
                    synced += 1;
                }
            }
            UiDeviceKind::CaseController => {
                let onboard = store
                    .case_controller
                    .as_ref()
                    .map(|p| p.use_onboard_memory)
                    .unwrap_or(false);
                if !onboard && apply_case_effect("all", effect, r, g, b, speed).is_ok() {
                    store.case_controller.get_or_insert_default().rgb = saved_rgb("all");
                    synced += 1;
                }
            }
            UiDeviceKind::Memory => {
                let onboard = store
                    .ram
                    .as_ref()
                    .map(|p| p.use_onboard_memory)
                    .unwrap_or(false);
                if !onboard && apply_ram_effect(effect, r, g, b, speed).is_ok() {
                    store.ram.get_or_insert_default().rgb = saved_rgb("all");
                    synced += 1;
                }
            }
            _ => {}
        }
    }

    synced
}

pub fn apply_headset_eq(dsp: AudioDspSettings) -> Result<String, String> {
    PipewireEqualizer::global().apply(dsp)
}

pub fn stop_headset_eq() {
    PipewireEqualizer::global().stop();
}

/// Builds an anonymized Markdown hardware diagnostic report (no serial numbers).
pub fn build_diagnostic_report(devices: &[DetectedDevice], last_error: Option<&str>) -> String {
    use std::fmt::Write as _;

    let mut md = String::new();
    let _ = writeln!(md, "## Hardware Diagnostic Report — L-Hub");
    let _ = writeln!(md, "- **Version:** v{}", env!("CARGO_PKG_VERSION"));

    if let Ok(os_release) = std::fs::read_to_string("/etc/os-release") {
        for line in os_release.lines() {
            if let Some(pretty) = line.strip_prefix("PRETTY_NAME=") {
                let _ = writeln!(md, "- **OS:** {}", pretty.trim_matches('"'));
                break;
            }
        }
    }
    if let Ok(out) = std::process::Command::new("uname").arg("-sr").output() {
        let kernel = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !kernel.is_empty() {
            let _ = writeln!(md, "- **Kernel:** `{kernel}`");
        }
    }

    if let Some(err) = last_error {
        if !err.trim().is_empty() {
            let clean_err = match std::env::var("HOME") {
                Ok(home) if !home.is_empty() => err.replace(&home, "~"),
                _ => err.to_string(),
            };
            let _ = writeln!(md, "\n### Last recorded error\n```\n{clean_err}\n```");
        }
    }

    let _ = writeln!(md, "\n### Detected devices ({})", devices.len());
    if devices.is_empty() {
        let _ = writeln!(md, "- (none)");
    } else {
        for d in devices {
            let _ = writeln!(
                md,
                "- **[{}] {}** (PID `0x{:04x}`) — {:?} · {} · {:?}",
                d.brand, d.name, d.pid, d.kind, d.connection, d.status
            );
        }
    }

    let catalog = DeviceCatalog::load();

    if let Ok(api) = hidapi::HidApi::new() {
        use std::collections::BTreeMap;

        // Group all connected HID devices by (vid, pid) to keep reports compact & complete
        let mut grouped: BTreeMap<(u16, u16), (String, String, Vec<String>, bool)> = BTreeMap::new();
        for dev in api.device_list() {
            let vid = dev.vendor_id();
            let pid = dev.product_id();
            if vid == 0 && pid == 0 {
                continue;
            }
            let mfg = dev
                .manufacturer_string()
                .unwrap_or("")
                .trim()
                .to_string();
            let prod = dev
                .product_string()
                .unwrap_or("(unnamed)")
                .trim()
                .to_string();
            let recognized = catalog.find_by_usb(vid, pid).is_some();
            let iface_tag = format!(
                "if{}:0x{:04x}/0x{:04x}",
                dev.interface_number(),
                dev.usage_page(),
                dev.usage()
            );

            let entry = grouped
                .entry((vid, pid))
                .or_insert_with(|| (mfg.clone(), prod.clone(), Vec::new(), recognized));
            if entry.0.is_empty() && !mfg.is_empty() {
                entry.0 = mfg;
            }
            if entry.1 == "(unnamed)" && prod != "(unnamed)" {
                entry.1 = prod;
            }
            if !entry.2.contains(&iface_tag) {
                entry.2.push(iface_tag);
            }
        }

        let unrecognized: Vec<_> = grouped
            .iter()
            .filter(|(_, (_, _, _, rec))| !*rec)
            .collect();
        let recognized: Vec<_> = grouped
            .iter()
            .filter(|(_, (_, _, _, rec))| *rec)
            .collect();

        let _ = writeln!(
            md,
            "\n### Unrecognized HID peripherals ({}) — candidates to add",
            unrecognized.len()
        );
        if unrecognized.is_empty() {
            let _ = writeln!(md, "- (none)");
        } else {
            for ((vid, pid), (mfg, prod, ifaces, _)) in unrecognized {
                let label = if mfg.is_empty() {
                    prod.clone()
                } else {
                    format!("{mfg} — {prod}")
                };
                let _ = writeln!(
                    md,
                    "- `{vid:04x}:{pid:04x}` **{label}** | `{}`",
                    ifaces.join(", ")
                );
            }
        }

        let _ = writeln!(md, "\n### Recognized HID interfaces ({})", recognized.len());
        for ((vid, pid), (mfg, prod, ifaces, _)) in recognized {
            let label = if mfg.is_empty() {
                prod.clone()
            } else {
                format!("{mfg} — {prod}")
            };
            let _ = writeln!(
                md,
                "- `{vid:04x}:{pid:04x}` {label} | `{}`",
                ifaces.join(", ")
            );
        }
    }

    // List connected ALSA audio cards (helps add new USB headsets / microphones)
    let mut audio_lines = Vec::new();
    for card in CardIter::new().flatten() {
        let idx = card.get_index();
        let name = card.get_name().unwrap_or_default();
        let long_name = card.get_longname().unwrap_or_default();
        if !name.is_empty() || !long_name.is_empty() {
            audio_lines.push(format!("- `hw:{idx}` **{name}** ({long_name})"));
        }
    }
    if !audio_lines.is_empty() {
        let _ = writeln!(md, "\n### Connected audio cards (ALSA)");
        for line in audio_lines {
            let _ = writeln!(md, "{line}");
        }
    }

    md
}

/// Saves the anonymized diagnostic report to `~/l-hub-report.md` (or `/tmp/l-hub-report.md`).
pub fn export_diagnostic_report(
    devices: &[DetectedDevice],
    last_error: Option<&str>,
) -> Result<std::path::PathBuf, String> {
    let report = build_diagnostic_report(devices, last_error);
    let path = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .map(|h| h.join("l-hub-report.md"))
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp/l-hub-report.md"));

    std::fs::write(&path, report).map_err(|e| format!("Failed to save diagnostic report: {e}"))?;
    Ok(path)
}

fn url_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => {
                use std::fmt::Write as _;
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// Exports the local diagnostic report and opens a pre-filled report form in the browser
/// so the user can describe the issue and attach screenshots.
pub fn open_report_form(
    repo: &str,
    devices: &[DetectedDevice],
    last_error: Option<&str>,
) -> Result<std::path::PathBuf, String> {
    let saved_path = export_diagnostic_report(devices, last_error)?;
    let full_report = build_diagnostic_report(devices, last_error);

    // Truncate body if long to stay well within browser URL length limits
    let snippet: String = full_report.chars().take(1800).collect();
    let title = match last_error {
        Some(err) if !err.trim().is_empty() => {
            let short: String = err.chars().take(60).collect();
            format!("[Bug] {short}")
        }
        _ => "[Report] L-Hub issue / device report".to_string(),
    };
    let body = format!(
        "### Problem description\n(Describe what happened and attach screenshots or images here)\n\n{snippet}\n\n*(Full diagnostic report saved locally to `~/l-hub-report.md`)*"
    );

    let url = format!(
        "https://github.com/{repo}/issues/new?title={}&body={}",
        url_encode_component(&title),
        url_encode_component(&body),
    );

    std::process::Command::new("xdg-open")
        .arg(&url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to open browser ({e}). Report saved to {}", saved_path.display()))?;

    Ok(saved_path)
}

/// Opens an external URL in the user's default browser.
pub fn open_external_url(url: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to open browser ({e})"))?;
    Ok(())
}

/// Opens the full list of supported brands and devices in the default browser.
pub fn open_supported_devices_list(repo: &str) -> Result<(), String> {
    let url = format!("https://github.com/{repo}/blob/main/SUPPORTED_DEVICES.md");
    open_external_url(&url)
}

/// Reads online state, battery percentage, and charging status exposed by the Linux kernel's
/// `hid-logitech-hidpp` driver at `/sys/class/hidraw/<hidrawN>/device/power_supply/hidpp_battery_*`.
///
/// Returns `Some((online, battery_percent, charging))` when a matching sysfs power_supply entry exists.
fn read_sysfs_hidpp_power(hid_path: &str) -> Option<(bool, Option<u8>, bool)> {
    let hidraw_name = std::path::Path::new(hid_path).file_name()?.to_str()?;
    let ps_dir = std::path::Path::new("/sys/class/hidraw")
        .join(hidraw_name)
        .join("device/power_supply");

    let entries = std::fs::read_dir(&ps_dir).ok()?;
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let online = std::fs::read_to_string(dir.join("online"))
            .ok()
            .map(|s| s.trim() == "1")
            .unwrap_or(true);

        let capacity = std::fs::read_to_string(dir.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok())
            .map(|v| v.min(100))
            .or_else(|| {
                let lvl = std::fs::read_to_string(dir.join("capacity_level")).ok()?;
                match lvl.trim().to_ascii_lowercase().as_str() {
                    "full" => Some(100),
                    "high" => Some(80),
                    "normal" => Some(50),
                    "low" => Some(20),
                    "critical" => Some(5),
                    _ => None,
                }
            });

        let charging = std::fs::read_to_string(dir.join("status"))
            .ok()
            .map(|s| s.trim().eq_ignore_ascii_case("charging"))
            .unwrap_or(false);

        return Some((online, capacity, charging));
    }

    None
}
