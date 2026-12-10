<div align="center">

<img src="assets/icon-1024.png" width="160" alt="SoundCore-Desktop icon">

# SoundCore-Desktop

**Your Soundcore settings, one tray click away. No phone app needed.**

SoundCore-Desktop is a lightweight cross-platform tray app for Soundcore devices. It reads your device's current settings the moment it connects, and gives you live controls for gaming mode, ANC, and EQ right from the system tray.

[![Release](https://img.shields.io/github/v/release/pamod-madubashana/SoundCore-Desktop?display_name=tag&color=blue)](https://github.com/pamod-madubashana/SoundCore-Desktop/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/pamod-madubashana/SoundCore-Desktop/latest/total?logo=github&label=Downloads)](https://github.com/pamod-madubashana/SoundCore-Desktop/releases)
[![License: MIT](https://img.shields.io/badge/License-GPL3.0-yellow.svg)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows-supported-46A75A?logo=windows&logoColor=white)](#download)
[![Linux](https://img.shields.io/badge/Linux-supported-46A75A?logo=linux&logoColor=white)](#download)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Powered by OpenSCQ30](https://img.shields.io/badge/Powered%20by-OpenSCQ30-46A75A)](https://github.com/Oppzippy/OpenSCQ30)

[Download](#download) · [Features](#features) · [Supported devices](#supported-devices) · [Build from source](#build-from-source) · [Docs](https://pamod.is-a.dev/SoundCore-Desktop)

</div>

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

<!-- TODO: If the Windows builds are unsigned, add: "Windows SmartScreen may warn about an unrecognized app because the builds are not code-signed. Choose More info → Run anyway." -->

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

<!-- TODO: State where config.toml lives on each OS (e.g. Windows: %APPDATA%\..., Linux: ~/.config/...), and list the main options beyond `model`. -->

The app reads its settings from `config.toml`. The most important option is `model`, which selects your device from the [supported devices](#supported-devices) table:

```toml
model = "SoundcoreA3951"
```

## Build from source

### Prerequisites

- Rust (latest stable)
- Windows 10/11 or Linux
- Git, with submodules (the OpenSCQ30 dependency is a submodule)

<!-- TODO: List the system libraries required on Linux (and WebView2 / MSVC build tools on Windows) if your UI toolkit needs them. Remove this comment if it only needs Rust. -->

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
