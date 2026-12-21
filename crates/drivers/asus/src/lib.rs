//! ASUS ROG peripheral HID driver (starting with ROG Gladius III Wireless).

use std::time::Duration;

use hidapi::{HidApi, HidDevice};
use peripherals_core::{
    BatteryCapability, ConnectionType, DeviceError, DeviceIdentity, DeviceKind, LightingCapability,
    LightingEffect, LightingZone, PointerCapability, RgbAnimator, RgbColor, VID_ASUS,
};
use tracing::debug;

pub const PID_GLADIUS_III_WIRELESS_USB: u16 = 0x197d;
pub const PID_GLADIUS_III_WIRELESS_DONGLE: u16 = 0x197f;
pub const PID_GLADIUS_III_WIRELESS_BT: u16 = 0x197b;

/// Interfaz HID propietaria de ASUS ROG (`usage_page = 0xff01`)
pub const ASUS_VENDOR_USAGE_PAGE: u16 = 0xff01;
/// Interfaz HID de controladores ASUS Aura USB en motherboards (`usage_page = 0xff72`)
pub const ASUS_AURA_MOBO_USAGE_PAGE: u16 = 0xff72;

pub fn is_known_aura_mobo_pid(pid: u16) -> bool {
    matches!(pid, 0x18f3 | 0x1939 | 0x19af | 0x1a52 | 0x1b11)
}

const PACKET_SIZE: usize = 64;
const HID_TIMEOUT_MS: i32 = 500;

pub fn is_known_mouse_pid(pid: u16) -> bool {
    matches!(
        pid,
        PID_GLADIUS_III_WIRELESS_USB
            | PID_GLADIUS_III_WIRELESS_DONGLE
            | PID_GLADIUS_III_WIRELESS_BT
    )
}

pub fn known_model_name(pid: u16) -> Option<&'static str> {
    match pid {
        PID_GLADIUS_III_WIRELESS_USB => Some("ASUS ROG Gladius III Wireless (USB)"),
        PID_GLADIUS_III_WIRELESS_DONGLE => Some("ASUS ROG Gladius III Wireless (2.4 GHz Dongle)"),
        PID_GLADIUS_III_WIRELESS_BT => Some("ASUS ROG Gladius III Wireless (Bluetooth)"),
        0x18f3 | 0x1939 | 0x19af | 0x1a52 | 0x1b11 => Some("ASUS Aura LED Controller (Motherboard)"),
        _ => None,
    }
}

pub fn connection_type_for_pid(pid: u16) -> ConnectionType {
    match pid {
        PID_GLADIUS_III_WIRELESS_USB => ConnectionType::Wired,
        PID_GLADIUS_III_WIRELESS_DONGLE => ConnectionType::WirelessDongle,
        PID_GLADIUS_III_WIRELESS_BT => ConnectionType::Bluetooth,
        _ => ConnectionType::Unknown,
    }
}

#[derive(Debug, Clone)]
pub struct AsusBatteryStatus {
    pub level_percent: u8,
    pub charging: bool,
    pub voltage_mv: u16,
    pub low_warning_percent: u8,
    pub raw_response: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct AsusMouseInfo {
    pub identity: DeviceIdentity,
    pub hid_path: String,
    pub dpi_stages: Vec<u16>,
    pub polling_rate_hz: u16,
    pub battery: Option<AsusBatteryStatus>,
    pub raw_dpi_response: Vec<u8>,
}

pub struct AsusRogMouse {
    device: HidDevice,
    identity: DeviceIdentity,
    hid_path: String,
}

impl AsusRogMouse {
    /// Abre un ratón ASUS ROG por su ruta física exacta (`/dev/hidrawX`), soportando múltiples dispositivos.
    pub fn open_path(path: &str, pid: u16, display_name: Option<&str>) -> Result<Self, DeviceError> {
        let api = HidApi::new().map_err(|e| DeviceError::Io(e.to_string()))?;
        let c_path = std::ffi::CString::new(path)
            .map_err(|_| DeviceError::Io(format!("ruta HID inválida: {path}")))?;
        let device = api.open_path(&c_path).map_err(|e| {
            let msg = e.to_string();
            if msg.contains("Permission denied") || msg.contains("os error 13") {
                DeviceError::PermissionDenied(path.to_string())
            } else {
                DeviceError::Io(msg)
            }
        })?;

        let name = display_name
            .map(str::to_string)
            .or_else(|| known_model_name(pid).map(str::to_string))
            .unwrap_or_else(|| "ASUS ROG Mouse".to_string());

        let identity = DeviceIdentity {
            id: format!("asus-{VID_ASUS:04x}-{pid:04x}-{path}"),
            vendor_id: VID_ASUS,
            product_id: pid,
            brand: peripherals_core::Brand::Asus,
            name,
            kind: DeviceKind::Mouse,
            connection: connection_type_for_pid(pid),
        };

        let mouse = Self {
            device,
            identity,
            hid_path: path.to_string(),
        };
        let _ = mouse.send_command_raw(&[0x12, 0x00]);
        Ok(mouse)
    }

    /// Abre el primer ratón ASUS ROG compatible en su interfaz de control (`usage_page = 0xff01`).
    pub fn open_first() -> Result<Self, DeviceError> {
        let api = HidApi::new().map_err(|e| DeviceError::Io(e.to_string()))?;

        let target = api
            .device_list()
            .find(|info| {
                info.vendor_id() == VID_ASUS
                    && is_known_mouse_pid(info.product_id())
                    && info.usage_page() == ASUS_VENDOR_USAGE_PAGE
            })
            .or_else(|| {
                // Fallback: interfaz 0 del ratón ASUS ROG si el kernel no reporta usage_page
                api.device_list().find(|info| {
                    info.vendor_id() == VID_ASUS
                        && is_known_mouse_pid(info.product_id())
                        && info.interface_number() == 0
                })
            })
            .ok_or_else(|| {
                DeviceError::NotFound("ASUS ROG Gladius III Wireless no detectado".to_string())
            })?;

        let pid = target.product_id();
        let path_str = target.path().to_string_lossy().to_string();
        let name = known_model_name(pid)
            .map(str::to_string)
            .unwrap_or_else(|| {
                target
                    .product_string()
                    .unwrap_or("ASUS ROG Mouse")
                    .to_string()
            });

        let device = api.open_path(target.path()).map_err(|e| {
            let msg = e.to_string();
            if msg.contains("Permission denied") || msg.contains("os error 13") {
                DeviceError::PermissionDenied(path_str.clone())
            } else {
                DeviceError::Io(msg)
            }
        })?;

        let identity = DeviceIdentity {
            id: format!("asus-{VID_ASUS:04x}-{pid:04x}"),
            vendor_id: VID_ASUS,
            product_id: pid,
            brand: peripherals_core::Brand::Asus,
            name,
            kind: DeviceKind::Mouse,
            connection: connection_type_for_pid(pid),
        };

        let mouse = Self {
            device,
            identity,
            hid_path: path_str,
        };

        // Handshake/despertar del dongle 2.4 GHz (0x12 0x00)
        let _ = mouse.send_command_raw(&[0x12, 0x00]);

        Ok(mouse)
    }

    pub fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }

    pub fn hid_path(&self) -> &str {
        &self.hid_path
    }

    /// Envía un comando HID crudo de 64 bytes sin filtrar `0xFF 0xAA` (útil para diagnóstico).
    pub fn send_command_raw(&self, payload: &[u8]) -> Result<Vec<u8>, DeviceError> {
        let mut buf = [0u8; PACKET_SIZE + 1];
        buf[0] = 0x00; // Report ID
        let copy_len = payload.len().min(PACKET_SIZE);
        buf[1..1 + copy_len].copy_from_slice(&payload[..copy_len]);

        debug!("ASUS TX: {:02x?}", &buf[1..1 + copy_len.max(12)]);
        self.device
            .write(&buf)
            .map_err(|e| DeviceError::Io(format!("write failed: {e}")))?;

        let mut resp = vec![0u8; PACKET_SIZE + 1];
        let read_len = self
            .device
            .read_timeout(&mut resp, HID_TIMEOUT_MS)
            .map_err(|e| DeviceError::Io(format!("read failed: {e}")))?;

        if read_len == 0 {
            return Err(DeviceError::Protocol(
                "timeout esperando respuesta del ratón (¿está despierto?)".to_string(),
            ));
        }

        resp.truncate(read_len);
        debug!("ASUS RX ({read_len} bytes): {:02x?}", &resp[..read_len.min(16)]);
        Ok(resp)
    }

    /// Envía un comando HID de 64 bytes (con Report ID 0x00 prefijado) y lee la respuesta.
    pub fn send_command(&self, payload: &[u8]) -> Result<Vec<u8>, DeviceError> {
        let resp = self.send_command_raw(payload)?;

        if resp.len() >= 2 && resp[0] == 0xff && resp[1] == 0xaa {
            return Err(DeviceError::Protocol(
                "el dongle respondió 0xFF 0xAA: el ratón está en reposo, apagado o en otro modo (mueve el ratón o verifica el interruptor en 2.4 GHz)".to_string(),
            ));
        }

        Ok(resp)
    }

    /// Extrae el slice de respuesta alineado al comando echo `(cmd, subcmd)`,
    /// tolerando si el kernel incluye o no un byte de Report ID al inicio.
    fn align_response<'a>(resp: &'a [u8], cmd: u8, subcmd: u8) -> &'a [u8] {
        if resp.len() >= 2 && resp[0] == cmd && resp[1] == subcmd {
            resp
        } else if resp.len() >= 3 && resp[1] == cmd && resp[2] == subcmd {
            &resp[1..]
        } else {
            resp
        }
    }

    /// Consulta batería y estado de carga (`0x12 0x07`).
    pub fn read_battery_status(&self) -> Result<AsusBatteryStatus, DeviceError> {
        let resp = self.send_command(&[0x12, 0x07])?;
        let aligned = Self::align_response(&resp, 0x12, 0x07);

        if aligned.len() < 10 {
            return Err(DeviceError::Protocol(format!(
                "respuesta de batería demasiado corta ({} bytes)",
                aligned.len()
            )));
        }

        let raw_level = aligned[4];
        // Algunos firmwares ASUS devuelven 0..100 directo; otros 0..4 en saltos de 25%.
        let level_percent = if raw_level <= 4 {
            raw_level.saturating_mul(25)
        } else {
            raw_level.min(100)
        };
        let low_warning_percent = aligned[6];
        let voltage_mv = u16::from_le_bytes([aligned[7], aligned[8]]);
        let charging = aligned[9] > 0;

        Ok(AsusBatteryStatus {
            level_percent,
            charging,
            voltage_mv,
            low_warning_percent,
            raw_response: resp,
        })
    }

    /// Consulta DPI y polling rate actuales (`0x12 0x04`).
    pub fn read_dpi_and_rate(&self) -> Result<(Vec<u16>, u16, Vec<u8>), DeviceError> {
        let resp = self.send_command(&[0x12, 0x04, 0x00])?;
        let aligned = Self::align_response(&resp, 0x12, 0x04);

        if aligned.len() < 14 {
            return Err(DeviceError::Protocol(format!(
                "respuesta DPI demasiado corta ({} bytes)",
                aligned.len()
            )));
        }

        // Gladius III guarda 4 etapas de DPI (2 bytes LE cada una a partir del offset 4)
        // Formato verificado en 0b05:197f: raw = (dpi / 50) - 1  =>  dpi = (raw + 1) * 50
        let mut stages = Vec::with_capacity(4);
        for i in 0..4 {
            let base = 4 + i * 2;
            let raw = u16::from_le_bytes([aligned[base], aligned[base + 1]]);
            stages.push(decode_dpi_step(raw));
        }

        let rate_code = aligned[12];
        let polling_rate_hz = decode_polling_rate(rate_code);

        Ok((stages, polling_rate_hz, resp))
    }

    /// Reads the raw on-board button mapping table (`0x12 0x05`, read-only).
    pub fn read_button_map_raw(&self) -> Result<Vec<u8>, DeviceError> {
        self.send_command(&[0x12, 0x05])
    }

    /// Parses `(slot_index, action_code, action_type)` tuples from a `0x12 0x05` response.
    pub fn parse_button_map(resp: &[u8]) -> Vec<(usize, u8, u8)> {
        let aligned = Self::align_response(resp, 0x12, 0x05);
        let mut out = Vec::new();
        if aligned.len() < 6 {
            return out;
        }
        // Each button slot uses 2 bytes (action_code, action_type) starting at offset 4
        for (slot, chunk) in aligned[4..].chunks_exact(2).take(16).enumerate() {
            out.push((slot, chunk[0], chunk[1]));
        }
        out
    }

    /// Escribe un color fijo en RAM volátil (sin `commit` a flash) para animaciones seguras por software.
    pub fn set_zone_static_volatile(
        &self,
        zone_byte: u8,
        color: &RgbColor,
    ) -> Result<(), DeviceError> {
        let _ = self.send_command(&[
            0x51, 0x28, zone_byte, 0x00, 0x00, 0x04, color.r, color.g, color.b, 0x00,
        ])?;
        Ok(())
    }

    /// Guarda los cambios actuales en la memoria interna del ratón (`0x50 0x03`).
    pub fn commit(&self) -> Result<(), DeviceError> {
        let _ = self.send_command(&[0x50, 0x03])?;
        Ok(())
    }

    /// Recopila información completa del ratón para diagnóstico/CLI.
    pub fn inspect(&self) -> AsusMouseInfo {
        let battery = self.read_battery_status().ok();
        let (dpi_stages, polling_rate_hz, raw_dpi_response) =
            self.read_dpi_and_rate().unwrap_or_else(|_| (vec![], 0, vec![]));

        AsusMouseInfo {
            identity: self.identity.clone(),
            hid_path: self.hid_path.clone(),
            dpi_stages,
            polling_rate_hz,
            battery,
            raw_dpi_response,
        }
    }
}

impl BatteryCapability for AsusRogMouse {
    fn battery_level(&self) -> Result<u8, DeviceError> {
        Ok(self.read_battery_status()?.level_percent)
    }

    fn is_charging(&self) -> Result<bool, DeviceError> {
        Ok(self.read_battery_status()?.charging)
    }
}

impl PointerCapability for AsusRogMouse {
    fn dpi_range(&self) -> (u16, u16, u16) {
        (100, 26_000, 50)
    }

    fn get_dpi_stages(&self) -> Result<Vec<u16>, DeviceError> {
        Ok(self.read_dpi_and_rate()?.0)
    }

    fn set_dpi_stages(&mut self, stages: &[u16], _active_index: usize) -> Result<(), DeviceError> {
        if stages.is_empty() || stages.len() > 4 {
            return Err(DeviceError::Unsupported(
                "Gladius III soporta entre 1 y 4 etapas de DPI".to_string(),
            ));
        }

        for (idx, &dpi) in stages.iter().enumerate() {
            let raw_step = encode_dpi_step(dpi);
            let bytes = raw_step.to_le_bytes();
            // 0x51 0x31 <stage_idx: 0..3> 0x00 <step_lo> <step_hi>
            let _ = self.send_command(&[0x51, 0x31, idx as u8, 0x00, bytes[0], bytes[1]])?;
        }

        self.commit()
    }

    fn get_polling_rate(&self) -> Result<u16, DeviceError> {
        Ok(self.read_dpi_and_rate()?.1)
    }

    fn set_polling_rate(&mut self, hz: u16) -> Result<(), DeviceError> {
        let code = encode_polling_rate(hz).ok_or_else(|| {
            DeviceError::Unsupported(format!(
                "polling rate no soportado: {hz} Hz (usa 125, 250, 500 o 1000)"
            ))
        })?;
        // 0x51 0x31 0x04 0x00 <rate_code>
        let _ = self.send_command(&[0x51, 0x31, 0x04, 0x00, code])?;
        self.commit()
    }
}

impl LightingCapability for AsusRogMouse {
    fn zones(&self) -> Vec<LightingZone> {
        vec![
            LightingZone {
                id: "logo".to_string(),
                name: "Logo ROG".to_string(),
            },
            LightingZone {
                id: "wheel".to_string(),
                name: "Rueda de desplazamiento".to_string(),
            },
            LightingZone {
                id: "side".to_string(),
                name: "Lateral".to_string(),
            },
            LightingZone {
                id: "all".to_string(),
                name: "Todas las zonas".to_string(),
            },
        ]
    }

    fn set_effect(&mut self, zone_id: &str, effect: LightingEffect) -> Result<(), DeviceError> {
        let zone_ids: &[u8] = match zone_id {
            "logo" => &[0x00],
            "wheel" => &[0x01],
            "side" => &[0x02],
            "all" => &[0x00, 0x01, 0x02],
            other => {
                return Err(DeviceError::Unsupported(format!(
                    "zona RGB desconocida: {other} (usa logo, wheel, side o all)"
                )))
            }
        };

        let (mode, brightness, color, speed) = match effect {
            LightingEffect::Off => (0x00u8, 0x00u8, RgbColor { r: 0, g: 0, b: 0 }, 0x00u8),
            LightingEffect::Static(c) => (0x00, 0x04, c, 0x00),
            LightingEffect::Breathing { color, speed } => (0x01, 0x04, color, speed.min(0x04)),
            LightingEffect::ColorCycle { speed } | LightingEffect::RainbowWave { speed } => {
                (0x02, 0x04, RgbColor { r: 0, g: 0, b: 0 }, speed.min(0x04))
            }
            LightingEffect::DualPulse { color, speed } => (0x01, 0x04, color, speed.min(0x04)),
        };

        for &z in zone_ids {
            // 0x51 0x28 <zone> 0x00 <mode> <brightness> <r> <g> <b> <speed>
            let _ = self.send_command(&[
                0x51, 0x28, z, 0x00, mode, brightness, color.r, color.g, color.b, speed,
            ])?;
        }

        self.commit()
    }
}

/// Controlador RGB unificado para ratones ASUS ROG: usa efectos nativos del firmware cuando existen
/// (`Off`, `Static`, `Breathing`, `ColorCycle`) y `peripherals_core::RgbAnimator` (en RAM volátil,
/// sin desgastar flash) para efectos avanzados multizona (`RainbowWave`, `DualPulse`).
pub struct AsusRgbAnimator {
    inner: RgbAnimator,
}

impl Default for AsusRgbAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl AsusRgbAnimator {
    pub fn new() -> Self {
        Self {
            inner: RgbAnimator::new(),
        }
    }

    pub fn stop(&self) {
        self.inner.stop();
    }

    pub fn start(&self, zone_id: &str, effect: LightingEffect) -> Result<(), DeviceError> {
        self.inner.stop();

        match effect {
            LightingEffect::RainbowWave { .. } | LightingEffect::DualPulse { .. } => {
                let zones: Vec<u8> = match zone_id {
                    "logo" => vec![0x00],
                    "wheel" => vec![0x01],
                    "side" => vec![0x02],
                    "all" => vec![0x00, 0x01, 0x02],
                    other => {
                        return Err(DeviceError::Unsupported(format!(
                            "zona RGB desconocida: {other}"
                        )));
                    }
                };
                let mouse = AsusRogMouse::open_first()?;
                let mouse_arc = std::sync::Arc::new(std::sync::Mutex::new(mouse));
                let led_count = zones.len();

                self.inner.start_loop(
                    led_count,
                    Duration::from_millis(100), // ~10 FPS amigable con batería inalámbrica
                    effect,
                    move |frame| {
                        let guard = mouse_arc
                            .lock()
                            .map_err(|_| DeviceError::Io("mutex poisoned".into()))?;
                        for (idx, &z) in zones.iter().enumerate() {
                            if let Some(col) = frame.get(idx) {
                                guard.set_zone_static_volatile(z, col)?;
                            }
                        }
                        Ok(())
                    },
                    || {},
                );
                Ok(())
            }
            native => {
                let mut mouse = AsusRogMouse::open_first()?;
                mouse.set_effect(zone_id, native)
            }
        }
    }
}

fn decode_dpi_step(raw: u16) -> u16 {
    raw.saturating_add(1).saturating_mul(50)
}

fn encode_dpi_step(dpi: u16) -> u16 {
    let clamped = dpi.clamp(100, 26_000);
    (clamped / 50).saturating_sub(1)
}

fn decode_polling_rate(code: u8) -> u16 {
    match code {
        0 => 125,
        1 => 250,
        2 => 500,
        3 => 1000,
        4 => 2000,
        5 => 4000,
        6 => 8000,
        _ => 0,
    }
}

fn encode_polling_rate(hz: u16) -> Option<u8> {
    match hz {
        125 => Some(0),
        250 => Some(1),
        500 => Some(2),
        1000 => Some(3),
        _ => None,
    }
}

/// Controlador USB HID de motherboards ASUS Aura Sync (`0b05:1939`, `usage_page = 0xff72`).
///
/// Usa el protocolo estándar `0xEC` de 65 bytes (`OpenRGB` `AuraUSBController`):
/// - `0xEC 0x35 <channel> 0x00 0x00 <mode>` (modo hardware o `0xFF` para Direct)
/// - `0xEC 0x36 <mask_lo> <mask_hi> 0x00 <r> <g> <b>` (color para modo hardware)
/// - `0xEC 0x40 <flags|channel> <start> <count> <r,g,b...>` (modo Direct por LED)
/// - `0xEC 0x3F 0x55` (aplicar / guardar en controlador)
pub struct AsusAuraMotherboard {
    device: HidDevice,
    identity: DeviceIdentity,
    hid_path: String,
}

impl AsusAuraMotherboard {
    /// Abre un controlador Aura de motherboard por su ruta física (`/dev/hidrawX`).
    pub fn open_path(path: &str, pid: u16, display_name: Option<&str>) -> Result<Self, DeviceError> {
        let api = HidApi::new().map_err(|e| DeviceError::Io(e.to_string()))?;
        let c_path = std::ffi::CString::new(path)
            .map_err(|_| DeviceError::Io(format!("ruta HID inválida: {path}")))?;
        let device = api.open_path(&c_path).map_err(|e| {
            let msg = e.to_string();
            if msg.contains("Permission denied") || msg.contains("os error 13") {
                DeviceError::PermissionDenied(path.to_string())
            } else {
                DeviceError::Io(msg)
            }
        })?;
        let name = display_name
            .map(str::to_string)
            .or_else(|| known_model_name(pid).map(str::to_string))
            .unwrap_or_else(|| "ASUS Aura Motherboard".to_string());
        let identity = DeviceIdentity {
            id: format!("asus-mobo-{VID_ASUS:04x}-{pid:04x}-{path}"),
            vendor_id: VID_ASUS,
            product_id: pid,
            brand: peripherals_core::Brand::Asus,
            name,
            kind: DeviceKind::Motherboard,
            connection: ConnectionType::Wired,
        };
        Ok(Self {
            device,
            identity,
            hid_path: path.to_string(),
        })
    }

    pub fn open_first() -> Result<Self, DeviceError> {
        let api = HidApi::new().map_err(|e| DeviceError::Io(e.to_string()))?;

        let target = api
            .device_list()
            .find(|info| {
                info.vendor_id() == VID_ASUS
                    && (is_known_aura_mobo_pid(info.product_id())
                        || info.usage_page() == ASUS_AURA_MOBO_USAGE_PAGE)
            })
            .ok_or_else(|| {
                DeviceError::NotFound("ASUS Aura LED Controller (Motherboard) no detectado".into())
            })?;

        let pid = target.product_id();
        let path_str = target.path().to_string_lossy().to_string();
        let name = known_model_name(pid)
            .map(str::to_string)
            .unwrap_or_else(|| "ASUS Aura Motherboard".to_string());

        let device = api.open_path(target.path()).map_err(|e| {
            let msg = e.to_string();
            if msg.contains("Permission denied") || msg.contains("os error 13") {
                DeviceError::PermissionDenied(path_str.clone())
            } else {
                DeviceError::Io(msg)
            }
        })?;

        let identity = DeviceIdentity {
            id: format!("asus-mobo-{VID_ASUS:04x}-{pid:04x}"),
            vendor_id: VID_ASUS,
            product_id: pid,
            brand: peripherals_core::Brand::Asus,
            name,
            kind: DeviceKind::Motherboard,
            connection: ConnectionType::Wired,
        };

        Ok(Self {
            device,
            identity,
            hid_path: path_str,
        })
    }

    pub fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }

    pub fn hid_path(&self) -> &str {
        &self.hid_path
    }

    fn write_ec(&self, payload: &[u8]) -> Result<(), DeviceError> {
        let mut buf = [0u8; 65];
        buf[0] = 0xEC; // Report ID Aura USB
        let n = payload.len().min(64);
        buf[1..1 + n].copy_from_slice(&payload[..n]);
        debug!("AURA MOBO TX: {:02x?}", &buf[..1 + n.min(12)]);
        self.device
            .write(&buf)
            .map_err(|e| DeviceError::Io(format!("Aura mobo write failed: {e}")))?;
        Ok(())
    }

    /// Aplica un efecto hardware nativo Aura a la placa y sus headers RGB/ARGB.
    pub fn set_hardware_effect(&self, mode: u8, color: &RgbColor) -> Result<(), DeviceError> {
        // Canal 0x00 = onboard + 12V RGB, canales 0x01..=0x03 = headers ARGB 5V
        for ch in 0x00u8..=0x03u8 {
            self.write_ec(&[0x35, ch, 0x00, 0x00, mode])?;
        }
        // Color aplicado a todas las zonas onboard/RGB (máscara 0xFF 0xFF)
        self.write_ec(&[0x36, 0xFF, 0xFF, 0x00, color.r, color.g, color.b])?;
        // Commit
        self.write_ec(&[0x3F, 0x55])
    }

    /// Cambia el controlador a modo Direct (`0xFF`) para streaming por software.
    pub fn enter_direct_mode(&self) -> Result<(), DeviceError> {
        for ch in 0x00u8..=0x03u8 {
            self.write_ec(&[0x35, ch, 0x00, 0x00, 0xFF])?;
        }
        Ok(())
    }

    /// Escribe un frame Direct (`0xEC 0x40`) en la placa y headers ARGB (hasta 20 LEDs por canal).
    pub fn write_direct_frame(&self, leds: &[RgbColor]) -> Result<(), DeviceError> {
        let count = leds.len().min(20);
        for ch in 0x00u8..=0x02u8 {
            let mut pkt = vec![0x40, 0x80 | ch, 0x00, count as u8];
            for c in &leds[..count] {
                pkt.push(c.r);
                pkt.push(c.g);
                pkt.push(c.b);
            }
            self.write_ec(&pkt)?;
        }
        Ok(())
    }
}

impl LightingCapability for AsusAuraMotherboard {
    fn zones(&self) -> Vec<LightingZone> {
        vec![LightingZone {
            id: "all".into(),
            name: "Placa + Headers RGB/ARGB".into(),
        }]
    }

    fn set_effect(&mut self, _zone_id: &str, effect: LightingEffect) -> Result<(), DeviceError> {
        match effect {
            LightingEffect::Off => self.set_hardware_effect(0x00, &RgbColor { r: 0, g: 0, b: 0 }),
            LightingEffect::Static(c) => self.set_hardware_effect(0x01, &c),
            LightingEffect::Breathing { color, .. } => self.set_hardware_effect(0x02, &color),
            LightingEffect::ColorCycle { .. } => {
                self.set_hardware_effect(0x04, &RgbColor { r: 0, g: 0, b: 0 })
            }
            LightingEffect::RainbowWave { .. } => {
                self.set_hardware_effect(0x05, &RgbColor { r: 0, g: 0, b: 0 })
            }
            LightingEffect::DualPulse { color, .. } => self.set_hardware_effect(0x02, &color),
        }
    }
}

/// Controlador RGB unificado para motherboards ASUS Aura (`0b05:1939`).
pub struct AsusMotherboardRgbAnimator {
    inner: RgbAnimator,
}

impl Default for AsusMotherboardRgbAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl AsusMotherboardRgbAnimator {
    pub fn new() -> Self {
        Self {
            inner: RgbAnimator::new(),
        }
    }

    pub fn stop(&self) {
        self.inner.stop();
    }

    pub fn start(&self, effect: LightingEffect) -> Result<(), DeviceError> {
        self.inner.stop();

        match effect {
            LightingEffect::DualPulse { .. } => {
                let mobo = AsusAuraMotherboard::open_first()?;
                mobo.enter_direct_mode()?;
                let mobo_arc = std::sync::Arc::new(std::sync::Mutex::new(mobo));
                self.inner.start_loop(
                    20,
                    Duration::from_millis(40),
                    effect,
                    move |frame| {
                        let guard = mobo_arc
                            .lock()
                            .map_err(|_| DeviceError::Io("mutex poisoned".into()))?;
                        guard.write_direct_frame(frame)
                    },
                    || {},
                );
                Ok(())
            }
            native => {
                let mut mobo = AsusAuraMotherboard::open_first()?;
                mobo.set_effect("all", native)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_step_encoding_matches_gladius_iii_defaults() {
        assert_eq!(decode_dpi_step(0x0007), 400);
        assert_eq!(decode_dpi_step(0x000f), 800);
        assert_eq!(decode_dpi_step(0x0017), 1200);
        assert_eq!(decode_dpi_step(0x003f), 3200);

        assert_eq!(encode_dpi_step(400), 0x0007);
        assert_eq!(encode_dpi_step(800), 0x000f);
        assert_eq!(encode_dpi_step(1200), 0x0017);
        assert_eq!(encode_dpi_step(3200), 0x003f);
    }

    #[test]
    fn polling_rate_roundtrip() {
        for hz in [125, 250, 500, 1000] {
            let code = encode_polling_rate(hz).unwrap();
            assert_eq!(decode_polling_rate(code), hz);
        }
    }

    #[test]
    fn align_response_handles_with_or_without_report_id() {
        let direct = [0x12, 0x07, 0x00, 0x00, 85, 0, 0, 0, 0, 1];
        assert_eq!(AsusRogMouse::align_response(&direct, 0x12, 0x07)[4], 85);

        let prefixed = [0x00, 0x12, 0x07, 0x00, 0x00, 85, 0, 0, 0, 0, 1];
        assert_eq!(AsusRogMouse::align_response(&prefixed, 0x12, 0x07)[4], 85);
    }
}
