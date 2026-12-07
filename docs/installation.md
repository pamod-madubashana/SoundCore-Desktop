---
id: installation
title: Installation
---

# Installation

## End users (prebuilt)

Download from the [GitHub releases](https://github.com/pamod-madubashana/SoundCore-Desktop/releases/latest) or the in-app download links:

- Windows: setup exe or portable exe
- Linux: `.deb` or `.rpm`

See **Downloads** for direct links.

## Developers

### Prerequisites

- Rust stable toolchain
- Git (clone with submodules)
- Windows 10/11 or Linux

**Linux system packages (Debian/Ubuntu/Mint):**

```bash
sudo apt-get install -y \
  pkg-config build-essential \
  libglib2.0-dev libgtk-3-dev \
  libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libasound2-dev \
  libxcb1-dev libx11-dev libsqlite3-dev
```

**Windows:** Visual Studio Build Tools (MSVC) and Rust MSVC toolchain.

### Clone

```bash
git clone --recurse-submodules https://github.com/pamod-madubashana/SoundCore-Desktop.git
cd SoundCore-Desktop
```

### Run in development

```bash
cargo run
```

Starts the tray app and opens the control popup.

### Build for production

```bash
cargo build --release
```

Binary: `target/release/soundcore-desktop` (or `.exe` on Windows).

### Protocol crates

App protocol code lives in `crates/soundcore-protocol` (vendored OpenSCQ30 under `crates/soundcore-protocol-vendor`). The `OpenSCQ30/` submodule is for upstream reference; do not edit it for application changes.

### Configuration

`config.toml` is resolved as: explicit path → next to the executable → current working directory. It is created/updated by the app (devices, mirrored profiles, EQ presets, autostart, notifications).
