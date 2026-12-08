# XM4 Connect

**A native Windows 11 companion app for Sony WH-1000XM4 headphones — featuring an interactive 3D preview, Acrylic tray flyout, Connect Card, 6-band equalizer, Multipoint device management, and automatic Sound Connect sharing.**

![XM4 Connect — Overview with 3D WH-1000XM4 preview, battery gauge, telemetry strip, and noise control](screenshots/overview-dark.png)

---

## Visual Showcase

| Quick Tray Panel | Connect Card |
| :---: | :---: |
| ![XM4 Connect Quick Tray Panel in dark mode](screenshots/quick-panel.png) | ![XM4 Connect Connect Card with synchronized battery ring](screenshots/connect-card.png) |
| **Quick Tray Panel** — Acrylic system tray flyout with live noise control, playback transport, headset volume, and expandable EQ sliders. | **Connect Card** — AirPods-style slide-up card on Bluetooth connect with animated 3D headphones, segmented battery gauge, and active mode. |

| Sound & Noise + Equalizer | Headphone Settings & Multipoint Devices |
| :---: | :---: |
| ![Sound & Noise page with live equalizer response curve](screenshots/sound-noise.png) | ![Headphone Settings with Multipoint and Registered devices](screenshots/headphone-settings.png) |
| **Sound & Noise** — 6-band + Clear Bass equalizer with live Catmull-Rom response curve, preset selection, seamless preset-to-Manual editing, and NC Optimizer. | **Headphone Settings** — DSEE Extreme, Speak-to-Chat, CUSTOM button mapping, Connect to two devices, and full Bluetooth device connection & pairing management. |

| App Settings & Shortcuts | Adaptive Light Mode |
| :---: | :---: |
| ![App Settings page with startup, alerts, Connect Card, and Sound Connect sharing](screenshots/app-settings.png) | ![XM4 Connect Overview in Windows 11 Light mode](screenshots/overview-light.png) |
| **App Settings** — Start with Windows, low-battery alert thresholds, Connect Card preview, `Ctrl+Alt+A` global toggle, and **Share control with other devices**. | **Adaptive Light Mode** — Syncs automatically with Windows 11 Light and Dark themes on native Mica surfaces. |

---

## Features at a Glance

| Area | Capability |
| :--- | :--- |
| **Tray & Connect Card** | Live monochrome battery icon in the Windows system tray, optional slide-up Connect Card on Bluetooth connect, nearby unpaired WH-1000XM4 pairing offer card, and instant tray Quick Panel |
| **Noise Control & Optimizer** | One-click **Noise Cancelling**, **Wind Reduction**, **Ambient Sound** (steps 1–20 + **Focus on Voice**), **Off**, plus **Acoustic & Atmospheric NC Optimizer** |
| **6-Band Equalizer & Clear Bass** | Smooth SVG response curve following sliders 1:1, Sony presets (`Off`, `Bright`, `Excited`, `Mellow`, `Relaxed`, `Vocal`, `Treble boost`, `Bass boost`, `Speech`, `Manual`, `Custom 1`, `Custom 2`), and seamless copy into **Manual** when tweaking a preset |
| **Multipoint & Device Management** | Toggle **Connect to two devices** reliably, inspect paired capacity (`2 of 2 connected · 3 of 8 paired`) with `Active` / `Linked` playback indicators, enter pairing mode, and connect, disconnect, or remove paired devices |
| **Sound Connect Coexistence** | Releases the single WH-1000XM4 control channel automatically when idle so **Sony \| Sound Connect** on a second device stays unlocked while keeping Windows tray battery updated |
| **Headphone Features** | **DSEE Extreme**, **Pause when taken off**, **Touch sensor panel**, **CUSTOM** button assignment, **Speak-to-Chat** (sensitivity & duration), **Bluetooth connection quality** (AAC/LDAC or SBC), **Voice guidance**, and **Automatic power-off** |
| **Windows 11 Integration** | Native Windows 11 **Mica** dashboard and **Acrylic** flyout, automatic dark/light theme & reduced-motion support, global `Ctrl+Alt+A` noise mode hotkey, Start with Windows, and toast low-battery alerts |

---

## Sound Connect Coexistence

The WH-1000XM4 supports two simultaneous Bluetooth audio connections, but only one active control socket across all devices. **Share control with other devices** (enabled by default in **App Settings**) solves background lockouts cleanly:

- Once you close the Connect Card, Quick Panel, and Dashboard, XM4 Connect yields its control connection after ~2 seconds while remaining connected in the tray.
- Battery level continues updating passively via Windows' native Hands-Free PnP battery property without reopening the control channel.
- Opening the Quick Panel, opening the Dashboard, or pressing `Ctrl+Alt+A` re-acquires control on demand. If another device currently holds the slot, XM4 Connect surfaces an inline **Retry** banner instead of spinning in the background.

---

## Installation

### Option 1: Windows Installer (Recommended)

1. Download the latest `XM4 Connect_*_x64-setup.exe` from [**Releases**](https://github.com/EnterPlaceHolder/xm4-connect/releases).
2. Run the installer on **Windows 11** (`Build 22000` or newer) and launch **XM4 Connect**.

### Option 2: Build from Source

#### Prerequisites

- **OS:** Windows 11 (Build 22000 or newer)
- **Node.js:** 22+
- **Rust:** `1.100.0` (pinned via `rust-toolchain.toml`, `x86_64-pc-windows-msvc`)
- **Visual Studio 2022 C++ Build Tools** with Windows 11 SDK

#### Commands

```powershell
git clone https://github.com/EnterPlaceHolder/xm4-connect.git
cd xm4-connect
npm install
npm run build
npm run app:build
```

For local development and testing:

```powershell
npm run dev          # UI preview in browser with simulated WH-1000XM4
npm run app:dev      # Launch desktop app in dev mode
cd core; cargo test
cd ..\src-tauri; cargo test --lib
```

---

## Troubleshooting

- **Another device is using Sound Connect:** Close or background Sound Connect on your phone/tablet and click **Retry** in XM4 Connect, or keep **Share control with other devices** enabled in **App Settings**.
- **Glass appears opaque or reduced:** Check **Personalization → Colors → Transparency effects** in Windows Settings; XM4 Connect honors Windows transparency, contrast, and animation preferences automatically.
- **Logs:** Diagnostic logs are written to `%LocalAppData%\dev.xm4connect.desktop\logs\app.log` (set `OHC_TRACE=1` to log raw Bluetooth frames).

---

## License

MIT License — see [LICENSE](LICENSE).

> **Notice:** XM4 Connect is an unofficial, open-source Windows 11 companion app for Sony WH-1000XM4 headphones. It is not made by, endorsed by, or affiliated with Sony Group Corporation. Sony and WH-1000XM4 are trademarks of Sony Group Corporation, used solely to identify compatible hardware.
