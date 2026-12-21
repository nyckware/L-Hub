<p align="center">
  <a href="README.md"><img src="packaging/icon.png" alt="L-Hub" width="56" /></a>
</p>

<h1 align="center">L-Hub — Supported Devices</h1>

<p align="center">
  Brands, device families, USB/Bluetooth <code>VID:PID</code> identifiers, and protocols currently supported by <strong>L-Hub</strong>.
</p>

<p align="center">
  <a href="README.md">README</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="docs/ARCHITECTURE.md">Technical Docs</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

---

> **Status legend:**
> - **Verified:** Tested directly on physical hardware.
> - **Community / Experimental:** Implemented from documented open protocols and community USB IDs; awaiting physical confirmation. You can enable or hide experimental devices in **Settings → Show experimental devices**.

---

## ASUS

### ROG Mice (`asus_rog_hid` · `0xff01`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| ASUS ROG Gladius III Wireless | `0b05:197f`, `0b05:197d`, `0b05:197b` | 2.4 GHz Dongle / Wired / Bluetooth | Verified |
| ASUS ROG Gladius III / AimPoint | `0b05:1979`, `0b05:1a70`, `0b05:1a72`, `0b05:1a74` | Wired / 2.4 GHz Dongle / Bluetooth | Experimental |
| ASUS ROG Keris / Wireless / AimPoint | `0b05:195e`, `0b05:1960`, `0b05:1a66`, `0b05:1a68` | Wired / 2.4 GHz Dongle | Experimental |
| ASUS ROG Chakram / Core / X | `0b05:18e3`, `0b05:18e5`, `0b05:1958`, `0b05:1a18`, `0b05:1a1a` | Wired / 2.4 GHz Dongle | Experimental |
| ASUS ROG Harpe Ace / Spatha X / Strix Impact | `0b05:1a96`, `0b05:1a98`, `0b05:1977`, `0b05:1947`, `0b05:1949`, `0b05:1906`, `0b05:1908` | Wired / 2.4 GHz Dongle | Experimental |

### Aura Motherboards (`asus_aura_mobo` · `0xff72`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| ASUS Aura LED Controller (Motherboard) | `0b05:1939`, `0b05:18f3`, `0b05:19af`, `0b05:1a52`, `0b05:1b11` | Internal USB | Verified (`0b05:1939`) |

---

## Logitech

### Gaming Audio (`logitech_alsa_audio`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| Logitech G PRO / PRO X (USB DAC) | `046d:0aaa`, `046d:0aab`, `046d:0a87` | Wired USB | Verified (`046d:0aaa`) |
| Logitech G Wireless Headsets (G733 / G535 / G435 / PRO X 2) | `046d:0ab5`, `046d:0ac4`, `046d:0adf`, `046d:0af7` | Wireless Dongle | Experimental |

### Office, Ergonomic & Bluetooth Mice (`logitech_hidpp` · HID++ 2.0)
| Model / Family | USB / BT `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| Logitech M590 Multi-Device Silent | `046d:b01b` | Bluetooth | Verified |
| Logitech M280 / M320 / M330 Wireless Mouse | `046d:4057`, `046d:4038`, `046d:4055` | 2.4 GHz Nano / Unifying | Verified |
| Logitech M185 / M186 / M220 Wireless Mouse | `046d:4091`, `046d:4054` | 2.4 GHz Nano / Unifying | Community |
| Logitech Pebble M350 / M350s / M510 / M325 | `046d:4080`, `046d:b021`, `046d:b036`, `046d:4051`, `046d:400a` | Nano / Unifying / Bluetooth | Community |
| Logitech MX Master 2S / 3 / 3S | `046d:4069`, `046d:b019`, `046d:4082`, `046d:b023`, `046d:b034` | Unifying / Bolt / Bluetooth | Community |
| Logitech MX Anywhere 3 / 3S | `046d:4090`, `046d:b025`, `046d:b037` | Unifying / Bolt / Bluetooth | Community |
| Logitech MX Vertical / Lift / ERGO M575 / MX Ergo | `046d:407b`, `046d:b020`, `046d:b031`, `046d:4096`, `046d:b027`, `046d:406f`, `046d:b01d` | Unifying / Bolt / Bluetooth | Community |
| Logitech Signature M650 / M750 / M720 / M705 | `046d:b02a`, `046d:405e`, `046d:b015`, `046d:406d` | Unifying / Bolt / Bluetooth | Community |

### Office & Wireless Keyboards (`logitech_hidpp` · HID++ 2.0)
| Model / Family | USB / BT `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| Logitech MK270 / K270 Wireless Keyboard | `046d:4023`, `046d:4003` | 2.4 GHz Nano / Unifying | Community |
| Logitech K400 Plus / K780 / K380 / K380s | `046d:404d`, `046d:405b`, `046d:b33b`, `046d:b342`, `046d:b37c` | Unifying / Bluetooth | Community |
| Logitech MX Keys / MX Keys S / MX Keys Mini | `046d:408a`, `046d:b35b`, `046d:b378`, `046d:b369` | Unifying / Bolt / Bluetooth | Community |
| Logitech MX Mechanical / Mini / ERGO K860 / K650 | `046d:b366`, `046d:b367`, `046d:4088`, `046d:b359`, `046d:b36c` | Unifying / Bolt / Bluetooth | Community |

### Gaming Mice (`logitech_hidpp` · HID++ 2.0)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| G Pro Wireless / Superlight / Superlight 2 | `046d:c088`, `046d:c094`, `046d:c09b` | Wired / Lightspeed | Experimental |
| G502 HERO / Lightspeed / G502 X | `046d:c08b`, `046d:c08d`, `046d:c099` | Wired / Lightspeed | Experimental |
| G203 / G305 / G403 / G703 / G903 / Lightspeed Receivers | `046d:c084`, `046d:c092`, `046d:c539`, `046d:c547` | Wired / Wireless Dongle | Experimental |

---

## Blue

### USB Microphones (`logitech_alsa_audio`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| Blue Yeti / Yeti Nano / Yeti X | `046d:0ab7`, `046d:0aaf`, `b58e:9e84` | Wired USB | Verified (`046d:0ab7`) |

---

## Corsair

### Bragi Keyboards (`corsair_bragi` · `0xff42`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| Corsair K70 RGB TKL Champion Series | `1b1c:1b73`, `1b1c:1bb9` | Wired USB | Verified (`1b1c:1b73`) |
| Corsair K70 RGB PRO / K65 MINI | `1b1c:1b71`, `1b1c:1b93`, `1b1c:1b66` | Wired USB | Experimental |
| Corsair K100 / K65 / K60 / K55 (Bragi) | `1b1c:1b7c`, `1b1c:1b7d`, `1b1c:1bc4`, `1b1c:1bc5`, `1b1c:1bfd`, `1b1c:1b80`, `1b1c:1ba1`, `1b1c:1ba4` | Wired USB | Experimental |

---

## NZXT

### RGB & Fan Controllers (`nzxt_hue2` · `0xff00`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| NZXT Smart Device V2 / RGB Controller | `1e71:200d`, `1e71:2006`, `1e71:2009`, `1e71:2010`, `1e71:2011`, `1e71:2019`, `1e71:201f` | Internal USB | Verified (`1e71:200d`) |
| NZXT Hue 2 / Ambient Controller | `1e71:2001`, `1e71:2002` | Internal USB | Experimental |

---

## Razer

### Gaming Mice (`razer_hid`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| DeathAdder Essential / V2 / V2 Mini / V2 Pro / V3 / V3 Pro | `1532:006e`, `1532:0098`, `1532:0084`, `1532:008c`, `1532:007c`, `1532:00b2`, `1532:00b6`, `1532:00b7`, `1532:00c2` | Wired / Wireless Dongle | Experimental |
| Viper Mini / 8KHz / Ultimate / V2 Pro / V3 HyperSpeed / V3 Pro | `1532:008a`, `1532:0091`, `1532:007a`, `1532:007b`, `1532:00a5`, `1532:00a6`, `1532:00b8`, `1532:00c0`, `1532:00c1` | Wired / Wireless Dongle | Experimental |
| Basilisk V2 / V3 / V3 Pro / V3 X HyperSpeed | `1532:0085`, `1532:0099`, `1532:00aa`, `1532:00ab`, `1532:00b9` | Wired / Wireless Dongle | Experimental |
| Cobra / Cobra Pro / Orochi V2 | `1532:00a3`, `1532:00af`, `1532:00b0`, `1532:0094` | Wired / Wireless Dongle | Experimental |
| Naga X / Naga Pro / Naga V2 Pro / Naga V2 HyperSpeed | `1532:0096`, `1532:008f`, `1532:0090`, `1532:00a7`, `1532:00a8`, `1532:00b4` | Wired / Wireless Dongle | Experimental |

### Gaming Keyboards (`razer_hid`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| BlackWidow V3 / V3 TKL / V3 Mini / V4 / V4 Pro / V4 75% | `1532:024e`, `1532:024f`, `1532:0258`, `1532:0271`, `1532:0287`, `1532:028d`, `1532:02a5` | Wired / Wireless Dongle | Experimental |
| Huntsman Mini / V2 / V2 TKL / V3 Pro / V3 Pro TKL / V3 Pro Mini | `1532:0257`, `1532:026b`, `1532:026c`, `1532:02a6`, `1532:02cf`, `1532:02a7`, `1532:02b0` | Wired USB | Experimental |
| Ornata V3 / DeathStalker V2 / V2 Pro / V2 Pro TKL | `1532:028f`, `1532:02a1`, `1532:0295`, `1532:0290`, `1532:0292`, `1532:0296`, `1532:0298` | Wired / Wireless Dongle | Experimental |

---

## G.Skill (RGB RAM)

### ENE SMBus DRAM RGB (`ene_smbus_ram` · `/dev/i2c-*`)
| Model / Family | Bus / Detection | Status |
| :--- | :--- | :--- |
| G.Skill Trident Z RGB (and ENE `AUMA0-` / `DIMM_LED` modules) | I2C/SMBus `0x70–0x77` (signature-verified) | Community |

---

## Don't see your device?

L-Hub is under active development and new devices are added through declarative `.toml` definitions in `devices/`.
See [CONTRIBUTING.md](CONTRIBUTING.md) or use **Settings → Support & Reports → Send report** inside L-Hub to share an anonymized diagnostic report.
