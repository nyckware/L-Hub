//! Logitech & Blue audio/HID peripheral driver (G PRO / G PRO X USB DAC, Blue Yeti, HID++ 2.0 mice).

pub mod eq;
pub mod hidpp;

use alsa::card::Iter as CardIter;
use alsa::mixer::{Mixer, Selem, SelemChannelId, SelemId};
use peripherals_core::{AudioCapability, DeviceError};

pub fn known_model_name(vid: u16, pid: u16) -> Option<&'static str> {
    match (vid, pid) {
        (0x046d, 0x0aaa) => Some("Logitech G PRO (USB DAC)"),
        (0x046d, 0x0aab) => Some("Logitech G PRO X (USB DAC)"),
        (0x046d, 0x0a87) => Some("Logitech G PRO Headset"),
        (0xb58e, 0x9e84) => Some("Blue Yeti Stereo Microphone"),
        (0x046d, 0x0ab7) => Some("Blue Yeti Nano"),
        (0x046d, 0x0aaf) => Some("Blue Yeti X"),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct AudioDeviceStatus {
    pub card_index: i32,
    pub card_name: String,
    pub long_name: String,
    pub volume_percent: Option<u8>,
    pub playback_muted: Option<bool>,
    pub mic_gain_percent: Option<u8>,
    pub mic_muted: Option<bool>,
    pub agc_enabled: Option<bool>,
}

pub struct LogitechAudioDevice {
    card_index: i32,
    card_name: String,
    long_name: String,
}

impl LogitechAudioDevice {
    /// Busca automáticamente la primera tarjeta ALSA de Logitech o Blue (ej. PRO X, Blue Yeti).
    pub fn open_first(filter: Option<&str>) -> Result<Self, DeviceError> {
        let needle = filter.map(|s| s.to_lowercase());

        for card in CardIter::new().flatten() {
            let index = card.get_index();
            let name = card.get_name().unwrap_or_default();
            let long_name = card.get_longname().unwrap_or_default();
            let combined = format!("{name} {long_name}").to_lowercase();

            let matches = match &needle {
                Some(f) => combined.contains(f),
                None => {
                    combined.contains("logitech")
                        || combined.contains("pro x")
                        || combined.contains("yeti")
                        || combined.contains("blue")
                }
            };

            if matches {
                return Ok(Self {
                    card_index: index,
                    card_name: name,
                    long_name,
                });
            }
        }

        Err(DeviceError::NotFound(
            "No se encontró ninguna tarjeta de audio USB Logitech / Blue (¿está conectado el DAC USB?)"
                .to_string(),
        ))
    }

    pub fn card_index(&self) -> i32 {
        self.card_index
    }

    pub fn card_name(&self) -> &str {
        &self.card_name
    }

    pub fn long_name(&self) -> &str {
        &self.long_name
    }

    fn open_mixer(&self) -> Result<Mixer, DeviceError> {
        Mixer::new(&format!("hw:{}", self.card_index), false)
            .map_err(|e| DeviceError::Io(format!("no se pudo abrir mixer hw:{}: {e}", self.card_index)))
    }

    fn find_selem<'a>(mixer: &'a Mixer, candidates: &[&str]) -> Option<Selem<'a>> {
        for &name in candidates {
            let id = SelemId::new(name, 0);
            if let Some(selem) = mixer.find_selem(&id) {
                return Some(selem);
            }
        }
        None
    }

    pub fn status(&self) -> Result<AudioDeviceStatus, DeviceError> {
        Ok(AudioDeviceStatus {
            card_index: self.card_index,
            card_name: self.card_name.clone(),
            long_name: self.long_name.clone(),
            volume_percent: self.get_volume().ok(),
            playback_muted: self.get_playback_muted().ok(),
            mic_gain_percent: self.get_mic_gain().ok(),
            mic_muted: self.get_mic_muted().ok(),
            agc_enabled: self.get_agc().ok(),
        })
    }

    pub fn get_playback_muted(&self) -> Result<bool, DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["PCM", "Headphone", "Speaker", "Master"])
            .ok_or_else(|| DeviceError::Unsupported("control de playback no encontrado".into()))?;
        let sw = selem
            .get_playback_switch(SelemChannelId::FrontLeft)
            .map_err(|e| DeviceError::Io(e.to_string()))?;
        Ok(sw == 0)
    }

    pub fn set_playback_muted(&mut self, muted: bool) -> Result<(), DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["PCM", "Headphone", "Speaker", "Master"])
            .ok_or_else(|| DeviceError::Unsupported("control de playback no encontrado".into()))?;
        selem
            .set_playback_switch_all(if muted { 0 } else { 1 })
            .map_err(|e| DeviceError::Io(e.to_string()))
    }

    pub fn get_mic_muted(&self) -> Result<bool, DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["Mic", "Capture"])
            .ok_or_else(|| DeviceError::Unsupported("control de micrófono no encontrado".into()))?;
        let sw = selem
            .get_capture_switch(SelemChannelId::FrontLeft)
            .map_err(|e| DeviceError::Io(e.to_string()))?;
        Ok(sw == 0)
    }

    pub fn set_mic_muted(&mut self, muted: bool) -> Result<(), DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["Mic", "Capture"])
            .ok_or_else(|| DeviceError::Unsupported("control de micrófono no encontrado".into()))?;
        selem
            .set_capture_switch_all(if muted { 0 } else { 1 })
            .map_err(|e| DeviceError::Io(e.to_string()))
    }

    pub fn get_agc(&self) -> Result<bool, DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["Auto Gain Control"]).ok_or_else(|| {
            DeviceError::Unsupported("Auto Gain Control no soportado en esta tarjeta".into())
        })?;
        let sw = selem
            .get_playback_switch(SelemChannelId::FrontLeft)
            .or_else(|_| selem.get_capture_switch(SelemChannelId::FrontLeft))
            .map_err(|e| DeviceError::Io(e.to_string()))?;
        Ok(sw != 0)
    }

    pub fn set_agc(&mut self, enabled: bool) -> Result<(), DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["Auto Gain Control"]).ok_or_else(|| {
            DeviceError::Unsupported("Auto Gain Control no soportado en esta tarjeta".into())
        })?;
        let val = if enabled { 1 } else { 0 };
        selem
            .set_playback_switch_all(val)
            .or_else(|_| selem.set_capture_switch_all(val))
            .map_err(|e| DeviceError::Io(e.to_string()))
    }
}

impl AudioCapability for LogitechAudioDevice {
    fn get_volume(&self) -> Result<u8, DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["PCM", "Headphone", "Speaker", "Master"])
            .ok_or_else(|| DeviceError::Unsupported("control de volumen no encontrado".into()))?;
        let (min, max) = selem.get_playback_volume_range();
        let cur = selem
            .get_playback_volume(SelemChannelId::FrontLeft)
            .map_err(|e| DeviceError::Io(e.to_string()))?;
        Ok(raw_to_percent(cur, min, max))
    }

    fn set_volume(&mut self, percent: u8) -> Result<(), DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["PCM", "Headphone", "Speaker", "Master"])
            .ok_or_else(|| DeviceError::Unsupported("control de volumen no encontrado".into()))?;
        let (min, max) = selem.get_playback_volume_range();
        let raw = percent_to_raw(percent, min, max);
        selem
            .set_playback_volume_all(raw)
            .map_err(|e| DeviceError::Io(e.to_string()))
    }

    fn get_mic_gain(&self) -> Result<u8, DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["Mic", "Capture"])
            .ok_or_else(|| DeviceError::Unsupported("control de ganancia de mic no encontrado".into()))?;
        let (min, max) = selem.get_capture_volume_range();
        let cur = selem
            .get_capture_volume(SelemChannelId::FrontLeft)
            .map_err(|e| DeviceError::Io(e.to_string()))?;
        Ok(raw_to_percent(cur, min, max))
    }

    fn set_mic_gain(&mut self, percent: u8) -> Result<(), DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["Mic", "Capture"])
            .ok_or_else(|| DeviceError::Unsupported("control de ganancia de mic no encontrado".into()))?;
        let (min, max) = selem.get_capture_volume_range();
        let raw = percent_to_raw(percent, min, max);
        selem
            .set_capture_volume_all(raw)
            .map_err(|e| DeviceError::Io(e.to_string()))
    }

    fn get_sidetone(&self) -> Result<u8, DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["Sidetone", "Mic"]).ok_or_else(|| {
            DeviceError::Unsupported("sidetone no expuesto en ALSA para este dispositivo".into())
        })?;
        if !selem.has_playback_volume() {
            return Err(DeviceError::Unsupported(
                "sidetone no expuesto como playback en ALSA".into(),
            ));
        }
        let (min, max) = selem.get_playback_volume_range();
        let cur = selem
            .get_playback_volume(SelemChannelId::FrontLeft)
            .map_err(|e| DeviceError::Io(e.to_string()))?;
        Ok(raw_to_percent(cur, min, max))
    }

    fn set_sidetone(&mut self, percent: u8) -> Result<(), DeviceError> {
        let mixer = self.open_mixer()?;
        let selem = Self::find_selem(&mixer, &["Sidetone", "Mic"]).ok_or_else(|| {
            DeviceError::Unsupported("sidetone no expuesto en ALSA para este dispositivo".into())
        })?;
        if !selem.has_playback_volume() {
            return Err(DeviceError::Unsupported(
                "sidetone no expuesto como playback en ALSA".into(),
            ));
        }
        let (min, max) = selem.get_playback_volume_range();
        let raw = percent_to_raw(percent, min, max);
        selem
            .set_playback_volume_all(raw)
            .map_err(|e| DeviceError::Io(e.to_string()))
    }

    fn set_eq_bands(&mut self, _bands_db: &[f32]) -> Result<(), DeviceError> {
        Err(DeviceError::Unsupported(
            "EQ por software vía PipeWire planificado en Fase 3.2".into(),
        ))
    }
}

fn raw_to_percent(val: i64, min: i64, max: i64) -> u8 {
    if max <= min {
        return 0;
    }
    let clamped = val.clamp(min, max);
    (((clamped - min) as f64 / (max - min) as f64) * 100.0).round() as u8
}

fn percent_to_raw(percent: u8, min: i64, max: i64) -> i64 {
    if max <= min {
        return min;
    }
    let p = percent.min(100) as f64 / 100.0;
    min + ((max - min) as f64 * p).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_percent_conversion() {
        assert_eq!(percent_to_raw(0, 0, 100), 0);
        assert_eq!(percent_to_raw(50, 0, 100), 50);
        assert_eq!(percent_to_raw(100, 0, 200), 200);
        assert_eq!(raw_to_percent(100, 0, 200), 50);
    }
}
