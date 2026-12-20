<p align="center">
  <img src="packaging/icon.png" alt="L-Hub Logo" width="112" />
</p>

<h1 align="center">L-Hub</h1>

<p align="center">
  <strong>A 100% native Rust hub for gaming peripherals and RGB hardware on Linux.</strong>
</p>

---

## Overview

**L-Hub** unifies configuration for gaming peripherals and PC RGB hardware on Linux in a single fast, low-footprint native application—aiming to bring together the core features of Windows-only vendor suites (Logitech G HUB, ASUS Armoury Crate / Aura, Corsair iCUE, NZXT CAM, and Razer Synapse) under one clean interface.

## Highlights

- **100% Native Rust GUI (`iced`):** GPU-accelerated, Wayland & X11 native, tiny memory footprint, with original transparent device renders embedded directly into the binary.
- **Unified RGB Engine:** Shared effects across compatible brands (`Static`, `Breathing`, `Color Cycle`, `Rainbow Wave`, `Dual Pulse`, `Off`) with adjustable speed.
- **Persistent Profiles & On-Board Memory Mode:** Automatically saves device settings to `~/.config/l-hub/profiles/default.toml` and restores them on startup—with a per-device **On-Board Memory Mode** toggle so L-Hub never overwrites devices you prefer to keep on internal memory.
- **Data-Driven Device Catalog (`devices/`):** Adding a new peripheral using an existing protocol requires only a small `.toml` file (plus user overrides in `~/.config/l-hub/devices/`).
- **Community Localization (`locales/`):** Switch languages live in **Settings** (`es`, `en`, and community `.toml` packs).
- **Built-in Settings:** XDG autostart (including `--minimized`), experimental device toggle, and GitHub Releases update checker.
- **Privacy-Safe Diagnostics (`l-hub-cli report`):** One-command anonymized Markdown hardware report (strips serial numbers and hostnames) for easy GitHub issue submissions.

## Supported Hardware & Protocols

| Brand | Protocol Family | Capabilities | Status |
| :--- | :--- | :--- | :--- |
| **ASUS ROG (Mice)** | `asus_rog_hid` (`0xff01`) | Battery + voltage, 4 DPI stages, polling rate (125–1000 Hz), Aura RGB zones | Verified (Gladius III Wireless) + 20+ experimental |
| **ASUS Aura (Motherboards)** | `asus_aura_mobo` (`0xEC`) | Onboard & RGB/ARGB header effects + Direct mode | Verified (`0b05:1939`) + sibling Aura PIDs |
| **Corsair (Keyboards)** | `corsair_bragi` (`0xff42`) | Brightness, AXON polling rate (up to 8000 Hz), Hardware/Software mode, real-time RGB | Verified (K70 RGB TKL) + 10+ experimental |
| **NZXT (Case Controllers)** | `nzxt_hue2` (`0xff00`) | RGB1 / RGB2 / Both channels, hardware & Direct GRB effects | Verified (Smart Device V2) + Hue 2 family |
| **Logitech G / Blue (Audio)** | `logitech_alsa_audio` | Playback volume, mic gain, independent mutes, Auto Gain Control | Verified (G PRO X DAC, Blue Yeti Nano) + G733/G535/G435 |
| **Logitech G (Mice)** | `logitech_hidpp` (HID++ 2.0) | Battery, DPI, polling rate, RGB effects | Experimental (G Pro, Superlight, G502, G305, etc.) |
| **Razer (Mice & Keyboards)** | `razer_hid` (90-byte) | Battery, DPI, polling rate, Chroma Extended Matrix RGB | Experimental (DeathAdder, Viper, Basilisk, BlackWidow, Huntsman) |
| **G.Skill Trident Z (RAM)** | `ene_smbus_ram` (I2C/SMBus) | Safe signature-verified ENE DRAM RGB effects | Community (`/dev/i2c-*`) |

See the full list of supported brands, models, and USB IDs in [SUPPORTED_DEVICES.md](SUPPORTED_DEVICES.md).

## Installation

### Prebuilt Packages (`.deb` / `.rpm`)

Download the latest `.deb` (Ubuntu/Debian/Mint) or `.rpm` (Fedora/openSUSE) from **GitHub Releases**:

```bash
# Fedora / RPM
sudo dnf install ./l-hub-*.rpm

# Ubuntu / Debian
sudo apt install ./l-hub_*.deb
```

Packages automatically install `l-hub`, `l-hub-cli`, `udev` rules (`70-l-hub.rules`), `i2c-dev` auto-loading, and the desktop launcher—no manual terminal steps required.

### Build from Source

Install native system libraries first:

```bash
# Fedora
sudo dnf install hidapi-devel systemd-devel alsa-lib-devel pkg-config gcc

# Ubuntu / Debian
sudo apt install libhidapi-dev libudev-dev libasound2-dev pkg-config build-essential

# Arch Linux
sudo pacman -S hidapi systemd-libs alsa-lib pkgconf base-devel
```

Then install udev rules, build, and launch:

```bash
sudo cp rules/70-peripherals.rules /etc/udev/rules.d/
sudo cp packaging/l-hub.conf /etc/modules-load.d/
sudo modprobe i2c-dev
sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=i2c-dev

cargo build --release --workspace
./target/release/l-hub
```

## CLI Usage (`l-hub-cli`)

```bash
# Scan connected HID peripherals and ALSA audio cards
l-hub-cli scan

# Generate an anonymized Markdown diagnostic report for GitHub Issues
l-hub-cli report --all

# Reapply saved profile (~/.config/l-hub/profiles/default.toml)
l-hub-cli apply

# Direct device control examples
l-hub-cli mouse info --raw
l-hub-cli keyboard effect wave --speed 3
l-hub-cli mobo static --color 22D3EE
l-hub-cli case static --zone rgb1 --color 22D3EE
l-hub-cli ram scan
l-hub-cli audio status
```

## Contributing

Contributions are very welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for how to add new devices via `.toml`, translate L-Hub into your language, or submit hardware reports.

## License

Licensed under the [MIT License](LICENSE).
