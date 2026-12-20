//! Safe SMBus / I2C RGB RAM driver for ENE DRAM controllers (G.Skill Trident Z RGB / Neo / Royal).
//!
//! Strict safety guarantees:
//! - Only scans chipset SMBus adapters (`PIIX4` / `I801` / `SMBus`), ignoring GPU DDC buses.
//! - Only probes addresses `0x70..=0x77` (NEVER `0x50..=0x57` where SPD/XMP EEPROMs live).
//! - Only enables writes if registers `0x1000..=0x100F` return a valid ENE signature (`AUMA0-` or `DIMM_LED`).

use std::fs::{self, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use peripherals_core::{DeviceError, LightingEffect, RgbAnimator, RgbColor};
use tracing::debug;

// Linux I2C / SMBus ioctl constants
const I2C_SLAVE: libc::c_ulong = 0x0703;
const I2C_SMBUS: libc::c_ulong = 0x0720;
const I2C_SMBUS_READ: u8 = 1;
const I2C_SMBUS_WRITE: u8 = 0;
const I2C_SMBUS_BYTE_DATA: u32 = 2;
const I2C_SMBUS_WORD_DATA: u32 = 3;

// ENE DRAM SMBus commands & registers
const ENE_CMD_SET_REG: u8 = 0x00;
const ENE_CMD_WRITE_BYTE: u8 = 0x01;
const ENE_CMD_READ_BYTE: u8 = 0x81;

const ENE_REG_DEVICE_NAME: u16 = 0x1000;
const ENE_REG_LED_COUNT: u16 = 0x1C02;
const ENE_REG_COLORS_DIRECT: u16 = 0x8000;
const ENE_REG_COLORS_EFFECT: u16 = 0x8010;
const ENE_REG_DIRECT: u16 = 0x8020;
const ENE_REG_MODE: u16 = 0x8021;
const ENE_REG_SPEED: u16 = 0x8022;
const ENE_REG_APPLY: u16 = 0x80A0;

#[repr(C)]
union I2cSmbusData {
    byte: u8,
    word: u16,
    block: [u8; 34],
}

#[repr(C)]
struct I2cSmbusIoctlData {
    read_write: u8,
    command: u8,
    size: u32,
    data: *mut I2cSmbusData,
}

#[derive(Debug, Clone)]
pub struct RamStickInfo {
    pub bus_index: u32,
    pub bus_name: String,
    pub address: u8,
    pub firmware_name: String,
    pub led_count: usize,
}

pub struct EneRamController {
    sticks: Vec<RamStickInfo>,
}

impl EneRamController {
    /// Safely discovers (read-only) all ENE/Trident Z RAM modules on chipset SMBus adapters.
    pub fn discover() -> Vec<RamStickInfo> {
        let mut found = Vec::new();

        for (bus_idx, bus_name, dev_path) in list_smbus_adapters() {
            let Ok(file) = OpenOptions::new().read(true).write(true).open(&dev_path) else {
                debug!("Failed to open {} (check modprobe i2c-dev and udev rules)", dev_path.display());
                continue;
            };

            // Probe exclusively 0x70..=0x77 (never 0x50..=0x57 SPD EEPROMs)
            for addr in 0x70u8..=0x77u8 {
                if select_slave(&file, addr).is_err() {
                    continue;
                }
                if let Some(fw) = read_ene_signature(&file) {
                    if is_valid_ene_signature(&fw) {
                        let led_count = ene_read_byte(&file, ENE_REG_LED_COUNT)
                            .ok()
                            .map(|v| v as usize)
                            .filter(|&n| (1..=16).contains(&n))
                            .unwrap_or(5);
                        found.push(RamStickInfo {
                            bus_index: bus_idx,
                            bus_name: bus_name.clone(),
                            address: addr,
                            firmware_name: fw,
                            led_count,
                        });
                    }
                }
            }
        }

        found
    }

    pub fn open_all() -> Result<Self, DeviceError> {
        let sticks = Self::discover();
        if sticks.is_empty() {
            return Err(DeviceError::NotFound(
                "No se detectaron memorias RAM RGB (Trident Z / ENE) en /dev/i2c-* (verifica `sudo modprobe i2c-dev` y reglas udev)"
                    .into(),
            ));
        }
        Ok(Self { sticks })
    }

    pub fn sticks(&self) -> &[RamStickInfo] {
        &self.sticks
    }

    /// Aplica un efecto hardware nativo a todos los módulos detectados.
    pub fn set_hardware_effect(
        &self,
        mode: u8,
        speed: u8,
        color: &RgbColor,
    ) -> Result<(), DeviceError> {
        for stick in &self.sticks {
            let file = open_stick(stick)?;
            ene_write_byte(&file, ENE_REG_DIRECT, 0x00)?;
            ene_write_byte(&file, ENE_REG_MODE, mode)?;
            ene_write_byte(&file, ENE_REG_SPEED, encode_ene_speed(speed))?;
            for led in 0..stick.led_count {
                let base = ENE_REG_COLORS_EFFECT + (led as u16) * 3;
                ene_write_byte(&file, base, color.r)?;
                ene_write_byte(&file, base + 1, color.g)?;
                ene_write_byte(&file, base + 2, color.b)?;
            }
            ene_write_byte(&file, ENE_REG_APPLY, 0x01)?;
        }
        Ok(())
    }

    /// Escribe un frame en modo Direct (`0x8020 = 1`, `0x8000..`) a todos los módulos.
    pub fn write_direct_frame(&self, leds: &[RgbColor]) -> Result<(), DeviceError> {
        let mut cursor = 0usize;
        for stick in &self.sticks {
            let file = open_stick(stick)?;
            ene_write_byte(&file, ENE_REG_DIRECT, 0x01)?;
            for led in 0..stick.led_count {
                let col = leds
                    .get(cursor)
                    .or_else(|| leds.first())
                    .cloned()
                    .unwrap_or(RgbColor { r: 0, g: 0, b: 0 });
                let base = ENE_REG_COLORS_DIRECT + (led as u16) * 3;
                ene_write_byte(&file, base, col.r)?;
                ene_write_byte(&file, base + 1, col.g)?;
                ene_write_byte(&file, base + 2, col.b)?;
                cursor += 1;
            }
            ene_write_byte(&file, ENE_REG_APPLY, 0x01)?;
        }
        Ok(())
    }
}

/// Controlador RGB unificado para memorias RAM Trident Z (ENE DRAM).
pub struct RamRgbAnimator {
    inner: RgbAnimator,
}

impl Default for RamRgbAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl RamRgbAnimator {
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
        let ctrl = EneRamController::open_all()?;

        match effect {
            LightingEffect::Off => {
                ctrl.set_hardware_effect(0x00, 3, &RgbColor { r: 0, g: 0, b: 0 })
            }
            LightingEffect::Static(c) => ctrl.set_hardware_effect(0x01, 3, &c),
            LightingEffect::Breathing { color, speed } => {
                ctrl.set_hardware_effect(0x02, speed, &color)
            }
            LightingEffect::ColorCycle { speed } => {
                ctrl.set_hardware_effect(0x04, speed, &RgbColor { r: 0, g: 0, b: 0 })
            }
            LightingEffect::RainbowWave { speed } => {
                ctrl.set_hardware_effect(0x05, speed, &RgbColor { r: 0, g: 0, b: 0 })
            }
            LightingEffect::DualPulse { .. } => {
                let total_leds: usize = ctrl.sticks().iter().map(|s| s.led_count).sum();
                let ctrl_arc = Arc::new(Mutex::new(ctrl));
                self.inner.start_loop(
                    total_leds.max(5),
                    Duration::from_millis(80), // ~12 FPS amigable con el bus SMBus
                    effect,
                    move |frame| {
                        let guard = ctrl_arc
                            .lock()
                            .map_err(|_| DeviceError::Io("mutex poisoned".into()))?;
                        guard.write_direct_frame(frame)
                    },
                    || {},
                );
                Ok(())
            }
        }
    }
}

fn list_smbus_adapters() -> Vec<(u32, String, PathBuf)> {
    let mut adapters = Vec::new();
    let base_dir = if std::path::Path::new("/sys/class/i2c-dev").exists() {
        "/sys/class/i2c-dev"
    } else {
        "/sys/class/i2c-adapter"
    };
    let Ok(entries) = fs::read_dir(base_dir) else {
        return adapters;
    };

    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_string();
        let Some(num_str) = fname.strip_prefix("i2c-") else {
            continue;
        };
        let Ok(idx) = num_str.parse::<u32>() else {
            continue;
        };
        let name = fs::read_to_string(entry.path().join("name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let lower = name.to_lowercase();
        // Filtrar estrictamente a buses SMBus del chipset (nunca DDC/GPU/DP)
        if lower.contains("smbus") || lower.contains("piix4") || lower.contains("i801") {
            let dev_path = PathBuf::from(format!("/dev/i2c-{idx}"));
            if dev_path.exists() {
                adapters.push((idx, name, dev_path));
            }
        }
    }

    adapters.sort_by_key(|(idx, _, _)| *idx);
    adapters
}

fn open_stick(stick: &RamStickInfo) -> Result<File, DeviceError> {
    let path = format!("/dev/i2c-{}", stick.bus_index);
    let file = OpenOptions::new().read(true).write(true).open(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            DeviceError::PermissionDenied(path)
        } else {
            DeviceError::Io(e.to_string())
        }
    })?;
    select_slave(&file, stick.address)?;
    Ok(file)
}

fn select_slave(file: &File, addr: u8) -> Result<(), DeviceError> {
    let ret = unsafe { libc::ioctl(file.as_raw_fd(), I2C_SLAVE, addr as libc::c_ulong) };
    if ret < 0 {
        return Err(DeviceError::Io(format!(
            "ioctl I2C_SLAVE 0x{addr:02x} failed: {}",
            std::io::Error::last_os_error()
        )));
    }
    Ok(())
}

fn smbus_write_word(file: &File, cmd: u8, word: u16) -> Result<(), DeviceError> {
    let mut data = I2cSmbusData { word };
    let mut args = I2cSmbusIoctlData {
        read_write: I2C_SMBUS_WRITE,
        command: cmd,
        size: I2C_SMBUS_WORD_DATA,
        data: &mut data,
    };
    let ret = unsafe { libc::ioctl(file.as_raw_fd(), I2C_SMBUS, &mut args) };
    if ret < 0 {
        return Err(DeviceError::Io(std::io::Error::last_os_error().to_string()));
    }
    Ok(())
}

fn smbus_write_byte(file: &File, cmd: u8, byte: u8) -> Result<(), DeviceError> {
    let mut data = I2cSmbusData { byte };
    let mut args = I2cSmbusIoctlData {
        read_write: I2C_SMBUS_WRITE,
        command: cmd,
        size: I2C_SMBUS_BYTE_DATA,
        data: &mut data,
    };
    let ret = unsafe { libc::ioctl(file.as_raw_fd(), I2C_SMBUS, &mut args) };
    if ret < 0 {
        return Err(DeviceError::Io(std::io::Error::last_os_error().to_string()));
    }
    Ok(())
}

fn smbus_read_byte(file: &File, cmd: u8) -> Result<u8, DeviceError> {
    let mut data = I2cSmbusData { byte: 0 };
    let mut args = I2cSmbusIoctlData {
        read_write: I2C_SMBUS_READ,
        command: cmd,
        size: I2C_SMBUS_BYTE_DATA,
        data: &mut data,
    };
    let ret = unsafe { libc::ioctl(file.as_raw_fd(), I2C_SMBUS, &mut args) };
    if ret < 0 {
        return Err(DeviceError::Io(std::io::Error::last_os_error().to_string()));
    }
    Ok(unsafe { data.byte })
}

fn ene_read_byte(file: &File, reg: u16) -> Result<u8, DeviceError> {
    // ENE SMBus espera la dirección de registro de 16 bits con bytes invertidos (big-endian en el bus)
    smbus_write_word(file, ENE_CMD_SET_REG, reg.swap_bytes())?;
    smbus_read_byte(file, ENE_CMD_READ_BYTE)
}

fn ene_write_byte(file: &File, reg: u16, value: u8) -> Result<(), DeviceError> {
    smbus_write_word(file, ENE_CMD_SET_REG, reg.swap_bytes())?;
    smbus_write_byte(file, ENE_CMD_WRITE_BYTE, value)
}

fn read_ene_signature(file: &File) -> Option<String> {
    let mut bytes = Vec::with_capacity(16);
    for i in 0..16u16 {
        let b = ene_read_byte(file, ENE_REG_DEVICE_NAME + i).ok()?;
        if b == 0 {
            break;
        }
        if !(0x20..=0x7E).contains(&b) {
            return None;
        }
        bytes.push(b);
    }
    if bytes.is_empty() {
        return None;
    }
    String::from_utf8(bytes).ok()
}

pub fn is_valid_ene_signature(sig: &str) -> bool {
    sig.starts_with("AUMA0-") || sig.starts_with("DIMM_LED")
}

fn encode_ene_speed(speed_1_to_5: u8) -> u8 {
    match speed_1_to_5 {
        1 => 0x02,
        2 => 0x01,
        3 => 0x00,
        4 => 0xFF,
        _ => 0xFE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ene_trident_z_signatures() {
        assert!(is_valid_ene_signature("AUMA0-E6K5-0106"));
        assert!(is_valid_ene_signature("DIMM_LED-0102"));
        assert!(!is_valid_ene_signature("UNKNOWN-CHIP"));
    }
}
