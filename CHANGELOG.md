# Changelog

All notable changes to **L-Hub** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
