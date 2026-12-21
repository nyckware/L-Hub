use std::collections::BTreeMap;

use alsa::card::Iter as CardIter;
use alsa::mixer::{Mixer, Selem};
use anyhow::{Context, bail};
use clap::{Parser, Subcommand, ValueEnum};
use driver_asus::{AsusAuraMotherboard, AsusMotherboardRgbAnimator, AsusRogMouse};
use driver_corsair::{
    BragiMode, CorsairBragiKeyboard, CorsairRgbAnimator, PROP_BRIGHTNESS, PROP_FIRMWARE,
    PROP_MODE, PROP_POLLING_RATE,
};
use driver_logitech::LogitechAudioDevice;
use driver_nzxt::{NzxtRgbAnimator, NzxtSmartDevice};
use driver_ram::{EneRamController, RamRgbAnimator};
use hidapi::HidApi;
use peripherals_core::catalog::DeviceCatalog;
use peripherals_core::profiles::DeviceProfileStore;
use peripherals_core::{
    AudioCapability, Brand, LightingCapability, LightingEffect, PointerCapability, RgbColor,
    VID_ASUS, VID_BLUE_MICROPHONES, VID_CORSAIR, VID_LOGITECH, VID_NZXT,
};
use serde::Serialize;

#[derive(Parser)]
#[command(
    name = "l-hub-cli",
    about = "Scanner, diagnostic reporter, and CLI controller for L-Hub on Linux"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scan connected HID devices and ALSA audio cards
    Scan {
        /// Show all HID devices, not only supported gaming brands
        #[arg(long)]
        all: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Generate an anonymized Markdown diagnostic report for issue submissions
    Report {
        /// Include HID devices from other brands as well
        #[arg(long)]
        all: bool,

        /// Save the report to a file instead of printing only to stdout
        #[arg(long)]
        out: Option<std::path::PathBuf>,
    },
    /// Reapply the saved profile (~/.config/l-hub/profiles/default.toml) to all connected devices
    Apply,
    /// Control ASUS ROG mice (e.g. Gladius III Wireless)
    Mouse {
        #[command(subcommand)]
        action: MouseAction,
    },
    /// Control Corsair Bragi keyboards (e.g. K70 RGB TKL)
    Keyboard {
        #[command(subcommand)]
        action: KeyboardAction,
    },
    /// Control ASUS Aura Sync motherboard RGB lighting
    Mobo {
        #[arg(value_enum)]
        effect: KbEffectArg,
        #[arg(long, default_value = "22D3EE")]
        color: String,
        #[arg(long, default_value_t = 3)]
        speed: u8,
    },
    /// Control NZXT Smart Device V2 / Hue 2 case RGB lighting
    Case {
        #[arg(value_enum)]
        effect: KbEffectArg,
        /// Channel: rgb1, rgb2, or all
        #[arg(long, default_value = "rgb1")]
        zone: String,
        #[arg(long, default_value = "22D3EE")]
        color: String,
        #[arg(long, default_value_t = 3)]
        speed: u8,
    },
    /// Scan and control ENE SMBus / I2C RGB RAM modules
    Ram {
        #[command(subcommand)]
        action: RamAction,
    },
    /// Control Logitech G PRO / PRO X and Blue Yeti USB audio
    Audio {
        /// Optional filter by ALSA card name (e.g. "PRO X" or "Yeti")
        #[arg(long, global = true)]
        device: Option<String>,

        #[command(subcommand)]
        action: AudioAction,
    },
}

#[derive(Subcommand)]
enum MouseAction {
    /// Show device info, battery, DPI stages, and polling rate
    Info {
        /// Also print raw HID response bytes
        #[arg(long)]
        raw: bool,
    },
    /// Send safe read-only probe commands (0x12 0x00..0x0F) to inspect the protocol
    Probe,
    /// Read the current on-board button mapping table (0x12 0x05, read-only)
    Buttons,
    /// Query battery level and charging status only
    Battery {
        #[arg(long)]
        raw: bool,
    },
    /// Set DPI stages (1 to 4 values, e.g. 800 1600 3200)
    Dpi {
        #[arg(required = true)]
        stages: Vec<u16>,
    },
    /// Set polling rate in Hz (125, 250, 500, or 1000)
    Rate { hz: u16 },
    /// Configure Aura RGB lighting
    Rgb {
        #[arg(value_enum)]
        mode: RgbModeArg,

        /// Zone: all, logo, wheel, side
        #[arg(long, default_value = "all")]
        zone: String,

        /// Hex color RRGGBB (e.g. FF0033)
        #[arg(long, default_value = "FF0000")]
        color: String,

        /// Effect speed (0 to 4)
        #[arg(long, default_value_t = 2)]
        speed: u8,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum RgbModeArg {
    Off,
    Static,
    Breathing,
    Cycle,
}

#[derive(Subcommand)]
enum KeyboardAction {
    /// Show Corsair keyboard info, brightness, polling rate, and mode
    Info,
    /// Read raw read-only Bragi properties (0x01, 0x02, 0x03, 0x13)
    Probe,
    /// Safely probe read-only Bragi keymap/macro resources
    KeysProbe,
    /// Set overall keyboard brightness (0..100)
    Brightness { percent: u8 },
    /// Set AXON polling rate (125, 250, 500, 1000, 2000, 4000, or 8000 Hz)
    Rate { hz: u16 },
    /// Apply a solid RGB color to all keys in Software mode (e.g. 00FFAA)
    Rgb { color: String },
    /// Run an animated RGB effect in Software mode (static, breathing, cycle, wave, pulse, off)
    Effect {
        #[arg(value_enum)]
        kind: KbEffectArg,
        /// Hex color RRGGBB (for static, breathing, and pulse)
        #[arg(long, default_value = "22D3EE")]
        color: String,
        /// Speed (1..5)
        #[arg(long, default_value_t = 3)]
        speed: u8,
        /// Duration in seconds for animated CLI effects (0 = run until Ctrl+C)
        #[arg(long, default_value_t = 0)]
        seconds: u64,
    },
    /// Switch between Hardware mode (on-board profiles) and Software mode (direct control)
    Mode {
        #[arg(value_enum)]
        mode: KeyboardModeArg,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum KbEffectArg {
    Static,
    Breathing,
    Cycle,
    Wave,
    Pulse,
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
enum KeyboardModeArg {
    Hardware,
    Software,
}

#[derive(Subcommand)]
enum RamAction {
    /// Safely scan (read-only) for ENE / Trident Z RAM modules on /dev/i2c-*
    Scan,
    /// Apply an RGB effect to all detected ENE RAM modules
    Rgb {
        #[arg(value_enum)]
        effect: KbEffectArg,
        #[arg(long, default_value = "22D3EE")]
        color: String,
        #[arg(long, default_value_t = 3)]
        speed: u8,
    },
}

#[derive(Subcommand)]
enum AudioAction {
    /// Show current audio device state (volume, mic gain, mute, AGC)
    Status,
    /// Set playback volume (0..100)
    Volume { percent: u8 },
    /// Set microphone capture gain (0..100)
    Mic { percent: u8 },
    /// Mute or unmute playback or microphone
    Mute {
        #[arg(value_enum)]
        state: ToggleArg,
        /// Apply to microphone instead of playback
        #[arg(long)]
        mic: bool,
    },
    /// Enable or disable Auto Gain Control (AGC)
    Agc {
        #[arg(value_enum)]
        state: ToggleArg,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ToggleArg {
    On,
    Off,
}

#[derive(Debug, Serialize)]
struct HidInterfaceSummary {
    interface_number: i32,
    usage_page: u16,
    usage: u16,
    path: String,
    can_open: bool,
    open_error: Option<String>,
}

#[derive(Debug, Serialize)]
struct HidDeviceGroup {
    vendor_id: String,
    product_id: String,
    brand: Brand,
    manufacturer: String,
    product: String,
    known_model: Option<String>,
    serial_number: Option<String>,
    interfaces: Vec<HidInterfaceSummary>,
}

#[derive(Debug, Serialize)]
struct AudioCardSummary {
    index: i32,
    name: String,
    long_name: String,
    controls: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ScanReport {
    hid_devices: Vec<HidDeviceGroup>,
    audio_cards: Vec<AudioCardSummary>,
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Scan { all, json } => run_scan(all, json),
        Commands::Report { all, out } => run_report(all, out.as_deref()),
        Commands::Apply => run_apply_profile(),
        Commands::Mouse { action } => run_mouse(action),
        Commands::Keyboard { action } => run_keyboard(action),
        Commands::Mobo {
            effect,
            color,
            speed,
        } => {
            let mobo = AsusAuraMotherboard::open_first()?;
            let name = mobo.identity().name.clone();
            drop(mobo);
            let rgb = parse_hex_color(&color)?;
            let eff = map_effect_arg(effect, rgb, speed);
            let anim = AsusMotherboardRgbAnimator::new();
            anim.start(eff)?;
            println!("RGB aplicado en {name}");
            Ok(())
        }
        Commands::Case {
            effect,
            zone,
            color,
            speed,
        } => {
            let dev = NzxtSmartDevice::open_first()?;
            let name = dev.identity().name.clone();
            drop(dev);
            let rgb = parse_hex_color(&color)?;
            let eff = map_effect_arg(effect, rgb, speed);
            let anim = NzxtRgbAnimator::new();
            anim.start(&zone, eff)?;
            println!("RGB aplicado en {name} (canal={zone})");
            Ok(())
        }
        Commands::Ram { action } => match action {
            RamAction::Scan => {
                let sticks = EneRamController::discover();
                if sticks.is_empty() {
                    println!("No se detectaron módulos RAM Trident Z (ENE SMBus) en /dev/i2c-*.");
                    println!("Verifica: `sudo modprobe i2c-dev` y reglas `rules/70-peripherals.rules`.");
                } else {
                    println!("Módulos RAM RGB detectados ({}):", sticks.len());
                    for s in sticks {
                        println!(
                            "  • /dev/i2c-{} ({}) @ 0x{:02x} — {} ({} LEDs)",
                            s.bus_index, s.bus_name, s.address, s.firmware_name, s.led_count
                        );
                    }
                }
                Ok(())
            }
            RamAction::Rgb {
                effect,
                color,
                speed,
            } => {
                let rgb = parse_hex_color(&color)?;
                let eff = map_effect_arg(effect, rgb, speed);
                let anim = RamRgbAnimator::new();
                anim.start(eff)?;
                println!("Efecto RGB aplicado a las memorias RAM Trident Z");
                Ok(())
            }
        },
        Commands::Audio { device, action } => run_audio(device.as_deref(), action),
    }
}

fn map_effect_arg(kind: KbEffectArg, rgb: RgbColor, speed: u8) -> LightingEffect {
    match kind {
        KbEffectArg::Static => LightingEffect::Static(rgb),
        KbEffectArg::Breathing => LightingEffect::Breathing { color: rgb, speed },
        KbEffectArg::Cycle => LightingEffect::ColorCycle { speed },
        KbEffectArg::Wave => LightingEffect::RainbowWave { speed },
        KbEffectArg::Pulse => LightingEffect::DualPulse { color: rgb, speed },
        KbEffectArg::Off => LightingEffect::Off,
    }
}

fn run_keyboard(action: KeyboardAction) -> anyhow::Result<()> {
    let kb = CorsairBragiKeyboard::open_first()?;

    match action {
        KeyboardAction::Info => {
            let info = kb.inspect();
            println!(
                "{} ({:04x}:{:04x}) — Bragi {}B",
                info.identity.name,
                info.identity.vendor_id,
                info.identity.product_id,
                info.packet_size
            );
            println!("  HID path:     {}", info.hid_path);
            println!(
                "  Brillo:       {}",
                info.brightness_percent
                    .map(|b| format!("{b}%"))
                    .unwrap_or_else(|| "N/A".into())
            );
            println!(
                "  Polling rate: {}",
                info.polling_rate_hz
                    .map(|r| format!("{r} Hz"))
                    .unwrap_or_else(|| "N/A".into())
            );
            println!(
                "  Modo:         {}",
                info.mode
                    .map(|m| format!("{m:?}"))
                    .unwrap_or_else(|| "N/A".into())
            );
        }
        KeyboardAction::Probe => {
            println!(
                "Probando propiedades Bragi en {} (paquete={}B):",
                kb.identity().name,
                kb.packet_size()
            );
            for (name, prop) in [
                ("PollingRate", PROP_POLLING_RATE),
                ("Brightness", PROP_BRIGHTNESS),
                ("Mode", PROP_MODE),
                ("Firmware", PROP_FIRMWARE),
            ] {
                match kb.get_property_raw(prop) {
                    Ok(resp) => {
                        let len = resp.len().min(16);
                        println!("  0x{prop:02x} ({name:<11}) -> {:02x?}", &resp[..len]);
                    }
                    Err(e) => println!("  0x{prop:02x} ({name:<11}) -> ERR: {e}"),
                }
            }
        }
        KeyboardAction::KeysProbe => {
            println!(
                "Probing read-only Bragi key/profile resources on {} ({}B):",
                kb.identity().name,
                kb.packet_size()
            );
            for (label, res_id) in [
                ("LightingPlanar", 0x0001u16),
                ("KeyMap/Profile?", 0x0002u16),
                ("Res 0x000F", 0x000fu16),
                ("Res 0x0010", 0x0010u16),
                ("Res 0x0016", 0x0016u16),
                ("Res 0x0017", 0x0017u16),
                ("Res 0x0018", 0x0018u16),
                ("Res 0x0022", 0x0022u16),
            ] {
                match kb.probe_resource_read(res_id) {
                    Ok(data) => {
                        let len = data.len().min(20);
                        println!("  0x{res_id:04x} ({label:<15}) -> {:02x?}", &data[..len]);
                    }
                    Err(e) => println!("  0x{res_id:04x} ({label:<15}) -> {e}"),
                }
            }
        }
        KeyboardAction::Brightness { percent } => {
            kb.set_brightness(percent)?;
            println!("Brillo ajustado a {}% en {}", percent.min(100), kb.identity().name);
        }
        KeyboardAction::Rate { hz } => {
            kb.set_polling_rate(hz)?;
            println!("Polling rate ajustado a {hz} Hz en {}", kb.identity().name);
        }
        KeyboardAction::Rgb { color } => {
            let rgb = parse_hex_color(&color)?;
            kb.set_solid_color(rgb)?;
            println!("RGB sólido #{color} aplicado en {}", kb.identity().name);
        }
        KeyboardAction::Effect {
            kind,
            color,
            speed,
            seconds,
        } => {
            let rgb = parse_hex_color(&color)?;
            let eff = match kind {
                KbEffectArg::Static => LightingEffect::Static(rgb),
                KbEffectArg::Breathing => LightingEffect::Breathing { color: rgb, speed },
                KbEffectArg::Cycle => LightingEffect::ColorCycle { speed },
                KbEffectArg::Wave => LightingEffect::RainbowWave { speed },
                KbEffectArg::Pulse => LightingEffect::DualPulse { color: rgb, speed },
                KbEffectArg::Off => LightingEffect::Off,
            };
            let animated = !matches!(eff, LightingEffect::Static(_) | LightingEffect::Off);
            drop(kb);
            let animator = CorsairRgbAnimator::new();
            animator.start(eff)?;
            if animated {
                println!(
                    "Efecto animado activo{} (Ctrl+C para detener)...",
                    if seconds > 0 {
                        format!(" durante {seconds}s")
                    } else {
                        String::new()
                    }
                );
                if seconds > 0 {
                    std::thread::sleep(std::time::Duration::from_secs(seconds));
                } else {
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(60));
                    }
                }
            } else {
                println!("Efecto aplicado al teclado Corsair");
            }
        }
        KeyboardAction::Mode { mode } => {
            let target = match mode {
                KeyboardModeArg::Hardware => BragiMode::Hardware,
                KeyboardModeArg::Software => BragiMode::Software,
            };
            kb.set_mode(target)?;
            println!("Modo {:?} activado en {}", target, kb.identity().name);
        }
    }

    Ok(())
}

fn run_mouse(action: MouseAction) -> anyhow::Result<()> {
    let mut mouse = AsusRogMouse::open_first()?;

    match action {
        MouseAction::Info { raw } => {
            let info = mouse.inspect();
            println!(
                "{} ({:04x}:{:04x}) — {:?}",
                info.identity.name,
                info.identity.vendor_id,
                info.identity.product_id,
                info.identity.connection
            );
            println!("  HID path:     {}", info.hid_path);
            if let Some(bat) = &info.battery {
                println!(
                    "  Batería:      {}% ({}, {:.3} V, alerta <{}%)",
                    bat.level_percent,
                    if bat.charging { "cargando" } else { "batería" },
                    bat.voltage_mv as f32 / 1000.0,
                    bat.low_warning_percent
                );
                if raw {
                    println!("  RAW batería:  {:02x?}", &bat.raw_response[..bat.raw_response.len().min(16)]);
                }
            } else {
                println!("  Batería:      (no disponible)");
            }
            if !info.dpi_stages.is_empty() {
                println!("  DPI stages:   {:?}", info.dpi_stages);
            }
            if info.polling_rate_hz > 0 {
                println!("  Polling rate: {} Hz", info.polling_rate_hz);
            }
            if raw && !info.raw_dpi_response.is_empty() {
                println!(
                    "  RAW DPI/Rate: {:02x?}",
                    &info.raw_dpi_response[..info.raw_dpi_response.len().min(20)]
                );
            }
        }
        MouseAction::Probe => {
            println!("Probando comandos de lectura 0x12 0x00..0x0F en {}:", mouse.identity().name);
            for sub in 0x00u8..=0x0fu8 {
                match mouse.send_command_raw(&[0x12, sub]) {
                    Ok(resp) => {
                        let len = resp.len().min(20);
                        println!("  0x12 0x{sub:02x} -> {:02x?}", &resp[..len]);
                    }
                    Err(e) => {
                        println!("  0x12 0x{sub:02x} -> ERR: {e}");
                    }
                }
            }
        }
        MouseAction::Buttons => {
            let raw = mouse.read_button_map_raw()?;
            println!(
                "On-board button map (0x12 0x05) for {}:",
                mouse.identity().name
            );
            println!("  RAW (first 36B): {:02x?}", &raw[..raw.len().min(36)]);
            for (slot, code, kind) in AsusRogMouse::parse_button_map(&raw) {
                println!("  slot {:>2}: code=0x{:02x}  type=0x{:02x}", slot, code, kind);
            }
        }
        MouseAction::Battery { raw } => {
            let bat = mouse.read_battery_status()?;
            println!(
                "{}: {}% ({})",
                mouse.identity().name,
                bat.level_percent,
                if bat.charging { "cargando" } else { "batería" }
            );
            if raw {
                println!("RAW: {:02x?}", &bat.raw_response[..bat.raw_response.len().min(16)]);
            }
        }
        MouseAction::Dpi { stages } => {
            mouse.set_dpi_stages(&stages, 0)?;
            println!("DPI actualizado a {:?} en {}", stages, mouse.identity().name);
        }
        MouseAction::Rate { hz } => {
            mouse.set_polling_rate(hz)?;
            println!("Polling rate actualizado a {hz} Hz en {}", mouse.identity().name);
        }
        MouseAction::Rgb {
            mode,
            zone,
            color,
            speed,
        } => {
            let rgb = parse_hex_color(&color)?;
            let effect = match mode {
                RgbModeArg::Off => LightingEffect::Off,
                RgbModeArg::Static => LightingEffect::Static(rgb),
                RgbModeArg::Breathing => LightingEffect::Breathing { color: rgb, speed },
                RgbModeArg::Cycle => LightingEffect::ColorCycle { speed },
            };
            mouse.set_effect(&zone, effect)?;
            println!("RGB actualizado (zona={zone}) en {}", mouse.identity().name);
        }
    }

    Ok(())
}

fn run_audio(filter: Option<&str>, action: AudioAction) -> anyhow::Result<()> {
    let mut audio = LogitechAudioDevice::open_first(filter)?;

    match action {
        AudioAction::Status => {
            let st = audio.status()?;
            println!("hw:{} — {} ({})", st.card_index, st.card_name, st.long_name);
            println!(
                "  Volumen: {}",
                st.volume_percent
                    .map(|v| format!("{v}%"))
                    .unwrap_or_else(|| "N/A".into())
            );
            println!(
                "  Audio silenciado: {}",
                st.playback_muted
                    .map(|m| if m { "sí" } else { "no" })
                    .unwrap_or("N/A")
            );
            println!(
                "  Ganancia Mic: {}",
                st.mic_gain_percent
                    .map(|v| format!("{v}%"))
                    .unwrap_or_else(|| "N/A".into())
            );
            println!(
                "  Mic silenciado: {}",
                st.mic_muted
                    .map(|m| if m { "sí" } else { "no" })
                    .unwrap_or("N/A")
            );
            println!(
                "  Auto Gain Control: {}",
                st.agc_enabled
                    .map(|e| if e { "activado" } else { "desactivado" })
                    .unwrap_or("N/A")
            );
        }
        AudioAction::Volume { percent } => {
            audio.set_volume(percent)?;
            println!("Volumen ajustado a {}% en {}", percent.min(100), audio.card_name());
        }
        AudioAction::Mic { percent } => {
            audio.set_mic_gain(percent)?;
            println!(
                "Ganancia de micrófono ajustada a {}% en {}",
                percent.min(100),
                audio.card_name()
            );
        }
        AudioAction::Mute { state, mic } => {
            let muted = matches!(state, ToggleArg::On);
            if mic {
                audio.set_mic_muted(muted)?;
                println!(
                    "Micrófono {} en {}",
                    if muted { "silenciado" } else { "activo" },
                    audio.card_name()
                );
            } else {
                audio.set_playback_muted(muted)?;
                println!(
                    "Audio {} en {}",
                    if muted { "silenciado" } else { "activo" },
                    audio.card_name()
                );
            }
        }
        AudioAction::Agc { state } => {
            let enabled = matches!(state, ToggleArg::On);
            audio.set_agc(enabled)?;
            println!(
                "Auto Gain Control {} en {}",
                if enabled { "activado" } else { "desactivado" },
                audio.card_name()
            );
        }
    }

    Ok(())
}

fn parse_hex_color(input: &str) -> anyhow::Result<RgbColor> {
    let clean = input.trim().trim_start_matches('#');
    if clean.len() != 6 {
        bail!("color inválido '{input}': usa formato hexadecimal RRGGBB (ej. FF0033)");
    }
    let r = u8::from_str_radix(&clean[0..2], 16).context("componente rojo inválido")?;
    let g = u8::from_str_radix(&clean[2..4], 16).context("componente verde inválido")?;
    let b = u8::from_str_radix(&clean[4..6], 16).context("componente azul inválido")?;
    Ok(RgbColor { r, g, b })
}

fn run_apply_profile() -> anyhow::Result<()> {
    let store = DeviceProfileStore::load_default();
    let mut restored = 0usize;

    if let Some(mp) = &store.mouse {
        if mp.use_onboard_memory {
            println!("⏭ Ratón en modo memoria interna (sin sobrescribir)");
        } else if let Ok(mut mouse) = AsusRogMouse::open_first() {
            if let Some(stages) = &mp.dpi_stages {
                let _ = mouse.set_dpi_stages(stages, 0);
            }
            if let Some(hz) = mp.polling_rate_hz {
                let _ = mouse.set_polling_rate(hz);
            }
            if let Some(rgb) = &mp.rgb {
                let _ = mouse.set_effect(&rgb.zone, rgb.to_lighting_effect());
            }
            println!("✓ Ratón ASUS restaurado");
            restored += 1;
        }
    }

    if let Some(kp) = &store.keyboard {
        if kp.use_onboard_memory {
            println!("⏭ Teclado en modo memoria interna (sin sobrescribir)");
        } else if let Ok(kb) = CorsairBragiKeyboard::open_first() {
            if let Some(b) = kp.brightness_percent {
                let _ = kb.set_brightness(b);
            }
            if let Some(hz) = kp.polling_rate_hz {
                let _ = kb.set_polling_rate(hz);
            }
            if let Some(false) = kp.software_mode {
                let _ = kb.set_mode(BragiMode::Hardware);
            } else if let Some(rgb) = &kp.rgb {
                let _ = kb.set_solid_color(RgbColor {
                    r: rgb.r,
                    g: rgb.g,
                    b: rgb.b,
                });
            }
            println!("✓ Teclado Corsair restaurado");
            restored += 1;
        }
    }

    if let Some(lp) = &store.motherboard {
        if lp.use_onboard_memory {
            println!("⏭ Motherboard en modo memoria interna (sin sobrescribir)");
        } else if let (Some(rgb), Ok(mut mobo)) = (&lp.rgb, AsusAuraMotherboard::open_first()) {
            let _ = mobo.set_effect("all", rgb.to_lighting_effect());
            println!("✓ Motherboard ASUS Aura restaurado");
            restored += 1;
        }
    }

    if let Some(lp) = &store.case_controller {
        if lp.use_onboard_memory {
            println!("⏭ Gabinete NZXT en modo memoria interna (sin sobrescribir)");
        } else if let (Some(rgb), Ok(mut nzxt)) = (&lp.rgb, NzxtSmartDevice::open_first()) {
            let _ = nzxt.set_effect(&rgb.zone, rgb.to_lighting_effect());
            println!("✓ Gabinete NZXT restaurado");
            restored += 1;
        }
    }

    if let Some(lp) = &store.ram {
        if lp.use_onboard_memory {
            println!("⏭ RAM Trident Z en modo memoria interna (sin sobrescribir)");
        } else if let Some(rgb) = &lp.rgb {
            let anim = RamRgbAnimator::new();
            if anim.start(rgb.to_lighting_effect()).is_ok() {
                println!("✓ Memorias RAM Trident Z restauradas");
                restored += 1;
            }
        }
    }

    for (key, ap) in &store.audio {
        if let Ok(mut dev) = LogitechAudioDevice::open_first(Some(key)) {
            if let Some(v) = ap.volume_percent {
                let _ = dev.set_volume(v);
            }
            if let Some(m) = ap.playback_muted {
                let _ = dev.set_playback_muted(m);
            }
            if let Some(g) = ap.mic_gain_percent {
                let _ = dev.set_mic_gain(g);
            }
            if let Some(mm) = ap.mic_muted {
                let _ = dev.set_mic_muted(mm);
            }
            if let Some(agc) = ap.agc_enabled {
                let _ = dev.set_agc(agc);
            }
            println!("✓ Audio '{key}' restaurado");
            restored += 1;
        }
    }

    println!("Restauración completada ({restored} dispositivo(s)).");
    Ok(())
}

fn run_report(show_all: bool, out_path: Option<&std::path::Path>) -> anyhow::Result<()> {
    use std::fmt::Write as _;

    let catalog = DeviceCatalog::load();
    let hid_devices = scan_hid(show_all)?;
    let audio_cards = scan_audio();
    let ram_sticks = EneRamController::discover();

    let os_pretty = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("PRETTY_NAME="))
                .map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "Linux (unknown)".to_string());
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".into());
    let udev_installed = std::path::Path::new("/etc/udev/rules.d/70-peripherals.rules").exists()
        || std::path::Path::new("/usr/lib/udev/rules.d/70-l-hub.rules").exists()
        || std::path::Path::new("/usr/lib/udev/rules.d/70-peripherals.rules").exists();
    let i2c_loaded = std::path::Path::new("/sys/class/i2c-dev").exists();

    let mut md = String::new();
    let _ = writeln!(md, "## Hardware Diagnostic Report — L-Hub");
    let _ = writeln!(md, "*(Anonymized report: no serial numbers, usernames, or hostnames)*\n");
    let _ = writeln!(md, "### Environment");
    let _ = writeln!(md, "- **Distro:** {os_pretty}");
    let _ = writeln!(md, "- **Kernel:** `{kernel}`");
    let _ = writeln!(md, "- **Display session:** `{session}`");
    let _ = writeln!(md, "- **udev rules (`70-l-hub.rules` / `70-peripherals.rules`):** {}", if udev_installed { "Yes" } else { "No" });
    let _ = writeln!(md, "- **`i2c-dev` module:** {}", if i2c_loaded { "Loaded" } else { "Not loaded" });
    let _ = writeln!(md, "- **Loaded `.toml` catalog:** {} definitions\n", catalog.specs().len());

    let _ = writeln!(md, "### HID Devices");
    if hid_devices.is_empty() {
        let _ = writeln!(md, "_No matching HID devices found._\n");
    } else {
        for dev in &hid_devices {
            let vid = u16::from_str_radix(&dev.vendor_id, 16).unwrap_or(0);
            let pid = u16::from_str_radix(&dev.product_id, 16).unwrap_or(0);
            let catalog_tag = match catalog.find_by_usb(vid, pid) {
                Some((spec, _)) => format!("{} ({})", spec.name, spec.status.label()),
                None => "Not in catalog yet".to_string(),
            };
            let _ = writeln!(
                md,
                "- **`{}:{}`** [{:?}] {} ({}) — _{}_",
                dev.vendor_id, dev.product_id, dev.brand, dev.product, dev.manufacturer, catalog_tag
            );
            for iface in &dev.interfaces {
                let perm = if iface.can_open { "OK" } else { "NO PERMISSION" };
                let _ = writeln!(
                    md,
                    "  - `iface {:>2}` | `usage_page=0x{:04x}` `usage=0x{:04x}` | `{}` | `{perm}`",
                    iface.interface_number, iface.usage_page, iface.usage, iface.path
                );
                // Attach HID report descriptor only for vendor-defined interfaces (usage_page >= 0xff00)
                if iface.usage_page >= 0xff00 {
                    if let Some(desc_hex) = read_hid_report_descriptor_hex(&iface.path) {
                        let _ = writeln!(md, "    - `report_descriptor`: `{desc_hex}`");
                    }
                }
            }
        }
        let _ = writeln!(md);
    }

    let _ = writeln!(md, "### ALSA Audio Cards");
    for card in &audio_cards {
        let _ = writeln!(md, "- `hw:{}` — {} ({})", card.index, card.name, card.long_name);
        if !card.controls.is_empty() {
            let _ = writeln!(md, "  - Controls: `{}`", card.controls.join(", "));
        }
    }
    let _ = writeln!(md);

    let _ = writeln!(md, "### RGB RAM Modules (ENE SMBus / I2C)");
    if ram_sticks.is_empty() {
        let _ = writeln!(md, "_No ENE DRAM modules detected._");
    } else {
        for s in &ram_sticks {
            let _ = writeln!(
                md,
                "- `/dev/i2c-{}` ({}) @ `0x{:02x}` — `{}` ({} LEDs)",
                s.bus_index, s.bus_name, s.address, s.firmware_name, s.led_count
            );
        }
    }

    if let Some(path) = out_path {
        std::fs::write(path, &md)?;
        println!("Report saved to {}", path.display());
    } else {
        println!("{md}");
    }

    Ok(())
}

fn read_hid_report_descriptor_hex(dev_path: &str) -> Option<String> {
    let hidraw_name = std::path::Path::new(dev_path).file_name()?.to_str()?;
    let sys_path = format!("/sys/class/hidraw/{hidraw_name}/device/report_descriptor");
    let bytes = std::fs::read(sys_path).ok()?;
    let preview: Vec<String> = bytes.iter().take(64).map(|b| format!("{b:02x}")).collect();
    let suffix = if bytes.len() > 64 { " ..." } else { "" };
    Some(format!("{} ({} B){suffix}", preview.join(" "), bytes.len()))
}

fn run_scan(show_all: bool, as_json: bool) -> anyhow::Result<()> {
    let report = ScanReport {
        hid_devices: scan_hid(show_all)?,
        audio_cards: scan_audio(),
    };

    if as_json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!(
        "=== HID Devices ({}) ===",
        if show_all {
            "all"
        } else {
            "ASUS / Logitech / Blue / Corsair / NZXT / Razer"
        }
    );
    if report.hid_devices.is_empty() {
        println!("  (No matching HID devices found)");
        println!(
            "  Tip: try `--all` or check udev rules in rules/70-peripherals.rules"
        );
    } else {
        for dev in &report.hid_devices {
            println!(
                "\n• [{:?}] {}:{} — {} ({})",
                dev.brand, dev.vendor_id, dev.product_id, dev.product, dev.manufacturer
            );
            if let Some(known) = &dev.known_model {
                println!("  Recognized model: {known}");
            }
            if let Some(serial) = &dev.serial_number {
                println!("  Serial: {serial}");
            }
            for iface in &dev.interfaces {
                let access = if iface.can_open {
                    "OK (lectura/escritura)".to_string()
                } else {
                    format!(
                        "SIN PERMISO ({})",
                        iface.open_error.as_deref().unwrap_or("error")
                    )
                };
                println!(
                    "  - iface {:>2} | usage_page=0x{:04x} usage=0x{:04x} | {} | {}",
                    iface.interface_number, iface.usage_page, iface.usage, iface.path, access
                );
            }
        }
    }

    println!("\n=== Tarjetas de Audio ALSA / USB ===");
    if report.audio_cards.is_empty() {
        println!("  (No se detectaron tarjetas de audio ALSA)");
    } else {
        for card in &report.audio_cards {
            println!("\n• hw:{} — {} ({})", card.index, card.name, card.long_name);
            if card.controls.is_empty() {
                println!("  Controles mixer: (ninguno expuesto directamente en ALSA)");
            } else {
                println!("  Controles mixer: {}", card.controls.join(", "));
            }
        }
    }

    Ok(())
}

fn scan_hid(show_all: bool) -> anyhow::Result<Vec<HidDeviceGroup>> {
    let api = HidApi::new()?;
    let mut grouped: BTreeMap<(u16, u16, String), HidDeviceGroup> = BTreeMap::new();

    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        let brand = Brand::from_vid(vid);

        if !show_all && !brand.is_supported_target() {
            continue;
        }

        let manufacturer = info
            .manufacturer_string()
            .unwrap_or("Desconocido")
            .trim()
            .to_string();
        let product = info
            .product_string()
            .unwrap_or("Dispositivo HID")
            .trim()
            .to_string();
        let serial = info
            .serial_number()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let path_str = info.path().to_string_lossy().to_string();
        let (can_open, open_error) = match api.open_path(info.path()) {
            Ok(_) => (true, None),
            Err(e) => (false, Some(e.to_string())),
        };

        let known_model = DeviceCatalog::load()
            .find_by_usb(vid, pid)
            .map(|(spec, _)| format!("{} ({})", spec.name, spec.status.label()))
            .or_else(|| match vid {
                VID_ASUS => driver_asus::known_model_name(pid).map(str::to_string),
                VID_LOGITECH | VID_BLUE_MICROPHONES => {
                    driver_logitech::known_model_name(vid, pid).map(str::to_string)
                }
                VID_CORSAIR => driver_corsair::known_model_name(pid).map(str::to_string),
                VID_NZXT => driver_nzxt::known_model_name(pid).map(str::to_string),
                _ => None,
            });

        let key = (vid, pid, serial.clone().unwrap_or_default());
        let entry = grouped.entry(key).or_insert_with(|| HidDeviceGroup {
            vendor_id: format!("{vid:04x}"),
            product_id: format!("{pid:04x}"),
            brand,
            manufacturer,
            product,
            known_model,
            serial_number: serial,
            interfaces: Vec::new(),
        });

        entry.interfaces.push(HidInterfaceSummary {
            interface_number: info.interface_number(),
            usage_page: info.usage_page(),
            usage: info.usage(),
            path: path_str,
            can_open,
            open_error,
        });
    }

    Ok(grouped.into_values().collect())
}

fn scan_audio() -> Vec<AudioCardSummary> {
    let mut cards = Vec::new();

    for card in CardIter::new().flatten() {
        let index = card.get_index();
        let name = card.get_name().unwrap_or_else(|_| format!("card{index}"));
        let long_name = card.get_longname().unwrap_or_else(|_| name.clone());

        let mut controls = Vec::new();
        if let Ok(mixer) = Mixer::new(&format!("hw:{index}"), false) {
            for elem in mixer.iter() {
                if let Some(selem) = Selem::new(elem) {
                    if let Ok(ctrl_name) = selem.get_id().get_name() {
                        let mut caps = Vec::new();
                        if selem.has_playback_volume() {
                            caps.push("playback");
                        }
                        if selem.has_capture_volume() {
                            caps.push("capture");
                        }
                        if selem.has_playback_switch() || selem.has_capture_switch() {
                            caps.push("mute");
                        }
                        if caps.is_empty() {
                            controls.push(ctrl_name.to_string());
                        } else {
                            controls.push(format!("{ctrl_name} [{}]", caps.join("/")));
                        }
                    }
                }
            }
        }

        cards.push(AudioCardSummary {
            index,
            name,
            long_name,
            controls,
        });
    }

    cards
}
