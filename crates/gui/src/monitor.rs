//! Background Hot-Plug (USB/HID/ALSA) & Low-Battery monitor subscription.
//!
//! Runs on a dedicated low-overhead background thread (zero extra crate dependencies):
//! - Detects added/removed `/dev/hidraw*` and `/proc/asound/cards` every 2 seconds and notifies the UI.
//! - Checks wireless mouse battery every 5 minutes and triggers a native Linux desktop notification
//!   (`notify-send`) when battery drops to <= 15% and is not charging.

use std::fs;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use iced::futures::{SinkExt, Stream, StreamExt, channel::mpsc};

use crate::hardware::check_low_battery_devices;

#[derive(Debug, Clone)]
pub enum MonitorEvent {
    HardwareChanged,
    LowBattery { device: String, percent: u8 },
}

pub fn subscription() -> iced::Subscription<MonitorEvent> {
    iced::Subscription::run(monitor_stream)
}

fn monitor_stream() -> impl Stream<Item = MonitorEvent> {
    iced::stream::channel(16, |mut output| async move {
        let (tx, mut rx) = mpsc::unbounded::<MonitorEvent>();

        thread::spawn(move || {
            let mut last_sig = hardware_signature();
            let mut last_battery_check = Instant::now();
            let mut last_low_alert: Option<Instant> = None;

            loop {
                thread::sleep(Duration::from_secs(2));

                let sig = hardware_signature();
                if sig != last_sig {
                    // Short debounce so multi-interface USB devices finish enumerating
                    thread::sleep(Duration::from_millis(600));
                    last_sig = hardware_signature();
                    if tx.unbounded_send(MonitorEvent::HardwareChanged).is_err() {
                        break;
                    }
                }

                // Check wireless battery every 5 minutes (300s)
                if last_battery_check.elapsed() >= Duration::from_secs(300) {
                    last_battery_check = Instant::now();
                    let can_alert = last_low_alert
                        .map(|t| t.elapsed() >= Duration::from_secs(1800))
                        .unwrap_or(true);
                    if can_alert {
                        for (name, pct) in check_low_battery_devices(15) {
                            send_desktop_notification(
                                "L-Hub — Low Battery",
                                &format!("{name} is at {pct}%. Connect charger soon."),
                            );
                            let _ = tx.unbounded_send(MonitorEvent::LowBattery {
                                device: name,
                                percent: pct,
                            });
                            last_low_alert = Some(Instant::now());
                        }
                    }
                }
            }
        });

        while let Some(ev) = rx.next().await {
            if output.send(ev).await.is_err() {
                break;
            }
        }
    })
}

fn hardware_signature() -> (Vec<String>, String) {
    let mut hidraws = Vec::new();
    if let Ok(entries) = fs::read_dir("/dev") {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.starts_with("hidraw") {
                    // Include sysfs power_supply online state so waking a sleeping wireless device
                    // triggers an automatic UI refresh even when the USB dongle stayed plugged in.
                    let mut tag = name.to_string();
                    let ps_dir = std::path::Path::new("/sys/class/hidraw")
                        .join(name)
                        .join("device/power_supply");
                    if let Ok(ps_entries) = fs::read_dir(&ps_dir) {
                        for ps in ps_entries.flatten() {
                            if let Ok(on) = fs::read_to_string(ps.path().join("online")) {
                                tag.push(':');
                                tag.push_str(on.trim());
                            }
                        }
                    }
                    hidraws.push(tag);
                }
            }
        }
    }
    hidraws.sort();

    let alsa_cards = fs::read_to_string("/proc/asound/cards").unwrap_or_default();
    (hidraws, alsa_cards)
}

fn send_desktop_notification(title: &str, body: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "L-Hub", "-i", "l-hub", "-u", "normal", title, body])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
