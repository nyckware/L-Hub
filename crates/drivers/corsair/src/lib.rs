//! Corsair Bragi HID peripheral driver (starting with K70 RGB TKL Champion Series).
//!
//! Referencia de protocolo: `ckb-next` (Bragi) y `OpenRGB` (`CorsairPeripheralV2Controller`).
//! Interfaz de control propietaria: `usage_page = 0xff42`, `usage = 0x0001`.

use std::time::Duration;

use hidapi::{HidApi, HidDevice};
use peripherals_core::{
    Brand, ConnectionType, DeviceError, DeviceIdentity, DeviceKind, LightingCapability,
    LightingEffect, LightingZone, RgbAnimator, RgbColor, VID_CORSAIR,
};
use tracing::debug;

pub const PID_K70_RGB_TKL: u16 = 0x1b73;
pub const PID_K70_RGB_TKL_OPTICAL: u16 = 0x1bb9;
pub const PID_K70_RGB_PRO: u16 = 0x1b71;
pub const PID_K70_PRO_TKL: u16 = 0x1b93;
pub const PID_K65_RGB_MINI: u16 = 0x1b66;

/// Interfaz HID propietaria de Corsair Bragi (`usage_page = 0xff42`)
pub const CORSAIR_BRAGI_USAGE_PAGE: u16 = 0xff42;

const BRAGI_PREFIX: u8 = 0x08;
const CMD_SET_PROPERTY: u8 = 0x01;
const CMD_GET_PROPERTY: u8 = 0x02;
const CMD_CLOSE_HANDLE: u8 = 0x05;
const CMD_WRITE_DATA: u8 = 0x06;
const CMD_WRITE_CONTINUE: u8 = 0x07;
const CMD_READ_DATA: u8 = 0x08;
const CMD_OPEN_HANDLE: u8 = 0x0d;

pub const PROP_POLLING_RATE: u8 = 0x01;
pub const PROP_BRIGHTNESS: u8 = 0x02;
pub const PROP_MODE: u8 = 0x03;
pub const PROP_FIRMWARE: u8 = 0x13;

/// Recurso Bragi estándar para mapa RGB planar (`0x0001`: `[0x00, 0x00, R..R, G..G, B..B]`).
const RESOURCE_LIGHTING_PLANAR: [u8; 2] = [0x01, 0x00];
/// Recurso Bragi alternativo para mapa RGB intercalado (`0x0022`: `[0x12, 0x00, R,G,B, ...]`),
/// usado por K70 RGB TKL / AXON.
const RESOURCE_LIGHTING_ALT: [u8; 2] = [0x22, 0x00];
const HANDLE_LIGHTING: u8 = 0x00;

/// K70 RGB TKL usa paquetes HID de 64 bytes en el endpoint Bragi (algunos firmwares AXON usan 1024).
const DEFAULT_PACKET_SIZE: usize = 64;
const HID_TIMEOUT_MS: i32 = 500;
/// Número de slots LED en la matriz Bragi del K70 RGB TKL.
const K70_TKL_LED_SLOTS: usize = 164;

pub fn known_model_name(pid: u16) -> Option<&'static str> {
    match pid {
        PID_K70_RGB_TKL => Some("Corsair K70 RGB TKL Champion Series"),
        PID_K70_RGB_TKL_OPTICAL => Some("Corsair K70 RGB TKL Optical"),
        PID_K70_RGB_PRO => Some("Corsair K70 RGB PRO"),
        PID_K70_PRO_TKL => Some("Corsair K70 PRO TKL"),
        PID_K65_RGB_MINI => Some("Corsair K65 RGB MINI"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BragiMode {
    Hardware = 1,
    Software = 2,
}

#[derive(Debug, Clone)]
pub struct CorsairKeyboardInfo {
    pub identity: DeviceIdentity,
    pub hid_path: String,
    pub packet_size: usize,
    pub polling_rate_hz: Option<u16>,
    pub brightness_percent: Option<u8>,
    pub mode: Option<BragiMode>,
}

pub struct CorsairBragiKeyboard {
    device: HidDevice,
    identity: DeviceIdentity,
    hid_path: String,
    packet_size: usize,
}

impl CorsairBragiKeyboard {
    /// Abre un teclado Corsair Bragi por su ruta física exacta (`/dev/hidrawX`).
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
            .unwrap_or_else(|| "Corsair Bragi Keyboard".to_string());
        let identity = DeviceIdentity {
            id: format!("corsair-{VID_CORSAIR:04x}-{pid:04x}-{path}"),
            vendor_id: VID_CORSAIR,
            product_id: pid,
            brand: Brand::Corsair,
            name,
            kind: DeviceKind::Keyboard,
            connection: ConnectionType::Wired,
        };
        let mut kb = Self {
            device,
            identity,
            hid_path: path.to_string(),
            packet_size: DEFAULT_PACKET_SIZE,
        };
        if kb.get_property_raw(PROP_MODE).is_err() {
            kb.packet_size = 1024;
            if kb.get_property_raw(PROP_MODE).is_err() {
                kb.packet_size = DEFAULT_PACKET_SIZE;
            }
        }
        Ok(kb)
    }

    /// Abre el primer teclado Corsair Bragi detectado (`usage_page = 0xff42`).
    pub fn open_first() -> Result<Self, DeviceError> {
        let api = HidApi::new().map_err(|e| DeviceError::Io(e.to_string()))?;

        let target = api
            .device_list()
            .find(|info| {
                info.vendor_id() == VID_CORSAIR && info.usage_page() == CORSAIR_BRAGI_USAGE_PAGE
            })
            .or_else(|| {
                api.device_list().find(|info| {
                    info.vendor_id() == VID_CORSAIR
                        && known_model_name(info.product_id()).is_some()
                        && info.interface_number() == 1
                })
            })
            .ok_or_else(|| {
                DeviceError::NotFound("Teclado Corsair (Bragi / K70 RGB TKL) no detectado".into())
            })?;

        let pid = target.product_id();
        let path_str = target.path().to_string_lossy().to_string();
        let name = known_model_name(pid)
            .map(str::to_string)
            .unwrap_or_else(|| {
                target
                    .product_string()
                    .unwrap_or("Corsair Bragi Keyboard")
                    .trim()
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
            id: format!("corsair-{VID_CORSAIR:04x}-{pid:04x}"),
            vendor_id: VID_CORSAIR,
            product_id: pid,
            brand: Brand::Corsair,
            name,
            kind: DeviceKind::Keyboard,
            connection: ConnectionType::Wired,
        };

        let mut kb = Self {
            device,
            identity,
            hid_path: path_str,
            packet_size: DEFAULT_PACKET_SIZE,
        };

        // Detección rápida de tamaño de paquete (64 vs 1024 bytes en teclados AXON)
        if kb.get_property_raw(PROP_MODE).is_err() {
            kb.packet_size = 1024;
            if kb.get_property_raw(PROP_MODE).is_err() {
                kb.packet_size = DEFAULT_PACKET_SIZE;
            }
        }

        Ok(kb)
    }

    pub fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }

    pub fn hid_path(&self) -> &str {
        &self.hid_path
    }

    pub fn packet_size(&self) -> usize {
        self.packet_size
    }

    /// Envía un comando Bragi `[0x00, 0x08, ...]` y lee la respuesta.
    pub fn send_bragi(&self, body: &[u8]) -> Result<Vec<u8>, DeviceError> {
        let mut buf = vec![0u8; self.packet_size + 1];
        buf[0] = 0x00; // Report ID
        buf[1] = BRAGI_PREFIX;
        let copy_len = body.len().min(self.packet_size.saturating_sub(1));
        buf[2..2 + copy_len].copy_from_slice(&body[..copy_len]);

        debug!("CORSAIR TX ({}B): {:02x?}", self.packet_size, &buf[1..1 + copy_len.min(12) + 1]);
        self.device
            .write(&buf)
            .map_err(|e| DeviceError::Io(format!("write failed: {e}")))?;

        let mut resp = vec![0u8; self.packet_size + 1];
        let read_len = self
            .device
            .read_timeout(&mut resp, HID_TIMEOUT_MS)
            .map_err(|e| DeviceError::Io(format!("read failed: {e}")))?;

        if read_len == 0 {
            return Err(DeviceError::Protocol(
                "timeout esperando respuesta Bragi del teclado Corsair".into(),
            ));
        }

        resp.truncate(read_len);
        debug!("CORSAIR RX ({read_len}B): {:02x?}", &resp[..read_len.min(16)]);
        Ok(resp)
    }

    /// Lee una propiedad Bragi (`0x08 0x02 <prop_id> 0x00`) devolviendo los bytes crudos.
    pub fn get_property_raw(&self, prop_id: u8) -> Result<Vec<u8>, DeviceError> {
        self.send_bragi(&[CMD_GET_PROPERTY, prop_id, 0x00])
    }

    /// Lee una propiedad entera u16 LE desde una respuesta Bragi.
    pub fn get_property_u16(&self, prop_id: u8) -> Result<u16, DeviceError> {
        let resp = self.get_property_raw(prop_id)?;
        parse_bragi_u16(&resp).ok_or_else(|| {
            DeviceError::Protocol(format!(
                "respuesta inválida al leer propiedad 0x{prop_id:02x}: {:02x?}",
                &resp[..resp.len().min(10)]
            ))
        })
    }

    /// Escribe una propiedad entera u16 LE (`0x08 0x01 <prop_id> 0x00 <lo> <hi>`).
    pub fn set_property_u16(&self, prop_id: u8, value: u16) -> Result<(), DeviceError> {
        let [lo, hi] = value.to_le_bytes();
        let _ = self.send_bragi(&[CMD_SET_PROPERTY, prop_id, 0x00, lo, hi])?;
        Ok(())
    }

    /// Safely opens a Bragi resource handle (read-only), reads the first chunk, and closes the handle.
    pub fn probe_resource_read(&self, resource_id: u16) -> Result<Vec<u8>, DeviceError> {
        let [lo, hi] = resource_id.to_le_bytes();
        let handle = 0x02u8;
        let _ = self.send_bragi(&[CMD_CLOSE_HANDLE, 0x01, handle]);
        let open_resp = self.send_bragi(&[CMD_OPEN_HANDLE, handle, lo, hi])?;
        // Bragi status byte is at offset 2 (0x00 = OK)
        if open_resp.len() >= 3 && open_resp[2] != 0x00 {
            let _ = self.send_bragi(&[CMD_CLOSE_HANDLE, 0x01, handle]);
            return Err(DeviceError::Protocol(format!(
                "resource 0x{resource_id:04x} open status=0x{:02x}",
                open_resp[2]
            )));
        }
        let read_res = self.send_bragi(&[CMD_READ_DATA, handle]);
        let _ = self.send_bragi(&[CMD_CLOSE_HANDLE, 0x01, handle]);
        read_res
    }

    pub fn get_brightness(&self) -> Result<u8, DeviceError> {
        let raw = self.get_property_u16(PROP_BRIGHTNESS)?;
        Ok(((raw.min(1000) as f32) / 10.0).round() as u8)
    }

    pub fn set_brightness(&self, percent: u8) -> Result<(), DeviceError> {
        let raw = (percent.min(100) as u16) * 10;
        self.set_property_u16(PROP_BRIGHTNESS, raw)
    }

    pub fn get_polling_rate(&self) -> Result<u16, DeviceError> {
        let code = self.get_property_u16(PROP_POLLING_RATE)? as u8;
        decode_polling_rate(code).ok_or_else(|| {
            DeviceError::Protocol(format!("código de polling rate desconocido: {code}"))
        })
    }

    pub fn set_polling_rate(&self, hz: u16) -> Result<(), DeviceError> {
        let code = encode_polling_rate(hz).ok_or_else(|| {
            DeviceError::Unsupported(format!(
                "polling rate no soportado: {hz} Hz (usa 125, 250, 500, 1000, 2000, 4000 u 8000)"
            ))
        })?;
        self.set_property_u16(PROP_POLLING_RATE, code as u16)
    }

    pub fn get_mode(&self) -> Result<BragiMode, DeviceError> {
        match self.get_property_u16(PROP_MODE)? {
            1 => Ok(BragiMode::Hardware),
            2 => Ok(BragiMode::Software),
            other => Err(DeviceError::Protocol(format!("modo Bragi desconocido: {other}"))),
        }
    }

    pub fn set_mode(&self, mode: BragiMode) -> Result<(), DeviceError> {
        self.set_property_u16(PROP_MODE, mode as u16)
    }

    /// Abre el canal de iluminación Bragi (`0x0022` intercalado o `0x0001` planar) y devuelve `true` si usa `0x0022`.
    pub fn open_lighting_channel(&self) -> Result<bool, DeviceError> {
        self.set_mode(BragiMode::Software)?;
        let _ = self.send_bragi(&[CMD_CLOSE_HANDLE, 0x01, HANDLE_LIGHTING]);

        let use_alt = match self.send_bragi(&[
            CMD_OPEN_HANDLE,
            HANDLE_LIGHTING,
            RESOURCE_LIGHTING_ALT[0],
            RESOURCE_LIGHTING_ALT[1],
        ]) {
            Ok(resp) => bragi_status_ok(&resp),
            Err(_) => false,
        };

        if !use_alt {
            let _ = self.send_bragi(&[CMD_CLOSE_HANDLE, 0x01, HANDLE_LIGHTING]);
            let _ = self.send_bragi(&[
                CMD_OPEN_HANDLE,
                HANDLE_LIGHTING,
                RESOURCE_LIGHTING_PLANAR[0],
                RESOURCE_LIGHTING_PLANAR[1],
            ])?;
        }

        Ok(use_alt)
    }

    pub fn close_lighting_channel(&self) {
        let _ = self.send_bragi(&[CMD_CLOSE_HANDLE, 0x01, HANDLE_LIGHTING]);
    }

    /// Escribe un frame completo de colores por LED sobre un canal ya abierto.
    pub fn write_lighting_frame(&self, leds: &[RgbColor], use_alt: bool) -> Result<(), DeviceError> {
        let payload = if use_alt {
            build_alt_frame_payload(leds)
        } else {
            build_planar_frame_payload(leds)
        };

        let total_len = (payload.len() as u32).to_le_bytes();
        let first_cap = self.packet_size.saturating_sub(7);
        let first_chunk = payload.len().min(first_cap);
        let mut first_body = Vec::with_capacity(6 + first_chunk);
        first_body.push(CMD_WRITE_DATA);
        first_body.push(HANDLE_LIGHTING);
        first_body.extend_from_slice(&total_len);
        first_body.extend_from_slice(&payload[..first_chunk]);
        let _ = self.send_bragi(&first_body)?;

        let cont_cap = self.packet_size.saturating_sub(3);
        let mut offset = first_chunk;
        while offset < payload.len() {
            let end = (offset + cont_cap).min(payload.len());
            let mut cont_body = Vec::with_capacity(2 + (end - offset));
            cont_body.push(CMD_WRITE_CONTINUE);
            cont_body.push(HANDLE_LIGHTING);
            cont_body.extend_from_slice(&payload[offset..end]);
            let _ = self.send_bragi(&cont_body)?;
            offset = end;
        }

        Ok(())
    }

    /// Aplica un color sólido a todas las teclas en modo Software.
    pub fn set_solid_color(&self, color: RgbColor) -> Result<(), DeviceError> {
        let use_alt = self.open_lighting_channel()?;
        let leds = vec![color; K70_TKL_LED_SLOTS];
        let res = self.write_lighting_frame(&leds, use_alt);
        self.close_lighting_channel();
        res
    }

    pub fn inspect(&self) -> CorsairKeyboardInfo {
        CorsairKeyboardInfo {
            identity: self.identity.clone(),
            hid_path: self.hid_path.clone(),
            packet_size: self.packet_size,
            polling_rate_hz: self.get_polling_rate().ok(),
            brightness_percent: self.get_brightness().ok(),
            mode: self.get_mode().ok(),
        }
    }
}

impl LightingCapability for CorsairBragiKeyboard {
    fn zones(&self) -> Vec<LightingZone> {
        vec![LightingZone {
            id: "all".to_string(),
            name: "Todas las teclas".to_string(),
        }]
    }

    fn set_effect(&mut self, _zone_id: &str, effect: LightingEffect) -> Result<(), DeviceError> {
        match effect {
            LightingEffect::Off => self.set_solid_color(RgbColor { r: 0, g: 0, b: 0 }),
            LightingEffect::Static(c) => self.set_solid_color(c),
            LightingEffect::Breathing { color, .. } | LightingEffect::DualPulse { color, .. } => {
                self.set_solid_color(color)
            }
            LightingEffect::ColorCycle { .. } | LightingEffect::RainbowWave { .. } => {
                self.set_mode(BragiMode::Hardware)
            }
        }
    }
}

/// Controlador de animaciones RGB para teclados Corsair Bragi apoyado en `peripherals_core::RgbAnimator`.
pub struct CorsairRgbAnimator {
    inner: RgbAnimator,
}

impl Default for CorsairRgbAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl CorsairRgbAnimator {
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
            LightingEffect::Off => {
                let kb = CorsairBragiKeyboard::open_first()?;
                kb.set_solid_color(RgbColor { r: 0, g: 0, b: 0 })
            }
            LightingEffect::Static(c) => {
                let kb = CorsairBragiKeyboard::open_first()?;
                kb.set_solid_color(c)
            }
            animated => {
                let kb = CorsairBragiKeyboard::open_first()?;
                let use_alt = kb.open_lighting_channel()?;
                let kb_cell = std::sync::Arc::new(std::sync::Mutex::new(kb));
                let kb_frame = std::sync::Arc::clone(&kb_cell);
                let kb_stop = kb_cell;

                self.inner.start_loop(
                    K70_TKL_LED_SLOTS,
                    Duration::from_millis(33),
                    animated,
                    move |frame| {
                        let guard = kb_frame
                            .lock()
                            .map_err(|_| DeviceError::Io("mutex poisoned".into()))?;
                        guard.write_lighting_frame(frame, use_alt)
                    },
                    move || {
                        if let Ok(guard) = kb_stop.lock() {
                            guard.close_lighting_channel();
                        }
                    },
                );
                Ok(())
            }
        }
    }
}

fn bragi_status_ok(resp: &[u8]) -> bool {
    // Respuesta estándar Bragi: [0x00, cmd, status, ...] donde status == 0x00 es OK
    (resp.len() >= 3 && resp[1] == CMD_OPEN_HANDLE && resp[2] == 0x00)
        || (resp.len() >= 4 && resp[2] == CMD_OPEN_HANDLE && resp[3] == 0x00)
}

fn build_alt_frame_payload(leds: &[RgbColor]) -> Vec<u8> {
    // Recurso 0x0022 (Alt Lighting): cabecera [0x12, 0x00] + RGB intercalado por LED
    let mut payload = Vec::with_capacity(2 + leds.len() * 3);
    payload.extend_from_slice(&[0x12, 0x00]);
    for c in leds {
        payload.push(c.r);
        payload.push(c.g);
        payload.push(c.b);
    }
    payload
}

fn build_planar_frame_payload(leds: &[RgbColor]) -> Vec<u8> {
    // Recurso 0x0001 (Standard Lighting): cabecera [0x00, 0x00] + plano R, plano G, plano B
    let mut payload = Vec::with_capacity(2 + leds.len() * 3);
    payload.extend_from_slice(&[0x00, 0x00]);
    for c in leds {
        payload.push(c.r);
    }
    for c in leds {
        payload.push(c.g);
    }
    for c in leds {
        payload.push(c.b);
    }
    payload
}

fn parse_bragi_u16(resp: &[u8]) -> Option<u16> {
    // Formato estándar Bragi GetProperty response:
    // [0x00, 0x02, status, val_lo, val_hi, ...] (o desplazado +1 si el kernel antepone Report ID)
    if resp.len() >= 5 && resp[1] == CMD_GET_PROPERTY && resp[2] == 0x00 {
        return Some(u16::from_le_bytes([resp[3], resp[4]]));
    }
    if resp.len() >= 6 && resp[2] == CMD_GET_PROPERTY && resp[3] == 0x00 {
        return Some(u16::from_le_bytes([resp[4], resp[5]]));
    }
    None
}

pub fn decode_polling_rate(code: u8) -> Option<u16> {
    match code {
        1 => Some(125),
        2 => Some(250),
        3 => Some(500),
        4 => Some(1000),
        5 => Some(2000),
        6 => Some(4000),
        7 => Some(8000),
        _ => None,
    }
}

pub fn encode_polling_rate(hz: u16) -> Option<u8> {
    match hz {
        125 => Some(1),
        250 => Some(2),
        500 => Some(3),
        1000 => Some(4),
        2000 => Some(5),
        4000 => Some(6),
        8000 => Some(7),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polling_rate_roundtrip_axon() {
        for hz in [125, 250, 500, 1000, 2000, 4000, 8000] {
            let code = encode_polling_rate(hz).unwrap();
            assert_eq!(decode_polling_rate(code), Some(hz));
        }
    }

    #[test]
    fn parse_bragi_property_response() {
        // Brightness 1000 (0x03e8) in Bragi response
        let resp = [0x00, 0x02, 0x00, 0xe8, 0x03, 0x00];
        assert_eq!(parse_bragi_u16(&resp), Some(1000));
    }

    #[test]
    fn planar_and_alt_lighting_payloads() {
        let c = RgbColor { r: 0x10, g: 0x80, b: 0xff };
        let leds = [c.clone(), c];
        let alt = build_alt_frame_payload(&leds);
        assert_eq!(alt, vec![0x12, 0x00, 0x10, 0x80, 0xff, 0x10, 0x80, 0xff]);

        let planar = build_planar_frame_payload(&leds);
        assert_eq!(planar, vec![0x00, 0x00, 0x10, 0x10, 0x80, 0x80, 0xff, 0xff]);
    }

    #[test]
    fn rainbow_wave_varies_across_leds() {
        let mut frame = vec![RgbColor { r: 0, g: 0, b: 0 }; 16];
        peripherals_core::render_effect_frame(
            &LightingEffect::RainbowWave { speed: 3 },
            0.5,
            &mut frame,
        );
        assert_ne!(frame[0].r, frame[10].r);
    }
}
