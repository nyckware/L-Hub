//! Clean-room Logitech HID++ 2.0 driver for Logitech G gaming mice & receivers.
//!
//! Standard HID++ 2.0 protocol:
//! - Long report (20 bytes): `[0x11, dev_idx, feature_idx, (func << 4) | sw_id, params...]`
//! - `dev_idx = 0xFF` for direct wired USB; `0x01..0x06` for Lightspeed/Unifying/Bolt receivers.
//! - Dynamic feature index resolution via Root Feature (`0x0000`, function `0x00`).

use std::ffi::CString;

use hidapi::{HidApi, HidDevice};
use peripherals_core::{DeviceError, LightingEffect, RgbColor};
use tracing::debug;

pub const REPORT_ID_LONG: u8 = 0x11;
const LONG_REPORT_LEN: usize = 20;
const SW_ID: u8 = 0x0A;
const TIMEOUT_MS: i32 = 400;

// Standard HID++ 2.0 feature IDs
pub const FEAT_ROOT: u16 = 0x0000;
pub const FEAT_BATTERY_STATUS: u16 = 0x1000;
pub const FEAT_UNIFIED_BATTERY: u16 = 0x1004;
pub const FEAT_ADJUSTABLE_DPI: u16 = 0x2201;
pub const FEAT_REPORT_RATE: u16 = 0x8060;
pub const FEAT_EXTENDED_REPORT_RATE: u16 = 0x8061;
pub const FEAT_COLOR_LED_EFFECTS: u16 = 0x8070;
pub const FEAT_RGB_EFFECTS: u16 = 0x8071;

#[derive(Debug, Clone)]
pub struct HidppDeviceInfo {
    pub hid_path: String,
    pub device_index: u8,
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub current_dpi: Option<u16>,
    pub polling_rate_hz: Option<u16>,
}

pub struct LogitechHidppDevice {
    device: HidDevice,
    hid_path: String,
    device_index: u8,
}

impl LogitechHidppDevice {
    pub fn open_path(path: &str, wireless_receiver: bool) -> Result<Self, DeviceError> {
        let api = HidApi::new().map_err(|e| DeviceError::Io(e.to_string()))?;
        let c_path = CString::new(path)
            .map_err(|_| DeviceError::Io(format!("invalid HID path: {path}")))?;
        let device = api.open_path(&c_path).map_err(|e| {
            let msg = e.to_string();
            if msg.contains("Permission denied") || msg.contains("os error 13") {
                DeviceError::PermissionDenied(path.to_string())
            } else {
                DeviceError::Io(msg)
            }
        })?;

        // 0x01 for the first Lightspeed/Unifying receiver slot, 0xFF for direct USB
        let device_index = if wireless_receiver { 0x01 } else { 0xFF };

        Ok(Self {
            device,
            hid_path: path.to_string(),
            device_index,
        })
    }

    /// Sends a 20-byte HID++ 2.0 long report and returns the matching response.
    pub fn request(
        &self,
        feature_idx: u8,
        function_id: u8,
        params: &[u8],
    ) -> Result<[u8; LONG_REPORT_LEN], DeviceError> {
        let pkt = build_hidpp_long_packet(self.device_index, feature_idx, function_id, params);
        debug!("HID++ TX: {:02x?}", &pkt[..10]);
        self.device
            .write(&pkt)
            .map_err(|e| DeviceError::Io(format!("HID++ write failed: {e}")))?;

        let mut resp = [0u8; LONG_REPORT_LEN];
        for _ in 0..4 {
            let n = self
                .device
                .read_timeout(&mut resp, TIMEOUT_MS)
                .map_err(|e| DeviceError::Io(format!("HID++ read failed: {e}")))?;
            if n == 0 {
                return Err(DeviceError::Protocol("HID++ 2.0 read timeout".into()));
            }
            // Ignore async events that do not match our request; 0x8F = HID++ 1.0 error (e.g. device offline)
            if resp[2] == 0x8F {
                return Err(DeviceError::Protocol(format!(
                    "HID++ 1.0 error code 0x{:02x}",
                    resp[5]
                )));
            }
            if resp[2] == 0xFF && (resp[4] & 0x0F) == SW_ID {
                return Err(DeviceError::Protocol(format!(
                    "HID++ 2.0 error code 0x{:02x}",
                    resp[5]
                )));
            }
            // Match by feature_idx + SW_ID (hid-logitech-dj rewrites resp[1] from 0xFF to the real slot 1..6)
            if resp[2] == feature_idx && (resp[3] & 0x0F) == SW_ID {
                debug!("HID++ RX: {:02x?}", &resp[..n.min(12)]);
                return Ok(resp);
            }
        }
        Err(DeviceError::Protocol("no se recibió respuesta HID++ 2.0".into()))
    }

    /// Checks whether the paired/connected HID++ 2.0 device is currently awake and reachable
    /// via Root `getProtocolVersion` (`0x0000`, func `0x01`), trying both 20-byte long (`0x11`)
    /// and 7-byte short (`0x10`) HID++ reports.
    pub fn is_online(&self) -> bool {
        if self.request(0x00, 0x01, &[0x00, 0x00, 0xAA]).is_ok() {
            return true;
        }
        // Fallback: 7-byte HID++ short ping (Report ID 0x10) used by some Nano/Unifying devices
        let short_pkt = [0x10, self.device_index, 0x00, (0x01 << 4) | SW_ID, 0x00, 0x00, 0xAA];
        if self.device.write(&short_pkt).is_err() {
            return false;
        }
        let mut resp = [0u8; LONG_REPORT_LEN];
        for _ in 0..4 {
            match self.device.read_timeout(&mut resp, TIMEOUT_MS) {
                Ok(n) if n >= 7 => {
                    if resp[2] == 0x8F || (resp[2] == 0xFF && (resp[4] & 0x0F) == SW_ID) {
                        return false;
                    }
                    if resp[2] == 0x00 && (resp[3] & 0x0F) == SW_ID {
                        return true;
                    }
                }
                _ => return false,
            }
        }
        false
    }

    /// Resuelve el índice dinámico de una feature HID++ 2.0 usando Root Feature (`0x0000`).
    pub fn resolve_feature(&self, feature_id: u16) -> Option<u8> {
        let [hi, lo] = feature_id.to_be_bytes();
        let resp = self.request(0x00, 0x00, &[hi, lo, 0x00]).ok()?;
        let idx = resp[4];
        if idx == 0 { None } else { Some(idx) }
    }

    pub fn read_battery(&self) -> Option<(u8, bool)> {
        if let Some(idx) = self.resolve_feature(FEAT_UNIFIED_BATTERY) {
            if let Ok(resp) = self.request(idx, 0x01, &[]) {
                let level = resp[4].min(100);
                let charging = matches!(resp[6], 1 | 2);
                return Some((level, charging));
            }
        }
        if let Some(idx) = self.resolve_feature(FEAT_BATTERY_STATUS) {
            if let Ok(resp) = self.request(idx, 0x00, &[]) {
                let level = resp[4].min(100);
                let charging = matches!(resp[6], 1 | 2);
                return Some((level, charging));
            }
        }
        None
    }

    pub fn read_dpi(&self) -> Option<u16> {
        let idx = self.resolve_feature(FEAT_ADJUSTABLE_DPI)?;
        let resp = self.request(idx, 0x02, &[0x00]).ok()?;
        let dpi = u16::from_be_bytes([resp[5], resp[6]]);
        if dpi > 0 { Some(dpi) } else { None }
    }

    pub fn set_dpi(&self, dpi: u16) -> Result<(), DeviceError> {
        let idx = self.resolve_feature(FEAT_ADJUSTABLE_DPI).ok_or_else(|| {
            DeviceError::Unsupported("feature HID++ DPI (0x2201) no soportada".into())
        })?;
        let [hi, lo] = dpi.clamp(100, 32_000).to_be_bytes();
        let _ = self.request(idx, 0x03, &[0x00, hi, lo])?;
        Ok(())
    }

    pub fn read_polling_rate(&self) -> Option<u16> {
        if let Some(idx) = self.resolve_feature(FEAT_REPORT_RATE) {
            if let Ok(resp) = self.request(idx, 0x01, &[]) {
                let ms = resp[4];
                if ms > 0 {
                    return Some(1000 / ms as u16);
                }
            }
        }
        if let Some(idx) = self.resolve_feature(FEAT_EXTENDED_REPORT_RATE) {
            if let Ok(resp) = self.request(idx, 0x01, &[]) {
                return match resp[4] {
                    0 => Some(1000),
                    1 => Some(500),
                    2 => Some(250),
                    3 => Some(125),
                    _ => None,
                };
            }
        }
        None
    }

    pub fn set_polling_rate(&self, hz: u16) -> Result<(), DeviceError> {
        if let Some(idx) = self.resolve_feature(FEAT_REPORT_RATE) {
            let ms = match hz {
                1000 => 1,
                500 => 2,
                250 => 4,
                125 => 8,
                _ => {
                    return Err(DeviceError::Unsupported(format!(
                        "polling rate no soportado: {hz} Hz"
                    )));
                }
            };
            let _ = self.request(idx, 0x02, &[ms])?;
            return Ok(());
        }
        Err(DeviceError::Unsupported(
            "feature HID++ Report Rate no soportada".into(),
        ))
    }

    pub fn set_rgb_effect(&self, effect: LightingEffect) -> Result<(), DeviceError> {
        let idx = self
            .resolve_feature(FEAT_RGB_EFFECTS)
            .or_else(|| self.resolve_feature(FEAT_COLOR_LED_EFFECTS))
            .ok_or_else(|| {
                DeviceError::Unsupported("feature HID++ RGB (0x8070/0x8071) no soportada".into())
            })?;

        let (mode, color, period_ms): (u8, RgbColor, u16) = match effect {
            LightingEffect::Off => (0x00, RgbColor { r: 0, g: 0, b: 0 }, 0),
            LightingEffect::Static(c) => (0x01, c, 0),
            LightingEffect::ColorCycle { speed } | LightingEffect::RainbowWave { speed } => {
                let ms = 12_000u16.saturating_sub((speed.min(5) as u16) * 2000).max(1500);
                (0x03, RgbColor { r: 0, g: 0, b: 0 }, ms)
            }
            LightingEffect::Breathing { color, speed }
            | LightingEffect::DualPulse { color, speed } => {
                let ms = 6_000u16.saturating_sub((speed.min(5) as u16) * 900).max(1000);
                (0x0A, color, ms)
            }
        };

        let [p_hi, p_lo] = period_ms.to_be_bytes();
        // Aplicar a zona 0 (logo) y zona 1 (primaria) si existen
        for zone in [0x00u8, 0x01u8] {
            let _ = self.request(
                idx,
                0x01,
                &[zone, mode, color.r, color.g, color.b, p_hi, p_lo, 0x00, 0x64],
            );
        }
        Ok(())
    }

    pub fn inspect(&self) -> HidppDeviceInfo {
        let (battery_percent, charging) = match self.read_battery() {
            Some((pct, chg)) => (Some(pct), chg),
            None => (None, false),
        };
        HidppDeviceInfo {
            hid_path: self.hid_path.clone(),
            device_index: self.device_index,
            battery_percent,
            charging,
            current_dpi: self.read_dpi(),
            polling_rate_hz: self.read_polling_rate(),
        }
    }
}

pub fn build_hidpp_long_packet(
    device_index: u8,
    feature_idx: u8,
    function_id: u8,
    params: &[u8],
) -> [u8; LONG_REPORT_LEN] {
    let mut pkt = [0u8; LONG_REPORT_LEN];
    pkt[0] = REPORT_ID_LONG;
    pkt[1] = device_index;
    pkt[2] = feature_idx;
    pkt[3] = ((function_id & 0x0F) << 4) | (SW_ID & 0x0F);
    let n = params.len().min(LONG_REPORT_LEN - 4);
    pkt[4..4 + n].copy_from_slice(&params[..n]);
    pkt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_hidpp20_root_query() {
        let pkt = build_hidpp_long_packet(0xFF, 0x00, 0x00, &[0x22, 0x01, 0x00]);
        assert_eq!(pkt[0], 0x11);
        assert_eq!(pkt[1], 0xFF);
        assert_eq!(pkt[2], 0x00);
        assert_eq!(pkt[3], SW_ID);
        assert_eq!([pkt[4], pkt[5]], [0x22, 0x01]);
    }
}
