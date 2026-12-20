# Supported Devices — L-Hub

This document lists the brands, device families, USB `VID:PID` identifiers, and protocols currently included in **L-Hub**.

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
| DeathAdder V2 / V2 Pro / V3 / V3 Pro | `1532:0084`, `1532:007c`, `1532:00b2`, `1532:00b6`, `1532:00b7` | Wired / Wireless Dongle | Experimental |
| Viper Ultimate / V2 Pro / V3 Pro | `1532:007a`, `1532:007b`, `1532:00a5`, `1532:00a6`, `1532:00c0`, `1532:00c1` | Wired / Wireless Dongle | Experimental |
| Basilisk V3 / V3 Pro | `1532:0099`, `1532:00aa`, `1532:00ab` | Wired / Wireless Dongle | Experimental |

### Gaming Keyboards (`razer_hid`)
| Model / Family | USB `VID:PID` | Connection | Status |
| :--- | :--- | :--- | :--- |
| BlackWidow V3 / V3 TKL / V4 | `1532:024e`, `1532:024f`, `1532:0287` | Wired USB | Experimental |
| Huntsman Mini / V2 / V2 TKL | `1532:0257`, `1532:026b`, `1532:026c` | Wired USB | Experimental |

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
