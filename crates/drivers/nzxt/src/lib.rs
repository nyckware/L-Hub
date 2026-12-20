//! NZXT Hue 2 / Smart Device V2 RGB controller driver (`VID 0x1e71`, e.g. `1e71:200d`).
//!
//! Protocol notes: NZXT Hue 2 / Smart Device V2 uses **GRB** byte order (`[G, R, B]`).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use hidapi::{HidApi, HidDevice};
use peripherals_core::{
    Brand, ConnectionType, DeviceError, DeviceIdentity, DeviceKind, LightingCapability,
    LightingEffect, LightingZone, RgbAnimator, RgbColor, VID_NZXT,
};
use tracing::debug;

pub const PID_SMART_DEVICE_V1: u16 = 0x1714;
pub const PID_SMART_DEVICE_V2: u16 = 0x2006;
pub const PID_RGB_FAN_CONTROLLER: u16 = 0x2009;
pub const PID_SMART_DEVICE_V2_REV2: u16 = 0x200d;
pub const PID_RGB_FAN_CONTROLLER_6CH: u16 = 0x2010;
pub const PID_RGB_FAN_CONTROLLER_GEN2: u16 = 0x2011;
pub const PID_RGB_CONTROLLER_2019: u16 = 0x2019;
pub const PID_RGB_CONTROLLER_201F: u16 = 0x201f;

const PACKET_SIZE: usize = 64;
const DIRECT_LED_COUNT: usize = 40; // Up to 40 LEDs per channel on Hue 2 / Smart Device V2

pub fn known_model_name(pid: u16) -> Option<&'static str> {
    match pid {
        PID_SMART_DEVICE_V1 => Some("NZXT Smart Device V1"),
        PID_SMART_DEVICE_V2 => Some("NZXT Smart Device V2"),
        PID_RGB_FAN_CONTROLLER => Some("NZXT RGB & Fan Controller"),
        PID_SMART_DEVICE_V2_REV2 => Some("NZXT Smart Device V2 (Rev 2)"),
        PID_RGB_FAN_CONTROLLER_6CH
        | PID_RGB_FAN_CONTROLLER_GEN2
        | PID_RGB_CONTROLLER_2019
        | PID_RGB_CONTROLLER_201F => Some("NZXT RGB & Fan Controller (Gen 2)"),
        _ => None,
    }
}

pub fn channel_mask_for_zone(zone_id: &str) -> Result<u8, DeviceError> {
    match zone_id {
        "rgb1" => Ok(0x01),
        "rgb2" => Ok(0x02),
        "all" => Ok(0x03),
        other => Err(DeviceError::Unsupported(format!(
            "unknown NZXT channel: {other} (expected rgb1, rgb2, or all)"
        ))),
    }
}

pub struct NzxtSmartDevice {
    device: HidDevice,
    identity: DeviceIdentity,
    hid_path: String,
}

impl NzxtSmartDevice {
    /// Opens an NZXT controller by its exact hidraw path (`/dev/hidrawX`).
    pub fn open_path(path: &str, pid: u16, display_name: Option<&str>) -> Result<Self, DeviceError> {
        let api = HidApi::new().map_err(|e| DeviceError::Io(e.to_string()))?;
        let c_path = std::ffi::CString::new(path)
            .map_err(|_| DeviceError::Io(format!("invalid HID path: {path}")))?;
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
            .unwrap_or_else(|| "NZXT RGB Controller".to_string());
        let identity = DeviceIdentity {
            id: format!("nzxt-{VID_NZXT:04x}-{pid:04x}-{path}"),
            vendor_id: VID_NZXT,
            product_id: pid,
            brand: Brand::Nzxt,
            name,
            kind: DeviceKind::CaseController,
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
            .find(|info| info.vendor_id() == VID_NZXT && info.usage_page() == 0xff00)
            .or_else(|| {
                api.device_list()
                    .find(|info| info.vendor_id() == VID_NZXT && info.interface_number() == 0)
            })
            .ok_or_else(|| {
                DeviceError::NotFound("Controlador NZXT (Smart Device V2 / RGB) no detectado".into())
            })?;

        let pid = target.product_id();
        let path_str = target.path().to_string_lossy().to_string();
        let name = known_model_name(pid)
            .map(str::to_string)
            .unwrap_or_else(|| {
                target
                    .product_string()
                    .unwrap_or("NZXT RGB Controller")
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
            id: format!("nzxt-{VID_NZXT:04x}-{pid:04x}"),
            vendor_id: VID_NZXT,
            product_id: pid,
            brand: Brand::Nzxt,
            name,
            kind: DeviceKind::CaseController,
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

    fn write_report(&self, buf: &[u8; PACKET_SIZE]) -> Result<(), DeviceError> {
        debug!("NZXT TX: {:02x?}", &buf[..14]);
        self.device
            .write(buf)
            .map_err(|e| DeviceError::Io(format!("NZXT write failed: {e}")))?;
        Ok(())
    }

    /// Envía un efecto hardware nativo Hue 2 (`0x28 0x03`, orden GRB).
    pub fn set_hardware_effect(
        &self,
        channel_mask: u8,
        mode: u8,
        speed: u8,
        color: &RgbColor,
    ) -> Result<(), DeviceError> {
        let buf = build_hue2_effect_packet(channel_mask, mode, speed, color);
        self.write_report(&buf)
    }

    /// Escribe un frame por LED en modo directo (`0x22 0x10`, `0x22 0x11`, `0x22 0xA0`, orden GRB).
    pub fn write_direct_frame(
        &self,
        channel_mask: u8,
        leds: &[RgbColor],
    ) -> Result<(), DeviceError> {
        // Bloque 0: LEDs 0..20
        let mut pkt0 = [0u8; PACKET_SIZE];
        pkt0[0] = 0x22;
        pkt0[1] = 0x10;
        pkt0[2] = channel_mask;
        pkt0[3] = 0x00;
        for (i, c) in leds.iter().take(20).enumerate() {
            let o = 4 + i * 3;
            pkt0[o] = c.g;
            pkt0[o + 1] = c.r;
            pkt0[o + 2] = c.b;
        }
        self.write_report(&pkt0)?;

        // Bloque 1: LEDs 20..40
        let mut pkt1 = [0u8; PACKET_SIZE];
        pkt1[0] = 0x22;
        pkt1[1] = 0x11;
        pkt1[2] = channel_mask;
        pkt1[3] = 0x00;
        for (i, c) in leds.iter().skip(20).take(20).enumerate() {
            let o = 4 + i * 3;
            pkt1[o] = c.g;
            pkt1[o + 1] = c.r;
            pkt1[o + 2] = c.b;
        }
        self.write_report(&pkt1)?;

        // Apply / latch
        let mut apply = [0u8; PACKET_SIZE];
        apply[0] = 0x22;
        apply[1] = 0xA0;
        apply[2] = channel_mask;
        apply[3] = 0x00;
        self.write_report(&apply)
    }

    /// Sets fixed PWM fan duty (0..=100%) on the selected NZXT fan channels (`channel_mask`: bit 0..2 = fans 1..3).
    pub fn set_fan_duty(&self, channel_mask: u8, duty_percent: u8) -> Result<(), DeviceError> {
        let pkt = build_fan_duty_packet(channel_mask, duty_percent);
        debug!(
            "NZXT fan duty mask=0x{:02x} duty={}%",
            channel_mask, duty_percent
        );
        self.write_report(&pkt)
    }

    /// Reads current fan RPMs (channels 1..3) from the NZXT Smart Device V2 status report.
    pub fn read_fan_rpms(&self) -> Result<Vec<u16>, DeviceError> {
        let mut req = [0u8; PACKET_SIZE];
        req[0] = 0x74;
        req[1] = 0x01;
        let _ = self.write_report(&req);

        let mut buf = [0u8; PACKET_SIZE];
        for _ in 0..6 {
            let n = self
                .device
                .read_timeout(&mut buf, 250)
                .map_err(|e| DeviceError::Io(format!("NZXT read failed: {e}")))?;
            if n >= 30 && buf[0] == 0x67 && buf[1] == 0x02 {
                let mut rpms = Vec::with_capacity(3);
                for ch in 0..3 {
                    let off = 24 + ch * 2;
                    rpms.push(u16::from_le_bytes([buf[off], buf[off + 1]]));
                }
                return Ok(rpms);
            }
        }
        Ok(vec![0, 0, 0])
    }
}

impl LightingCapability for NzxtSmartDevice {
    fn zones(&self) -> Vec<LightingZone> {
        vec![
            LightingZone {
                id: "rgb1".into(),
                name: "Canal RGB1".into(),
            },
            LightingZone {
                id: "rgb2".into(),
                name: "Canal RGB2".into(),
            },
            LightingZone {
                id: "all".into(),
                name: "Todos los canales".into(),
            },
        ]
    }

    fn set_effect(&mut self, zone_id: &str, effect: LightingEffect) -> Result<(), DeviceError> {
        let mask = channel_mask_for_zone(zone_id)?;
        match effect {
            LightingEffect::Off => {
                self.set_hardware_effect(mask, 0x00, 0x02, &RgbColor { r: 0, g: 0, b: 0 })
            }
            LightingEffect::Static(c) => self.set_hardware_effect(mask, 0x00, 0x02, &c),
            LightingEffect::Breathing { color, speed } => {
                self.set_hardware_effect(mask, 0x07, speed.saturating_sub(1).min(4), &color)
            }
            LightingEffect::ColorCycle { speed } | LightingEffect::RainbowWave { speed } => self
                .set_hardware_effect(
                    mask,
                    0x02,
                    speed.saturating_sub(1).min(4),
                    &RgbColor { r: 0, g: 0, b: 0 },
                ),
            LightingEffect::DualPulse { color, speed } => {
                self.set_hardware_effect(mask, 0x06, speed.saturating_sub(1).min(4), &color)
            }
        }
    }
}

/// Controlador RGB unificado para NZXT Smart Device V2:
/// usa efectos hardware nativos para Static/Off/Breathing/Rainbow y `RgbAnimator` en modo Direct
/// (`0x22`) para efectos por software como `DualPulse` o `ColorCycle`.
pub struct NzxtRgbAnimator {
    inner: RgbAnimator,
}

impl Default for NzxtRgbAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl NzxtRgbAnimator {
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
        let mask = channel_mask_for_zone(zone_id)?;

        match effect {
            LightingEffect::ColorCycle { .. } | LightingEffect::DualPulse { .. } => {
                let dev = NzxtSmartDevice::open_first()?;
                let dev_arc = Arc::new(Mutex::new(dev));
                self.inner.start_loop(
                    DIRECT_LED_COUNT,
                    Duration::from_millis(33),
                    effect,
                    move |frame| {
                        let guard = dev_arc
                            .lock()
                            .map_err(|_| DeviceError::Io("mutex poisoned".into()))?;
                        guard.write_direct_frame(mask, frame)
                    },
                    || {},
                );
                Ok(())
            }
            native => {
                let mut dev = NzxtSmartDevice::open_first()?;
                dev.set_effect(zone_id, native)
            }
        }
    }
}

pub fn build_hue2_effect_packet(
    channel_mask: u8,
    mode: u8,
    speed: u8,
    color: &RgbColor,
) -> [u8; PACKET_SIZE] {
    let mut buf = [0u8; PACKET_SIZE];
    buf[0] = 0x28; // Report ID: Hue 2 lighting config
    buf[1] = 0x03; // Subcmd: Set effect
    buf[2] = channel_mask;
    buf[3] = 0x00;
    buf[4] = mode;
    buf[5] = speed.min(4);
    buf[6] = 0x00; // Direction: forward
    buf[7] = 0x01; // 1 color
    // Orden GRB propio de NZXT Hue 2
    buf[8] = color.g;
    buf[9] = color.r;
    buf[10] = color.b;
    buf
}

pub fn build_fan_duty_packet(channel_mask: u8, duty_percent: u8) -> [u8; PACKET_SIZE] {
    let mut buf = [0u8; PACKET_SIZE];
    let clamped = duty_percent.min(100);
    buf[0] = 0x62; // Report ID: Fan control
    buf[1] = 0x01; // Subcmd: Fixed duty
    buf[2] = channel_mask;
    buf[3] = clamped;
    buf[4] = clamped;
    buf[5] = clamped;
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hue2_packet_uses_grb_order() {
        let pkt = build_hue2_effect_packet(
            0x01,
            0x00,
            2,
            &RgbColor {
                r: 0xAA,
                g: 0xBB,
                b: 0xCC,
            },
        );
        assert_eq!(pkt[0], 0x28);
        assert_eq!(pkt[1], 0x03);
        assert_eq!(pkt[2], 0x01);
        assert_eq!([pkt[8], pkt[9], pkt[10]], [0xBB, 0xAA, 0xCC]);
    }

    #[test]
    fn fan_duty_packet_clamps_and_targets_channels() {
        let pkt = build_fan_duty_packet(0x07, 120);
        assert_eq!(pkt[0], 0x62);
        assert_eq!(pkt[1], 0x01);
        assert_eq!(pkt[2], 0x07);
        assert_eq!([pkt[3], pkt[4], pkt[5]], [100, 100, 100]);
    }
}
