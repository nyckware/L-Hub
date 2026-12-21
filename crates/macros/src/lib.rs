//! Universal Linux software macro runtime using `evdev` + `/dev/uinput`.
//!
//! Works across Wayland and X11 for any USB or Bluetooth mouse/keyboard.
//! Includes an emergency kill-switch (`KEY_ESC` or `stop_all()`).

use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Duration;

use evdev::{
    AttributeSet, EventType, InputEvent, Key, uinput::VirtualDevice, uinput::VirtualDeviceBuilder,
};
use peripherals_core::macros::{MacroDefinition, MacroStep, RepeatMode};
use tracing::{debug, warn};

const VIRTUAL_DEVICE_NAME: &str = "L-Hub Virtual Input";

pub struct MacroRuntime {
    macros: Arc<Mutex<Vec<MacroDefinition>>>,
    active_flag: Arc<AtomicBool>,
    kill_switch: Arc<AtomicBool>,
    started: AtomicBool,
}

impl MacroRuntime {
    pub fn global() -> &'static Self {
        static RT: OnceLock<MacroRuntime> = OnceLock::new();
        RT.get_or_init(|| MacroRuntime {
            macros: Arc::new(Mutex::new(Vec::new())),
            active_flag: Arc::new(AtomicBool::new(false)),
            kill_switch: Arc::new(AtomicBool::new(false)),
            started: AtomicBool::new(false),
        })
    }

    /// Updates the live macro table and starts the background listener if any macro is enabled.
    pub fn sync_macros(&self, defs: Vec<MacroDefinition>) -> Result<(), String> {
        let any_enabled = defs.iter().any(|m| m.enabled && !m.steps.is_empty());
        if let Ok(mut guard) = self.macros.lock() {
            *guard = defs;
        }
        self.kill_switch.store(false, Ordering::SeqCst);
        self.active_flag.store(any_enabled, Ordering::SeqCst);

        if any_enabled && !self.started.swap(true, Ordering::SeqCst) {
            // Verify uinput availability up front so the user gets a clear error if permissions are missing
            let vdev = create_virtual_device()?;
            let vdev = Arc::new(Mutex::new(vdev));
            let macros = Arc::clone(&self.macros);
            let active = Arc::clone(&self.active_flag);
            let kill = Arc::clone(&self.kill_switch);

            thread::spawn(move || {
                run_evdev_supervisor(macros, active, kill, vdev);
            });
        }

        Ok(())
    }

    /// Emergency kill-switch: immediately aborts any running or toggled macro.
    pub fn stop_all(&self) {
        self.kill_switch.store(true, Ordering::SeqCst);
        self.active_flag.store(false, Ordering::SeqCst);
    }
}

/// Detects the actual configurable extra buttons/keys exposed via Linux `evdev`
/// for a given mouse or keyboard (matched by PID when available, with sensible fallbacks).
pub fn detect_device_triggers(pid: u16, is_keyboard: bool) -> Vec<peripherals_core::macros::MacroTrigger> {
    use peripherals_core::macros::MacroTrigger;

    let candidates: &[MacroTrigger] = if is_keyboard {
        &[
            MacroTrigger::KeyPause,
            MacroTrigger::KeyScrollLock,
            MacroTrigger::KeyF13,
            MacroTrigger::KeyF14,
            MacroTrigger::KeyF15,
            MacroTrigger::KeyF16,
        ]
    } else {
        &[
            MacroTrigger::MouseSideForward,
            MacroTrigger::MouseSideBack,
            MacroTrigger::MouseMiddle,
        ]
    };

    let mut found = Vec::new();
    for (_path, dev) in evdev::enumerate() {
        let name = dev.name().unwrap_or("");
        if name == VIRTUAL_DEVICE_NAME {
            continue;
        }
        if pid != 0 && dev.input_id().product() != pid {
            continue;
        }
        if let Some(keys) = dev.supported_keys() {
            for &trig in candidates {
                if keys.contains(Key::new(trig.evdev_code())) && !found.contains(&trig) {
                    found.push(trig);
                }
            }
        }
    }

    if found.is_empty() {
        candidates.to_vec()
    } else {
        found
    }
}

fn create_virtual_device() -> Result<VirtualDevice, String> {
    let mut keys = AttributeSet::<Key>::new();
    // Register standard keyboard keys (1..=248) + common mouse buttons
    for code in 1u16..=248u16 {
        keys.insert(Key::new(code));
    }
    for btn in [Key::BTN_LEFT, Key::BTN_RIGHT, Key::BTN_MIDDLE] {
        keys.insert(btn);
    }

    VirtualDeviceBuilder::new()
        .map_err(|e| {
            format!(
                "Cannot open /dev/uinput ({e}). Install udev rules (`70-peripherals.rules`) and run `sudo modprobe uinput`."
            )
        })?
        .name(VIRTUAL_DEVICE_NAME)
        .with_keys(&keys)
        .map_err(|e| format!("Failed to configure virtual input keys: {e}"))?
        .build()
        .map_err(|e| format!("Failed to create virtual uinput device: {e}"))
}

fn run_evdev_supervisor(
    macros: Arc<Mutex<Vec<MacroDefinition>>>,
    active: Arc<AtomicBool>,
    kill: Arc<AtomicBool>,
    vdev: Arc<Mutex<VirtualDevice>>,
) {
    let mut watched_paths: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();

    loop {
        for (path, dev) in evdev::enumerate() {
            if watched_paths.contains(&path) {
                continue;
            }
            let name = dev.name().unwrap_or("");
            if name == VIRTUAL_DEVICE_NAME {
                continue;
            }
            // Only watch devices that support keys/buttons
            let has_keys = dev.supported_keys().is_some();
            if !has_keys {
                continue;
            }
            watched_paths.insert(path.clone());
            let macros_c = Arc::clone(&macros);
            let active_c = Arc::clone(&active);
            let kill_c = Arc::clone(&kill);
            let vdev_c = Arc::clone(&vdev);

            thread::spawn(move || {
                watch_device_loop(dev, macros_c, active_c, kill_c, vdev_c);
            });
        }
        thread::sleep(Duration::from_secs(3));
    }
}

fn watch_device_loop(
    mut dev: evdev::Device,
    macros: Arc<Mutex<Vec<MacroDefinition>>>,
    active: Arc<AtomicBool>,
    kill: Arc<AtomicBool>,
    vdev: Arc<Mutex<VirtualDevice>>,
) {
    let held_flag = Arc::new(AtomicBool::new(false));
    let toggle_flag = Arc::new(AtomicBool::new(false));

    loop {
        let Ok(events) = dev.fetch_events() else {
            break;
        };

        for ev in events {
            if ev.event_type() != EventType::KEY {
                continue;
            }

            let code = ev.code();
            let value = ev.value(); // 1 = press, 0 = release, 2 = repeat

            // Global emergency kill-switch on ESC
            if code == Key::KEY_ESC.code() && value == 1 {
                kill.store(true, Ordering::SeqCst);
                toggle_flag.store(false, Ordering::SeqCst);
                continue;
            }

            if !active.load(Ordering::Relaxed) {
                continue;
            }

            let matched = macros.lock().ok().and_then(|list| {
                list.iter()
                    .find(|m| m.enabled && !m.steps.is_empty() && m.trigger.evdev_code() == code)
                    .cloned()
            });

            let Some(mdef) = matched else {
                continue;
            };

            match mdef.repeat_mode {
                RepeatMode::Once => {
                    if value == 1 {
                        kill.store(false, Ordering::SeqCst);
                        let vdev_c = Arc::clone(&vdev);
                        let kill_c = Arc::clone(&kill);
                        let steps = mdef.steps;
                        thread::spawn(move || {
                            execute_steps(&steps, &vdev_c, &kill_c);
                        });
                    }
                }
                RepeatMode::WhileHeld => {
                    if value == 1 {
                        kill.store(false, Ordering::SeqCst);
                        held_flag.store(true, Ordering::SeqCst);
                        let vdev_c = Arc::clone(&vdev);
                        let kill_c = Arc::clone(&kill);
                        let held_c = Arc::clone(&held_flag);
                        let steps = mdef.steps;
                        thread::spawn(move || {
                            while held_c.load(Ordering::Relaxed) && !kill_c.load(Ordering::Relaxed)
                            {
                                execute_steps(&steps, &vdev_c, &kill_c);
                                thread::sleep(Duration::from_millis(30));
                            }
                        });
                    } else if value == 0 {
                        held_flag.store(false, Ordering::SeqCst);
                    }
                }
                RepeatMode::Toggle => {
                    if value == 1 {
                        let was_on = toggle_flag.fetch_xor(true, Ordering::SeqCst);
                        if !was_on {
                            kill.store(false, Ordering::SeqCst);
                            let vdev_c = Arc::clone(&vdev);
                            let kill_c = Arc::clone(&kill);
                            let tog_c = Arc::clone(&toggle_flag);
                            let steps = mdef.steps;
                            thread::spawn(move || {
                                while tog_c.load(Ordering::Relaxed)
                                    && !kill_c.load(Ordering::Relaxed)
                                {
                                    execute_steps(&steps, &vdev_c, &kill_c);
                                    thread::sleep(Duration::from_millis(30));
                                }
                            });
                        }
                    }
                }
            }
        }
    }
}

fn execute_steps(
    steps: &[MacroStep],
    vdev: &Arc<Mutex<VirtualDevice>>,
    kill: &Arc<AtomicBool>,
) {
    for step in steps {
        if kill.load(Ordering::Relaxed) {
            break;
        }
        match step {
            MacroStep::DelayMs { ms } => {
                let capped = (*ms).clamp(1, 10_000);
                thread::sleep(Duration::from_millis(capped as u64));
            }
            MacroStep::KeyTap { key } => {
                if let Some(k) = parse_key_name(key) {
                    emit_key(vdev, k, 1);
                    thread::sleep(Duration::from_millis(12));
                    emit_key(vdev, k, 0);
                } else {
                    warn!("Unknown macro key: {key}");
                }
            }
            MacroStep::KeyCombo { keys } => {
                let resolved: Vec<Key> = keys.iter().filter_map(|k| parse_key_name(k)).collect();
                for &k in &resolved {
                    emit_key(vdev, k, 1);
                    thread::sleep(Duration::from_millis(8));
                }
                thread::sleep(Duration::from_millis(18));
                for &k in resolved.iter().rev() {
                    emit_key(vdev, k, 0);
                    thread::sleep(Duration::from_millis(8));
                }
            }
            MacroStep::MouseClick { button } => {
                if let Some(k) = parse_key_name(button) {
                    emit_key(vdev, k, 1);
                    thread::sleep(Duration::from_millis(15));
                    emit_key(vdev, k, 0);
                }
            }
        }
    }
}

fn emit_key(vdev: &Arc<Mutex<VirtualDevice>>, key: Key, value: i32) {
    if let Ok(mut dev) = vdev.lock() {
        let ev = InputEvent::new(EventType::KEY, key.code(), value);
        if let Err(e) = dev.emit(&[ev]) {
            debug!("uinput emit error: {e}");
        }
    }
}

pub fn parse_key_name(name: &str) -> Option<Key> {
    match name.trim().to_ascii_uppercase().as_str() {
        "BTN_LEFT" => Some(Key::BTN_LEFT),
        "BTN_RIGHT" => Some(Key::BTN_RIGHT),
        "BTN_MIDDLE" => Some(Key::BTN_MIDDLE),
        "KEY_LEFTCTRL" | "CTRL" => Some(Key::KEY_LEFTCTRL),
        "KEY_LEFTSHIFT" | "SHIFT" => Some(Key::KEY_LEFTSHIFT),
        "KEY_LEFTALT" | "ALT" => Some(Key::KEY_LEFTALT),
        "KEY_LEFTMETA" | "SUPER" => Some(Key::KEY_LEFTMETA),
        "KEY_SPACE" | "SPACE" => Some(Key::KEY_SPACE),
        "KEY_ENTER" | "ENTER" => Some(Key::KEY_ENTER),
        "KEY_TAB" | "TAB" => Some(Key::KEY_TAB),
        "KEY_BACKSPACE" => Some(Key::KEY_BACKSPACE),
        "KEY_PLAYPAUSE" | "PLAY_PAUSE" => Some(Key::KEY_PLAYPAUSE),
        "KEY_NEXTSONG" | "NEXT" => Some(Key::KEY_NEXTSONG),
        "KEY_PREVIOUSSONG" | "PREV" => Some(Key::KEY_PREVIOUSSONG),
        "KEY_VOLUMEUP" | "VOL_UP" => Some(Key::KEY_VOLUMEUP),
        "KEY_VOLUMEDOWN" | "VOL_DOWN" => Some(Key::KEY_VOLUMEDOWN),
        "KEY_MUTE" | "MUTE" => Some(Key::KEY_MUTE),
        "KEY_F1" => Some(Key::KEY_F1),
        "KEY_F2" => Some(Key::KEY_F2),
        "KEY_F3" => Some(Key::KEY_F3),
        "KEY_F4" => Some(Key::KEY_F4),
        "KEY_F5" => Some(Key::KEY_F5),
        "KEY_F6" => Some(Key::KEY_F6),
        "KEY_F7" => Some(Key::KEY_F7),
        "KEY_F8" => Some(Key::KEY_F8),
        "KEY_F9" => Some(Key::KEY_F9),
        "KEY_F10" => Some(Key::KEY_F10),
        "KEY_F11" => Some(Key::KEY_F11),
        "KEY_F12" => Some(Key::KEY_F12),
        "KEY_A" | "A" => Some(Key::KEY_A),
        "KEY_B" | "B" => Some(Key::KEY_B),
        "KEY_C" | "C" => Some(Key::KEY_C),
        "KEY_D" | "D" => Some(Key::KEY_D),
        "KEY_E" | "E" => Some(Key::KEY_E),
        "KEY_F" | "F" => Some(Key::KEY_F),
        "KEY_G" | "G" => Some(Key::KEY_G),
        "KEY_H" | "H" => Some(Key::KEY_H),
        "KEY_I" | "I" => Some(Key::KEY_I),
        "KEY_J" | "J" => Some(Key::KEY_J),
        "KEY_K" | "K" => Some(Key::KEY_K),
        "KEY_L" | "L" => Some(Key::KEY_L),
        "KEY_M" | "M" => Some(Key::KEY_M),
        "KEY_N" | "N" => Some(Key::KEY_N),
        "KEY_O" | "O" => Some(Key::KEY_O),
        "KEY_P" | "P" => Some(Key::KEY_P),
        "KEY_Q" | "Q" => Some(Key::KEY_Q),
        "KEY_R" | "R" => Some(Key::KEY_R),
        "KEY_S" | "S" => Some(Key::KEY_S),
        "KEY_T" | "T" => Some(Key::KEY_T),
        "KEY_U" | "U" => Some(Key::KEY_U),
        "KEY_V" | "V" => Some(Key::KEY_V),
        "KEY_W" | "W" => Some(Key::KEY_W),
        "KEY_X" | "X" => Some(Key::KEY_X),
        "KEY_Y" | "Y" => Some(Key::KEY_Y),
        "KEY_Z" | "Z" => Some(Key::KEY_Z),
        "KEY_0" | "0" => Some(Key::KEY_0),
        "KEY_1" | "1" => Some(Key::KEY_1),
        "KEY_2" | "2" => Some(Key::KEY_2),
        "KEY_3" | "3" => Some(Key::KEY_3),
        "KEY_4" | "4" => Some(Key::KEY_4),
        "KEY_5" | "5" => Some(Key::KEY_5),
        "KEY_6" | "6" => Some(Key::KEY_6),
        "KEY_7" | "7" => Some(Key::KEY_7),
        "KEY_8" | "8" => Some(Key::KEY_8),
        "KEY_9" | "9" => Some(Key::KEY_9),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_common_keys_and_buttons() {
        assert_eq!(parse_key_name("KEY_LEFTCTRL"), Some(Key::KEY_LEFTCTRL));
        assert_eq!(parse_key_name("PLAY_PAUSE"), Some(Key::KEY_PLAYPAUSE));
        assert_eq!(parse_key_name("BTN_LEFT"), Some(Key::BTN_LEFT));
        assert_eq!(parse_key_name("M"), Some(Key::KEY_M));
    }
}
