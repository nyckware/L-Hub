use iced::widget::image;

use crate::hardware::UiDeviceKind;

pub const APP_ICON_PNG: &[u8] = include_bytes!("../../../packaging/icon.png");

const MOUSE_PNG: &[u8] = include_bytes!("../assets/devices/asus_gladius3.png");
const OFFICE_MOUSE_PNG: &[u8] = include_bytes!("../assets/devices/office_mouse.png");
const HEADSET_PNG: &[u8] = include_bytes!("../assets/devices/logitech_prox.png");
const MIC_PNG: &[u8] = include_bytes!("../assets/devices/blue_yeti.png");
const KEYBOARD_PNG: &[u8] = include_bytes!("../assets/devices/corsair_k70_tkl.png");
const OFFICE_KEYBOARD_PNG: &[u8] = include_bytes!("../assets/devices/office_keyboard.png");
const MOBO_PNG: &[u8] = include_bytes!("../assets/devices/asus_motherboard.png");
const CASE_PNG: &[u8] = include_bytes!("../assets/devices/nzxt_case.png");
const RAM_PNG: &[u8] = include_bytes!("../assets/devices/trident_z_ram.png");

pub struct DeviceImages {
    pub app_icon: image::Handle,
    pub mouse: image::Handle,
    pub office_mouse: image::Handle,
    pub headset: image::Handle,
    pub microphone: image::Handle,
    pub keyboard: image::Handle,
    pub office_keyboard: image::Handle,
    pub motherboard: image::Handle,
    pub case_controller: image::Handle,
    pub memory: image::Handle,
}

impl DeviceImages {
    pub fn load() -> Self {
        Self {
            app_icon: image::Handle::from_bytes(APP_ICON_PNG),
            mouse: image::Handle::from_bytes(MOUSE_PNG),
            office_mouse: image::Handle::from_bytes(OFFICE_MOUSE_PNG),
            headset: image::Handle::from_bytes(HEADSET_PNG),
            microphone: image::Handle::from_bytes(MIC_PNG),
            keyboard: image::Handle::from_bytes(KEYBOARD_PNG),
            office_keyboard: image::Handle::from_bytes(OFFICE_KEYBOARD_PNG),
            motherboard: image::Handle::from_bytes(MOBO_PNG),
            case_controller: image::Handle::from_bytes(CASE_PNG),
            memory: image::Handle::from_bytes(RAM_PNG),
        }
    }

    pub fn for_device(&self, dev: &crate::hardware::DetectedDevice) -> image::Handle {
        match dev.kind {
            UiDeviceKind::Mouse if !dev.supports_rgb => self.office_mouse.clone(),
            UiDeviceKind::Keyboard if !dev.supports_rgb => self.office_keyboard.clone(),
            other => self.for_kind(other),
        }
    }

    pub fn for_kind(&self, kind: UiDeviceKind) -> image::Handle {
        match kind {
            UiDeviceKind::Mouse => self.mouse.clone(),
            UiDeviceKind::Headset => self.headset.clone(),
            UiDeviceKind::Microphone => self.microphone.clone(),
            UiDeviceKind::Keyboard => self.keyboard.clone(),
            UiDeviceKind::Motherboard => self.motherboard.clone(),
            UiDeviceKind::CaseController => self.case_controller.clone(),
            UiDeviceKind::Memory => self.memory.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_app_icon_decodes_for_window_manager() {
        let icon = iced::window::icon::from_file_data(APP_ICON_PNG, None);
        assert!(icon.is_ok(), "packaging/icon.png must decode as window icon");
    }
}
