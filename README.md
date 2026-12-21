<p align="center">
  <img src="packaging/icon.png" alt="L-Hub" width="88" />
</p>

<h1 align="center">L-Hub</h1>

<p align="center">
  <strong>Unified peripheral &amp; RGB control hub for Linux, written in Rust.</strong><br />
  Free and open source. Native Wayland &amp; X11.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-0891b2?style=flat-square&labelColor=1e293b" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/platform-Linux%20%C2%B7%20Wayland%20%C2%B7%20X11-0891b2?style=flat-square&labelColor=1e293b" alt="Platform Linux" />
  <img src="https://img.shields.io/badge/Rust-2024-0891b2?style=flat-square&labelColor=1e293b&logo=rust&logoColor=white" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/UI-iced-0891b2?style=flat-square&labelColor=1e293b" alt="iced UI" />
  <a href="https://github.com/nyckware/L-Hub/releases"><img src="https://img.shields.io/github/v/release/nyckware/L-Hub?style=flat-square&label=release&color=0891b2&labelColor=1e293b" alt="Latest Release" /></a>
  <a href="https://ko-fi.com/nyckware"><img src="https://img.shields.io/badge/Donate-Ko--fi-0891b2?style=flat-square&labelColor=1e293b&logo=kofi&logoColor=white" alt="Donate on Ko-fi" /></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="SUPPORTED_DEVICES.md">Supported Devices</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="docs/ARCHITECTURE.md">Technical Docs</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="#support">Donate</a>
</p>

---

## What is L-Hub?

**L-Hub** brings together the controls you normally need multiple Windows-only apps for—mice, keyboards, headsets, microphones, PC RGB, and cooling—into **one fast, lightweight native Linux app**.

Built from the ground up in Rust with a clean dark interface, L-Hub starts in milliseconds, uses minimal memory, and stays out of your way in the system tray.

---

## Features

- **Mice & Keyboards (Gaming & Office)** — Configure DPI stages, polling rates, brightness, wireless battery telemetry, and per-zone lighting on supported gaming and office peripherals (USB, 2.4 GHz receivers, and Bluetooth).
- **Universal Macros & Button Remapping** — Assign shortcuts, media controls, or multi-step macros to mouse buttons and keyboard keys on **any** USB or Bluetooth mouse/keyboard across Wayland and X11, with an instant `Esc` kill-switch.
- **Unified RGB Sync & PC Cooling** — Synchronize lighting effects (`Static`, `Breathing`, `Color Cycle`, `Rainbow Wave`, `Dual Pulse`, `Off`) across your mouse, keyboard, motherboard, case, and RAM in one click, plus live fan RPM and speed control.
- **Headset Equalizer & Audio DSP** — Real-time 5-band graphic equalizer (`60 Hz – 14 kHz`), 5 presets, **Bass Boost**, **Virtual Spatial Audio**, volume, mic gain, mute toggles, and Auto Gain Control via native PipeWire DSP.
- **Multi-Profiles & On-Board Memory Mode** — Switch between `Desktop`, `Gaming`, `Night`, or up to 5 custom profiles—while respecting a per-device **On-Board Memory Mode** switch so L-Hub never overwrites hardware profiles you prefer to keep untouched.
- **Native Linux Experience** — Automatic USB/Bluetooth hot-plug detection, low-battery desktop notifications, system tray minimization, start-with-system option, multi-language UI (`en` / `es`), and built-in one-click updates.

---

## Install

Download the latest `.deb` or `.rpm` package from **[Releases](https://github.com/nyckware/L-Hub/releases)**:

```bash
# Fedora / openSUSE / RPM
sudo dnf install ./l-hub-*.rpm

# Ubuntu / Debian / Mint / Zorin OS
sudo apt install ./l-hub_*.deb
```

Packages automatically configure device permissions (`udev`), kernel modules (`i2c-dev`, `uinput`), and the desktop launcher—just install and open **L-Hub**.

> Want to compile from source or inspect the CLI and protocols? See **[Technical Docs (ARCHITECTURE.md)](docs/ARCHITECTURE.md)**.

---

## Supported Brands

L-Hub is under active development and continuously expanding support across:

| Brand | Devices |
| :--- | :--- |
| **ASUS / ROG** | ROG wireless & wired mice, Aura Sync motherboards |
| **Logitech / Logitech G** | Gaming mice, MX/M-series & ergonomic office mice, wireless/Bluetooth keyboards, USB headsets |
| **Corsair** | Bragi mechanical keyboards |
| **Razer** | DeathAdder, Viper, Basilisk, Cobra, Orochi, Naga mice; BlackWidow, Huntsman, Ornata, DeathStalker keyboards |
| **NZXT** | Smart Device V2 & Hue 2 RGB / fan controllers |
| **Blue** | Yeti / Yeti Nano / Yeti X USB microphones |
| **G.Skill** | Trident Z RGB memory |

See the complete list of verified, community, and experimental models in **[SUPPORTED_DEVICES.md](SUPPORTED_DEVICES.md)**.

---

## Support

**L-Hub** is 100% free and open source. If you find it useful and want to support ongoing Linux development and testing with new peripherals, you can make a one-time or monthly contribution:

- **[Ko-fi](https://ko-fi.com/nyckware)** — One-time or monthly donations (no account required).
- **[GitHub Sponsors](https://github.com/sponsors/nyckware)** — One-time or monthly sponsorship directly on GitHub.

---

## Contributing & License

Contributions—new device `.toml` definitions, translations, bug reports, or code—are always welcome. Read **[CONTRIBUTING.md](CONTRIBUTING.md)** to get started.

L-Hub is open-source software licensed under the **[MIT License](LICENSE)**.
