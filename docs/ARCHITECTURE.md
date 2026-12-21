<p align="center">
  <a href="../README.md"><img src="../packaging/icon.png" alt="L-Hub" width="56" /></a>
</p>

<h1 align="center">L-Hub — Technical Documentation</h1>

<p align="center">
  Architecture, hardware protocols, CLI reference, and building from source.
</p>

<p align="center">
  <a href="../README.md">README</a> ·
  <a href="../SUPPORTED_DEVICES.md">Supported Devices</a> ·
  <a href="../CHANGELOG.md">Changelog</a> ·
  <a href="../CONTRIBUTING.md">Contributing</a>
</p>

---

## Workspace Architecture

L-Hub is a 100% native Rust Cargo workspace with zero Electron, Node.js, or WebView dependencies:

| Crate | Path | Purpose |
| :--- | :--- | :--- |
| **`l-hub`** | `crates/gui` | Native GPU-accelerated desktop GUI (`iced 0.13`), frameless dark titlebar, D-Bus system tray (`ksni`), auto-updater, hot-plug monitor |
| **`l-hub-cli`** | `crates/cli` | Command-line interface for scanning, direct hardware control, profile application, and anonymized diagnostic reports |
| **`peripherals-core`** | `crates/core` | Shared device traits, declarative `.toml` device catalog, profile storage, app settings, i18n loader, macro data models |
| **`l-hub-macros`** | `crates/macros` | Universal Wayland/X11 macro runtime (`evdev` listener + `/dev/uinput` virtual input emitter + `Esc` emergency kill-switch) |
| **`driver-asus`** | `crates/drivers/asus` | ASUS ROG wireless/wired mice (`0xff01`) and Aura motherboard controllers (`0xEC` / `0xff72`) |
| **`driver-corsair`** | `crates/drivers/corsair` | Corsair Bragi keyboards (`0xff42`), AXON polling, Hardware/Software RGB modes |
| **`driver-logitech`** | `crates/drivers/logitech` | Logitech HID++ 2.0 mice & keyboards (USB/Nano/Unifying/Bolt/Bluetooth), ALSA USB audio, PipeWire EQ/DSP filter-chain |
| **`driver-nzxt`** | `crates/drivers/nzxt` | NZXT Smart Device V2 / Hue 2 RGB channels & PWM fan telemetry/control |
| **`driver-razer`** | `crates/drivers/razer` | Razer 90-byte HID Feature Report driver (DPI, polling, battery, Extended & Standard Matrix Chroma RGB) |
| **`driver-ram`** | `crates/drivers/ram` | Signature-verified ENE SMBus/I2C DRAM RGB controller (`/dev/i2c-*`) |

---

## Hardware Protocols

| Brand / Subsystem | Protocol Family | Transport | Capabilities |
| :--- | :--- | :--- | :--- |
| **ASUS ROG (Mice)** | `asus_rog_hid` | USB HID (`0xff01`) | Battery + voltage, 4 DPI stages, polling rate (125–1000 Hz), Aura RGB zones |
| **ASUS Aura (Motherboards)** | `asus_aura_mobo` | Internal USB HID (`0xEC`) | Onboard & RGB/ARGB header effects + Direct mode |
| **Corsair (Keyboards)** | `corsair_bragi` | USB HID (`0xff42`) | Brightness, AXON polling (up to 8000 Hz), Hardware/Software RGB |
| **NZXT (Case Controllers)** | `nzxt_hue2` | Internal USB HID (`0xff00`) | RGB1 / RGB2 / Both channels, live fan RPM & PWM duty control |
| **Logitech / Blue (Audio)** | `logitech_alsa_audio` | ALSA + PipeWire DSP | Output volume, mic gain, independent mutes, AGC, 5-band EQ, Bass Boost, Spatial Audio |
| **Logitech (Mice & Keyboards)** | `logitech_hidpp` | HID++ 2.0 + `sysfs` | Online/battery state via `hid-logitech-hidpp`, DPI, polling rate, RGB |
| **Razer (Mice & Keyboards)** | `razer_hid` | 90-byte HID Feature | Battery, DPI, polling rate, Extended & Standard Matrix Chroma RGB |
| **G.Skill Trident Z (RAM)** | `ene_smbus_ram` | Linux I2C/SMBus (`0x70–0x77`) | Signature-verified ENE DRAM RGB effects |
| **Universal Macros** | `l-hub-macros` | Linux `evdev` + `/dev/uinput` | Button/key remapping & multi-step macros across Wayland & X11 |

---

## Configuration & Data Paths

- **App settings:** `~/.config/l-hub/settings.toml`
- **Profiles (up to 5):** `~/.config/l-hub/profiles/<profile>.toml`
- **Macros & button bindings:** `~/.config/l-hub/macros.toml`
- **PipeWire EQ filter-chain:** `~/.config/l-hub/eq-filter-chain.conf`
- **Custom user device definitions:** `~/.config/l-hub/devices/*.toml` (overrides built-in `devices/` without recompiling)
- **Built-in catalog & locales:** Embedded at compile time via `crates/core/build.rs` from `devices/` and `locales/`

---

## Build from Source

### 1. System Dependencies

```bash
# Fedora
sudo dnf install hidapi-devel systemd-devel alsa-lib-devel pkg-config gcc curl libnotify

# Ubuntu / Debian
sudo apt install libhidapi-dev libudev-dev libasound2-dev pkg-config build-essential curl libnotify-bin

# Arch Linux
sudo pacman -S hidapi systemd-libs alsa-lib pkgconf base-devel curl libnotify
```

### 2. Kernel Modules & `udev` Permissions

```bash
sudo cp rules/70-peripherals.rules /etc/udev/rules.d/70-l-hub.rules
sudo cp packaging/l-hub.conf /etc/modules-load.d/l-hub.conf
sudo modprobe i2c-dev
sudo modprobe uinput
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=i2c-dev --subsystem-match=misc --subsystem-match=input
```

### 3. Build & Run

```bash
cargo test --workspace
cargo build --release --workspace
./target/release/l-hub
```

---

## CLI Reference (`l-hub-cli`)

```bash
# Scan connected HID peripherals and ALSA audio cards
l-hub-cli scan

# Generate an anonymized Markdown diagnostic report for GitHub Issues
l-hub-cli report --all

# Reapply saved profile (~/.config/l-hub/profiles/default.toml)
l-hub-cli apply

# Direct device inspection & control
l-hub-cli mouse info --raw
l-hub-cli mouse buttons
l-hub-cli keyboard effect wave --speed 3
l-hub-cli keyboard keys-probe
l-hub-cli mobo static --color 22D3EE
l-hub-cli case static --zone rgb1 --color 22D3EE
l-hub-cli ram scan
l-hub-cli audio status
```
