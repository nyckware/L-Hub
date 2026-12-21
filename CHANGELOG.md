<p align="center">
  <a href="README.md"><img src="packaging/icon.png" alt="L-Hub" width="56" /></a>
</p>

<h1 align="center">L-Hub — Changelog</h1>

<p align="center">
  All notable changes to <strong>L-Hub</strong> will be documented in this file.
</p>

<p align="center">
  <a href="README.md">README</a> ·
  <a href="SUPPORTED_DEVICES.md">Supported Devices</a> ·
  <a href="docs/ARCHITECTURE.md">Technical Docs</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

---

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.4] - 2026-12-21

### Added
- **Community Support (Ko-fi & Sponsors):** Added a subtle, permanently dismissible **Donate** button in the top bar (saved in `settings.toml` once closed) and a dedicated **Support L-Hub** card in **Settings** linking to Ko-fi and GitHub Sponsors.
- **Offline / Sleeping Wireless Device Cards:** Wireless peripherals whose USB dongle is connected while the device is asleep or powered off (ASUS ROG, Logitech Nano/Unifying/Bolt, Razer) now stay visible as dimmed, non-clickable **Offline** cards and automatically wake up as soon as the device becomes active (with an optional toggle in **Settings → Devices**).
- **Unrecognized Device Discovery in Reports:** The in-app diagnostic report (`Settings → Send report`) now scans and groups **all** connected HID peripherals (any brand, with `VID:PID`, manufacturer, product name, and `usage_page` interfaces) plus all ALSA audio cards, separating unrecognized devices as ready-to-add candidates (while remaining 100% anonymized with zero serial numbers).

### Changed
- **Device Card Battery Icon:** Added a crisp vector battery icon next to the battery percentage pill on wireless/Bluetooth device cards (with green charging and red low-battery states).
- **Mouse Back Button Navigation:** Pressing the mouse **Back** side button now closes open modals or navigates back to the Home dashboard from any device, Settings, RGB Sync, or Macros view.
- **Dedicated Office Mouse & Keyboard Renders + Cleaner PNG Cutouts:** Added minimalist non-RGB renders for office mice and keyboards (`supports_rgb = false`) and removed white anti-aliasing halos around device image edges.

## [0.2.3] - 2026-12-21

### Added
- **Universal Software Macro Engine (`l-hub-macros` · `evdev` + `uinput`):** Create, toggle, and run multi-step keyboard/mouse macros (key taps, shortcuts, media controls, clicks, delays, Once/WhileHeld/Toggle modes, and `Esc` emergency kill-switch) on any USB or Bluetooth mouse/keyboard across Wayland and X11.
- **In-Device Buttons & Keys Remapper:** Added a **Buttons** tab to all mice and a **Keys & Macros** tab to all keyboards with automatic `evdev` trigger detection and per-button dropdowns (shortcuts, media controls, or custom macros).
- **Office, Bluetooth & Unifying/Nano Support (`udev` + Catalog):** Added `KERNELS=="0005:*"` Bluetooth HID `udev` rules for Logitech, ASUS, Corsair, and Razer, verified support for **Logitech M590 (`046d:b01b`)** and **M280 (`046d:4057`)**, added the full Logitech office lineup (**MX Master 2S/3/3S, MX Anywhere 3/3S, MX Vertical, Lift, ERGO M575/MX Ergo, Signature M650/M750, M720, M705, Pebble M350/M350s, M510, M325**, and wireless/Bluetooth keyboards **MK270/K270, K400+, K780, K380/K380s, MX Keys/S/Mini, MX Mechanical/Mini, ERGO K860, Signature K650**), and added Linux `hid-logitech-hidpp` `sysfs` online/battery detection so powered-off paired devices are hidden.
- **Capability-Aware Device Views:** Added `supports_dpi`, `supports_polling_rate`, `supports_rgb`, and `has_side_buttons` flags to `.toml` device definitions so non-RGB/office mice and keyboards hide unsupported gaming controls cleanly and open straight into **Buttons** / **Keys & Macros**.
- **Read-Only Hardware Probes (`l-hub-cli`):** Added `l-hub-cli mouse buttons` (`0x12 0x05`) and `l-hub-cli keyboard keys-probe` for safe hardware button/key table inspection.
- **Expanded Razer Catalog & Chroma Protocol Fallback (`driver-razer`):** Added verified PIDs for DeathAdder Essential / V2 Mini / V3 Pro Wireless, Viper Mini / 8KHz / V3 HyperSpeed, Basilisk V2 / V3 X HyperSpeed, Cobra / Cobra Pro, Orochi V2, Naga X / Pro / V2 Pro / V2 HyperSpeed, BlackWidow V3 Mini / V4 Pro / V4 75%, Huntsman V3 Pro / TKL / Mini, Ornata V3, and DeathStalker V2 / Pro / TKL, plus automatic `0x1F`/`0x3F` transaction ID and Extended/Standard Matrix RGB fallbacks.
- **Packaging (`uinput`, `curl`, `libnotify`):** Added automatic `uinput` kernel module loading, `udev` permissions, and `curl`/`libnotify` runtime dependencies to `.deb` and `.rpm` packages so macros, auto-updates, and low-battery alerts work out of the box.

### Changed
- **Instant Navigation & Faster HID++ Polling:** Removed blocking `scan_devices()` calls on returning to Home and skipped unnecessary HID++ feature timeouts when `sysfs` already reports battery state or when a device lacks DPI/polling hardware, making opening device cards and navigating back instantaneous.
- **Wider 3-Column Window Layout:** Increased the default window size to `1280×760` and minimum size to `1220×720` so 3 device cards always fit comfortably in a single row.

## [0.2.2] - 2026-12-21

### Changed
- **Integrated Frameless Titlebar:** Replaced the OS window frame (`decorations: false`) with a custom dark titlebar integrated into L-Hub's top bar featuring drag-to-move and crisp SVG Minimize, Maximize, and Close buttons (fixing non-responsive GNOME/Zorin OS Wayland & touchscreen titlebars).
- **Minimum Window Size:** Adjusted minimum window size to `1024×680` (default `1160×720`) for better compatibility with smaller laptops and touchscreens.

## [0.2.1] - 2026-12-20

### Added
- **Floating Confirmation Toast:** Saving or applying settings (DPI, polling rate, RGB lighting, keyboard effects, headset EQ/DSP, profiles, and app preferences) now displays a sleek floating green confirmation toast (`✓ ...`) at the bottom-center of the window that auto-dismisses after 3 seconds without shifting the layout.
- **Global RGB Sync All:** New **RGB Sync** panel in the sidebar to synchronize the same color or animated effect across all connected RGB devices (mouse, keyboard, motherboard, case, RAM) in one click while respecting On-Board Memory Mode.
- **Multi-Profile Switcher & Custom Profiles (up to 5):** Switch between `Desktop`, `Gaming`, and `Night` or create/delete custom profiles (up to 5 total) directly from the top bar dropdown and the `+` profiles modal, immediately reapplying saved DPI, RGB, fan, and EQ settings.
- **Automatic USB/Bluetooth Hot-Plug Detection:** Background monitor detects newly connected or disconnected HID/ALSA devices automatically, updates the UI, and reapplies the active profile without clicking Scan.
- **Low-Battery Desktop Alerts:** Periodic wireless battery check sends a native Linux desktop notification (`notify-send`) when a wireless mouse drops to ≤ 15% and is not charging.
- **NZXT Fan Control:** Added a **Fans** tab for NZXT Smart Device V2 controllers with live RPM readout, speed presets (`Silent`, `Balanced`, `Performance`, `Max`), and manual PWM duty control (`20–100%`).

### Changed
- **Minimum Window Size:** Locked the minimum window size so resizing smaller cannot clip or break the UI layout.

### Fixed
- **Missing Unicode Glyphs:** Replaced font-dependent Unicode symbols (`←`, `↗`, `✓`, `✕`, `⚡`) with crisp embedded vector SVG icons so they render identically on every Linux distribution.

## [0.2.0] - 2026-12-20

### Added
- **Universal 5-Band Headset Equalizer & Audio DSP (PipeWire):** Native PipeWire filter-chain DSP (`L-Hub EQ` virtual sink, zero daemon restarts, zero external LADSPA plugins) compatible with any headset in L-Hub:
  - 5-band graphic equalizer (`60 Hz`, `230 Hz`, `910 Hz`, `3.6 kHz`, `14 kHz`, `-12.0 dB` to `+12.0 dB` in `0.5 dB` steps) with 5 built-in presets (`Flat`, `FPS`, `Bass Boost`, `Cinema`, `Voice`).
  - **Bass Boost (`0–100%`)** low-shelf sub-bass enhancement.
  - **Spatial Audio / Virtual Surround** (`Off`, `Gaming / FPS`, `Cinema`) using open-source PipeWire biquad/allpass DSP.
  - Per-device profile persistence and automatic restore on startup.
- **Modern UI Refresh (`iced`):**
  - Embedded minimalist vector SVG icons across the top bar and category sidebar.
  - Live GPU-accelerated reactive RGB ambient glow (`AmbientGlow` canvas) behind mouse, keyboard, motherboard, case, and RAM previews synchronized with the selected lighting effect.
  - Modern pill toggle switches (`toggler`) across Settings and Audio controls.
  - Subtle dark linear gradients, deeper hover elevation shadows on device cards, and thin non-overlapping dark scrollbars.

## [0.1.3] - 2026-12-20

### Fixed
- **Wayland Minimize-to-Tray:** Switched the GUI lifecycle from `iced::application` to `iced::daemon` so closing the window (`X`) with **Minimize to system tray on close** enabled genuinely closes the Wayland/X11 surface and removes the app from the taskbar while keeping L-Hub, RGB animators, and the system tray icon running in the background.
- **Silent `--minimized` Startup:** Starting with `--minimized` now launches directly into the system tray without opening or flashing a window first.

## [0.1.2] - 2026-12-20

### Added
- **Minimize to System Tray on Close:** Added an optional toggle in **Settings → System Startup** (`Minimize to system tray on close`) backed by a pure-Rust `ksni` (StatusNotifierItem) tray icon with **Open L-Hub** and **Quit** actions so L-Hub can keep running in the background without appearing in the taskbar.
- **One-Click Native Update Installer:** When a newer release is detected, **Settings → Updates** now offers a **Download & install** button that automatically downloads the matching `.rpm` or `.deb` package, installs it via PolicyKit (`pkexec dnf` / `pkexec apt-get`), and offers a **Restart now** button (falling back to the browser on other distros).

### Changed
- Optimized the GitHub Actions release workflow with Rust build caching and prebuilt `cargo-deb` binaries for significantly faster `.deb` and `.rpm` builds.

## [0.1.1] - 2026-12-20

### Added
- **Optional Automatic Update Checks:** Added a toggle in **Settings → Updates** to check for updates automatically in the background on startup, a top-bar notification badge (`↑ vX.Y.Z`) when a newer version is found, and a direct **Download update** button.
- **Supported Devices Guide (`SUPPORTED_DEVICES.md`):** Full brand/model/USB ID compatibility list linked directly from **Settings → About L-Hub**.
- **In-App Support & Error Reporting:** Export anonymized Markdown diagnostics (`~/l-hub-report.md`) or open a pre-filled report form directly from **Settings** or from the dismissible error banner.
- **About Section in Settings:** Brand overview, app version, and link to the supported devices list.

### Changed
- Replaced the permanent bottom status bar with a clean dismissible error banner that only appears when an error occurs.
- Replaced the language buttons in Settings with a native dropdown selector (`pick_list`) and fixed toggle button text wrapping.
- Removed GitHub-specific wording and internal config paths from end-user UI copy and localized update error messages.
- Migrated all configuration, profile, and autostart paths cleanly to `~/.config/l-hub/` and `l-hub.desktop`.
- Updated the application icon (`packaging/icon.png`) to a crisp 256×256 transparent RGBA icon and added Wayland `application_id` + `.deb`/`.rpm` icon cache refresh hooks.
- Translated CLI help, diagnostic reports, desktop entry defaults, and driver comments to English (defaulting initial UI language to `en`, with `es` selectable in Settings).

### Fixed
- Fixed `cargo-deb` asset and maintainer-script relative paths in `crates/gui/Cargo.toml` for workspace builds.

## [0.1.0] - 2026-12-20

### Added
- **100% Native Rust GUI (`l-hub`):** Built with `iced` (GPU-accelerated Wayland/X11), dark minimalist hub layout, category filter sidebar, responsive wrapped device grid, and original embedded transparent device renders.
- **Unified RGB Engine (`peripherals-core`):** Brand-agnostic `LightingEffect` and generic `RgbAnimator` supporting `Static`, `Breathing`, `Color Cycle`, `Rainbow Wave`, `Dual Pulse`, and `Off`.
- **Declarative TOML Device Catalog (`devices/`):** Auto-embedded at compile time via `build.rs` with runtime user overrides in `~/.config/l-hub/devices/`, covering 60+ USB VID:PIDs across ASUS, Corsair, NZXT, Logitech, Blue, and Razer.
- **Clean-Room Hardware Drivers:**
  - `driver-asus`: ASUS ROG mice HID protocol (verified on ROG Gladius III Wireless) and ASUS Aura USB motherboard controller (`0xEC`, verified on `0b05:1939`).
  - `driver-corsair`: Corsair Bragi HID protocol with `0x0022` interleaved / `0x0001` planar RGB support, AXON polling rate up to 8000 Hz, and Hardware/Software mode (verified on K70 RGB TKL).
  - `driver-nzxt`: NZXT Hue 2 / Smart Device V2 RGB controller with GRB ordering and `RGB1` / `RGB2` channel selection (verified on `1e71:200d`).
  - `driver-logitech`: USB Audio ALSA control (verified on Logitech G PRO X DAC and Blue Yeti Nano) and clean-room Logitech HID++ 2.0 mouse driver (experimental).
  - `driver-razer`: Clean-room Razer 90-byte HID Feature Report driver with XOR checksum (experimental).
  - `driver-ram`: Safe read-verified ENE SMBus/I2C driver for G.Skill Trident Z RGB RAM (`/dev/i2c-*`).
- **Persistent Profiles & On-Board Memory Mode:** Auto-save to `~/.config/l-hub/profiles/default.toml`, automatic restore on GUI startup, per-device **On-Board Memory Mode** toggle, and headless `l-hub-cli apply`.
- **Settings & Community Localization:** TOML-based i18n (`locales/es.toml`, `locales/en.toml`), XDG autostart (`--minimized`), experimental device filter, and GitHub Releases update checker.
- **Community Tooling & Packaging:** Anonymized `l-hub-cli report`, GitHub Issue templates, `.deb` (`cargo-deb`) and `.rpm` (`cargo-generate-rpm`) metadata, and GitHub Actions release workflow.
