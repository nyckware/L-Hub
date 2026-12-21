mod assets;
mod canvas_art;
mod glow;
mod hardware;
mod icons;
mod monitor;
mod theme;
mod tray;

use iced::widget::{
    button, column, container, horizontal_space, image, mouse_area, pick_list, row, scrollable,
    slider, stack, text, text_input, toggler, vertical_space,
};
use iced::{Alignment, Color, ContentFit, Element, Length, Size, Theme};
use l_hub_macros::{MacroRuntime, detect_device_triggers};
use peripherals_core::catalog::DeviceStatus;
use peripherals_core::i18n::I18n;
use peripherals_core::macros::{MacroDefinition, MacroStep, MacroStore, MacroTrigger, RepeatMode};
use peripherals_core::profiles::{DeviceProfileStore, SavedRgb};
use peripherals_core::settings::{
    AppSettings, PackageKind, UpdateErrorKind, UpdateStatus, check_github_update,
    detect_system_package_kind, download_and_install_update,
};

use assets::DeviceImages;
use hardware::{
    AudioSnapshot, DetectedDevice, KeyboardSnapshot, MouseSnapshot, RgbEffectKind, RgbZone,
    UiDeviceKind, apply_audio_agc, apply_audio_mic, apply_audio_mute, apply_audio_volume,
    apply_case_effect, apply_case_fan_duty, apply_headset_eq, apply_keyboard_brightness,
    apply_keyboard_effect, apply_keyboard_mode, apply_keyboard_rate, apply_mobo_effect,
    apply_mouse_dpi_for, apply_mouse_rate_for, apply_mouse_rgb_for, apply_ram_effect,
    apply_saved_profile, apply_sync_all_rgb, export_diagnostic_report, open_external_url,
    open_report_form, open_supported_devices_list, read_audio_snapshot, read_case_fan_rpms,
    read_keyboard_snapshot, read_mouse_snapshot_for, scan_devices, stop_device_animator,
    stop_headset_eq,
};

const COLOR_PRESETS: &[(u8, u8, u8)] = &[
    (34, 211, 238),  // Cyan
    (56, 189, 248),  // Sky
    (129, 140, 248), // Indigo
    (168, 85, 247),  // Violet
    (236, 72, 153),  // Pink
    (239, 68, 68),   // Red
    (249, 115, 22),  // Orange
    (34, 197, 94),   // Green
    (255, 255, 255), // White
];

fn main_window_settings() -> iced::window::Settings {
    let app_icon = iced::window::icon::from_file_data(assets::APP_ICON_PNG, None).ok();
    #[cfg(target_os = "linux")]
    let platform_specific = iced::window::settings::PlatformSpecific {
        application_id: "l-hub".to_string(),
        ..Default::default()
    };
    #[cfg(not(target_os = "linux"))]
    let platform_specific = iced::window::settings::PlatformSpecific::default();

    iced::window::Settings {
        size: Size::new(1280.0, 760.0),
        min_size: Some(Size::new(1220.0, 720.0)),
        decorations: false,
        exit_on_close_request: false,
        icon: app_icon,
        platform_specific,
        ..Default::default()
    }
}

pub fn main() -> iced::Result {
    iced::daemon("L-Hub", App::update, App::view)
        .theme(|_, _| Theme::Dark)
        .subscription(App::subscription)
        .run_with(App::new)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LanguageOption {
    code: String,
    name: String,
}

impl std::fmt::Display for LanguageOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.name, self.code)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum UpdateInstallState {
    Idle,
    Installing,
    Installed,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MouseTab {
    Sensitivity,
    Lighting,
    Buttons,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyboardTab {
    PerformanceRgb,
    Keys,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum QuickButtonAction {
    Default,
    Copy,
    Paste,
    PlayPause,
    VolumeUp,
    VolumeDown,
    Mute,
    Space,
    Enter,
    RunMacro { id: String, name: String },
}

impl QuickButtonAction {
    fn to_steps(&self, custom_macros: &[MacroDefinition]) -> Vec<MacroStep> {
        match self {
            Self::Default => Vec::new(),
            Self::Copy => vec![MacroStep::KeyCombo {
                keys: vec!["KEY_LEFTCTRL".into(), "KEY_C".into()],
            }],
            Self::Paste => vec![MacroStep::KeyCombo {
                keys: vec!["KEY_LEFTCTRL".into(), "KEY_V".into()],
            }],
            Self::PlayPause => vec![MacroStep::KeyTap {
                key: "KEY_PLAYPAUSE".into(),
            }],
            Self::VolumeUp => vec![MacroStep::KeyTap {
                key: "KEY_VOLUMEUP".into(),
            }],
            Self::VolumeDown => vec![MacroStep::KeyTap {
                key: "KEY_VOLUMEDOWN".into(),
            }],
            Self::Mute => vec![MacroStep::KeyTap {
                key: "KEY_MUTE".into(),
            }],
            Self::Space => vec![MacroStep::KeyTap {
                key: "KEY_SPACE".into(),
            }],
            Self::Enter => vec![MacroStep::KeyTap {
                key: "KEY_ENTER".into(),
            }],
            Self::RunMacro { id, .. } => custom_macros
                .iter()
                .find(|m| m.id == *id)
                .map(|m| m.steps.clone())
                .unwrap_or_default(),
        }
    }

    fn all_options(custom_macros: &[MacroDefinition]) -> Vec<Self> {
        let mut opts = vec![
            Self::Default,
            Self::Copy,
            Self::Paste,
            Self::PlayPause,
            Self::VolumeUp,
            Self::VolumeDown,
            Self::Mute,
            Self::Space,
            Self::Enter,
        ];
        for m in custom_macros {
            if !m.id.starts_with("btn_") {
                opts.push(Self::RunMacro {
                    id: m.id.clone(),
                    name: m.name.clone(),
                });
            }
        }
        opts
    }
}

impl std::fmt::Display for QuickButtonAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Default => f.write_str("Predeterminado"),
            Self::Copy => f.write_str("Copiar (Ctrl + C)"),
            Self::Paste => f.write_str("Pegar (Ctrl + V)"),
            Self::PlayPause => f.write_str("Play / Pausa"),
            Self::VolumeUp => f.write_str("Subir volumen"),
            Self::VolumeDown => f.write_str("Bajar volumen"),
            Self::Mute => f.write_str("Silenciar audio"),
            Self::Space => f.write_str("Espacio"),
            Self::Enter => f.write_str("Enter"),
            Self::RunMacro { name, .. } => write!(f, "Macro: {name}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AudioTab {
    Acoustics,
    Equalizer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaseTab {
    Lighting,
    Fans,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HomeFilter {
    All,
    Mice,
    Keyboards,
    Audio,
    System,
}

impl HomeFilter {
    fn matches(self, kind: UiDeviceKind) -> bool {
        match self {
            Self::All => true,
            Self::Mice => kind == UiDeviceKind::Mouse,
            Self::Keyboards => kind == UiDeviceKind::Keyboard,
            Self::Audio => matches!(kind, UiDeviceKind::Headset | UiDeviceKind::Microphone),
            Self::System => matches!(
                kind,
                UiDeviceKind::Motherboard | UiDeviceKind::CaseController | UiDeviceKind::Memory
            ),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::All => "Todos los dispositivos",
            Self::Mice => "Ratones",
            Self::Keyboards => "Teclados",
            Self::Audio => "Audio y Micrófonos",
            Self::System => "Placa base y Gabinete",
        }
    }
}

struct App {
    window_id: Option<iced::window::Id>,
    anim_start: std::time::Instant,
    anim_t: f32,
    images: DeviceImages,
    settings: AppSettings,
    profiles: DeviceProfileStore,
    i18n: I18n,
    show_settings: bool,
    show_rgb_sync: bool,
    show_macros: bool,
    show_profiles_modal: bool,
    update_status: Option<UpdateStatus>,
    update_install_state: UpdateInstallState,
    last_report_msg: Option<String>,
    new_profile_name: String,
    devices: Vec<DetectedDevice>,
    home_filter: HomeFilter,
    selected: Option<DetectedDevice>,
    status_msg: String,
    status_is_error: bool,
    toast_until: Option<std::time::Instant>,

    // Mouse state
    mouse_tab: MouseTab,
    mouse_snapshot: Option<MouseSnapshot>,
    dpi_stages: Vec<u16>,
    polling_rate: u16,
    rgb_mode: RgbEffectKind,
    rgb_zone: RgbZone,
    rgb_r: u8,
    rgb_g: u8,
    rgb_b: u8,
    rgb_speed: u8,

    // Audio state
    audio_tab: AudioTab,
    audio_snapshot: Option<AudioSnapshot>,
    volume: u8,
    mic_gain: u8,
    playback_muted: bool,
    mic_muted: bool,
    agc_enabled: bool,
    eq_enabled: bool,
    eq_bands: [f32; 5],
    bass_boost: u8,
    spatial_mode: driver_logitech::eq::SpatialMode,

    // Keyboard (Corsair) state
    kb_tab: KeyboardTab,
    kb_snapshot: Option<KeyboardSnapshot>,
    kb_brightness: u8,
    kb_polling_rate: u16,
    kb_software_mode: bool,
    kb_effect: RgbEffectKind,
    kb_speed: u8,
    kb_r: u8,
    kb_g: u8,
    kb_b: u8,

    // System RGB & Case Fans state
    case_tab: CaseTab,
    case_fan_duty: u8,
    case_fan_rpms: Vec<u16>,
    sys_effect: RgbEffectKind,
    sys_zone: String,
    sys_speed: u8,
    sys_r: u8,
    sys_g: u8,
    sys_b: u8,

    // Global RGB Sync All state
    sync_effect: RgbEffectKind,
    sync_speed: u8,
    sync_r: u8,
    sync_g: u8,
    sync_b: u8,

    // Universal Macros state
    macro_store: MacroStore,
    selected_macro_idx: Option<usize>,
    custom_macro_key: String,
}

#[derive(Debug, Clone)]
enum Message {
    ScanDevices,
    OpenSettings,
    OpenRgbSync,
    OpenMacros,
    SwitchProfile(String),
    ToggleProfilesModal(bool),
    NewProfileNameChanged(String),
    CreateProfile,
    DeleteProfile(String),
    HotPlugDetected,
    LowBatteryAlert { device: String, percent: u8 },
    SetLanguage(String),
    ToggleAutostart,
    ToggleStartMinimized,
    ToggleMinimizeToTray,
    ToggleShowExperimental,
    ToggleShowOfflineDevices,
    ToggleRestoreProfiles,
    ReapplyProfileNow,
    ToggleDeviceOnboard(UiDeviceKind),
    ToggleAutoCheckUpdates,
    CheckUpdates,
    UpdateChecked { status: UpdateStatus, silent: bool },
    InstallUpdate,
    UpdateInstallFinished(Result<(), String>),
    RestartApp,
    ExportDiagnostic,
    SendReport,
    OpenSupportedDevices,
    OpenDonateKofi,
    OpenDonateSponsors,
    DismissDonateButton,
    DismissError,
    WindowCloseRequested(iced::window::Id),
    DragWindow,
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindowButton,
    TrayShow,
    TrayQuit,
    AnimTick(std::time::Instant),
    SetHomeFilter(HomeFilter),
    SelectDevice(usize),
    GoHome,

    // Mouse actions
    SetMouseTab(MouseTab),
    RefreshMouse,
    DpiChanged(usize, u16),
    ApplyDpi,
    ApplyRate(u16),
    RgbZoneChanged(RgbZone),
    RgbModeChanged(RgbEffectKind),
    RgbPresetSelected(u8, u8, u8),
    RgbRedChanged(u8),
    RgbGreenChanged(u8),
    RgbBlueChanged(u8),
    RgbSpeedChanged(u8),
    ApplyRgb,

    // Audio actions
    RefreshAudio,
    VolumeChanged(u8),
    CommitVolume,
    MicGainChanged(u8),
    CommitMicGain,
    TogglePlaybackMute,
    ToggleMicMute,
    ToggleAgc,
    SetAudioTab(AudioTab),
    ToggleEq,
    EqBandChanged(usize, f32),
    ApplyEqPreset([f32; 5]),
    BassBoostChanged(u8),
    SpatialModeChanged(driver_logitech::eq::SpatialMode),
    CommitEq,

    // Keyboard (Corsair) actions
    SetKbTab(KeyboardTab),
    RefreshKeyboard,
    KbBrightnessChanged(u8),
    CommitKbBrightness,
    ApplyKbRate(u16),
    ApplyKbMode(bool),
    KbPresetSelected(u8, u8, u8),
    KbEffectChanged(RgbEffectKind),
    KbSpeedChanged(u8),
    KbRedChanged(u8),
    KbGreenChanged(u8),
    KbBlueChanged(u8),
    ApplyKbRgb,

    // System RGB actions (Motherboard / Case)
    SysZoneChanged(String),
    SysEffectChanged(RgbEffectKind),
    SysSpeedChanged(u8),
    SysPresetSelected(u8, u8, u8),
    SysRedChanged(u8),
    SysGreenChanged(u8),
    SysBlueChanged(u8),
    ApplySysRgb,
    SetCaseTab(CaseTab),
    CaseFanDutyChanged(u8),
    ApplyCaseFanDuty(u8),
    RefreshCaseFans,
    SyncEffectChanged(RgbEffectKind),
    SyncSpeedChanged(u8),
    SyncPresetSelected(u8, u8, u8),
    SyncRedChanged(u8),
    SyncGreenChanged(u8),
    SyncBlueChanged(u8),
    ApplySyncAllRgb,
    SelectMacro(usize),
    CreateMacro,
    DeleteMacro(usize),
    ToggleMacroEnabled(usize),
    MacroNameChanged(String),
    MacroTriggerChanged(MacroTrigger),
    MacroRepeatChanged(RepeatMode),
    MacroAddStep(MacroStep),
    MacroRemoveStep(usize),
    CustomMacroKeyChanged(String),
    MacroAddCustomKey,
    SaveAndSyncMacros,
    StopAllMacros,
    AssignQuickButton(MacroTrigger, QuickButtonAction),
}

impl App {
    fn new() -> (Self, iced::Task<Message>) {
        let start_minimized = std::env::args().any(|a| a == "--minimized");
        let (window_id, open_task) = if start_minimized {
            (None, iced::Task::none())
        } else {
            let (id, task) = iced::window::open(main_window_settings());
            (Some(id), task.discard())
        };

        let settings = AppSettings::load();
        let profiles = DeviceProfileStore::load_named(&settings.active_profile);
        let macro_store = MacroStore::load();
        if macro_store.macros.iter().any(|m| m.enabled && !m.steps.is_empty()) {
            let _ = MacroRuntime::global().sync_macros(macro_store.macros.clone());
        }
        let selected_macro_idx = if macro_store.macros.is_empty() {
            None
        } else {
            Some(0)
        };
        let i18n = I18n::load(&settings.language);
        let devices = scan_devices();
        let count = devices.len();
        let restored = if settings.restore_profiles_on_start {
            apply_saved_profile(&profiles, &devices)
        } else {
            0
        };
        let status_msg = if restored > 0 {
            format!("{count} dispositivo(s) detectado(s) · perfil restaurado en {restored}")
        } else {
            format!("{count} dispositivo(s) detectado(s)")
        };

        let app = Self {
            window_id,
            anim_start: std::time::Instant::now(),
            anim_t: 0.0,
            images: DeviceImages::load(),
            settings,
            profiles,
            i18n,
            show_settings: false,
            show_rgb_sync: false,
            show_macros: false,
            show_profiles_modal: false,
            update_status: None,
            update_install_state: UpdateInstallState::Idle,
            last_report_msg: None,
            new_profile_name: String::new(),
            devices,
            home_filter: HomeFilter::All,
            selected: None,
            status_msg,
            status_is_error: false,
            toast_until: None,

            mouse_tab: MouseTab::Sensitivity,
            mouse_snapshot: None,
            dpi_stages: vec![400, 800, 1200, 3200],
            polling_rate: 1000,
            rgb_mode: RgbEffectKind::Static,
            rgb_zone: RgbZone::All,
            rgb_r: 34,
            rgb_g: 211,
            rgb_b: 238,
            rgb_speed: 3,

            audio_tab: AudioTab::Acoustics,
            audio_snapshot: None,
            volume: 70,
            mic_gain: 80,
            playback_muted: false,
            mic_muted: false,
            agc_enabled: false,
            eq_enabled: false,
            eq_bands: [0.0; 5],
            bass_boost: 0,
            spatial_mode: driver_logitech::eq::SpatialMode::Off,

            kb_tab: KeyboardTab::PerformanceRgb,
            kb_snapshot: None,
            kb_brightness: 100,
            kb_polling_rate: 1000,
            kb_software_mode: false,
            kb_effect: RgbEffectKind::Static,
            kb_speed: 3,
            kb_r: 34,
            kb_g: 211,
            kb_b: 238,

            case_tab: CaseTab::Lighting,
            case_fan_duty: 60,
            case_fan_rpms: vec![0, 0, 0],
            sys_effect: RgbEffectKind::Static,
            sys_zone: "rgb1".to_string(),
            sys_speed: 3,
            sys_r: 34,
            sys_g: 211,
            sys_b: 238,

            sync_effect: RgbEffectKind::RainbowWave,
            sync_speed: 3,
            sync_r: 34,
            sync_g: 211,
            sync_b: 238,

            macro_store,
            selected_macro_idx,
            custom_macro_key: String::new(),
        };
        let update_task = if app.settings.auto_check_updates {
            let repo = app.settings.update_repo.clone();
            iced::Task::perform(
                async move { check_github_update(&repo, env!("CARGO_PKG_VERSION")) },
                |status| Message::UpdateChecked {
                    status,
                    silent: true,
                },
            )
        } else {
            iced::Task::none()
        };
        (app, iced::Task::batch([open_task, update_task]))
    }

    fn save_active_profile(&self) {
        let _ = self.profiles.save_named(&self.settings.active_profile);
    }

    fn set_ok(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
        self.status_is_error = false;
        self.toast_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
    }

    fn set_err(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
        self.status_is_error = true;
        self.toast_until = None;
    }

    fn handle_update_status(&mut self, status: UpdateStatus, silent: bool) {
        match &status {
            UpdateStatus::UpToDate { current } => {
                if !silent {
                    self.set_ok(format!("v{current} — {}", self.i18n.t("update_up_to_date")));
                    self.update_status = Some(status);
                }
            }
            UpdateStatus::UpdateAvailable { latest, .. } => {
                self.set_ok(format!("{}: v{latest}", self.i18n.t("update_available")));
                self.update_status = Some(status);
            }
            UpdateStatus::Error(kind) => {
                if !silent {
                    let key = match kind {
                        UpdateErrorKind::ConnectionFailed => "update_err_connection",
                        UpdateErrorKind::NoVersionFound => "update_err_not_found",
                        UpdateErrorKind::ServerError => "update_err_server",
                    };
                    let msg = self.i18n.t(key).to_string();
                    self.set_err(msg);
                    self.update_status = Some(status);
                }
            }
        }
    }

    fn commit_audio_dsp(&mut self) {
        let dsp = driver_logitech::eq::AudioDspSettings {
            enabled: self.eq_enabled,
            bands_db: self.eq_bands,
            bass_boost_percent: self.bass_boost,
            spatial_mode: self.spatial_mode,
        };
        let filter = self.current_audio_filter().map(str::to_string);
        match apply_headset_eq(dsp) {
            Ok(msg) => {
                if let Some(key) = filter {
                    let entry = self.profiles.audio.entry(key).or_default();
                    entry.eq_enabled = Some(self.eq_enabled);
                    entry.eq_bands_db = Some(self.eq_bands);
                    entry.bass_boost_percent = Some(self.bass_boost);
                    entry.spatial_mode = Some(self.spatial_mode.as_key().to_string());
                    self.save_active_profile();
                }
                self.set_ok(msg);
            }
            Err(e) => self.set_err(e),
        }
    }

    fn load_mouse(&mut self) {
        match read_mouse_snapshot_for(self.selected.as_ref()) {
            Ok(snap) => {
                self.dpi_stages = snap.dpi_stages.clone();
                self.polling_rate = snap.polling_rate_hz;
                self.mouse_snapshot = Some(snap);
                self.set_ok("Telemetría del ratón actualizada");
            }
            Err(e) => self.set_err(format!("Error leyendo ratón: {e}")),
        }
    }

    fn load_audio(&mut self, filter: Option<&str>) {
        if let Some(key) = filter {
            if let Some(saved) = self.profiles.audio.get(key) {
                if let Some(en) = saved.eq_enabled {
                    self.eq_enabled = en;
                }
                if let Some(bands) = saved.eq_bands_db {
                    self.eq_bands = bands;
                }
                if let Some(bass) = saved.bass_boost_percent {
                    self.bass_boost = bass;
                }
                if let Some(sp) = saved.spatial_mode.as_deref() {
                    self.spatial_mode = driver_logitech::eq::SpatialMode::from_key(sp);
                }
            }
        }
        match read_audio_snapshot(filter) {
            Ok(snap) => {
                if let Some(v) = snap.volume_percent {
                    self.volume = v;
                }
                if let Some(m) = snap.mic_gain_percent {
                    self.mic_gain = m;
                }
                if let Some(pm) = snap.playback_muted {
                    self.playback_muted = pm;
                }
                if let Some(mm) = snap.mic_muted {
                    self.mic_muted = mm;
                }
                if let Some(agc) = snap.agc_enabled {
                    self.agc_enabled = agc;
                }
                self.audio_snapshot = Some(snap);
                self.set_ok("Estado de audio actualizado");
            }
            Err(e) => self.set_err(format!("Error leyendo audio: {e}")),
        }
    }

    fn load_keyboard(&mut self) {
        match read_keyboard_snapshot() {
            Ok(snap) => {
                self.kb_brightness = snap.brightness_percent;
                self.kb_polling_rate = snap.polling_rate_hz;
                self.kb_software_mode = snap.software_mode;
                self.kb_snapshot = Some(snap);
                self.set_ok("Estado del teclado Corsair actualizado");
            }
            Err(e) => self.set_err(format!("Error leyendo teclado Corsair: {e}")),
        }
    }

    fn current_audio_filter(&self) -> Option<&str> {
        self.selected
            .as_ref()
            .and_then(|d| d.filter_hint.as_deref())
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        let needs_anim = self.window_id.is_some()
            && (self.toast_until.is_some()
                || (self.show_rgb_sync && self.sync_effect.needs_speed())
                || (!self.show_settings
                    && !self.show_rgb_sync
                    && match self.selected.as_ref().map(|d| d.kind) {
                        Some(UiDeviceKind::Mouse) => self.rgb_mode.needs_speed(),
                        Some(UiDeviceKind::Keyboard) => self.kb_effect.needs_speed(),
                        Some(
                            UiDeviceKind::Motherboard
                            | UiDeviceKind::CaseController
                            | UiDeviceKind::Memory,
                        ) => self.sys_effect.needs_speed(),
                        _ => false,
                    }));

        let mut subs = vec![
            iced::window::close_requests().map(Message::WindowCloseRequested),
            tray::subscription().map(|ev| match ev {
                tray::TrayEvent::Show => Message::TrayShow,
                tray::TrayEvent::Quit => Message::TrayQuit,
            }),
            monitor::subscription().map(|ev| match ev {
                monitor::MonitorEvent::HardwareChanged => Message::HotPlugDetected,
                monitor::MonitorEvent::LowBattery { device, percent } => {
                    Message::LowBatteryAlert { device, percent }
                }
            }),
            iced::event::listen_with(|event, _status, _window| match event {
                iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
                    iced::mouse::Button::Back,
                )) => Some(Message::GoHome),
                _ => None,
            }),
        ];

        if needs_anim {
            subs.push(iced::window::frames().map(Message::AnimTick));
        }

        iced::Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> iced::Task<Message> {
        match message {
            Message::ScanDevices => {
                self.devices = scan_devices();
                self.set_ok(format!("{} dispositivo(s) detectado(s)", self.devices.len()));
            }
            Message::OpenSettings => {
                self.selected = None;
                self.show_rgb_sync = false;
                self.show_macros = false;
                self.show_settings = true;
            }
            Message::OpenRgbSync => {
                self.selected = None;
                self.show_settings = false;
                self.show_macros = false;
                self.show_rgb_sync = true;
            }
            Message::OpenMacros => {
                self.selected = None;
                self.show_settings = false;
                self.show_rgb_sync = false;
                self.show_macros = true;
            }
            Message::SwitchProfile(name) => {
                self.settings.active_profile = name.clone();
                let _ = self.settings.save();
                self.profiles = DeviceProfileStore::load_named(&name);
                let applied = apply_saved_profile(&self.profiles, &self.devices);
                self.set_ok(format!("Perfil '{name}' activado ({applied} equipo(s))"));
            }
            Message::ToggleProfilesModal(open) => {
                self.show_profiles_modal = open;
                if !open {
                    self.new_profile_name.clear();
                }
            }
            Message::NewProfileNameChanged(val) => {
                self.new_profile_name = val;
            }
            Message::CreateProfile => {
                let candidate = self.new_profile_name.clone();
                match DeviceProfileStore::create_profile(&candidate, &self.profiles) {
                    Ok(slug) => {
                        self.new_profile_name.clear();
                        self.settings.active_profile = slug.clone();
                        let _ = self.settings.save();
                        self.profiles = DeviceProfileStore::load_named(&slug);
                        self.set_ok(format!("Perfil '{slug}' creado y activado"));
                    }
                    Err(e) => self.set_err(e),
                }
            }
            Message::DeleteProfile(name) => {
                match DeviceProfileStore::delete_profile(&name) {
                    Ok(()) => {
                        if self.settings.active_profile.eq_ignore_ascii_case(&name) {
                            self.settings.active_profile = "Desktop".to_string();
                            let _ = self.settings.save();
                            self.profiles = DeviceProfileStore::load_named("Desktop");
                        }
                        self.set_ok(format!("Perfil '{name}' eliminado"));
                    }
                    Err(e) => self.set_err(e),
                }
            }
            Message::HotPlugDetected => {
                self.devices = scan_devices();
                if self.settings.restore_profiles_on_start {
                    let applied = apply_saved_profile(&self.profiles, &self.devices);
                    if applied > 0 {
                        self.set_ok(format!(
                            "Dispositivo detectado · perfil '{}' aplicado",
                            self.settings.active_profile
                        ));
                    }
                }
            }
            Message::LowBatteryAlert { device, percent } => {
                self.set_err(format!("Batería baja: {device} ({percent}%)"));
            }
            Message::SetLanguage(code) => {
                self.i18n.set_language(&code);
                self.settings.language = code;
                match self.settings.save() {
                    Ok(()) => self.set_ok("Idioma actualizado"),
                    Err(e) => self.set_err(format!("Error guardando configuración: {e}")),
                }
            }
            Message::ToggleAutostart => {
                self.settings.autostart = !self.settings.autostart;
                if let Err(e) = self.settings.sync_autostart() {
                    self.set_err(format!("Error configurando autostart: {e}"));
                } else if let Err(e) = self.settings.save() {
                    self.set_err(format!("Error guardando configuración: {e}"));
                } else {
                    self.set_ok(if self.settings.autostart {
                        "Inicio automático activado"
                    } else {
                        "Inicio automático desactivado"
                    });
                }
            }
            Message::ToggleStartMinimized => {
                self.settings.start_minimized = !self.settings.start_minimized;
                let _ = self.settings.sync_autostart();
                match self.settings.save() {
                    Ok(()) => self.set_ok("Preferencia de inicio minimizado guardada"),
                    Err(e) => self.set_err(format!("Error guardando configuración: {e}")),
                }
            }
            Message::ToggleMinimizeToTray => {
                self.settings.minimize_to_tray = !self.settings.minimize_to_tray;
                if let Err(e) = self.settings.save() {
                    self.set_err(format!("Failed to save settings: {e}"));
                }
            }
            Message::ToggleShowExperimental => {
                self.settings.show_experimental = !self.settings.show_experimental;
                match self.settings.save() {
                    Ok(()) => self.set_ok("Filtro de dispositivos experimentales actualizado"),
                    Err(e) => self.set_err(format!("Error guardando configuración: {e}")),
                }
            }
            Message::ToggleShowOfflineDevices => {
                self.settings.show_offline_devices = !self.settings.show_offline_devices;
                match self.settings.save() {
                    Ok(()) => self.set_ok("Preferencia de dispositivos desconectados guardada"),
                    Err(e) => self.set_err(format!("Error guardando configuración: {e}")),
                }
            }
            Message::ToggleRestoreProfiles => {
                self.settings.restore_profiles_on_start = !self.settings.restore_profiles_on_start;
                match self.settings.save() {
                    Ok(()) => self.set_ok("Preferencia de restauración automática guardada"),
                    Err(e) => self.set_err(format!("Error guardando configuración: {e}")),
                }
            }
            Message::ReapplyProfileNow => {
                let n = apply_saved_profile(&self.profiles, &self.devices);
                self.set_ok(format!("Perfil reaplicado a {n} dispositivo(s)"));
            }
            Message::ToggleDeviceOnboard(kind) => {
                let enabled = match kind {
                    UiDeviceKind::Mouse => {
                        let p = self.profiles.mouse.get_or_insert_default();
                        p.use_onboard_memory = !p.use_onboard_memory;
                        p.use_onboard_memory
                    }
                    UiDeviceKind::Keyboard => {
                        let p = self.profiles.keyboard.get_or_insert_default();
                        p.use_onboard_memory = !p.use_onboard_memory;
                        if p.use_onboard_memory {
                            let _ = apply_keyboard_mode(false);
                            self.kb_software_mode = false;
                        }
                        p.use_onboard_memory
                    }
                    UiDeviceKind::Motherboard => {
                        let p = self.profiles.motherboard.get_or_insert_default();
                        p.use_onboard_memory = !p.use_onboard_memory;
                        p.use_onboard_memory
                    }
                    UiDeviceKind::CaseController => {
                        let p = self.profiles.case_controller.get_or_insert_default();
                        p.use_onboard_memory = !p.use_onboard_memory;
                        p.use_onboard_memory
                    }
                    UiDeviceKind::Memory => {
                        let p = self.profiles.ram.get_or_insert_default();
                        p.use_onboard_memory = !p.use_onboard_memory;
                        p.use_onboard_memory
                    }
                    _ => false,
                };
                if enabled {
                    stop_device_animator(kind);
                }
                self.save_active_profile();
                self.set_ok(if enabled {
                    "Modo memoria interna activado (la app no sobrescribirá este equipo al iniciar)"
                } else {
                    "Modo perfil de la app activado (se restaurará al iniciar)"
                });
            }
            Message::ToggleAutoCheckUpdates => {
                self.settings.auto_check_updates = !self.settings.auto_check_updates;
                if let Err(e) = self.settings.save() {
                    self.set_err(format!("Failed to save settings: {e}"));
                }
            }
            Message::CheckUpdates => {
                let status = check_github_update(&self.settings.update_repo, env!("CARGO_PKG_VERSION"));
                self.handle_update_status(status, false);
            }
            Message::UpdateChecked { status, silent } => {
                self.handle_update_status(status, silent);
            }
            Message::InstallUpdate => {
                if let Some(UpdateStatus::UpdateAvailable {
                    url,
                    rpm_url,
                    deb_url,
                    ..
                }) = self.update_status.clone()
                {
                    let can_auto_install = match detect_system_package_kind() {
                        Some(PackageKind::Rpm) => rpm_url.is_some(),
                        Some(PackageKind::Deb) => deb_url.is_some(),
                        None => false,
                    };

                    if can_auto_install {
                        self.update_install_state = UpdateInstallState::Installing;
                        return iced::Task::perform(
                            async move {
                                download_and_install_update(rpm_url.as_deref(), deb_url.as_deref())
                            },
                            Message::UpdateInstallFinished,
                        );
                    } else if let Err(e) = open_external_url(&url) {
                        self.set_err(e);
                    }
                }
            }
            Message::UpdateInstallFinished(res) => match res {
                Ok(()) => {
                    self.update_install_state = UpdateInstallState::Installed;
                    self.set_ok(self.i18n.t("update_installed").to_string());
                }
                Err(e) => {
                    self.update_install_state = UpdateInstallState::Failed(e.clone());
                    self.set_err(e);
                }
            },
            Message::RestartApp => {
                let exe = if std::path::Path::new("/usr/bin/l-hub").exists() {
                    std::path::PathBuf::from("/usr/bin/l-hub")
                } else {
                    std::env::current_exe()
                        .unwrap_or_else(|_| std::path::PathBuf::from("/usr/bin/l-hub"))
                };
                let _ = std::process::Command::new(exe)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
                return iced::exit();
            }
            Message::ExportDiagnostic => {
                let err_ctx = self.status_is_error.then_some(self.status_msg.as_str());
                match export_diagnostic_report(&self.devices, err_ctx) {
                    Ok(path) => {
                        let msg = format!("{}: {}", self.i18n.t("report_saved"), path.display());
                        self.last_report_msg = Some(msg.clone());
                        self.set_ok(msg);
                    }
                    Err(e) => self.set_err(e),
                }
            }
            Message::SendReport => {
                let err_ctx = self.status_is_error.then_some(self.status_msg.as_str());
                match open_report_form(&self.settings.update_repo, &self.devices, err_ctx) {
                    Ok(path) => {
                        let msg = format!("{}: {}", self.i18n.t("report_opened"), path.display());
                        self.last_report_msg = Some(msg.clone());
                        self.set_ok(msg);
                    }
                    Err(e) => self.set_err(e),
                }
            }
            Message::OpenSupportedDevices => {
                if let Err(e) = open_supported_devices_list(&self.settings.update_repo) {
                    self.set_err(e);
                }
            }
            Message::OpenDonateKofi => {
                if let Err(e) = open_external_url("https://ko-fi.com/nyckware") {
                    self.set_err(e);
                }
            }
            Message::OpenDonateSponsors => {
                if let Err(e) = open_external_url("https://github.com/sponsors/nyckware") {
                    self.set_err(e);
                }
            }
            Message::DismissDonateButton => {
                self.settings.hide_donate_button = true;
                let _ = self.settings.save();
            }
            Message::DismissError => {
                self.status_is_error = false;
                self.toast_until = None;
                self.status_msg.clear();
            }
            Message::WindowCloseRequested(id) => {
                if self.settings.minimize_to_tray {
                    if self.window_id == Some(id) {
                        self.window_id = None;
                    }
                    return iced::window::close(id);
                } else {
                    stop_headset_eq();
                    MacroRuntime::global().stop_all();
                    return iced::exit();
                }
            }
            Message::DragWindow => {
                if let Some(id) = self.window_id {
                    return iced::window::drag(id);
                }
            }
            Message::MinimizeWindow => {
                if let Some(id) = self.window_id {
                    return iced::window::minimize(id, true);
                }
            }
            Message::ToggleMaximizeWindow => {
                if let Some(id) = self.window_id {
                    return iced::window::toggle_maximize(id);
                }
            }
            Message::CloseWindowButton => {
                if let Some(id) = self.window_id {
                    if self.settings.minimize_to_tray {
                        self.window_id = None;
                        return iced::window::close(id);
                    } else {
                        stop_headset_eq();
                        return iced::exit();
                    }
                }
            }
            Message::TrayShow => {
                if let Some(id) = self.window_id {
                    return iced::window::gain_focus(id);
                } else {
                    let (id, open_task) = iced::window::open(main_window_settings());
                    self.window_id = Some(id);
                    return open_task.discard();
                }
            }
            Message::TrayQuit => {
                stop_headset_eq();
                MacroRuntime::global().stop_all();
                return iced::exit();
            }
            Message::AnimTick(now) => {
                self.anim_t = now.saturating_duration_since(self.anim_start).as_secs_f32();
                if let Some(until) = self.toast_until {
                    if now >= until {
                        self.toast_until = None;
                    }
                }
            }
            Message::SetHomeFilter(filter) => {
                self.home_filter = filter;
            }
            Message::SelectDevice(idx) => {
                self.show_settings = false;
                self.show_rgb_sync = false;
                self.show_macros = false;
                if let Some(dev) = self.devices.get(idx).cloned() {
                    if !dev.is_online {
                        return iced::Task::none();
                    }
                    let kind = dev.kind;
                    let filter = dev.filter_hint.clone();
                    let has_mouse_hw =
                        dev.supports_dpi || dev.supports_polling_rate || dev.supports_rgb;
                    let supports_rgb = dev.supports_rgb;
                    self.selected = Some(dev);
                    match kind {
                        UiDeviceKind::Mouse => {
                            if !has_mouse_hw {
                                self.mouse_tab = MouseTab::Buttons;
                            } else {
                                self.mouse_tab = MouseTab::Sensitivity;
                            }
                            self.load_mouse();
                        }
                        UiDeviceKind::Keyboard => {
                            if !supports_rgb {
                                self.kb_tab = KeyboardTab::Keys;
                            } else {
                                self.kb_tab = KeyboardTab::PerformanceRgb;
                                self.load_keyboard();
                            }
                        }
                        UiDeviceKind::Motherboard => {
                            self.sys_zone = "all".to_string();
                        }
                        UiDeviceKind::CaseController => {
                            self.sys_zone = "rgb1".to_string();
                            self.case_tab = CaseTab::Lighting;
                            self.case_fan_rpms = read_case_fan_rpms();
                            if let Some(duty) = self
                                .profiles
                                .case_controller
                                .as_ref()
                                .and_then(|p| p.fan_duty_percent)
                            {
                                self.case_fan_duty = duty;
                            }
                        }
                        UiDeviceKind::Memory => {
                            self.sys_zone = "all".to_string();
                        }
                        UiDeviceKind::Headset | UiDeviceKind::Microphone => {
                            self.load_audio(filter.as_deref());
                        }
                    }
                }
            }
            Message::GoHome => {
                if self.show_profiles_modal {
                    self.show_profiles_modal = false;
                    self.new_profile_name.clear();
                } else {
                    self.selected = None;
                    self.show_settings = false;
                    self.show_rgb_sync = false;
                    self.show_macros = false;
                }
            }

            // Mouse
            Message::SetMouseTab(tab) => self.mouse_tab = tab,
            Message::RefreshMouse => self.load_mouse(),
            Message::DpiChanged(idx, val) => {
                if let Some(slot) = self.dpi_stages.get_mut(idx) {
                    *slot = (val / 50).max(2) * 50;
                }
            }
            Message::ApplyDpi => match apply_mouse_dpi_for(self.selected.as_ref(), &self.dpi_stages) {
                Ok(()) => {
                    self.profiles.mouse.get_or_insert_default().dpi_stages =
                        Some(self.dpi_stages.clone());
                    self.save_active_profile();
                    self.set_ok(format!("DPI guardado en ratón y perfil: {:?}", self.dpi_stages));
                }
                Err(e) => self.set_err(format!("Error aplicando DPI: {e}")),
            },
            Message::ApplyRate(hz) => {
                self.polling_rate = hz;
                match apply_mouse_rate_for(self.selected.as_ref(), hz) {
                    Ok(()) => {
                        self.profiles.mouse.get_or_insert_default().polling_rate_hz = Some(hz);
                        self.save_active_profile();
                        self.set_ok(format!("Polling rate actualizado a {hz} Hz"));
                    }
                    Err(e) => self.set_err(format!("Error cambiando polling rate: {e}")),
                }
            }
            Message::RgbZoneChanged(z) => self.rgb_zone = z,
            Message::RgbModeChanged(m) => self.rgb_mode = m,
            Message::RgbPresetSelected(r, g, b) => {
                self.rgb_r = r;
                self.rgb_g = g;
                self.rgb_b = b;
            }
            Message::RgbRedChanged(r) => self.rgb_r = r,
            Message::RgbGreenChanged(g) => self.rgb_g = g,
            Message::RgbBlueChanged(b) => self.rgb_b = b,
            Message::RgbSpeedChanged(s) => self.rgb_speed = s,
            Message::ApplyRgb => match apply_mouse_rgb_for(
                self.selected.as_ref(),
                self.rgb_zone,
                self.rgb_mode,
                self.rgb_r,
                self.rgb_g,
                self.rgb_b,
                self.rgb_speed,
            ) {
                Ok(()) => {
                    self.profiles.mouse.get_or_insert_default().rgb = Some(SavedRgb {
                        mode: self.rgb_mode.as_key().to_string(),
                        zone: self.rgb_zone.as_str().to_string(),
                        r: self.rgb_r,
                        g: self.rgb_g,
                        b: self.rgb_b,
                        speed: self.rgb_speed,
                    });
                    self.save_active_profile();
                    self.set_ok(format!(
                        "Efecto '{}' guardado (zona {})",
                        self.rgb_mode.label(),
                        self.rgb_zone.as_str()
                    ));
                }
                Err(e) => self.set_err(format!("Error aplicando RGB: {e}")),
            },

            // Audio
            Message::RefreshAudio => {
                let filter = self.current_audio_filter().map(str::to_string);
                self.load_audio(filter.as_deref());
            }
            Message::VolumeChanged(v) => self.volume = v,
            Message::CommitVolume => {
                let filter = self.current_audio_filter().map(str::to_string);
                match apply_audio_volume(filter.as_deref(), self.volume) {
                    Ok(()) => {
                        if let Some(key) = filter {
                            self.profiles.audio.entry(key).or_default().volume_percent =
                                Some(self.volume);
                            self.save_active_profile();
                        }
                        self.set_ok(format!("Volumen ajustado a {}%", self.volume));
                    }
                    Err(e) => self.set_err(format!("Error cambiando volumen: {e}")),
                }
            }
            Message::MicGainChanged(v) => self.mic_gain = v,
            Message::CommitMicGain => {
                let filter = self.current_audio_filter().map(str::to_string);
                match apply_audio_mic(filter.as_deref(), self.mic_gain) {
                    Ok(()) => {
                        if let Some(key) = filter {
                            self.profiles.audio.entry(key).or_default().mic_gain_percent =
                                Some(self.mic_gain);
                            self.save_active_profile();
                        }
                        self.set_ok(format!("Ganancia de mic ajustada a {}%", self.mic_gain));
                    }
                    Err(e) => self.set_err(format!("Error cambiando ganancia de mic: {e}")),
                }
            }
            Message::TogglePlaybackMute => {
                self.playback_muted = !self.playback_muted;
                let filter = self.current_audio_filter().map(str::to_string);
                match apply_audio_mute(filter.as_deref(), false, self.playback_muted) {
                    Ok(()) => {
                        if let Some(key) = filter {
                            self.profiles.audio.entry(key).or_default().playback_muted =
                                Some(self.playback_muted);
                            self.save_active_profile();
                        }
                        self.set_ok(if self.playback_muted {
                            "Audio silenciado"
                        } else {
                            "Audio activo"
                        });
                    }
                    Err(e) => self.set_err(format!("Error cambiando mute: {e}")),
                }
            }
            Message::ToggleMicMute => {
                self.mic_muted = !self.mic_muted;
                let filter = self.current_audio_filter().map(str::to_string);
                match apply_audio_mute(filter.as_deref(), true, self.mic_muted) {
                    Ok(()) => {
                        if let Some(key) = filter {
                            self.profiles.audio.entry(key).or_default().mic_muted =
                                Some(self.mic_muted);
                            self.save_active_profile();
                        }
                        self.set_ok(if self.mic_muted {
                            "Micrófono silenciado"
                        } else {
                            "Micrófono activo"
                        });
                    }
                    Err(e) => self.set_err(format!("Error cambiando mute de mic: {e}")),
                }
            }
            Message::ToggleAgc => {
                self.agc_enabled = !self.agc_enabled;
                let filter = self.current_audio_filter().map(str::to_string);
                match apply_audio_agc(filter.as_deref(), self.agc_enabled) {
                    Ok(()) => {
                        if let Some(key) = filter {
                            self.profiles.audio.entry(key).or_default().agc_enabled =
                                Some(self.agc_enabled);
                            self.save_active_profile();
                        }
                        self.set_ok(if self.agc_enabled {
                            "Auto Gain Control activado"
                        } else {
                            "Auto Gain Control desactivado"
                        });
                    }
                    Err(e) => self.set_err(format!("Error cambiando AGC: {e}")),
                }
            }
            Message::SetAudioTab(tab) => self.audio_tab = tab,
            Message::ToggleEq => {
                self.eq_enabled = !self.eq_enabled;
                self.commit_audio_dsp();
            }
            Message::EqBandChanged(idx, val) => {
                if let Some(slot) = self.eq_bands.get_mut(idx) {
                    *slot = (val * 2.0).round() / 2.0; // 0.5 dB steps
                }
            }
            Message::ApplyEqPreset(bands) => {
                self.eq_bands = bands;
                self.eq_enabled = true;
                self.commit_audio_dsp();
            }
            Message::BassBoostChanged(pct) => {
                self.bass_boost = pct;
            }
            Message::SpatialModeChanged(mode) => {
                self.spatial_mode = mode;
                self.commit_audio_dsp();
            }
            Message::CommitEq => {
                self.commit_audio_dsp();
            }

            // Keyboard (Corsair)
            Message::SetKbTab(tab) => self.kb_tab = tab,
            Message::RefreshKeyboard => self.load_keyboard(),
            Message::KbBrightnessChanged(v) => self.kb_brightness = v,
            Message::CommitKbBrightness => match apply_keyboard_brightness(self.kb_brightness) {
                Ok(()) => {
                    self.profiles.keyboard.get_or_insert_default().brightness_percent =
                        Some(self.kb_brightness);
                    self.save_active_profile();
                    self.set_ok(format!("Brillo del teclado ajustado a {}%", self.kb_brightness));
                }
                Err(e) => self.set_err(format!("Error cambiando brillo: {e}")),
            },
            Message::ApplyKbRate(hz) => {
                self.kb_polling_rate = hz;
                match apply_keyboard_rate(hz) {
                    Ok(()) => {
                        self.profiles.keyboard.get_or_insert_default().polling_rate_hz = Some(hz);
                        self.save_active_profile();
                        self.set_ok(format!("Polling rate AXON actualizado a {hz} Hz"));
                    }
                    Err(e) => self.set_err(format!("Error cambiando polling rate: {e}")),
                }
            }
            Message::ApplyKbMode(software) => {
                self.kb_software_mode = software;
                match apply_keyboard_mode(software) {
                    Ok(()) => {
                        self.profiles.keyboard.get_or_insert_default().software_mode =
                            Some(software);
                        self.save_active_profile();
                        self.set_ok(if software {
                            "Teclado en modo Software (RGB directo)"
                        } else {
                            "Teclado en modo Hardware (perfiles internos)"
                        });
                    }
                    Err(e) => self.set_err(format!("Error cambiando modo: {e}")),
                }
            }
            Message::KbPresetSelected(r, g, b) => {
                self.kb_r = r;
                self.kb_g = g;
                self.kb_b = b;
            }
            Message::KbEffectChanged(eff) => self.kb_effect = eff,
            Message::KbSpeedChanged(s) => self.kb_speed = s,
            Message::KbRedChanged(r) => self.kb_r = r,
            Message::KbGreenChanged(g) => self.kb_g = g,
            Message::KbBlueChanged(b) => self.kb_b = b,
            Message::ApplyKbRgb => {
                self.kb_software_mode = true;
                match apply_keyboard_effect(
                    self.kb_effect,
                    self.kb_r,
                    self.kb_g,
                    self.kb_b,
                    self.kb_speed,
                ) {
                    Ok(()) => {
                        let kp = self.profiles.keyboard.get_or_insert_default();
                        kp.software_mode = Some(true);
                        kp.rgb = Some(SavedRgb {
                            mode: self.kb_effect.as_key().to_string(),
                            zone: "all".into(),
                            r: self.kb_r,
                            g: self.kb_g,
                            b: self.kb_b,
                            speed: self.kb_speed,
                        });
                        self.save_active_profile();
                        self.set_ok(format!(
                            "Efecto '{}' guardado y aplicado al teclado",
                            self.kb_effect.label()
                        ));
                    }
                    Err(e) => self.set_err(format!("Error aplicando efecto RGB: {e}")),
                }
            }

            // System RGB (Motherboard / Case)
            Message::SysZoneChanged(z) => self.sys_zone = z,
            Message::SysEffectChanged(e) => self.sys_effect = e,
            Message::SysSpeedChanged(s) => self.sys_speed = s,
            Message::SysPresetSelected(r, g, b) => {
                self.sys_r = r;
                self.sys_g = g;
                self.sys_b = b;
            }
            Message::SysRedChanged(r) => self.sys_r = r,
            Message::SysGreenChanged(g) => self.sys_g = g,
            Message::SysBlueChanged(b) => self.sys_b = b,
            Message::ApplySysRgb => {
                let kind = self.selected.as_ref().map(|d| d.kind);
                let res = match kind {
                    Some(UiDeviceKind::Motherboard) => apply_mobo_effect(
                        self.sys_effect,
                        self.sys_r,
                        self.sys_g,
                        self.sys_b,
                        self.sys_speed,
                    ),
                    Some(UiDeviceKind::CaseController) => apply_case_effect(
                        &self.sys_zone,
                        self.sys_effect,
                        self.sys_r,
                        self.sys_g,
                        self.sys_b,
                        self.sys_speed,
                    ),
                    Some(UiDeviceKind::Memory) => apply_ram_effect(
                        self.sys_effect,
                        self.sys_r,
                        self.sys_g,
                        self.sys_b,
                        self.sys_speed,
                    ),
                    _ => Err("Dispositivo no seleccionado".into()),
                };
                match res {
                    Ok(()) => {
                        let saved_rgb = Some(SavedRgb {
                            mode: self.sys_effect.as_key().to_string(),
                            zone: self.sys_zone.clone(),
                            r: self.sys_r,
                            g: self.sys_g,
                            b: self.sys_b,
                            speed: self.sys_speed,
                        });
                        match kind {
                            Some(UiDeviceKind::Motherboard) => {
                                self.profiles.motherboard.get_or_insert_default().rgb = saved_rgb;
                            }
                            Some(UiDeviceKind::CaseController) => {
                                self.profiles.case_controller.get_or_insert_default().rgb =
                                    saved_rgb;
                            }
                            Some(UiDeviceKind::Memory) => {
                                self.profiles.ram.get_or_insert_default().rgb = saved_rgb;
                            }
                            _ => {}
                        }
                        self.save_active_profile();
                        self.set_ok(format!(
                            "Efecto '{}' guardado y aplicado ({})",
                            self.sys_effect.label(),
                            self.sys_zone
                        ));
                    }
                    Err(e) => self.set_err(format!("Error aplicando RGB: {e}")),
                }
            }
            Message::SetCaseTab(tab) => {
                self.case_tab = tab;
                if tab == CaseTab::Fans {
                    self.case_fan_rpms = read_case_fan_rpms();
                }
            }
            Message::CaseFanDutyChanged(duty) => self.case_fan_duty = duty,
            Message::ApplyCaseFanDuty(duty) => {
                self.case_fan_duty = duty;
                match apply_case_fan_duty(duty) {
                    Ok(()) => {
                        self.profiles
                            .case_controller
                            .get_or_insert_default()
                            .fan_duty_percent = Some(duty);
                        self.save_active_profile();
                        self.case_fan_rpms = read_case_fan_rpms();
                        self.set_ok(format!("Ventiladores ajustados al {duty}%"));
                    }
                    Err(e) => self.set_err(format!("Error ajustando ventiladores: {e}")),
                }
            }
            Message::RefreshCaseFans => {
                self.case_fan_rpms = read_case_fan_rpms();
                self.set_ok("RPM de ventiladores actualizadas");
            }
            Message::SyncEffectChanged(e) => self.sync_effect = e,
            Message::SyncSpeedChanged(s) => self.sync_speed = s,
            Message::SyncPresetSelected(r, g, b) => {
                self.sync_r = r;
                self.sync_g = g;
                self.sync_b = b;
            }
            Message::SyncRedChanged(r) => self.sync_r = r,
            Message::SyncGreenChanged(g) => self.sync_g = g,
            Message::SyncBlueChanged(b) => self.sync_b = b,
            Message::ApplySyncAllRgb => {
                let synced = apply_sync_all_rgb(
                    &self.devices,
                    &mut self.profiles,
                    self.sync_effect,
                    self.sync_r,
                    self.sync_g,
                    self.sync_b,
                    self.sync_speed,
                );
                self.save_active_profile();
                self.set_ok(format!(
                    "RGB '{}' sincronizado en {synced} dispositivo(s)",
                    self.sync_effect.label()
                ));
            }
            Message::SelectMacro(idx) => {
                if idx < self.macro_store.macros.len() {
                    self.selected_macro_idx = Some(idx);
                }
            }
            Message::CreateMacro => {
                let n = self.macro_store.macros.len() + 1;
                self.macro_store.macros.push(MacroDefinition {
                    id: format!("macro_{n}"),
                    name: format!("Macro {n}"),
                    enabled: true,
                    trigger: MacroTrigger::MouseSideForward,
                    repeat_mode: RepeatMode::Once,
                    steps: vec![MacroStep::KeyCombo {
                        keys: vec!["KEY_LEFTCTRL".into(), "KEY_C".into()],
                    }],
                });
                self.selected_macro_idx = Some(self.macro_store.macros.len() - 1);
            }
            Message::DeleteMacro(idx) => {
                if idx < self.macro_store.macros.len() {
                    self.macro_store.macros.remove(idx);
                    self.selected_macro_idx = if self.macro_store.macros.is_empty() {
                        None
                    } else {
                        Some(idx.min(self.macro_store.macros.len() - 1))
                    };
                    let _ = self.macro_store.save();
                    let _ = MacroRuntime::global().sync_macros(self.macro_store.macros.clone());
                    self.set_ok("Macro eliminada");
                }
            }
            Message::ToggleMacroEnabled(idx) => {
                if let Some(m) = self.macro_store.macros.get_mut(idx) {
                    m.enabled = !m.enabled;
                }
                let _ = self.macro_store.save();
                match MacroRuntime::global().sync_macros(self.macro_store.macros.clone()) {
                    Ok(()) => self.set_ok("Estado de macro actualizado"),
                    Err(e) => self.set_err(e),
                }
            }
            Message::MacroNameChanged(name) => {
                if let Some(m) = self
                    .selected_macro_idx
                    .and_then(|i| self.macro_store.macros.get_mut(i))
                {
                    m.name = name;
                }
            }
            Message::MacroTriggerChanged(trigger) => {
                if let Some(m) = self
                    .selected_macro_idx
                    .and_then(|i| self.macro_store.macros.get_mut(i))
                {
                    m.trigger = trigger;
                }
            }
            Message::MacroRepeatChanged(mode) => {
                if let Some(m) = self
                    .selected_macro_idx
                    .and_then(|i| self.macro_store.macros.get_mut(i))
                {
                    m.repeat_mode = mode;
                }
            }
            Message::MacroAddStep(step) => {
                if let Some(m) = self
                    .selected_macro_idx
                    .and_then(|i| self.macro_store.macros.get_mut(i))
                {
                    m.steps.push(step);
                }
            }
            Message::MacroRemoveStep(sidx) => {
                if let Some(m) = self
                    .selected_macro_idx
                    .and_then(|i| self.macro_store.macros.get_mut(i))
                {
                    if sidx < m.steps.len() {
                        m.steps.remove(sidx);
                    }
                }
            }
            Message::CustomMacroKeyChanged(val) => {
                self.custom_macro_key = val;
            }
            Message::MacroAddCustomKey => {
                let raw = self.custom_macro_key.trim().to_ascii_uppercase();
                if !raw.is_empty() {
                    if let Some(m) = self
                        .selected_macro_idx
                        .and_then(|i| self.macro_store.macros.get_mut(i))
                    {
                        m.steps.push(MacroStep::KeyTap { key: raw });
                        self.custom_macro_key.clear();
                    }
                }
            }
            Message::SaveAndSyncMacros => {
                if let Err(e) = self.macro_store.save() {
                    self.set_err(format!("Error guardando macros: {e}"));
                } else {
                    match MacroRuntime::global().sync_macros(self.macro_store.macros.clone()) {
                        Ok(()) => self.set_ok("Macros guardadas y activas"),
                        Err(e) => self.set_err(e),
                    }
                }
            }
            Message::StopAllMacros => {
                MacroRuntime::global().stop_all();
                self.set_ok("Todas las macros detenidas");
            }
            Message::AssignQuickButton(trigger, action) => {
                let id = format!("btn_{}", trigger.evdev_code());
                self.macro_store.macros.retain(|m| m.id != id);
                if action != QuickButtonAction::Default {
                    let steps = action.to_steps(&self.macro_store.macros);
                    if !steps.is_empty() {
                        self.macro_store.macros.push(MacroDefinition {
                            id,
                            name: format!("{action}"),
                            enabled: true,
                            trigger,
                            repeat_mode: RepeatMode::Once,
                            steps,
                        });
                    }
                }
                if let Err(e) = self.macro_store.save() {
                    self.set_err(format!("Error guardando botón: {e}"));
                } else {
                    match MacroRuntime::global().sync_macros(self.macro_store.macros.clone()) {
                        Ok(()) => self.set_ok(format!("Botón actualizado: {action}")),
                        Err(e) => self.set_err(e),
                    }
                }
            }
        }
        iced::Task::none()
    }

    fn view(&self, _window: iced::window::Id) -> Element<'_, Message> {
        let topbar = self.view_topbar();
        let body: Element<'_, Message> = if self.show_settings {
            self.view_settings()
        } else if self.show_rgb_sync {
            self.view_rgb_sync()
        } else if self.show_macros {
            self.view_macros()
        } else {
            match &self.selected {
                None => self.view_home(),
                Some(dev) if dev.kind == UiDeviceKind::Mouse => self.view_mouse(),
                Some(dev) if dev.kind == UiDeviceKind::Keyboard => self.view_keyboard(dev),
                Some(dev)
                    if matches!(
                        dev.kind,
                        UiDeviceKind::Motherboard
                            | UiDeviceKind::CaseController
                            | UiDeviceKind::Memory
                    ) =>
                {
                    self.view_system_rgb(dev)
                }
                Some(dev) => self.view_audio(dev),
            }
        };
        let mut root_col = column![topbar, body].height(Length::Fill);
        if self.status_is_error {
            root_col = root_col.push(self.view_error_banner());
        }

        let base = container(root_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_bg);

        let mut layers = stack![base].width(Length::Fill).height(Length::Fill);

        if self.show_profiles_modal {
            layers = layers.push(self.view_profiles_modal());
        }

        if self.toast_until.is_some() && !self.status_is_error && !self.status_msg.is_empty() {
            let toast = container(
                row![
                    icons::render(icons::Icon::Check, 14.0, theme::ACCENT_GREEN),
                    text(&self.status_msg).size(12).color(theme::TEXT_PRIMARY),
                    button(icons::render(icons::Icon::Close, 11.0, theme::TEXT_MUTED))
                        .padding([4, 6])
                        .style(theme::secondary_btn)
                        .on_press(Message::DismissError),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([9, 16])
            .style(theme::toast_ok_style);

            let overlay = container(toast)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Bottom)
                .padding(20);

            layers = layers.push(overlay);
        }

        layers.into()
    }

    fn view_topbar(&self) -> Element<'_, Message> {
        let left: Element<'_, Message> = if self.selected.is_some()
            || self.show_settings
            || self.show_rgb_sync
            || self.show_macros
        {
            button(
                row![
                    icons::render(icons::Icon::ArrowLeft, 14.0, theme::TEXT_PRIMARY),
                    text(self.i18n.t("back_home")).size(13),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([8, 14])
            .style(theme::secondary_btn)
            .on_press(Message::GoHome)
            .into()
        } else {
            mouse_area(
                row![
                    image(self.images.app_icon.clone())
                        .width(Length::Fixed(28.0))
                        .height(Length::Fixed(28.0))
                        .content_fit(ContentFit::Contain),
                    text(self.i18n.t("app_title"))
                        .size(16)
                        .color(theme::TEXT_PRIMARY),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .on_press(Message::DragWindow)
            .into()
        };

        let mut right = row![].spacing(10).align_y(Alignment::Center);

        if let Some(UpdateStatus::UpdateAvailable { latest, .. }) = &self.update_status {
            right = right.push(
                button(
                    row![
                        icons::render(
                            icons::Icon::Download,
                            14.0,
                            Color::from_rgb(0.04, 0.06, 0.09)
                        ),
                        text(format!("v{latest}"))
                            .size(12)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .style(theme::primary_btn)
                .on_press(Message::OpenSettings),
            );
        }

        let profile_options = DeviceProfileStore::list_profiles();
        let active_profile = Some(self.settings.active_profile.clone());

        right = right
            .push(
                row![
                    pick_list(profile_options, active_profile, Message::SwitchProfile)
                        .width(Length::Fixed(134.0))
                        .padding([6, 12])
                        .text_size(12)
                        .style(theme::hub_pick_list)
                        .menu_style(theme::hub_pick_list_menu),
                    button(icons::render(icons::Icon::Plus, 14.0, theme::ACCENT_CYAN))
                        .padding([7, 9])
                        .style(theme::secondary_btn)
                        .on_press(Message::ToggleProfilesModal(true)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .push(
                button(
                    row![
                        icons::render(icons::Icon::Refresh, 14.0, theme::TEXT_PRIMARY),
                        text(self.i18n.t("scan")).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([7, 14])
                .style(theme::secondary_btn)
                .on_press(Message::ScanDevices),
            );

        if !self.settings.hide_donate_button {
            let heart_pink = Color::from_rgb(0.957, 0.35, 0.56);
            right = right.push(
                container(
                    row![
                        button(
                            row![
                                icons::render(icons::Icon::Heart, 13.0, heart_pink),
                                text(self.i18n.t("donate_btn"))
                                    .size(12)
                                    .color(theme::TEXT_PRIMARY),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .padding([6, 10])
                        .style(theme::win_ctrl_btn)
                        .on_press(Message::OpenDonateKofi),
                        button(icons::render(icons::Icon::Close, 10.0, theme::TEXT_MUTED))
                            .padding([6, 7])
                            .style(theme::win_ctrl_btn)
                            .on_press(Message::DismissDonateButton),
                    ]
                    .spacing(0)
                    .align_y(Alignment::Center),
                )
                .style(theme::card_style),
            );
        }

        right = right
            .push(
                button(
                    row![
                        icons::render(
                            icons::Icon::Settings,
                            14.0,
                            if self.show_settings {
                                theme::ACCENT_CYAN
                            } else {
                                theme::TEXT_MUTED
                            }
                        ),
                        text(self.i18n.t("settings")).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([7, 14])
                .style(theme::nav_btn(self.show_settings))
                .on_press(Message::OpenSettings),
            )
            .push(
                container(text(" "))
                    .width(Length::Fixed(1.0))
                    .height(Length::Fixed(20.0))
                    .style(|_| iced::widget::container::Style {
                        background: Some(iced::Background::Color(theme::BORDER_SUBTLE)),
                        ..Default::default()
                    }),
            )
            .push(
                row![
                    button(icons::render(icons::Icon::Minus, 14.0, theme::TEXT_MUTED))
                        .padding([6, 8])
                        .style(theme::win_ctrl_btn)
                        .on_press(Message::MinimizeWindow),
                    button(icons::render(icons::Icon::Maximize, 13.0, theme::TEXT_MUTED))
                        .padding([6, 8])
                        .style(theme::win_ctrl_btn)
                        .on_press(Message::ToggleMaximizeWindow),
                    button(icons::render(icons::Icon::Close, 14.0, theme::TEXT_PRIMARY))
                        .padding([6, 8])
                        .style(theme::win_close_btn)
                        .on_press(Message::CloseWindowButton),
                ]
                .spacing(2)
                .align_y(Alignment::Center),
            );

        let drag_spacer = mouse_area(
            container(horizontal_space())
                .width(Length::Fill)
                .height(Length::Fixed(34.0)),
        )
        .on_press(Message::DragWindow);

        container(
            row![left, drag_spacer, right]
                .spacing(10)
                .align_y(Alignment::Center)
                .padding([10, 16]),
        )
        .width(Length::Fill)
        .style(theme::topbar_style)
        .into()
    }

    fn view_device_card<'a>(&'a self, idx: usize, dev: &'a DetectedDevice) -> Element<'a, Message> {
        let online = dev.is_online;
        let badge_right: Element<'a, Message> = if !online {
            container(
                text(self.i18n.t("device_offline"))
                    .size(11)
                    .color(theme::TEXT_MUTED),
            )
            .padding([4, 10])
            .style(theme::offline_pill_style)
            .into()
        } else {
            match dev.battery_percent {
                Some(pct) => {
                    let bat_color = if dev.charging {
                        theme::ACCENT_GREEN
                    } else if pct <= 15 {
                        theme::ACCENT_RED
                    } else {
                        theme::ACCENT_CYAN
                    };
                    let mut r = row![
                        icons::render(icons::Icon::Battery, 15.0, bat_color),
                        text(format!("{pct}%")).size(12).color(bat_color),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center);
                    if dev.charging {
                        r = r.push(icons::render(icons::Icon::Zap, 12.0, bat_color));
                    }
                    container(r).padding([4, 10]).style(theme::pill_style)
                }
                .into(),
                None => text(dev.connection.as_str())
                    .size(12)
                    .color(theme::TEXT_MUTED)
                    .into(),
            }
        };

        let art = container(
            image(self.images.for_device(dev))
                .content_fit(ContentFit::Contain)
                .opacity(if online { 1.0 } else { 0.30 })
                .width(Length::Fixed(210.0))
                .height(Length::Fixed(210.0)),
        )
        .width(Length::Fill)
        .height(Length::Fixed(215.0))
        .center_x(Length::Fill)
        .center_y(Length::Fill);

        let card_content = column![
            row![
                text(dev.brand.to_uppercase())
                    .size(11)
                    .color(theme::TEXT_MUTED),
                horizontal_space(),
                badge_right,
            ]
            .align_y(Alignment::Center),
            art,
            column![
                text(&dev.name).size(14).color(if online {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_MUTED
                }),
                row![
                    text(if online {
                        dev.connection.as_str()
                    } else {
                        self.i18n.t("device_offline")
                    })
                    .size(12)
                    .color(theme::TEXT_MUTED),
                    horizontal_space(),
                    text(dev.status.label()).size(10).color(if !online {
                        theme::TEXT_MUTED
                    } else {
                        match dev.status {
                            peripherals_core::catalog::DeviceStatus::Verified => theme::ACCENT_GREEN,
                            peripherals_core::catalog::DeviceStatus::Community => theme::ACCENT_CYAN,
                            peripherals_core::catalog::DeviceStatus::Experimental => {
                                Color::from_rgb(0.96, 0.72, 0.25)
                            }
                        }
                    }),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(3),
        ]
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fill);

        let card_btn = button(card_content)
            .width(Length::Fixed(290.0))
            .height(Length::Fixed(335.0))
            .padding(16)
            .style(if online {
                theme::device_card_btn
            } else {
                theme::device_card_offline_btn
            });

        if online {
            card_btn.on_press(Message::SelectDevice(idx)).into()
        } else {
            card_btn.into()
        }
    }

    fn view_home(&self) -> Element<'_, Message> {
        let visible_device = |d: &&DetectedDevice| -> bool {
            (self.settings.show_experimental || d.status != DeviceStatus::Experimental)
                && (self.settings.show_offline_devices || d.is_online)
        };

        let count_for = |f: HomeFilter| -> usize {
            self.devices
                .iter()
                .filter(|d| visible_device(d) && f.matches(d.kind))
                .count()
        };

        let filter_btn = |label: String, filter: HomeFilter| -> Element<'_, Message> {
            let active = self.home_filter == filter;
            let count = count_for(filter);
            let icon = match filter {
                HomeFilter::All => icons::Icon::Grid,
                HomeFilter::Mice => icons::Icon::Mouse,
                HomeFilter::Keyboards => icons::Icon::Keyboard,
                HomeFilter::Audio => icons::Icon::Headphones,
                HomeFilter::System => icons::Icon::Cpu,
            };
            let icon_color = if active {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_MUTED
            };
            button(
                row![
                    icons::render(icon, 16.0, icon_color),
                    text(label).size(13),
                    horizontal_space(),
                    text(format!("{count}")).size(12).color(icon_color),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .style(theme::nav_btn(active))
            .on_press(Message::SetHomeFilter(filter))
            .into()
        };

        let sidebar = container(
            column![
                text(self.i18n.t("cat_header"))
                    .size(11)
                    .color(theme::TEXT_MUTED),
                filter_btn(self.i18n.t("cat_all").to_string(), HomeFilter::All),
                filter_btn(self.i18n.t("cat_mice").to_string(), HomeFilter::Mice),
                filter_btn(
                    self.i18n.t("cat_keyboards").to_string(),
                    HomeFilter::Keyboards
                ),
                filter_btn(self.i18n.t("cat_audio").to_string(), HomeFilter::Audio),
                filter_btn(self.i18n.t("cat_system").to_string(), HomeFilter::System),
                button(
                    row![
                        icons::render(icons::Icon::Sparkles, 16.0, theme::ACCENT_CYAN),
                        text(self.i18n.t("rgb_sync_nav"))
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([11, 14])
                .style(theme::secondary_btn)
                .on_press(Message::OpenRgbSync),
                button(
                    row![
                        icons::render(icons::Icon::Zap, 16.0, theme::ACCENT_CYAN),
                        text(self.i18n.t("macros_nav"))
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([11, 14])
                .style(theme::secondary_btn)
                .on_press(Message::OpenMacros),
                vertical_space(),
                container(
                    column![
                        text(self.i18n.t("connected_label"))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        text(format!(
                            "{} {}",
                            count_for(HomeFilter::All),
                            self.i18n.t("devices_count")
                        ))
                        .size(16)
                        .color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(4),
                )
                .width(Length::Fill)
                .padding(14)
                .style(theme::card_style),
            ]
            .spacing(8)
            .padding(16),
        )
        .width(Length::Fixed(220.0))
        .height(Length::Fill)
        .style(theme::panel_style);

        let filtered: Vec<(usize, &DetectedDevice)> = self
            .devices
            .iter()
            .enumerate()
            .filter(|(_, d)| visible_device(d) && self.home_filter.matches(d.kind))
            .collect();

        let title_key = match self.home_filter {
            HomeFilter::All => "home_title_all",
            HomeFilter::Mice => "home_title_mice",
            HomeFilter::Keyboards => "home_title_keyboards",
            HomeFilter::Audio => "home_title_audio",
            HomeFilter::System => "home_title_system",
        };

        let header = column![
            text(self.i18n.t(title_key))
                .size(22)
                .color(theme::TEXT_PRIMARY),
            text(self.i18n.t("home_subtitle"))
                .size(13)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(5);

        let content: Element<'_, Message> = if filtered.is_empty() {
            container(
                column![
                    text(self.i18n.t("empty_category_title"))
                        .size(16)
                        .color(theme::TEXT_PRIMARY),
                    text(self.i18n.t("empty_category_desc"))
                        .size(13)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(48)
            .center_x(Length::Fill)
            .style(theme::card_style)
            .into()
        } else {
            let mut cards = row![].spacing(18);
            for (idx, dev) in filtered {
                cards = cards.push(self.view_device_card(idx, dev));
            }
            cards.wrap().into()
        };

        let main_area = scrollable(
            column![header, content]
                .spacing(24)
                .padding([28, 32])
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        row![sidebar, main_area]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let lang_options: Vec<LanguageOption> = self
            .i18n
            .available()
            .into_iter()
            .map(|(code, name)| LanguageOption {
                code: code.to_string(),
                name: name.to_string(),
            })
            .collect();
        let selected_lang = lang_options
            .iter()
            .find(|opt| opt.code == self.i18n.active_code())
            .cloned();

        let toggle_btn = |active: bool, msg: Message| {
            toggler(active)
                .size(22.0)
                .style(theme::hub_toggler)
                .on_toggle(move |_| msg.clone())
        };

        let lang_card = container(
            row![
                column![
                    text(self.i18n.t("settings_lang_title"))
                        .size(15)
                        .color(theme::TEXT_PRIMARY),
                    text(self.i18n.t("settings_lang_desc"))
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(4)
                .width(Length::Fill),
                pick_list(lang_options, selected_lang, |opt| {
                    Message::SetLanguage(opt.code)
                })
                .width(Length::Fixed(210.0))
                .padding([9, 14])
                .text_size(13)
                .style(theme::hub_pick_list)
                .menu_style(theme::hub_pick_list_menu),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(20)
        .style(theme::card_style);

        let startup_card = container(
            column![
                text(self.i18n.t("settings_startup_title"))
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
                row![
                    text(self.i18n.t("settings_autostart"))
                        .size(13)
                        .color(theme::TEXT_PRIMARY)
                        .width(Length::Fill),
                    toggle_btn(self.settings.autostart, Message::ToggleAutostart),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                row![
                    text(self.i18n.t("settings_minimized"))
                        .size(13)
                        .color(theme::TEXT_PRIMARY)
                        .width(Length::Fill),
                    toggle_btn(
                        self.settings.start_minimized,
                        Message::ToggleStartMinimized
                    ),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                row![
                    text(self.i18n.t("settings_minimize_to_tray"))
                        .size(13)
                        .color(theme::TEXT_PRIMARY)
                        .width(Length::Fill),
                    toggle_btn(
                        self.settings.minimize_to_tray,
                        Message::ToggleMinimizeToTray
                    ),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
        .width(Length::Fill)
        .padding(20)
        .style(theme::card_style);

        let devices_card = container(
            column![
                text(self.i18n.t("settings_devices_title"))
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
                row![
                    column![
                        text(self.i18n.t("settings_experimental"))
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                        text(self.i18n.t("settings_experimental_desc"))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    toggle_btn(
                        self.settings.show_experimental,
                        Message::ToggleShowExperimental
                    ),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                row![
                    column![
                        text(self.i18n.t("settings_show_offline"))
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                        text(self.i18n.t("settings_show_offline_desc"))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    toggle_btn(
                        self.settings.show_offline_devices,
                        Message::ToggleShowOfflineDevices
                    ),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                row![
                    column![
                        text(self.i18n.t("settings_restore_profiles"))
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                        text(self.i18n.t("settings_restore_profiles_desc"))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    button(
                        text(self.i18n.t("settings_reapply_now"))
                            .size(12)
                            .wrapping(text::Wrapping::None)
                    )
                    .padding([8, 14])
                    .style(theme::secondary_btn)
                    .on_press(Message::ReapplyProfileNow),
                    toggle_btn(
                        self.settings.restore_profiles_on_start,
                        Message::ToggleRestoreProfiles
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(12),
        )
        .width(Length::Fill)
        .padding(20)
        .style(theme::card_style);

        let update_detail: Element<'_, Message> = match &self.update_status {
            None => text(format!(
                "{}: v{}",
                self.i18n.t("settings_current_version"),
                env!("CARGO_PKG_VERSION"),
            ))
            .size(12)
            .color(theme::TEXT_MUTED)
            .into(),
            Some(UpdateStatus::UpToDate { current }) => row![
                icons::render(icons::Icon::Check, 14.0, theme::ACCENT_GREEN),
                text(format!("v{current} — {}", self.i18n.t("update_up_to_date")))
                    .size(12)
                    .color(theme::ACCENT_GREEN),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into(),
            Some(UpdateStatus::UpdateAvailable {
                current, latest, ..
            }) => match &self.update_install_state {
                UpdateInstallState::Installing => text(self.i18n.t("update_installing"))
                    .size(13)
                    .color(theme::ACCENT_CYAN)
                    .into(),
                UpdateInstallState::Installed => row![
                    icons::render(icons::Icon::Check, 15.0, theme::ACCENT_GREEN),
                    text(self.i18n.t("update_installed"))
                        .size(13)
                        .color(theme::ACCENT_GREEN)
                        .width(Length::Fill),
                    button(
                        text(self.i18n.t("update_restart_now"))
                            .size(12)
                            .wrapping(text::Wrapping::None)
                    )
                    .padding([8, 16])
                    .style(theme::primary_btn)
                    .on_press(Message::RestartApp),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
                UpdateInstallState::Failed(err) => column![
                    row![
                        text(format!(
                            "{}: v{latest} ({}: v{current})",
                            self.i18n.t("update_available"),
                            self.i18n.t("settings_current_version"),
                        ))
                        .size(13)
                        .color(theme::ACCENT_CYAN)
                        .width(Length::Fill),
                        button(
                            text(self.i18n.t("update_download_btn"))
                                .size(12)
                                .wrapping(text::Wrapping::None)
                        )
                        .padding([8, 16])
                        .style(theme::primary_btn)
                        .on_press(Message::InstallUpdate),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                    text(err).size(12).color(theme::ACCENT_RED),
                ]
                .spacing(8)
                .into(),
                UpdateInstallState::Idle => row![
                    text(format!(
                        "{}: v{latest} ({}: v{current})",
                        self.i18n.t("update_available"),
                        self.i18n.t("settings_current_version"),
                    ))
                    .size(13)
                    .color(theme::ACCENT_CYAN)
                    .width(Length::Fill),
                    button(
                        text(self.i18n.t("update_download_btn"))
                            .size(12)
                            .wrapping(text::Wrapping::None)
                    )
                    .padding([8, 16])
                    .style(theme::primary_btn)
                    .on_press(Message::InstallUpdate),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
            },
            Some(UpdateStatus::Error(kind)) => {
                let key = match kind {
                    UpdateErrorKind::ConnectionFailed => "update_err_connection",
                    UpdateErrorKind::NoVersionFound => "update_err_not_found",
                    UpdateErrorKind::ServerError => "update_err_server",
                };
                text(self.i18n.t(key))
                    .size(12)
                    .color(theme::ACCENT_RED)
                    .into()
            }
        };

        let updates_card = container(
            column![
                row![
                    column![
                        text(self.i18n.t("settings_updates_title"))
                            .size(15)
                            .color(theme::TEXT_PRIMARY),
                        text(self.i18n.t("settings_updates_desc"))
                            .size(12)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    button(
                        text(self.i18n.t("settings_check_updates"))
                            .size(12)
                            .wrapping(text::Wrapping::None)
                    )
                    .padding([9, 16])
                    .style(theme::primary_btn)
                    .on_press(Message::CheckUpdates),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                row![
                    text(self.i18n.t("settings_auto_updates"))
                        .size(13)
                        .color(theme::TEXT_PRIMARY)
                        .width(Length::Fill),
                    toggle_btn(
                        self.settings.auto_check_updates,
                        Message::ToggleAutoCheckUpdates
                    ),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                update_detail,
            ]
            .spacing(12),
        )
        .width(Length::Fill)
        .padding(20)
        .style(theme::card_style);

        let mut support_col = column![
            row![
                column![
                    text(self.i18n.t("settings_support_title"))
                        .size(15)
                        .color(theme::TEXT_PRIMARY),
                    text(self.i18n.t("settings_support_desc"))
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(4)
                .width(Length::Fill),
                button(
                    text(self.i18n.t("settings_export_diag"))
                        .size(12)
                        .wrapping(text::Wrapping::None)
                )
                .padding([9, 14])
                .style(theme::secondary_btn)
                .on_press(Message::ExportDiagnostic),
                button(
                    text(self.i18n.t("settings_send_report"))
                        .size(12)
                        .wrapping(text::Wrapping::None)
                )
                .padding([9, 16])
                .style(theme::primary_btn)
                .on_press(Message::SendReport),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10);

        if let Some(msg) = &self.last_report_msg {
            support_col = support_col.push(text(msg).size(12).color(theme::ACCENT_GREEN));
        }

        let support_card = container(support_col)
            .width(Length::Fill)
            .padding(20)
            .style(theme::card_style);

        let heart_pink = Color::from_rgb(0.957, 0.35, 0.56);
        let donate_card = container(
            row![
                icons::render(icons::Icon::Heart, 22.0, heart_pink),
                column![
                    text(self.i18n.t("settings_donate_title"))
                        .size(15)
                        .color(theme::TEXT_PRIMARY),
                    text(self.i18n.t("settings_donate_desc"))
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(4)
                .width(Length::Fill),
                button(
                    row![
                        text(self.i18n.t("settings_donate_sponsors"))
                            .size(12)
                            .wrapping(text::Wrapping::None),
                        icons::render(icons::Icon::ExternalLink, 13.0, theme::TEXT_PRIMARY),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([9, 14])
                .style(theme::secondary_btn)
                .on_press(Message::OpenDonateSponsors),
                button(
                    row![
                        text(self.i18n.t("settings_donate_kofi"))
                            .size(12)
                            .wrapping(text::Wrapping::None),
                        icons::render(icons::Icon::ExternalLink, 13.0, Color::from_rgb(0.04, 0.06, 0.09)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([9, 16])
                .style(theme::primary_btn)
                .on_press(Message::OpenDonateKofi),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(20)
        .style(theme::card_style);

        let about_card = container(
            column![
                row![
                    image(self.images.app_icon.clone())
                        .width(Length::Fixed(34.0))
                        .height(Length::Fixed(34.0))
                        .content_fit(ContentFit::Contain),
                    column![
                        text(self.i18n.t("settings_about_title"))
                            .size(15)
                            .color(theme::TEXT_PRIMARY),
                        text(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(11)
                            .color(theme::ACCENT_CYAN),
                    ]
                    .spacing(2),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                text(self.i18n.t("settings_about_desc"))
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
                column![
                    text(self.i18n.t("settings_about_compat_title"))
                        .size(12)
                        .color(theme::TEXT_PRIMARY),
                    text(self.i18n.t("settings_about_compat_list"))
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(4),
                text(self.i18n.t("settings_about_dev_note"))
                    .size(12)
                    .color(theme::TEXT_MUTED),
                button(
                    row![
                        text(self.i18n.t("settings_about_devices_link"))
                            .size(12)
                            .wrapping(text::Wrapping::None),
                        icons::render(icons::Icon::ExternalLink, 13.0, theme::TEXT_PRIMARY),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .style(theme::secondary_btn)
                .on_press(Message::OpenSupportedDevices),
            ]
            .spacing(12),
        )
        .width(Length::Fill)
        .padding(20)
        .style(theme::card_style);

        let page = scrollable(
            column![
                column![
                    text(self.i18n.t("settings_title"))
                        .size(22)
                        .color(theme::TEXT_PRIMARY),
                    text(self.i18n.t("settings_subtitle"))
                        .size(13)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(5),
                lang_card,
                startup_card,
                devices_card,
                updates_card,
                support_card,
                donate_card,
                about_card,
            ]
            .spacing(18)
            .padding([28, 40])
            .max_width(860),
        )
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(5)
                .margin(2)
                .scroller_width(5),
        ))
        .style(theme::hub_scrollable)
        .width(Length::Fill)
        .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .into()
    }

    fn view_mouse(&self) -> Element<'_, Message> {
        let current_color = Color::from_rgb8(self.rgb_r, self.rgb_g, self.rgb_b);

        // Rail izquierdo
        let battery_block = {
            let pct_text = self
                .mouse_snapshot
                .as_ref()
                .and_then(|s| s.battery_percent)
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "--".to_string());
            let volt_text = self
                .mouse_snapshot
                .as_ref()
                .and_then(|s| s.voltage_mv)
                .map(|v| format!("{:.2} V", v as f32 / 1000.0))
                .unwrap_or_default();

            container(
                column![
                    row![
                        text("BATERÍA").size(11).color(theme::TEXT_MUTED),
                        horizontal_space(),
                        button(text("↻").size(12))
                            .padding([2, 6])
                            .style(theme::secondary_btn)
                            .on_press(Message::RefreshMouse),
                    ]
                    .align_y(Alignment::Center),
                    row![
                        text(pct_text).size(24).color(theme::TEXT_PRIMARY),
                        horizontal_space(),
                        text(volt_text).size(12).color(theme::ACCENT_CYAN),
                    ]
                    .align_y(Alignment::End),
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(14)
            .style(theme::card_style)
        };

        let mouse_onboard = self
            .profiles
            .mouse
            .as_ref()
            .map(|p| p.use_onboard_memory)
            .unwrap_or(false);

        let selected_mouse = self.selected.as_ref();
        let supports_dpi = selected_mouse.map(|d| d.supports_dpi).unwrap_or(true);
        let supports_rate = selected_mouse
            .map(|d| d.supports_polling_rate)
            .unwrap_or(true);
        let supports_rgb = selected_mouse.map(|d| d.supports_rgb).unwrap_or(true);
        let has_perf_tab = supports_dpi || supports_rate;

        let mut rail_col = column![
            text("AJUSTES DE RATÓN")
                .size(11)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(10)
        .padding(16);

        if has_perf_tab {
            rail_col = rail_col.push(
                button(text("Sensibilidad (DPI)").size(13))
                    .width(Length::Fill)
                    .padding([11, 14])
                    .style(theme::nav_btn(self.mouse_tab == MouseTab::Sensitivity))
                    .on_press(Message::SetMouseTab(MouseTab::Sensitivity)),
            );
        }
        if supports_rgb {
            rail_col = rail_col.push(
                button(text("Iluminación RGB").size(13))
                    .width(Length::Fill)
                    .padding([11, 14])
                    .style(theme::nav_btn(self.mouse_tab == MouseTab::Lighting))
                    .on_press(Message::SetMouseTab(MouseTab::Lighting)),
            );
        }
        rail_col = rail_col.push(
            button(
                row![
                    icons::render(icons::Icon::Zap, 14.0, theme::ACCENT_CYAN),
                    text("Botones").size(13),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .style(theme::nav_btn(self.mouse_tab == MouseTab::Buttons))
            .on_press(Message::SetMouseTab(MouseTab::Buttons)),
        );

        rail_col = rail_col.push(vertical_space());
        if has_perf_tab || supports_rgb {
            rail_col = rail_col.push(onboard_memory_card(UiDeviceKind::Mouse, mouse_onboard));
        }
        rail_col = rail_col.push(battery_block);

        let left_rail = container(rail_col)
            .width(Length::Fixed(220.0))
            .height(Length::Fill)
            .style(theme::panel_style);

        // Escenario central
        let device_title = selected_mouse
            .map(|d| d.name.as_str())
            .or_else(|| self.mouse_snapshot.as_ref().map(|s| s.name.as_str()))
            .unwrap_or("Mouse");
        let conn_label = selected_mouse
            .map(|d| d.connection.as_str())
            .or_else(|| self.mouse_snapshot.as_ref().map(|s| s.connection.as_str()))
            .unwrap_or("HID");

        let glow_effect = if supports_rgb {
            self.rgb_mode
        } else {
            RgbEffectKind::Off
        };

        let stage_footer: Element<'_, Message> = if has_perf_tab || supports_rgb {
            row![
                container(text(" "))
                    .width(Length::Fixed(12.0))
                    .height(Length::Fixed(12.0))
                    .style(move |_| iced::widget::container::Style {
                        background: Some(iced::Background::Color(
                            if !supports_rgb || self.rgb_mode == RgbEffectKind::Off {
                                Color::from_rgb(0.25, 0.30, 0.38)
                            } else {
                                current_color
                            }
                        )),
                        border: iced::Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                text(format!(
                    "{} Hz  ·  {} niveles de DPI{}",
                    self.polling_rate,
                    self.dpi_stages.len(),
                    if supports_rgb {
                        format!("  ·  RGB {}", self.rgb_mode.label())
                    } else {
                        String::new()
                    }
                ))
                .size(12)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        } else {
            text(format!("{conn_label} · Macros universales disponibles"))
                .size(12)
                .color(theme::TEXT_MUTED)
                .into()
        };

        let stage = container(
            column![
                column![
                    container(text(conn_label).size(11).color(theme::ACCENT_CYAN))
                        .padding([4, 10])
                        .style(theme::pill_style),
                    text(device_title).size(19).color(theme::TEXT_PRIMARY),
                ]
                .spacing(8)
                .width(Length::Fill),
                stack![
                    glow::AmbientGlow::from_effect(
                        glow_effect,
                        self.rgb_r,
                        self.rgb_g,
                        self.rgb_b,
                        self.rgb_speed,
                        self.anim_t,
                    )
                    .view(),
                    container(
                        image(
                            selected_mouse
                                .map(|d| self.images.for_device(d))
                                .unwrap_or_else(|| self.images.for_kind(UiDeviceKind::Mouse)),
                        )
                            .content_fit(ContentFit::Contain)
                            .width(Length::Fixed(340.0))
                            .height(Length::Fixed(340.0)),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
                ]
                .width(Length::Fill)
                .height(Length::Fill),
                stage_footer,
            ]
            .align_x(Alignment::Center)
            .padding(24)
            .spacing(12),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        // Panel derecho
        let mouse_pid = selected_mouse.map(|d| d.pid).unwrap_or(0);
        let has_side_btns = selected_mouse.map(|d| d.has_side_buttons).unwrap_or(true);
        let right_content: Element<'_, Message> = if self.mouse_tab == MouseTab::Buttons
            || (!has_perf_tab && !supports_rgb)
        {
            self.view_button_remapper(mouse_pid, false, has_side_btns)
        } else {
            match self.mouse_tab {
            MouseTab::Buttons => self.view_button_remapper(mouse_pid, false, has_side_btns),
            MouseTab::Sensitivity => {
                let mut dpi_col = column![
                    text("Niveles de DPI").size(16).color(theme::TEXT_PRIMARY),
                    text("Ajusta las 4 velocidades guardadas en la memoria del ratón (pasos de 50 DPI).")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(10);

                for (idx, &dpi) in self.dpi_stages.iter().enumerate() {
                    let stage_card = container(
                        column![
                            row![
                                text(format!("NIVEL {}", idx + 1))
                                    .size(11)
                                    .color(theme::TEXT_MUTED),
                                horizontal_space(),
                                text(format!("{dpi} DPI"))
                                    .size(14)
                                    .color(theme::ACCENT_CYAN),
                            ],
                            slider(100..=16000, dpi, move |v| Message::DpiChanged(idx, v))
                                .step(50u16)
                                .style(theme::hub_slider),
                        ]
                        .spacing(8),
                    )
                    .padding(14)
                    .style(theme::card_style);
                    dpi_col = dpi_col.push(stage_card);
                }

                dpi_col = dpi_col.push(
                    button(
                        text("Guardar DPI en el ratón")
                            .size(13)
                            .width(Length::Fill)
                            .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(12)
                    .style(theme::primary_btn)
                    .on_press(Message::ApplyDpi),
                );

                let mut rate_row = row![].spacing(8);
                for hz in [125u16, 250, 500, 1000] {
                    rate_row = rate_row.push(
                        button(
                            text(format!("{hz} Hz"))
                                .size(12)
                                .width(Length::Fill)
                                .align_x(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([9, 6])
                        .style(theme::nav_btn(self.polling_rate == hz))
                        .on_press(Message::ApplyRate(hz)),
                    );
                }

                dpi_col = dpi_col.push(
                    column![
                        text("Tasa de sondeo (Polling Rate)")
                            .size(14)
                            .color(theme::TEXT_PRIMARY),
                        rate_row,
                    ]
                    .spacing(10),
                );

                scrollable(dpi_col.spacing(14)).into()
            }

            MouseTab::Lighting => {
                let zones = row![
                    zone_btn("Todas", RgbZone::All, self.rgb_zone),
                    zone_btn("Logo", RgbZone::Logo, self.rgb_zone),
                    zone_btn("Rueda", RgbZone::Wheel, self.rgb_zone),
                    zone_btn("Lateral", RgbZone::Side, self.rgb_zone),
                ]
                .spacing(6);

                let modes = column![
                    row![
                        mode_btn(RgbEffectKind::Static, self.rgb_mode),
                        mode_btn(RgbEffectKind::Breathing, self.rgb_mode),
                    ]
                    .spacing(8),
                    row![
                        mode_btn(RgbEffectKind::ColorCycle, self.rgb_mode),
                        mode_btn(RgbEffectKind::RainbowWave, self.rgb_mode),
                    ]
                    .spacing(8),
                    row![
                        mode_btn(RgbEffectKind::DualPulse, self.rgb_mode),
                        mode_btn(RgbEffectKind::Off, self.rgb_mode),
                    ]
                    .spacing(8),
                ]
                .spacing(8);

                let mut swatches = row![].spacing(8);
                for &(r, g, b) in COLOR_PRESETS {
                    let selected = self.rgb_r == r && self.rgb_g == g && self.rgb_b == b;
                    swatches = swatches.push(
                        button(text(" "))
                            .width(Length::Fixed(26.0))
                            .height(Length::Fixed(26.0))
                            .style(theme::swatch_btn(Color::from_rgb8(r, g, b), selected))
                            .on_press(Message::RgbPresetSelected(r, g, b)),
                    );
                }

                let rgb_sliders = container(
                    column![
                        row![
                            text("Color RGB").size(12).color(theme::TEXT_MUTED),
                            horizontal_space(),
                            text(format!("#{:02X}{:02X}{:02X}", self.rgb_r, self.rgb_g, self.rgb_b))
                                .size(12)
                                .color(theme::ACCENT_CYAN),
                        ],
                        swatches,
                        row![
                            text("R").size(12).color(Color::from_rgb(0.95, 0.4, 0.4)).width(16),
                            slider(0..=255, self.rgb_r, Message::RgbRedChanged).style(theme::hub_slider),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        row![
                            text("G").size(12).color(Color::from_rgb(0.4, 0.9, 0.5)).width(16),
                            slider(0..=255, self.rgb_g, Message::RgbGreenChanged).style(theme::hub_slider),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        row![
                            text("B").size(12).color(Color::from_rgb(0.4, 0.7, 1.0)).width(16),
                            slider(0..=255, self.rgb_b, Message::RgbBlueChanged).style(theme::hub_slider),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(10),
                )
                .padding(14)
                .style(theme::card_style);

                let speed_box = container(
                    column![
                        row![
                            text("Velocidad de efecto").size(12).color(theme::TEXT_MUTED),
                            horizontal_space(),
                            text(format!("{} / 5", self.rgb_speed))
                                .size(12)
                                .color(theme::ACCENT_CYAN),
                        ],
                        slider(1..=5, self.rgb_speed, Message::RgbSpeedChanged)
                            .style(theme::hub_slider),
                    ]
                    .spacing(8),
                )
                .padding(14)
                .style(theme::card_style);

                scrollable(
                    column![
                        text("Estudio RGB Aura").size(16).color(theme::TEXT_PRIMARY),
                        text("Configura color y efecto por zona en el Gladius III.")
                            .size(12)
                            .color(theme::TEXT_MUTED),
                        text("ZONA").size(11).color(theme::TEXT_MUTED),
                        zones,
                        text("EFECTO").size(11).color(theme::TEXT_MUTED),
                        modes,
                        rgb_sliders,
                        speed_box,
                        button(
                            text("Aplicar iluminación RGB")
                                .size(13)
                                .width(Length::Fill)
                                .align_x(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding(12)
                        .style(theme::primary_btn)
                        .on_press(Message::ApplyRgb),
                    ]
                    .spacing(12),
                )
                .into()
            }
            }
        };

        let right_panel = container(right_content)
            .width(Length::Fixed(390.0))
            .height(Length::Fill)
            .padding(22)
            .style(theme::panel_style);

        row![left_rail, stage, right_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_audio<'a>(&'a self, dev: &'a DetectedDevice) -> Element<'a, Message> {
        let card_label = self
            .audio_snapshot
            .as_ref()
            .map(|s| format!("hw:{} ({})", s.card_index, s.card_name))
            .unwrap_or_else(|| dev.connection.clone());

        let mut rail_col = column![
            text("ESTUDIO DE AUDIO")
                .size(11)
                .color(theme::TEXT_MUTED),
            button(text("Acústica y Mic").size(13))
                .width(Length::Fill)
                .padding([11, 14])
                .style(theme::nav_btn(self.audio_tab == AudioTab::Acoustics))
                .on_press(Message::SetAudioTab(AudioTab::Acoustics)),
        ]
        .spacing(10)
        .padding(16);

        if dev.kind == UiDeviceKind::Headset {
            rail_col = rail_col.push(
                button(text("Ecualizador (EQ)").size(13))
                    .width(Length::Fill)
                    .padding([11, 14])
                    .style(theme::nav_btn(self.audio_tab == AudioTab::Equalizer))
                    .on_press(Message::SetAudioTab(AudioTab::Equalizer)),
            );
        }

        let left_rail = container(
            rail_col.push(vertical_space()).push(
                container(
                    column![
                        row![
                            text("TARJETA ALSA").size(11).color(theme::TEXT_MUTED),
                            horizontal_space(),
                            button(text("↻").size(12))
                                .padding([2, 6])
                                .style(theme::secondary_btn)
                                .on_press(Message::RefreshAudio),
                        ]
                        .align_y(Alignment::Center),
                        text(card_label).size(12).color(theme::ACCENT_CYAN),
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding(14)
                .style(theme::card_style),
            ),
        )
        .width(Length::Fixed(220.0))
        .height(Length::Fill)
        .style(theme::panel_style);

        let stage = container(
            column![
                column![
                    container(
                        text(format!("{} · {}", dev.brand, dev.connection))
                            .size(11)
                            .color(theme::ACCENT_CYAN)
                    )
                    .padding([4, 10])
                    .style(theme::pill_style),
                    text(&dev.name).size(19).color(theme::TEXT_PRIMARY),
                ]
                .spacing(8)
                .width(Length::Fill),
                container(
                    image(self.images.for_kind(dev.kind))
                        .content_fit(ContentFit::Contain)
                        .width(Length::Fixed(340.0))
                        .height(Length::Fixed(340.0)),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
                text(if self.mic_muted || self.playback_muted {
                    "Estado: Silenciado"
                } else {
                    "Estado: Audio activo"
                })
                .size(12)
                .color(if self.mic_muted || self.playback_muted {
                    theme::ACCENT_RED
                } else {
                    theme::ACCENT_GREEN
                }),
            ]
            .align_x(Alignment::Center)
            .padding(24)
            .spacing(12),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        let vol_card = container(
            column![
                row![
                    text("Volumen de salida").size(13).color(theme::TEXT_PRIMARY),
                    horizontal_space(),
                    text(format!("{}%", self.volume))
                        .size(14)
                        .color(theme::ACCENT_CYAN),
                    button(text(if self.playback_muted { "Silenciado" } else { "Silenciar" }).size(11))
                        .padding([5, 10])
                        .style(theme::danger_toggle_btn(self.playback_muted))
                        .on_press(Message::TogglePlaybackMute),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                slider(0..=100, self.volume, Message::VolumeChanged)
                    .on_release(Message::CommitVolume)
                    .style(theme::hub_slider),
            ]
            .spacing(10),
        )
        .padding(16)
        .style(theme::card_style);

        let mic_card = container(
            column![
                row![
                    text("Ganancia de micrófono")
                        .size(13)
                        .color(theme::TEXT_PRIMARY),
                    horizontal_space(),
                    text(format!("{}%", self.mic_gain))
                        .size(14)
                        .color(theme::ACCENT_CYAN),
                    button(text(if self.mic_muted { "Muteado" } else { "Mutear" }).size(11))
                        .padding([5, 10])
                        .style(theme::danger_toggle_btn(self.mic_muted))
                        .on_press(Message::ToggleMicMute),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                slider(0..=100, self.mic_gain, Message::MicGainChanged)
                    .on_release(Message::CommitMicGain)
                    .style(theme::hub_slider),
            ]
            .spacing(10),
        )
        .padding(16)
        .style(theme::card_style);

        let agc_card = container(
            row![
                column![
                    text("Auto Gain Control (AGC)")
                        .size(13)
                        .color(theme::TEXT_PRIMARY),
                    text("Control automático de nivel de entrada")
                        .size(11)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(3),
                horizontal_space(),
                toggler(self.agc_enabled)
                    .size(22.0)
                    .style(theme::hub_toggler)
                    .on_toggle(|_| Message::ToggleAgc),
            ]
            .align_y(Alignment::Center),
        )
        .padding(16)
        .style(theme::card_style);

        let right_content: Element<'_, Message> = if dev.kind == UiDeviceKind::Headset
            && self.audio_tab == AudioTab::Equalizer
        {
            let mut preset_row = row![].spacing(6);
            for &(name, bands) in driver_logitech::eq::EQ_PRESETS {
                let active = self.eq_enabled
                    && self
                        .eq_bands
                        .iter()
                        .zip(bands.iter())
                        .all(|(a, b)| (a - b).abs() < 0.05);
                preset_row = preset_row.push(
                    button(
                        text(name)
                            .size(11)
                            .wrapping(text::Wrapping::None),
                    )
                    .padding([6, 10])
                    .style(theme::nav_btn(active))
                    .on_press(Message::ApplyEqPreset(bands)),
                );
            }

            let mut bands_col = column![].spacing(8);
            for (idx, (label, _freq)) in driver_logitech::eq::EQ_BANDS.iter().enumerate() {
                let val = self.eq_bands[idx];
                bands_col = bands_col.push(
                    column![
                        row![
                            text(*label).size(12).color(theme::TEXT_PRIMARY),
                            horizontal_space(),
                            text(format!("{:+.1} dB", val))
                                .size(12)
                                .color(theme::ACCENT_CYAN),
                        ]
                        .align_y(Alignment::Center),
                        slider(-12.0..=12.0, val, move |v| Message::EqBandChanged(idx, v))
                            .step(0.5_f32)
                            .on_release(Message::CommitEq)
                            .style(theme::hub_slider),
                    ]
                    .spacing(3),
                );
            }

            let spatial_row = row![
                button(
                    text(driver_logitech::eq::SpatialMode::Off.label())
                        .size(11)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 6])
                .style(theme::nav_btn(
                    self.spatial_mode == driver_logitech::eq::SpatialMode::Off
                ))
                .on_press(Message::SpatialModeChanged(
                    driver_logitech::eq::SpatialMode::Off
                )),
                button(
                    text(driver_logitech::eq::SpatialMode::Gaming.label())
                        .size(11)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 6])
                .style(theme::nav_btn(
                    self.spatial_mode == driver_logitech::eq::SpatialMode::Gaming
                ))
                .on_press(Message::SpatialModeChanged(
                    driver_logitech::eq::SpatialMode::Gaming
                )),
                button(
                    text(driver_logitech::eq::SpatialMode::Cinema.label())
                        .size(11)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 6])
                .style(theme::nav_btn(
                    self.spatial_mode == driver_logitech::eq::SpatialMode::Cinema
                ))
                .on_press(Message::SpatialModeChanged(
                    driver_logitech::eq::SpatialMode::Cinema
                )),
            ]
            .spacing(6);

            let enhance_card = container(
                column![
                    text("REALCE Y AUDIO ESPACIAL")
                        .size(11)
                        .color(theme::TEXT_MUTED),
                    column![
                        row![
                            text("Realce de graves (Bass Boost)")
                                .size(12)
                                .color(theme::TEXT_PRIMARY),
                            horizontal_space(),
                            text(format!("{}%", self.bass_boost))
                                .size(12)
                                .color(theme::ACCENT_CYAN),
                        ]
                        .align_y(Alignment::Center),
                        slider(0..=100, self.bass_boost, Message::BassBoostChanged)
                            .on_release(Message::CommitEq)
                            .style(theme::hub_slider),
                    ]
                    .spacing(4),
                    column![
                        text("Audio Espacial / Surround Virtual")
                            .size(12)
                            .color(theme::TEXT_PRIMARY),
                        spatial_row,
                    ]
                    .spacing(6),
                ]
                .spacing(12),
            )
            .width(Length::Fill)
            .padding(16)
            .style(theme::card_style);

            scrollable(
                column![
                    row![
                        column![
                            text("Ecualizador y DSP")
                                .size(16)
                                .color(theme::TEXT_PRIMARY),
                            text("Procesamiento PipeWire en tiempo real (salida 'L-Hub EQ').")
                                .size(11)
                                .color(theme::TEXT_MUTED),
                        ]
                        .spacing(3)
                        .width(Length::Fill),
                        toggler(self.eq_enabled)
                            .size(22.0)
                            .style(theme::hub_toggler)
                            .on_toggle(|_| Message::ToggleEq),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                    enhance_card,
                    container(
                        column![
                            text("PRESETS DE EQ").size(11).color(theme::TEXT_MUTED),
                            preset_row,
                        ]
                        .spacing(8),
                    )
                    .width(Length::Fill)
                    .padding(12)
                    .style(theme::card_style),
                    container(bands_col)
                        .width(Length::Fill)
                        .padding(14)
                        .style(theme::card_style),
                    button(
                        text("Aplicar y guardar perfil de audio")
                            .size(13)
                            .width(Length::Fill)
                            .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([10, 16])
                    .style(theme::primary_btn)
                    .on_press(Message::CommitEq),
                ]
                .spacing(10)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 12.0,
                    bottom: 8.0,
                    left: 0.0,
                }),
            )
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(5)
                    .margin(2)
                    .scroller_width(5),
            ))
            .style(theme::hub_scrollable)
            .into()
        } else {
            scrollable(
                column![
                    text("Mezclador USB").size(16).color(theme::TEXT_PRIMARY),
                    text("Control directo sobre ALSA / USB Audio.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    vol_card,
                    mic_card,
                    agc_card,
                ]
                .spacing(14)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 12.0,
                    bottom: 8.0,
                    left: 0.0,
                }),
            )
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(5)
                    .margin(2)
                    .scroller_width(5),
            ))
            .style(theme::hub_scrollable)
            .into()
        };

        let right_panel = container(right_content)
            .width(Length::Fixed(390.0))
            .height(Length::Fill)
            .padding(22)
            .style(theme::panel_style);

        row![left_rail, stage, right_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_keyboard<'a>(&'a self, dev: &'a DetectedDevice) -> Element<'a, Message> {
        let kb_title = if dev.supports_rgb {
            self.kb_snapshot
                .as_ref()
                .map(|s| s.name.as_str())
                .unwrap_or(dev.name.as_str())
        } else {
            dev.name.as_str()
        };
        let pkt_info = if dev.supports_rgb {
            self.kb_snapshot
                .as_ref()
                .map(|s| format!("Bragi · {} B", s.packet_size))
                .unwrap_or_else(|| "Bragi HID".to_string())
        } else {
            dev.connection.clone()
        };

        let kb_onboard = self
            .profiles
            .keyboard
            .as_ref()
            .map(|p| p.use_onboard_memory)
            .unwrap_or(false);

        let mut rail_col = column![
            text("TECLADO")
                .size(11)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(10)
        .padding(16);

        if dev.supports_rgb {
            rail_col = rail_col.push(
                button(text("Iluminación y AXON").size(13))
                    .width(Length::Fill)
                    .padding([11, 14])
                    .style(theme::nav_btn(self.kb_tab == KeyboardTab::PerformanceRgb))
                    .on_press(Message::SetKbTab(KeyboardTab::PerformanceRgb)),
            );
        }

        rail_col = rail_col.push(
            button(
                row![
                    icons::render(icons::Icon::Zap, 14.0, theme::ACCENT_CYAN),
                    text("Teclas y Macros").size(13),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .style(theme::nav_btn(self.kb_tab == KeyboardTab::Keys))
            .on_press(Message::SetKbTab(KeyboardTab::Keys)),
        );

        rail_col = rail_col.push(vertical_space());

        if dev.supports_rgb {
            rail_col = rail_col.push(onboard_memory_card(UiDeviceKind::Keyboard, kb_onboard));
            rail_col = rail_col.push(
                container(
                    column![
                        row![
                            text("PROTOCOLO").size(11).color(theme::TEXT_MUTED),
                            horizontal_space(),
                            button(icons::render(icons::Icon::Refresh, 12.0, theme::TEXT_PRIMARY))
                                .padding([3, 6])
                                .style(theme::secondary_btn)
                                .on_press(Message::RefreshKeyboard),
                        ]
                        .align_y(Alignment::Center),
                        text(pkt_info).size(12).color(theme::ACCENT_CYAN),
                        text(if self.kb_software_mode {
                            "Modo: Software"
                        } else {
                            "Modo: Hardware"
                        })
                        .size(11)
                        .color(theme::TEXT_MUTED),
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding(14)
                .style(theme::card_style),
            );
        } else {
            let bat_label = match dev.battery_percent {
                Some(p) if dev.charging => format!("{p}% (Cargando)"),
                Some(p) => format!("{p}%"),
                None => "Conectado".to_string(),
            };
            rail_col = rail_col.push(
                container(
                    column![
                        text("CONEXIÓN / BATERÍA").size(11).color(theme::TEXT_MUTED),
                        text(pkt_info).size(12).color(theme::ACCENT_CYAN),
                        text(bat_label).size(13).color(theme::ACCENT_GREEN),
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding(14)
                .style(theme::card_style),
            );
        }

        let left_rail = container(rail_col)
            .width(Length::Fixed(220.0))
            .height(Length::Fill)
            .style(theme::panel_style);

        let current_color = Color::from_rgb8(self.kb_r, self.kb_g, self.kb_b);

        let kb_image_area: Element<'a, Message> = if dev.supports_rgb {
            stack![
                glow::AmbientGlow::from_effect(
                    self.kb_effect,
                    self.kb_r,
                    self.kb_g,
                    self.kb_b,
                    self.kb_speed,
                    self.anim_t,
                )
                .view(),
                container(
                    image(self.images.for_device(dev))
                        .content_fit(ContentFit::Contain)
                        .width(Length::Fixed(390.0))
                        .height(Length::Fixed(340.0)),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            container(
                image(self.images.for_device(dev))
                    .content_fit(ContentFit::Contain)
                    .width(Length::Fixed(390.0))
                    .height(Length::Fixed(340.0)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
        };

        let kb_footer: Element<'a, Message> = if dev.supports_rgb {
            row![
                container(text(" "))
                    .width(Length::Fixed(12.0))
                    .height(Length::Fixed(12.0))
                    .style(move |_| iced::widget::container::Style {
                        background: Some(iced::Background::Color(current_color)),
                        border: iced::Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                text(format!(
                    "{} Hz  ·  Brillo {}%  ·  {}",
                    self.kb_polling_rate,
                    self.kb_brightness,
                    if self.kb_software_mode {
                        "Modo Software"
                    } else {
                        "Modo Hardware"
                    }
                ))
                .size(12)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        } else {
            text(format!("{}  ·  Teclas y Macros por software", dev.connection))
                .size(12)
                .color(theme::TEXT_MUTED)
                .into()
        };

        let stage = container(
            column![
                column![
                    container(
                        text(format!("{} · {}", dev.brand, dev.connection))
                            .size(11)
                            .color(theme::ACCENT_CYAN)
                    )
                    .padding([4, 10])
                    .style(theme::pill_style),
                    text(kb_title).size(19).color(theme::TEXT_PRIMARY),
                ]
                .spacing(8)
                .width(Length::Fill),
                kb_image_area,
                kb_footer,
            ]
            .align_x(Alignment::Center)
            .padding(24)
            .spacing(12),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        let brightness_card = container(
            column![
                row![
                    text("Brillo general").size(13).color(theme::TEXT_PRIMARY),
                    horizontal_space(),
                    text(format!("{}%", self.kb_brightness))
                        .size(14)
                        .color(theme::ACCENT_CYAN),
                ],
                slider(0..=100, self.kb_brightness, Message::KbBrightnessChanged)
                    .on_release(Message::CommitKbBrightness)
                    .style(theme::hub_slider),
            ]
            .spacing(10),
        )
        .padding(14)
        .style(theme::card_style);

        let mode_row = row![
            button(
                text("Hardware (Onboard)")
                    .size(12)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9, 6])
            .style(theme::nav_btn(!self.kb_software_mode))
            .on_press(Message::ApplyKbMode(false)),
            button(
                text("Software (RGB directo)")
                    .size(12)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9, 6])
            .style(theme::nav_btn(self.kb_software_mode))
            .on_press(Message::ApplyKbMode(true)),
        ]
        .spacing(8);

        let mut swatches = row![].spacing(8);
        for &(r, g, b) in COLOR_PRESETS {
            let selected = self.kb_r == r && self.kb_g == g && self.kb_b == b;
            swatches = swatches.push(
                button(text(" "))
                    .width(Length::Fixed(26.0))
                    .height(Length::Fixed(26.0))
                    .style(theme::swatch_btn(Color::from_rgb8(r, g, b), selected))
                    .on_press(Message::KbPresetSelected(r, g, b)),
            );
        }

        let effects_grid = column![
            row![
                kb_effect_btn(RgbEffectKind::Static, self.kb_effect),
                kb_effect_btn(RgbEffectKind::Breathing, self.kb_effect),
            ]
            .spacing(8),
            row![
                kb_effect_btn(RgbEffectKind::ColorCycle, self.kb_effect),
                kb_effect_btn(RgbEffectKind::RainbowWave, self.kb_effect),
            ]
            .spacing(8),
            row![
                kb_effect_btn(RgbEffectKind::DualPulse, self.kb_effect),
                kb_effect_btn(RgbEffectKind::Off, self.kb_effect),
            ]
            .spacing(8),
        ]
        .spacing(8);

        let needs_color = self.kb_effect.needs_color();
        let needs_speed = self.kb_effect.needs_speed();

        let mut rgb_inner = column![
            text("EFECTO RGB").size(11).color(theme::TEXT_MUTED),
            effects_grid,
        ]
        .spacing(10);

        if needs_color {
            rgb_inner = rgb_inner
                .push(
                    row![
                        text("Color principal").size(12).color(theme::TEXT_MUTED),
                        horizontal_space(),
                        text(format!("#{:02X}{:02X}{:02X}", self.kb_r, self.kb_g, self.kb_b))
                            .size(12)
                            .color(theme::ACCENT_CYAN),
                    ],
                )
                .push(swatches)
                .push(
                    row![
                        text("R").size(12).color(Color::from_rgb(0.95, 0.4, 0.4)).width(16),
                        slider(0..=255, self.kb_r, Message::KbRedChanged).style(theme::hub_slider),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        text("G").size(12).color(Color::from_rgb(0.4, 0.9, 0.5)).width(16),
                        slider(0..=255, self.kb_g, Message::KbGreenChanged).style(theme::hub_slider),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        text("B").size(12).color(Color::from_rgb(0.4, 0.7, 1.0)).width(16),
                        slider(0..=255, self.kb_b, Message::KbBlueChanged).style(theme::hub_slider),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
        }

        if needs_speed {
            rgb_inner = rgb_inner.push(
                column![
                    row![
                        text("Velocidad de animación").size(12).color(theme::TEXT_MUTED),
                        horizontal_space(),
                        text(format!("{} / 5", self.kb_speed))
                            .size(12)
                            .color(theme::ACCENT_CYAN),
                    ],
                    slider(1..=5, self.kb_speed, Message::KbSpeedChanged).style(theme::hub_slider),
                ]
                .spacing(6),
            );
        }

        rgb_inner = rgb_inner.push(
            button(
                text("Aplicar efecto RGB al teclado")
                    .size(13)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(11)
            .style(theme::primary_btn)
            .on_press(Message::ApplyKbRgb),
        );

        let rgb_card = container(rgb_inner)
            .padding(14)
            .style(theme::card_style);

        let mut rate_row_1 = row![].spacing(6);
        for hz in [125u16, 250, 500, 1000] {
            rate_row_1 = rate_row_1.push(
                button(
                    text(format!("{hz} Hz"))
                        .size(11)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 4])
                .style(theme::nav_btn(self.kb_polling_rate == hz))
                .on_press(Message::ApplyKbRate(hz)),
            );
        }
        let mut rate_row_2 = row![].spacing(6);
        for hz in [2000u16, 4000, 8000] {
            rate_row_2 = rate_row_2.push(
                button(
                    text(format!("{hz} Hz"))
                        .size(11)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 4])
                .style(theme::nav_btn(self.kb_polling_rate == hz))
                .on_press(Message::ApplyKbRate(hz)),
            );
        }

        let right_content: Element<'_, Message> = if self.kb_tab == KeyboardTab::Keys {
            self.view_button_remapper(dev.pid, true, true)
        } else {
            scrollable(
                column![
                    text(kb_title).size(16).color(theme::TEXT_PRIMARY),
                    text("Protocolo Corsair Bragi: brillo, RGB directo y tasa AXON.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    brightness_card,
                    text("MODO DE ILUMINACIÓN").size(11).color(theme::TEXT_MUTED),
                    mode_row,
                    rgb_card,
                    text("TASA DE SONDEO AXON").size(11).color(theme::TEXT_MUTED),
                    column![rate_row_1, rate_row_2].spacing(6),
                ]
                .spacing(12)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 12.0,
                    bottom: 8.0,
                    left: 0.0,
                }),
            )
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(5)
                    .margin(2)
                    .scroller_width(5),
            ))
            .style(theme::hub_scrollable)
            .into()
        };

        let right_panel = container(right_content)
            .width(Length::Fixed(390.0))
            .height(Length::Fill)
            .padding(22)
            .style(theme::panel_style);

        row![left_rail, stage, right_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_system_rgb<'a>(&'a self, dev: &'a DetectedDevice) -> Element<'a, Message> {
        let is_case = dev.kind == UiDeviceKind::CaseController;
        let current_color = Color::from_rgb8(self.sys_r, self.sys_g, self.sys_b);

        let sys_onboard = match dev.kind {
            UiDeviceKind::Motherboard => self
                .profiles
                .motherboard
                .as_ref()
                .map(|p| p.use_onboard_memory)
                .unwrap_or(false),
            UiDeviceKind::CaseController => self
                .profiles
                .case_controller
                .as_ref()
                .map(|p| p.use_onboard_memory)
                .unwrap_or(false),
            UiDeviceKind::Memory => self
                .profiles
                .ram
                .as_ref()
                .map(|p| p.use_onboard_memory)
                .unwrap_or(false),
            _ => false,
        };

        let mut rail_col = column![
            text(match dev.kind {
                UiDeviceKind::CaseController => "GABINETE NZXT",
                UiDeviceKind::Memory => "MEMORIAS RAM",
                _ => "MOTHERBOARD ASUS",
            })
            .size(11)
            .color(theme::TEXT_MUTED),
            button(text("Iluminación RGB").size(13))
                .width(Length::Fill)
                .padding([11, 14])
                .style(theme::nav_btn(
                    dev.kind != UiDeviceKind::CaseController || self.case_tab == CaseTab::Lighting
                ))
                .on_press(Message::SetCaseTab(CaseTab::Lighting)),
        ]
        .spacing(10)
        .padding(16);

        if dev.kind == UiDeviceKind::CaseController {
            rail_col = rail_col.push(
                button(text("Ventiladores").size(13))
                    .width(Length::Fill)
                    .padding([11, 14])
                    .style(theme::nav_btn(self.case_tab == CaseTab::Fans))
                    .on_press(Message::SetCaseTab(CaseTab::Fans)),
            );
        }

        let left_rail = container(
            rail_col
                .push(vertical_space())
                .push(onboard_memory_card(dev.kind, sys_onboard))
                .push(
                    container(
                        column![
                            text("CONEXIÓN").size(11).color(theme::TEXT_MUTED),
                            text(&dev.connection).size(12).color(theme::ACCENT_CYAN),
                        ]
                        .spacing(6),
                    )
                    .width(Length::Fill)
                    .padding(14)
                    .style(theme::card_style),
                ),
        )
        .width(Length::Fixed(220.0))
        .height(Length::Fill)
        .style(theme::panel_style);

        let stage = container(
            column![
                column![
                    container(
                        text(format!("{} · {}", dev.brand, dev.connection))
                            .size(11)
                            .color(theme::ACCENT_CYAN)
                    )
                    .padding([4, 10])
                    .style(theme::pill_style),
                    text(&dev.name).size(19).color(theme::TEXT_PRIMARY),
                ]
                .spacing(8)
                .width(Length::Fill),
                stack![
                    glow::AmbientGlow::from_effect(
                        self.sys_effect,
                        self.sys_r,
                        self.sys_g,
                        self.sys_b,
                        self.sys_speed,
                        self.anim_t,
                    )
                    .view(),
                    container(
                        image(self.images.for_kind(dev.kind))
                            .content_fit(ContentFit::Contain)
                            .width(Length::Fixed(360.0))
                            .height(Length::Fixed(360.0)),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
                ]
                .width(Length::Fill)
                .height(Length::Fill),
                row![
                    container(text(" "))
                        .width(Length::Fixed(12.0))
                        .height(Length::Fixed(12.0))
                        .style(move |_| iced::widget::container::Style {
                            background: Some(iced::Background::Color(
                                if self.sys_effect == RgbEffectKind::Off {
                                    Color::from_rgb(0.25, 0.30, 0.38)
                                } else {
                                    current_color
                                }
                            )),
                            border: iced::Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    text(format!(
                        "Efecto: {}  ·  Canal: {}",
                        self.sys_effect.label(),
                        self.sys_zone.to_uppercase()
                    ))
                    .size(12)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .align_x(Alignment::Center)
            .padding(24)
            .spacing(12),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        let mut panel_col = column![
            text(match dev.kind {
                UiDeviceKind::CaseController => "Control RGB NZXT",
                UiDeviceKind::Memory => "Control Trident Z RGB",
                _ => "Control ASUS Aura Sync",
            })
            .size(16)
            .color(theme::TEXT_PRIMARY),
            text(match dev.kind {
                UiDeviceKind::CaseController => {
                    "Controla las tiras/ventiladores conectados a RGB1 y RGB2 del gabinete."
                }
                UiDeviceKind::Memory => {
                    "Controla la iluminación RGB de todos los módulos RAM por SMBus (ENE DRAM)."
                }
                _ => "Controla los LEDs integrados y los headers RGB/ARGB de tu placa base.",
            })
            .size(12)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(12);

        if is_case {
            let zone_row = row![
                sys_zone_btn("RGB1", "rgb1", &self.sys_zone),
                sys_zone_btn("RGB2", "rgb2", &self.sys_zone),
                sys_zone_btn("Ambos", "all", &self.sys_zone),
            ]
            .spacing(8);
            panel_col = panel_col
                .push(text("CANAL").size(11).color(theme::TEXT_MUTED))
                .push(zone_row);
        }

        let effects_grid = column![
            row![
                sys_effect_btn(RgbEffectKind::Static, self.sys_effect),
                sys_effect_btn(RgbEffectKind::Breathing, self.sys_effect),
            ]
            .spacing(8),
            row![
                sys_effect_btn(RgbEffectKind::ColorCycle, self.sys_effect),
                sys_effect_btn(RgbEffectKind::RainbowWave, self.sys_effect),
            ]
            .spacing(8),
            row![
                sys_effect_btn(RgbEffectKind::DualPulse, self.sys_effect),
                sys_effect_btn(RgbEffectKind::Off, self.sys_effect),
            ]
            .spacing(8),
        ]
        .spacing(8);

        let mut swatches = row![].spacing(8);
        for &(r, g, b) in COLOR_PRESETS {
            let selected = self.sys_r == r && self.sys_g == g && self.sys_b == b;
            swatches = swatches.push(
                button(text(" "))
                    .width(Length::Fixed(26.0))
                    .height(Length::Fixed(26.0))
                    .style(theme::swatch_btn(Color::from_rgb8(r, g, b), selected))
                    .on_press(Message::SysPresetSelected(r, g, b)),
            );
        }

        let mut rgb_inner = column![
            text("EFECTO RGB").size(11).color(theme::TEXT_MUTED),
            effects_grid,
        ]
        .spacing(10);

        if self.sys_effect.needs_color() {
            rgb_inner = rgb_inner
                .push(
                    row![
                        text("Color principal").size(12).color(theme::TEXT_MUTED),
                        horizontal_space(),
                        text(format!(
                            "#{:02X}{:02X}{:02X}",
                            self.sys_r, self.sys_g, self.sys_b
                        ))
                        .size(12)
                        .color(theme::ACCENT_CYAN),
                    ],
                )
                .push(swatches)
                .push(
                    row![
                        text("R").size(12).color(Color::from_rgb(0.95, 0.4, 0.4)).width(16),
                        slider(0..=255, self.sys_r, Message::SysRedChanged).style(theme::hub_slider),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        text("G").size(12).color(Color::from_rgb(0.4, 0.9, 0.5)).width(16),
                        slider(0..=255, self.sys_g, Message::SysGreenChanged)
                            .style(theme::hub_slider),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        text("B").size(12).color(Color::from_rgb(0.4, 0.7, 1.0)).width(16),
                        slider(0..=255, self.sys_b, Message::SysBlueChanged)
                            .style(theme::hub_slider),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
        }

        if self.sys_effect.needs_speed() {
            rgb_inner = rgb_inner.push(
                column![
                    row![
                        text("Velocidad").size(12).color(theme::TEXT_MUTED),
                        horizontal_space(),
                        text(format!("{} / 5", self.sys_speed))
                            .size(12)
                            .color(theme::ACCENT_CYAN),
                    ],
                    slider(1..=5, self.sys_speed, Message::SysSpeedChanged)
                        .style(theme::hub_slider),
                ]
                .spacing(6),
            );
        }

        rgb_inner = rgb_inner.push(
            button(
                text("Aplicar iluminación RGB")
                    .size(13)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(11)
            .style(theme::primary_btn)
            .on_press(Message::ApplySysRgb),
        );

        panel_col = panel_col.push(
            container(rgb_inner)
                .padding(14)
                .style(theme::card_style),
        );

        let right_content: Element<'_, Message> = if dev.kind == UiDeviceKind::CaseController
            && self.case_tab == CaseTab::Fans
        {
            let mut rpm_col = column![
                row![
                    text("LECTURA DE VENTILADORES (RPM)")
                        .size(11)
                        .color(theme::TEXT_MUTED),
                    horizontal_space(),
                    button(icons::render(icons::Icon::Refresh, 12.0, theme::TEXT_PRIMARY))
                        .padding([4, 7])
                        .style(theme::secondary_btn)
                        .on_press(Message::RefreshCaseFans),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(8);

            for (i, rpm) in self.case_fan_rpms.iter().enumerate() {
                rpm_col = rpm_col.push(
                    row![
                        text(format!("Ventilador {}", i + 1))
                            .size(12)
                            .color(theme::TEXT_PRIMARY),
                        horizontal_space(),
                        text(if *rpm > 0 {
                            format!("{rpm} RPM")
                        } else {
                            "—".to_string()
                        })
                        .size(12)
                        .color(theme::ACCENT_CYAN),
                    ]
                    .align_y(Alignment::Center),
                );
            }

            let preset_btn = |label: &'static str, duty: u8| {
                button(
                    text(label)
                        .size(11)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 6])
                .style(theme::nav_btn(self.case_fan_duty == duty))
                .on_press(Message::ApplyCaseFanDuty(duty))
            };

            scrollable(
                column![
                    text("Control de Ventiladores")
                        .size(16)
                        .color(theme::TEXT_PRIMARY),
                    text("Control PWM de 3 canales (NZXT Smart Device V2).")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    container(rpm_col)
                        .width(Length::Fill)
                        .padding(14)
                        .style(theme::card_style),
                    container(
                        column![
                            text("PRESETS RÁPIDOS").size(11).color(theme::TEXT_MUTED),
                            row![
                                preset_btn("Silencioso (35%)", 35),
                                preset_btn("Balanceado (60%)", 60),
                            ]
                            .spacing(8),
                            row![
                                preset_btn("Rendimiento (85%)", 85),
                                preset_btn("Máximo (100%)", 100),
                            ]
                            .spacing(8),
                        ]
                        .spacing(8),
                    )
                    .width(Length::Fill)
                    .padding(14)
                    .style(theme::card_style),
                    container(
                        column![
                            row![
                                text("Velocidad manual").size(12).color(theme::TEXT_PRIMARY),
                                horizontal_space(),
                                text(format!("{}%", self.case_fan_duty))
                                    .size(13)
                                    .color(theme::ACCENT_CYAN),
                            ],
                            slider(20..=100, self.case_fan_duty, Message::CaseFanDutyChanged)
                                .style(theme::hub_slider),
                            button(
                                text("Aplicar velocidad")
                                    .size(13)
                                    .width(Length::Fill)
                                    .align_x(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding(11)
                            .style(theme::primary_btn)
                            .on_press(Message::ApplyCaseFanDuty(self.case_fan_duty)),
                        ]
                        .spacing(10),
                    )
                    .width(Length::Fill)
                    .padding(14)
                    .style(theme::card_style),
                ]
                .spacing(12)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 12.0,
                    bottom: 8.0,
                    left: 0.0,
                }),
            )
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(5)
                    .margin(2)
                    .scroller_width(5),
            ))
            .style(theme::hub_scrollable)
            .into()
        } else {
            scrollable(panel_col.padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 8.0,
                left: 0.0,
            }))
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(5)
                    .margin(2)
                    .scroller_width(5),
            ))
            .style(theme::hub_scrollable)
            .into()
        };

        let right_panel = container(right_content)
            .width(Length::Fixed(390.0))
            .height(Length::Fill)
            .padding(22)
            .style(theme::panel_style);

        row![left_rail, stage, right_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_rgb_sync(&self) -> Element<'_, Message> {
        let rgb_device_count = self
            .devices
            .iter()
            .filter(|d| {
                matches!(
                    d.kind,
                    UiDeviceKind::Mouse
                        | UiDeviceKind::Keyboard
                        | UiDeviceKind::Motherboard
                        | UiDeviceKind::CaseController
                        | UiDeviceKind::Memory
                )
            })
            .count();

        let stage = container(
            column![
                column![
                    container(
                        text(format!("RGB Sync · {rgb_device_count} equipo(s)"))
                            .size(11)
                            .color(theme::ACCENT_CYAN)
                    )
                    .padding([4, 10])
                    .style(theme::pill_style),
                    text("Sincronización RGB Global")
                        .size(20)
                        .color(theme::TEXT_PRIMARY),
                    text("Aplica el mismo color o efecto a todos tus periféricos y componentes compatibles a la vez.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(6)
                .width(Length::Fill),
                stack![
                    glow::AmbientGlow::from_effect(
                        self.sync_effect,
                        self.sync_r,
                        self.sync_g,
                        self.sync_b,
                        self.sync_speed,
                        self.anim_t,
                    )
                    .view(),
                    container(
                        column![
                            icons::render(icons::Icon::Sparkles, 64.0, theme::ACCENT_CYAN),
                            text(self.sync_effect.label())
                                .size(18)
                                .color(theme::TEXT_PRIMARY),
                            text(format!(
                                "#{:02X}{:02X}{:02X} · Velocidad {}/5",
                                self.sync_r, self.sync_g, self.sync_b, self.sync_speed
                            ))
                            .size(12)
                            .color(theme::TEXT_MUTED),
                        ]
                        .spacing(10)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
                ]
                .width(Length::Fill)
                .height(Length::Fill),
            ]
            .padding(24)
            .spacing(12),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        let sync_btn = |kind: RgbEffectKind| {
            button(
                text(kind.label())
                    .size(12)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9, 6])
            .style(theme::nav_btn(self.sync_effect == kind))
            .on_press(Message::SyncEffectChanged(kind))
        };

        let mut swatches = row![].spacing(8);
        for &(r, g, b) in COLOR_PRESETS {
            let selected = self.sync_r == r && self.sync_g == g && self.sync_b == b;
            swatches = swatches.push(
                button(text(" "))
                    .width(Length::Fixed(26.0))
                    .height(Length::Fixed(26.0))
                    .style(theme::swatch_btn(Color::from_rgb8(r, g, b), selected))
                    .on_press(Message::SyncPresetSelected(r, g, b)),
            );
        }

        let mut controls = column![
            text("EFECTO GLOBAL").size(11).color(theme::TEXT_MUTED),
            row![
                sync_btn(RgbEffectKind::Static),
                sync_btn(RgbEffectKind::Breathing),
            ]
            .spacing(8),
            row![
                sync_btn(RgbEffectKind::ColorCycle),
                sync_btn(RgbEffectKind::RainbowWave),
            ]
            .spacing(8),
            row![
                sync_btn(RgbEffectKind::DualPulse),
                sync_btn(RgbEffectKind::Off),
            ]
            .spacing(8),
        ]
        .spacing(10);

        if self.sync_effect.needs_color() {
            controls = controls
                .push(swatches)
                .push(
                    row![
                        text("R").size(12).color(Color::from_rgb(0.95, 0.4, 0.4)).width(16),
                        slider(0..=255, self.sync_r, Message::SyncRedChanged)
                            .style(theme::hub_slider),
                        text(format!("{}", self.sync_r))
                            .size(11)
                            .color(theme::TEXT_MUTED)
                            .width(28),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        text("G").size(12).color(Color::from_rgb(0.35, 0.9, 0.55)).width(16),
                        slider(0..=255, self.sync_g, Message::SyncGreenChanged)
                            .style(theme::hub_slider),
                        text(format!("{}", self.sync_g))
                            .size(11)
                            .color(theme::TEXT_MUTED)
                            .width(28),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        text("B").size(12).color(Color::from_rgb(0.35, 0.7, 0.98)).width(16),
                        slider(0..=255, self.sync_b, Message::SyncBlueChanged)
                            .style(theme::hub_slider),
                        text(format!("{}", self.sync_b))
                            .size(11)
                            .color(theme::TEXT_MUTED)
                            .width(28),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
        }

        if self.sync_effect.needs_speed() {
            controls = controls.push(
                column![
                    row![
                        text("Velocidad").size(12).color(theme::TEXT_MUTED),
                        horizontal_space(),
                        text(format!("{}/5", self.sync_speed))
                            .size(12)
                            .color(theme::ACCENT_CYAN),
                    ],
                    slider(1..=5, self.sync_speed, Message::SyncSpeedChanged)
                        .style(theme::hub_slider),
                ]
                .spacing(6),
            );
        }

        controls = controls.push(
            button(
                text("Sincronizar todos los equipos")
                    .size(13)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(12)
            .style(theme::primary_btn)
            .on_press(Message::ApplySyncAllRgb),
        );

        let right_panel = container(
            scrollable(
                container(controls)
                    .padding(16)
                    .style(theme::card_style),
            )
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(5)
                    .margin(2)
                    .scroller_width(5),
            ))
            .style(theme::hub_scrollable),
        )
        .width(Length::Fixed(390.0))
        .height(Length::Fill)
        .padding(22)
        .style(theme::panel_style);

        row![stage, right_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn current_quick_action(&self, trigger: MacroTrigger) -> QuickButtonAction {
        let id = format!("btn_{}", trigger.evdev_code());
        let Some(existing) = self.macro_store.macros.iter().find(|m| m.id == id && m.enabled)
        else {
            return QuickButtonAction::Default;
        };
        let opts = QuickButtonAction::all_options(&self.macro_store.macros);
        for opt in opts {
            if opt != QuickButtonAction::Default && format!("{opt}") == existing.name {
                return opt;
            }
        }
        QuickButtonAction::Default
    }

    fn view_button_remapper(
        &self,
        pid: u16,
        is_keyboard: bool,
        has_side_buttons: bool,
    ) -> Element<'_, Message> {
        let mut triggers = detect_device_triggers(pid, is_keyboard);
        if !is_keyboard && !has_side_buttons {
            triggers.retain(|t| {
                !matches!(
                    t,
                    MacroTrigger::MouseSideForward | MacroTrigger::MouseSideBack
                )
            });
        }
        let options = QuickButtonAction::all_options(&self.macro_store.macros);

        let mut list_col = column![
            text(if is_keyboard {
                "Teclas configurables"
            } else {
                "Botones del ratón"
            })
            .size(16)
            .color(theme::TEXT_PRIMARY),
            text("Asigna accesos rápidos, controles multimedia o cualquiera de tus macros directamente a cada botón detectado.")
                .size(12)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(12);

        for trig in triggers {
            let selected = Some(self.current_quick_action(trig));
            list_col = list_col.push(
                container(
                    column![
                        text(trig.label()).size(12).color(theme::TEXT_PRIMARY),
                        pick_list(options.clone(), selected, move |act| {
                            Message::AssignQuickButton(trig, act)
                        })
                        .width(Length::Fill)
                        .padding([8, 12])
                        .text_size(12)
                        .style(theme::hub_pick_list)
                        .menu_style(theme::hub_pick_list_menu),
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding(14)
                .style(theme::card_style),
            );
        }

        list_col = list_col.push(
            button(
                row![
                    icons::render(icons::Icon::Zap, 14.0, theme::ACCENT_CYAN),
                    text("Abrir editor de Macros avanzadas").size(12),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(theme::secondary_btn)
            .on_press(Message::OpenMacros),
        );

        scrollable(list_col.padding(iced::Padding {
            top: 0.0,
            right: 12.0,
            bottom: 8.0,
            left: 0.0,
        }))
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(5)
                .margin(2)
                .scroller_width(5),
        ))
        .style(theme::hub_scrollable)
        .into()
    }

    fn view_macros(&self) -> Element<'_, Message> {
        let mut list_col = column![
            row![
                text("MACROS").size(11).color(theme::TEXT_MUTED),
                horizontal_space(),
                text(format!("{}", self.macro_store.macros.len()))
                    .size(11)
                    .color(theme::ACCENT_CYAN),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        for (idx, m) in self.macro_store.macros.iter().enumerate() {
            let selected = self.selected_macro_idx == Some(idx);
            list_col = list_col.push(
                container(
                    row![
                        button(
                            column![
                                text(&m.name).size(13).color(theme::TEXT_PRIMARY),
                                text(m.trigger.label()).size(10).color(theme::TEXT_MUTED),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                        )
                        .width(Length::Fill)
                        .padding([6, 8])
                        .style(theme::nav_btn(selected))
                        .on_press(Message::SelectMacro(idx)),
                        toggler(m.enabled)
                            .size(18.0)
                            .style(theme::hub_toggler)
                            .on_toggle(move |_| Message::ToggleMacroEnabled(idx)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([4, 6])
                .style(theme::card_style),
            );
        }

        let left_rail = container(
            column![
                scrollable(list_col.padding(iced::Padding {
                    top: 0.0,
                    right: 8.0,
                    bottom: 8.0,
                    left: 0.0,
                }))
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(5)
                        .margin(2)
                        .scroller_width(5),
                ))
                .style(theme::hub_scrollable)
                .height(Length::Fill),
                button(
                    row![
                        icons::render(
                            icons::Icon::Plus,
                            14.0,
                            Color::from_rgb(0.04, 0.06, 0.09)
                        ),
                        text("Nueva macro").size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(theme::primary_btn)
                .on_press(Message::CreateMacro),
                button(
                    text("Detener todas (Esc)")
                        .size(11)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 10])
                .style(theme::danger_toggle_btn(false))
                .on_press(Message::StopAllMacros),
            ]
            .spacing(10)
            .padding(16),
        )
        .width(Length::Fixed(270.0))
        .height(Length::Fill)
        .style(theme::panel_style);

        let editor: Element<'_, Message> = if let Some((idx, m)) = self
            .selected_macro_idx
            .and_then(|i| self.macro_store.macros.get(i).map(|m| (i, m)))
        {
            let repeat_btn = |mode: RepeatMode| {
                button(
                    text(mode.label())
                        .size(12)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 6])
                .style(theme::nav_btn(m.repeat_mode == mode))
                .on_press(Message::MacroRepeatChanged(mode))
            };

            let quick_chip = |label: &'static str, step: MacroStep| {
                button(text(label).size(11).wrapping(text::Wrapping::None))
                    .padding([6, 10])
                    .style(theme::secondary_btn)
                    .on_press(Message::MacroAddStep(step))
            };

            let mut steps_col = column![].spacing(6);
            if m.steps.is_empty() {
                steps_col = steps_col.push(
                    text("Agrega pasos usando los accesos rápidos o escribe una tecla.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                );
            } else {
                for (sidx, step) in m.steps.iter().enumerate() {
                    steps_col = steps_col.push(
                        container(
                            row![
                                text(format!("#{}", sidx + 1))
                                    .size(11)
                                    .color(theme::ACCENT_CYAN)
                                    .width(Length::Fixed(28.0)),
                                text(step.summary())
                                    .size(12)
                                    .color(theme::TEXT_PRIMARY)
                                    .width(Length::Fill),
                                button(icons::render(
                                    icons::Icon::Close,
                                    11.0,
                                    theme::TEXT_MUTED
                                ))
                                .padding([4, 6])
                                .style(theme::secondary_btn)
                                .on_press(Message::MacroRemoveStep(sidx)),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([8, 12])
                        .style(theme::card_style),
                    );
                }
            }

            scrollable(
                column![
                    row![
                        column![
                            text("Editor de Macros Universales")
                                .size(20)
                                .color(theme::TEXT_PRIMARY),
                            text("Funciona en cualquier ratón o teclado (USB y Bluetooth) en Wayland y X11.")
                                .size(12)
                                .color(theme::TEXT_MUTED),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        button(text("Eliminar").size(12))
                            .padding([8, 14])
                            .style(theme::danger_toggle_btn(true))
                            .on_press(Message::DeleteMacro(idx)),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                    container(
                        column![
                            row![
                                column![
                                    text("Nombre").size(11).color(theme::TEXT_MUTED),
                                    text_input("Nombre de la macro...", &m.name)
                                        .on_input(Message::MacroNameChanged)
                                        .padding([8, 12])
                                        .size(13)
                                        .style(theme::hub_text_input),
                                ]
                                .spacing(6)
                                .width(Length::Fill),
                                column![
                                    text("Botón / Tecla disparador").size(11).color(theme::TEXT_MUTED),
                                    pick_list(
                                        MacroTrigger::ALL,
                                        Some(m.trigger),
                                        Message::MacroTriggerChanged,
                                    )
                                    .width(Length::Fixed(260.0))
                                    .padding([8, 12])
                                    .text_size(12)
                                    .style(theme::hub_pick_list)
                                    .menu_style(theme::hub_pick_list_menu),
                                ]
                                .spacing(6),
                            ]
                            .spacing(14),
                            column![
                                text("Modo de ejecución").size(11).color(theme::TEXT_MUTED),
                                row![
                                    repeat_btn(RepeatMode::Once),
                                    repeat_btn(RepeatMode::WhileHeld),
                                    repeat_btn(RepeatMode::Toggle),
                                ]
                                .spacing(8),
                            ]
                            .spacing(6),
                        ]
                        .spacing(14),
                    )
                    .width(Length::Fill)
                    .padding(18)
                    .style(theme::card_style),
                    container(
                        column![
                            text("AGREGAR PASOS RÁPIDOS").size(11).color(theme::TEXT_MUTED),
                            row![
                                quick_chip(
                                    "Ctrl + C",
                                    MacroStep::KeyCombo {
                                        keys: vec!["KEY_LEFTCTRL".into(), "KEY_C".into()],
                                    }
                                ),
                                quick_chip(
                                    "Ctrl + V",
                                    MacroStep::KeyCombo {
                                        keys: vec!["KEY_LEFTCTRL".into(), "KEY_V".into()],
                                    }
                                ),
                                quick_chip(
                                    "Play / Pausa",
                                    MacroStep::KeyTap {
                                        key: "KEY_PLAYPAUSE".into(),
                                    }
                                ),
                                quick_chip(
                                    "Vol +",
                                    MacroStep::KeyTap {
                                        key: "KEY_VOLUMEUP".into(),
                                    }
                                ),
                                quick_chip(
                                    "Vol -",
                                    MacroStep::KeyTap {
                                        key: "KEY_VOLUMEDOWN".into(),
                                    }
                                ),
                                quick_chip(
                                    "Silenciar",
                                    MacroStep::KeyTap {
                                        key: "KEY_MUTE".into(),
                                    }
                                ),
                            ]
                            .spacing(6),
                            row![
                                quick_chip(
                                    "Espacio",
                                    MacroStep::KeyTap {
                                        key: "KEY_SPACE".into(),
                                    }
                                ),
                                quick_chip(
                                    "Enter",
                                    MacroStep::KeyTap {
                                        key: "KEY_ENTER".into(),
                                    }
                                ),
                                quick_chip(
                                    "Clic Izq",
                                    MacroStep::MouseClick {
                                        button: "BTN_LEFT".into(),
                                    }
                                ),
                                quick_chip("Pausa 50ms", MacroStep::DelayMs { ms: 50 }),
                                quick_chip("Pausa 200ms", MacroStep::DelayMs { ms: 200 }),
                            ]
                            .spacing(6),
                            row![
                                text_input(
                                    "Tecla personalizada (ej. A, F5, M, TAB)...",
                                    &self.custom_macro_key,
                                )
                                .on_input(Message::CustomMacroKeyChanged)
                                .on_submit(Message::MacroAddCustomKey)
                                .padding([8, 12])
                                .size(12)
                                .style(theme::hub_text_input)
                                .width(Length::Fill),
                                button(text("Agregar tecla").size(12))
                                    .padding([8, 14])
                                    .style(theme::secondary_btn)
                                    .on_press(Message::MacroAddCustomKey),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(10),
                    )
                    .width(Length::Fill)
                    .padding(18)
                    .style(theme::card_style),
                    container(
                        column![
                            text(format!("SECUENCIA DE PASOS ({})", m.steps.len()))
                                .size(11)
                                .color(theme::TEXT_MUTED),
                            steps_col,
                        ]
                        .spacing(10),
                    )
                    .width(Length::Fill)
                    .padding(18)
                    .style(theme::card_style),
                    button(
                        text("Guardar y activar macros")
                            .size(13)
                            .width(Length::Fill)
                            .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(12)
                    .style(theme::primary_btn)
                    .on_press(Message::SaveAndSyncMacros),
                ]
                .spacing(16)
                .padding([24, 32])
                .max_width(820),
            )
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(5)
                    .margin(2)
                    .scroller_width(5),
            ))
            .style(theme::hub_scrollable)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            container(
                column![
                    icons::render(icons::Icon::Zap, 44.0, theme::ACCENT_CYAN),
                    text("Sin macros configuradas")
                        .size(18)
                        .color(theme::TEXT_PRIMARY),
                    text("Crea una macro para asignar atajos, controles multimedia o secuencias a los botones extra de tu ratón o teclado.")
                        .size(13)
                        .color(theme::TEXT_MUTED),
                    button(text("+ Crear primera macro").size(13))
                        .padding([10, 18])
                        .style(theme::primary_btn)
                        .on_press(Message::CreateMacro),
                ]
                .spacing(12)
                .align_x(Alignment::Center)
                .max_width(420),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
        };

        row![left_rail, editor]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_profiles_modal(&self) -> Element<'_, Message> {
        let all_profiles = DeviceProfileStore::list_profiles();
        let count = all_profiles.len();
        let at_limit = count >= DeviceProfileStore::MAX_PROFILES;

        let mut list_col = column![].spacing(8);
        for pname in all_profiles {
            let is_active = self.settings.active_profile.eq_ignore_ascii_case(&pname);
            let is_builtin = DeviceProfileStore::is_builtin_profile(&pname);
            let switch_name = pname.clone();

            let mut item_row = row![
                text(pname.clone())
                    .size(13)
                    .color(if is_active {
                        theme::ACCENT_CYAN
                    } else {
                        theme::TEXT_PRIMARY
                    })
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if is_active {
                item_row = item_row.push(
                    container(text("Activo").size(11).color(theme::ACCENT_CYAN))
                        .padding([4, 10])
                        .style(theme::pill_style),
                );
            } else {
                item_row = item_row.push(
                    button(text("Activar").size(11).wrapping(text::Wrapping::None))
                        .padding([5, 12])
                        .style(theme::secondary_btn)
                        .on_press(Message::SwitchProfile(switch_name)),
                );
            }

            if !is_builtin {
                item_row = item_row.push(
                    button(icons::render(icons::Icon::Close, 12.0, theme::ACCENT_RED))
                        .padding([5, 8])
                        .style(theme::danger_toggle_btn(false))
                        .on_press(Message::DeleteProfile(pname)),
                );
            }

            list_col = list_col.push(
                container(item_row)
                    .width(Length::Fill)
                    .padding([10, 14])
                    .style(theme::card_style),
            );
        }

        let create_section: Element<'_, Message> = if at_limit {
            text(self.i18n.t("settings_profile_limit"))
                .size(12)
                .color(theme::TEXT_MUTED)
                .into()
        } else {
            row![
                text_input(
                    self.i18n.t("settings_profile_placeholder"),
                    &self.new_profile_name,
                )
                .on_input(Message::NewProfileNameChanged)
                .on_submit(Message::CreateProfile)
                .padding([9, 12])
                .size(12)
                .style(theme::hub_text_input)
                .width(Length::Fill),
                button(
                    text(self.i18n.t("settings_profile_create"))
                        .size(12)
                        .wrapping(text::Wrapping::None),
                )
                .padding([9, 16])
                .style(theme::primary_btn)
                .on_press(Message::CreateProfile),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        };

        let modal = container(
            column![
                row![
                    column![
                        text(format!(
                            "{} ({}/{})",
                            self.i18n.t("settings_profiles_title"),
                            count,
                            DeviceProfileStore::MAX_PROFILES
                        ))
                        .size(16)
                        .color(theme::TEXT_PRIMARY),
                        text(self.i18n.t("settings_profiles_desc"))
                            .size(12)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    button(icons::render(icons::Icon::Close, 14.0, theme::TEXT_PRIMARY))
                        .padding([6, 8])
                        .style(theme::secondary_btn)
                        .on_press(Message::ToggleProfilesModal(false)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                list_col,
                create_section,
            ]
            .spacing(16),
        )
        .width(Length::Fixed(480.0))
        .padding(22)
        .style(theme::modal_card_style);

        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::modal_backdrop_style)
            .into()
    }

    fn view_error_banner(&self) -> Element<'_, Message> {
        let bar = row![
            text("●").size(10).color(theme::ACCENT_RED),
            text(&self.status_msg)
                .size(12)
                .color(theme::TEXT_PRIMARY)
                .width(Length::Fill),
            button(
                text(self.i18n.t("report_error_btn"))
                    .size(11)
                    .wrapping(text::Wrapping::None),
            )
            .padding([5, 12])
            .style(theme::danger_toggle_btn(true))
            .on_press(Message::SendReport),
            button(icons::render(icons::Icon::Close, 12.0, theme::TEXT_PRIMARY))
                .padding([5, 8])
                .style(theme::secondary_btn)
                .on_press(Message::DismissError),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .padding([8, 18]);

        container(bar)
            .width(Length::Fill)
            .style(theme::topbar_style)
            .into()
    }
}

fn onboard_memory_card<'a>(kind: UiDeviceKind, active: bool) -> Element<'a, Message> {
    container(
        column![
            text("MEMORIA DEL EQUIPO").size(10).color(theme::TEXT_MUTED),
            text(if active {
                "Usando memoria interna"
            } else {
                "Controlado por la app"
            })
            .size(11)
            .color(if active {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_PRIMARY
            }),
            button(
                text(if active {
                    "Modo Onboard: SÍ"
                } else {
                    "Modo Onboard: NO"
                })
                .size(11)
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 8])
            .style(theme::nav_btn(active))
            .on_press(Message::ToggleDeviceOnboard(kind)),
        ]
        .spacing(6),
    )
    .width(Length::Fill)
    .padding(12)
    .style(theme::card_style)
    .into()
}

fn zone_btn<'a>(label: &'a str, zone: RgbZone, current: RgbZone) -> Element<'a, Message> {
    button(
        text(label)
            .size(12)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 4])
    .style(theme::nav_btn(zone == current))
    .on_press(Message::RgbZoneChanged(zone))
    .into()
}

fn mode_btn<'a>(mode: RgbEffectKind, current: RgbEffectKind) -> Element<'a, Message> {
    button(
        text(mode.label())
            .size(12)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 6])
    .style(theme::nav_btn(mode == current))
    .on_press(Message::RgbModeChanged(mode))
    .into()
}

fn kb_effect_btn<'a>(kind: RgbEffectKind, current: RgbEffectKind) -> Element<'a, Message> {
    button(
        text(kind.label())
            .size(12)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 6])
    .style(theme::nav_btn(kind == current))
    .on_press(Message::KbEffectChanged(kind))
    .into()
}

fn sys_effect_btn<'a>(kind: RgbEffectKind, current: RgbEffectKind) -> Element<'a, Message> {
    button(
        text(kind.label())
            .size(12)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 6])
    .style(theme::nav_btn(kind == current))
    .on_press(Message::SysEffectChanged(kind))
    .into()
}

fn sys_zone_btn<'a>(label: &'a str, value: &'static str, current: &str) -> Element<'a, Message> {
    button(
        text(label)
            .size(12)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 4])
    .style(theme::nav_btn(value == current))
    .on_press(Message::SysZoneChanged(value.to_string()))
    .into()
}
