# Contributing to L-Hub

Thank you for helping improve **L-Hub**! You can contribute new hardware, translations, bug reports, or Rust code—even if you are not a Rust developer.

## 1. Report a New Device or a Bug

Run the anonymized diagnostic reporter in your terminal (it automatically omits serial numbers, usernames, and hostnames):

```bash
l-hub-cli report --all
```

Open a GitHub Issue using one of our templates (**Request or add a new device** or **Report a bug**) and paste the complete Markdown output.

## 2. Add a Device to the Catalog (`.toml`)

If your peripheral uses a protocol family already supported by L-Hub (`asus_rog_hid`, `asus_aura_mobo`, `corsair_bragi`, `nzxt_hue2`, `logitech_alsa_audio`, `logitech_hidpp`, `razer_hid`):

1. Create a `.toml` file under `devices/<brand>/<model>.toml` following the format of existing files.
2. You can test it locally without recompiling by placing it in `~/.config/l-hub/devices/`.
3. Run `cargo test --workspace` to verify that every `.toml` file parses cleanly, then open a Pull Request.
4. New untested entries should start with `status = "experimental"` and can be promoted to `"community"` or `"verified"` once confirmed on real hardware.

## 3. Add or Improve a Translation

1. Copy `locales/en.toml` to `locales/<code>.toml` (for example `locales/pt.toml`, `locales/fr.toml`, `locales/de.toml`).
2. Update `code`, `name`, and all entries under `[strings]`.
3. `crates/core/build.rs` automatically embeds all `locales/*.toml` files at build time. Run `cargo test -p peripherals-core` and open a Pull Request.

## 4. Clean-Room Policy & Hardware Safety (MIT License)

**L-Hub** is released under the **MIT License**:

- **No GPL code copying:** Do not copy or paste source code from GPL-licensed projects (`OpenRGB`, `ckb-next`, `Solaar`, `OpenRazer`, `liquidctl`, `HeadsetControl`). Clean-room Rust implementations derived from public hardware protocol specifications and your own USB/HID captures are welcome.
- **No firmware flashing:** Never implement or send DFU/OTA firmware update commands.
- **Read before write:** Always validate new hardware protocols with read-only probes (`l-hub-cli mouse probe`, `l-hub-cli keyboard probe`, `l-hub-cli ram scan`) before writing to onboard flash or SMBus/I2C registers.
