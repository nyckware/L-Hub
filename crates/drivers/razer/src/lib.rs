//! Clean-room Razer 90-byte USB HID Feature Report driver (mice & keyboards).
//!
//! Standard Razer report layout (90 bytes + Report ID 0x00 = 91 bytes in hidapi):
//! - Byte 0: status (`0x00` on send; `0x02` success on response)
//! - Byte 1: transaction_id (`0x1F` / `0x3F` / `0xFF`)
//! - Bytes 2..4: remaining_packets (u16 BE)
//! - Byte 4: protocol_type (`0x00`)
//! - Byte 5: data_size
//! - Byte 6: command_class
//! - Byte 7: command_id
//! - Bytes 8..88: arguments (80 bytes)
//! - Byte 88: XOR checksum of `bytes[2..88]`
//! - Byte 89: reserved (`0x00`)

use std::ffi::CString;
use std::thread;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};
use peripherals_core::{DeviceError, LightingEffect};
use tracing::debug;

const RAZER_REPORT_LEN: usize = 90;

#[derive(Debug, Clone)]
pub struct RazerDeviceInfo {
    pub hid_path: String,
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub dpi: Option<u16>,
    pub polling_rate_hz: Option<u16>,
}

pub struct RazerHidDevice {
    device: HidDevice,
    hid_path: String,
    transaction_id: u8,
}

impl RazerHidDevice {
    pub fn open_path(path: &str) -> Result<Self, DeviceError> {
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

        Ok(Self {
            device,
            hid_path: path.to_string(),
            transaction_id: 0x1F,
        })
    }

    fn send_with_tx_id(
        &self,
        tx_id: u8,
        command_class: u8,
        command_id: u8,
        args: &[u8],
    ) -> Result<[u8; RAZER_REPORT_LEN], DeviceError> {
        let report = build_razer_report(tx_id, command_class, command_id, args);
        let mut tx = [0u8; RAZER_REPORT_LEN + 1];
        tx[0] = 0x00; // Report ID
        tx[1..].copy_from_slice(&report);

        debug!(
            "RAZER TX tid=0x{:02x} cls=0x{:02x} cmd=0x{:02x}",
            tx_id, command_class, command_id
        );
        self.device
            .send_feature_report(&tx)
            .map_err(|e| DeviceError::Io(format!("Razer send_feature_report failed: {e}")))?;

        thread::sleep(Duration::from_millis(12));

        let mut rx = [0u8; RAZER_REPORT_LEN + 1];
        rx[0] = 0x00;
        let n = self
            .device
            .get_feature_report(&mut rx)
            .map_err(|e| DeviceError::Io(format!("Razer get_feature_report failed: {e}")))?;

        if n < RAZER_REPORT_LEN {
            return Err(DeviceError::Protocol(format!(
                "incomplete Razer response ({n} bytes)"
            )));
        }

        let mut resp = [0u8; RAZER_REPORT_LEN];
        resp.copy_from_slice(&rx[1..1 + RAZER_REPORT_LEN]);
        Ok(resp)
    }

    pub fn send_command(
        &self,
        command_class: u8,
        command_id: u8,
        args: &[u8],
    ) -> Result<[u8; RAZER_REPORT_LEN], DeviceError> {
        let resp = self.send_with_tx_id(self.transaction_id, command_class, command_id, args)?;
        // Status 0x02 = command succeeded; newer 2023+ Razer devices use transaction_id 0x3F
        if resp[0] == 0x02 || self.transaction_id == 0x3F {
            return Ok(resp);
        }
        self.send_with_tx_id(0x3F, command_class, command_id, args)
    }

    pub fn read_battery(&self) -> Option<(u8, bool)> {
        let resp = self.send_command(0x07, 0x80, &[0x00, 0x00]).ok()?;
        let raw = resp[9];
        let pct = ((raw as f32 / 255.0) * 100.0).round().clamp(0.0, 100.0) as u8;
        let charging = self
            .send_command(0x07, 0x84, &[0x00, 0x00])
            .ok()
            .map(|r| r[9] != 0)
            .unwrap_or(false);
        Some((pct, charging))
    }

    pub fn read_dpi(&self) -> Option<u16> {
        let resp = self.send_command(0x04, 0x85, &[0x00; 7]).ok()?;
        let dpi_x = u16::from_be_bytes([resp[9], resp[10]]);
        if dpi_x > 0 { Some(dpi_x) } else { None }
    }

    pub fn set_dpi(&self, dpi: u16) -> Result<(), DeviceError> {
        let clamped = dpi.clamp(100, 30_000);
        let [hi, lo] = clamped.to_be_bytes();
        // varstore=0x01, dpi_x (u16 BE), dpi_y (u16 BE), reserved 2 bytes
        let _ = self.send_command(0x04, 0x05, &[0x01, hi, lo, hi, lo, 0x00, 0x00])?;
        Ok(())
    }

    pub fn read_polling_rate(&self) -> Option<u16> {
        let resp = self.send_command(0x00, 0x85, &[0x00]).ok()?;
        decode_razer_poll_rate(resp[8])
    }

    pub fn set_polling_rate(&self, hz: u16) -> Result<(), DeviceError> {
        let code = encode_razer_poll_rate(hz).ok_or_else(|| {
            DeviceError::Unsupported(format!("polling rate Razer no soportado: {hz} Hz"))
        })?;
        let _ = self.send_command(0x00, 0x05, &[code])?;
        Ok(())
    }

    /// Applies Chroma RGB effects using Extended Matrix Effect (`class 0x0F, cmd 0x02`),
    /// with automatic fallback to Backlight LED (`0x05`) and Standard Matrix (`class 0x03, cmd 0x0A`)
    /// for older Razer hardware.
    pub fn set_chroma_effect(&self, effect: LightingEffect) -> Result<(), DeviceError> {
        let build_ext = |led_id: u8| -> Vec<u8> {
            match &effect {
                LightingEffect::Off => vec![0x01, led_id, 0x00, 0x00, 0x00, 0x00],
                LightingEffect::Static(c) => {
                    vec![0x01, led_id, 0x01, 0x00, 0x00, 0x01, c.r, c.g, c.b]
                }
                LightingEffect::Breathing { color, .. }
                | LightingEffect::DualPulse { color, .. } => {
                    vec![0x01, led_id, 0x02, 0x01, 0x00, 0x01, color.r, color.g, color.b]
                }
                LightingEffect::ColorCycle { .. } => vec![0x01, led_id, 0x03, 0x00, 0x00, 0x00],
                LightingEffect::RainbowWave { .. } => vec![0x01, led_id, 0x04, 0x01, 0x28, 0x00],
            }
        };

        // 1. Extended Matrix on LED 0x00 (all zones)
        if let Ok(resp) = self.send_command(0x0F, 0x02, &build_ext(0x00)) {
            if resp[0] == 0x02 {
                return Ok(());
            }
        }
        // 2. Extended Matrix on LED 0x05 (backlight)
        if let Ok(resp) = self.send_command(0x0F, 0x02, &build_ext(0x05)) {
            if resp[0] == 0x02 {
                return Ok(());
            }
        }
        // 3. Fallback: Standard Matrix Effect (class 0x03, cmd 0x0A)
        let std_args: Vec<u8> = match &effect {
            LightingEffect::Off => vec![0x00],
            LightingEffect::Static(c) => vec![0x06, c.r, c.g, c.b],
            LightingEffect::Breathing { color, .. } | LightingEffect::DualPulse { color, .. } => {
                vec![0x03, 0x01, color.r, color.g, color.b]
            }
            LightingEffect::ColorCycle { .. } => vec![0x04],
            LightingEffect::RainbowWave { .. } => vec![0x01, 0x01],
        };
        let _ = self.send_command(0x03, 0x0A, &std_args)?;
        Ok(())
    }

    pub fn inspect(&self) -> RazerDeviceInfo {
        let (battery_percent, charging) = match self.read_battery() {
            Some((p, c)) => (Some(p), c),
            None => (None, false),
        };
        RazerDeviceInfo {
            hid_path: self.hid_path.clone(),
            battery_percent,
            charging,
            dpi: self.read_dpi(),
            polling_rate_hz: self.read_polling_rate(),
        }
    }
}

pub fn build_razer_report(
    transaction_id: u8,
    command_class: u8,
    command_id: u8,
    args: &[u8],
) -> [u8; RAZER_REPORT_LEN] {
    let mut report = [0u8; RAZER_REPORT_LEN];
    let data_size = args.len().min(80);
    report[0] = 0x00;
    report[1] = transaction_id;
    report[5] = data_size as u8;
    report[6] = command_class;
    report[7] = command_id;
    report[8..8 + data_size].copy_from_slice(&args[..data_size]);
    report[88] = compute_razer_crc(&report);
    report
}

pub fn compute_razer_crc(report: &[u8; RAZER_REPORT_LEN]) -> u8 {
    let mut crc = 0u8;
    for &b in &report[2..88] {
        crc ^= b;
    }
    crc
}

fn decode_razer_poll_rate(code: u8) -> Option<u16> {
    match code {
        0x01 => Some(1000),
        0x02 => Some(500),
        0x08 => Some(125),
        _ => None,
    }
}

fn encode_razer_poll_rate(hz: u16) -> Option<u8> {
    match hz {
        1000 => Some(0x01),
        500 => Some(0x02),
        125 => Some(0x08),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn razer_report_checksum_is_xor_of_bytes_2_to_87() {
        let rep = build_razer_report(0x1F, 0x0F, 0x02, &[0x01, 0x00, 0x01, 0x00, 0x00, 0x01, 0xFF, 0x00, 0x80]);
        let expected_crc = rep[2..88].iter().fold(0u8, |acc, &b| acc ^ b);
        assert_eq!(rep[88], expected_crc);
        assert_eq!(rep[5], 9);
        assert_eq!(rep[6], 0x0F);
        assert_eq!(rep[7], 0x02);
    }

    #[test]
    fn razer_poll_rate_roundtrip() {
        for hz in [125, 500, 1000] {
            let code = encode_razer_poll_rate(hz).unwrap();
            assert_eq!(decode_razer_poll_rate(code), Some(hz));
        }
    }
}
