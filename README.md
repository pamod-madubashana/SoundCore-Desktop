<div align="center">

<img src="assets/icon-1024.png" width="160" alt="SoundCore-Desktop icon">

# SoundCore-Desktop

**Your Soundcore settings, one tray click away. No phone app needed.**

SoundCore-Desktop is a lightweight cross-platform tray app for Soundcore devices. It reads your device's current settings the moment it connects, and gives you live controls for gaming mode, ANC, and EQ right from the system tray.

[![Release](https://img.shields.io/github/v/release/pamod-madubashana/SoundCore-Desktop?display_name=tag&color=blue)](https://github.com/pamod-madubashana/SoundCore-Desktop/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/pamod-madubashana/SoundCore-Desktop/latest/total?logo=github&label=Downloads)](https://github.com/pamod-madubashana/SoundCore-Desktop/releases)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue.svg)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows-supported-46A75A?logo=windows&logoColor=white)](#download)
[![Linux](https://img.shields.io/badge/Linux-supported-46A75A?logo=linux&logoColor=white)](#download)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Powered by OpenSCQ30](https://img.shields.io/badge/Powered%20by-OpenSCQ30-46A75A)](https://github.com/Oppzippy/OpenSCQ30)

[Download](#download) · [Features](#features) · [Supported devices](#supported-devices) · [Build from source](#build-from-source) · [Docs](https://pamod.is-a.dev/SoundCore-Desktop)

</div>

---

## Why SoundCore-Desktop?

- **Native Rust application** built with GPUI — no embedded WebView.
- **Direct Bluetooth communication** with devices through [OpenSCQ30](https://github.com/Oppzippy/OpenSCQ30): `bluer` on Linux, the system Bluetooth APIs on Windows.
- **Tray-first**: a compact native popup instead of a full window you keep open.
- **Cross-platform**: Windows and Linux from one Rust codebase.

---

## Screenshots

<div align="center">
  <img src="assets/screenshots/devices.png" width="200" alt="Devices screen">
  <img src="assets/screenshots/control.png" width="200" alt="Control screen">
  <img src="assets/screenshots/about.png" width="200" alt="About screen">
  <img src="assets/screenshots/settings.png" width="200" alt="Settings screen">
  <br>
  <sub>Devices · Control · About · Settings</sub>
</div>

## Download

| Platform | Package |
|----------|---------|
| Windows (installer) | [SoundCore-Desktop-x64-setup.exe](https://github.com/pamod-madubashana/SoundCore-Desktop/releases/latest/download/SoundCore-Desktop-x64-setup.exe) |
| Windows (portable) | [SoundCore-Desktop.exe](https://github.com/pamod-madubashana/SoundCore-Desktop/releases/latest/download/SoundCore-Desktop.exe) |
| Linux (DEB) | [SoundCore-Desktop-amd64.deb](https://github.com/pamod-madubashana/SoundCore-Desktop/releases/latest/download/SoundCore-Desktop-amd64.deb) |
| Linux (RPM) | [SoundCore-Desktop-x86_64.rpm](https://github.com/pamod-madubashana/SoundCore-Desktop/releases/latest/download/SoundCore-Desktop-x86_64.rpm) |

All releases: [Releases page](https://github.com/pamod-madubashana/SoundCore-Desktop/releases)

## Features

- Lives in the system tray with a compact control panel
- Reads your device's current settings on connect and never overwrites them automatically
- Live controls for gaming mode, ANC, and EQ
- Changes are applied to the device immediately and saved to your profile
- Windows and Linux builds
- No phone app required once your device is paired

## Supported devices

SoundCore-Desktop supports the Soundcore models below. The model ID is the value used in `config.toml` (`model = "..."`).

<details>
<summary><b>Show all supported models</b></summary>

<br>

| Device | Model ID |
|--------|----------|
| Soundcore A20i | `SoundcoreA3948` |
| Soundcore AeroClip | `SoundcoreA3388` |
| Soundcore C30i | `SoundcoreA3330` |
| Soundcore C50i | `SoundcoreD1101` |
| Soundcore Liberty 2 Pro | `SoundcoreA3909` |
| Soundcore Liberty 2 Pro+ | `SoundcoreA3930` |
| Soundcore Liberty 3 Pro | `SoundcoreA3952` |
| Soundcore Liberty 4 | `SoundcoreA3953` |
| Soundcore Liberty 4 NC | `SoundcoreA3947` |
| Soundcore Liberty 4 Pro | `SoundcoreA3954` |
| Soundcore Liberty 5 | `SoundcoreA3957` |
| Soundcore Liberty 5 Pro Max | `SoundcoreD1204` |
| Soundcore Liberty Air 2 Pro | `SoundcoreA3951` |
| Soundcore Life 2 Neo | `SoundcoreA3033` |
| Soundcore Life A2 NC | `SoundcoreA3935` |
| Soundcore Life Dot 2 NC | `SoundcoreA3931` |
| Soundcore Life Dot 2S | `SoundcoreA3926` |
| Soundcore Life Note 3 | `SoundcoreA3933` |
| Soundcore Life Note 3S | `SoundcoreA3945` |
| Soundcore Life P2 Mini | `SoundcoreA3944` |
| Soundcore Life P3 | `SoundcoreA3939` |
| Soundcore Life Q35 | `SoundcoreA3027` |
| Soundcore Life Tune | `SoundcoreA3029` |
| Soundcore Life Tune Pro | `SoundcoreA3030` |
| Soundcore Motion+ | `SoundcoreA3116` |
| Soundcore P20i / P25i / R50i | `SoundcoreA3949` |
| Soundcore P30i / R50i NC | `SoundcoreA3959` |
| Soundcore P31i | `SoundcoreD1202` |
| Soundcore P40i | `SoundcoreA3955` |
| Soundcore Q11i | `SoundcoreA3005` |
| Soundcore Q20i | `SoundcoreA3004` |
| Soundcore Q30 / Life Q30 | `SoundcoreA3028` |
| Soundcore R60i NC | `SoundcoreD1202C` |
| Soundcore Sleep A30 | `SoundcoreD1301` |
| Soundcore Space 2 | `SoundcoreD1402` |
| Soundcore Space A40 | `SoundcoreA3936` |
| Soundcore Space One | `SoundcoreA3035` |
| Soundcore Space One Pro | `SoundcoreA3062` |
| Soundcore Space Q45 | `SoundcoreA3040` |
| Soundcore Sport X20 | `SoundcoreA3968` |
| Soundcore V20i | `SoundcoreA3876` |
| Soundcore Vortex | `SoundcoreA3031` |

</details>

**Device not listed?** Open **Protocol Lab** from Settings, capture your device's traffic, and attach the generated report to a [new issue](https://github.com/pamod-madubashana/SoundCore-Desktop/issues/new). That data is what's needed to add support.

## Usage

1. Launch SoundCore-Desktop. It appears in your system tray.
2. Click the tray icon to open the control panel.
3. Add your Soundcore device. It is auto-detected on most setups; if yours isn't, pick your model manually or set `model = "..."` in `config.toml` (see [Configuration](#configuration)).
4. Change settings from the popup. Each change is written to the device immediately and saved to your profile.
5. On the next connect, the app re-reads the device's settings, so the popup always reflects reality.

### Tray controls

| Action | Result |
|--------|--------|
| Left-click tray icon | Show / hide the control panel |
| Right-click tray icon | Open the menu (Show / Hide, Quit) |

## Configuration

The app reads and writes a single `config.toml`. Its location is resolved in this order:

1. A `config.toml` next to the executable (portable layout), if one exists.
2. Otherwise, `config.toml` in the current working directory.

There is no separate per-OS config directory. The exact path in use is shown in **Settings → Open config file**.

### Top-level options

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `autostart` | boolean | `true` | Start the app when the user logs in. |
| `notify_connect` | boolean | `true` | Notify on device connect/disconnect. |
| `devices` | array of tables | `[]` | Devices to watch. |
| `eq_presets` | array of tables | `[]` | Custom equalizer presets. |

### Device options

Each `[[devices]]` entry accepts:

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `name` | string | `""` | Friendly label shown in the UI. |
| `mac_address` | string | required | Bluetooth MAC address. |
| `model` | string | `SoundcoreA3959` | Model ID from [Supported devices](#supported-devices). |
| `poll_seconds` | integer | `5` | Poll interval in seconds. |
| `apply_delay_seconds` | integer | `2` | Seconds after connect before reading device settings. |
| `image` | string | none | Optional product image URL. |
| `color` | string | none | Hex color (e.g. `#1a1a1a`) or a Soundcore color code. |

Example:

```toml
autostart = true
notify_connect = true

[[devices]]
name = "My Liberty Air 2 Pro"
mac_address = "34:09:C9:B9:EC:30"
model = "SoundcoreA3951"
poll_seconds = 5
apply_delay_seconds = 2
```

A device's `profile` list mirrors what the device last reported; it is managed by the app, not a user option. `update_restart` is an internal flag cleared on startup.

### Resetting configuration

Quit the app, move or delete `config.toml`, then relaunch. A missing or unreadable config is loaded as defaults, and a fresh file is written on the next settings save.

## Build from source

### Prerequisites

- Rust (latest stable)
- Windows 10/11 or Linux
- Git, with submodules (the OpenSCQ30 dependency is a submodule)
- A C/C++ toolchain for native dependencies (Visual Studio C++ workload on Windows)

### Linux dependencies

GPUI links against native system libraries; no WebView runtime is needed. On Debian/Ubuntu:

```sh
sudo apt install build-essential clang lld cmake pkg-config \
  libfontconfig-dev libglib2.0-dev libssl-dev libvulkan1 \
  libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev
```

Both Wayland and X11 backends are compiled in, and `libxkbcommon-x11-dev` is required for X11 keyboard handling. For other distributions, see upstream Zed's `script/linux` for the equivalent package list.

### Run in development

```bash
git clone --recurse-submodules https://github.com/pamod-madubashana/SoundCore-Desktop.git
cd SoundCore-Desktop
cargo run
```

Already cloned without submodules? Run `git submodule update --init --recursive`.

### Production build

```bash
cargo build --release
```

The binary is written to `target/release/soundcore-desktop` (`soundcore-desktop.exe` on Windows). The release profile uses `opt-level = 3`, thin LTO, a single codegen unit, and symbol stripping.

### Architecture

A single Rust binary, with no web runtime in the process:

- `src/main.rs` — GPUI application shell, tray icon, and popup window; bridges UI actions to the worker.
- `src/ui/` — GPUI views for devices, controls, settings, EQ, and Protocol Lab, rendered natively.
- `src/services/worker.rs` — Tokio background worker for Bluetooth connections and single-setting changes.
- `crates/soundcore-protocol` and `crates/soundcore-protocol-vendor` — device protocol and model definitions from OpenSCQ30.
- `src/config/` — TOML config, path resolution, and autostart registration.
- `src/platform/` — OS integration: shell helpers, Windows accent color, Linux session/backend selection (Wayland or X11), and the Linux single-instance guard.

On every connect the worker fetches the device's current settings into the profile; it never pushes the whole profile back. A UI action writes only the setting that changed.

## Troubleshooting

- **Device not detected:** make sure it is paired and connected over Bluetooth in your OS settings first, then reopen the control panel.
- **Settings don't change:** confirm your `model` in `config.toml` matches your device's model ID exactly.
- **Model not supported:** see [Device not listed?](#supported-devices).

Still stuck? [Open an issue](https://github.com/pamod-madubashana/SoundCore-Desktop/issues) with your OS, device model, and app version.

## Contributing

Issues and pull requests are welcome. For device support, the fastest help is a Protocol Lab report. For code changes, please open an issue first to discuss what you'd like to change.

## License

Released under the GNU General Public License v3.0, the same license as OpenSCQ30, on which this project is built.

## Credits

Built on [OpenSCQ30](https://github.com/Oppzippy/OpenSCQ30), which provides the underlying Soundcore Bluetooth support and device handling.

## Disclaimer

SoundCore-Desktop is an unofficial, community project. It is not affiliated with, endorsed by, or sponsored by Soundcore or Anker Innovations. All product names and trademarks belong to their respective owners.
