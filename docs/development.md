---
id: development
title: Development
---

# Development

Notes for contributing to SoundCore-Desktop (v2.2.0 line).

## Project structure

| Path | Purpose |
|------|---------|
| `src/main.rs` | Process entry, tray wiring, window show/hide, UI↔worker bridge |
| `src/ui/` | GPUI root view, screens, theme, data helpers |
| `src/ui/screens/` | Control, Devices, Searching, Sound Effects, Settings, About, Protocol Lab, etc. |
| `src/platform/` | OS shell (acrylic/position), single-instance IPC |
| `src/services/` | Background worker (device sessions) and in-app updater |
| `src/config/` | `config.toml` load/save, autostart |
| `src/device/` | Device colors and product images |
| `crates/soundcore-protocol/` | App-facing protocol API (session, capabilities, analysis) |
| `crates/soundcore-protocol-vendor/` | Vendored OpenSCQ30 (`openscq30-lib`) — do not hand-edit for app features |
| `OpenSCQ30/` | Git submodule (upstream reference; not the app dependency path) |
| `assets/` | Icons, tray icon, screenshots, device art |
| `packaging/` | Windows NSIS installer, Linux `.desktop` |
| `docs/` | This documentation (plain markdown) |
| `.github/workflows/` | `ci.yml` (PR checks), `release.yml` (release bundles) |

## Prerequisites

**Linux (Debian/Ubuntu/Mint):**

```bash
sudo apt-get install -y \
  pkg-config build-essential \
  libglib2.0-dev libgtk-3-dev \
  libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libasound2-dev \
  libxcb1-dev libx11-dev libsqlite3-dev
```

**Windows:** Visual Studio Build Tools (MSVC) + Rust MSVC toolchain.

## Clone and run

```bash
git clone --recurse-submodules https://github.com/pamod-madubashana/SoundCore-Desktop.git
cd SoundCore-Desktop
cargo run
```

Release:

```bash
cargo build --release
```

## Where to change what

- **UI screens / layout / theme:** `src/ui/screens/`, `src/ui/theme.rs`, `src/ui/mod.rs`
- **Device I/O, polling, fetch-only profile:** `src/services/worker.rs`
- **Config schema / path resolution:** `src/config/mod.rs` (`config.toml` next to exe, else CWD)
- **Tray, windows, notifications, IPC:** `src/main.rs`, `src/platform/`
- **Updater:** `src/services/updater.rs`
- **Protocol surface used by the app:** `crates/soundcore-protocol/`
- **Wire format / device drivers:** vendored crate under `crates/soundcore-protocol-vendor/lib/`

## Checks before a PR

Same as CI:

```bash
cargo fmt --all -- --check
cargo test
cargo test --manifest-path crates/soundcore-protocol-vendor/lib/Cargo.toml --lib
cargo test --manifest-path crates/soundcore-protocol/Cargo.toml
```

On Linux, also confirm a release build if you touch build or platform code:

```bash
cargo build --release
```

Commits must be signed off (`git commit -s`). No `Co-authored-by` trailers. See `CONTRIBUTING.md`.

## Platform rules

- Windows-only APIs stay behind `#[cfg(windows)]` or target-gated deps.
- Linux enables both `wayland` and `x11` `gpui_platform` features (X11 sessions need `libxkbcommon-x11-dev`).
- Release Linux binaries target glibc ≤ **2.39** (Ubuntu 24.04 / Mint 22); `release.yml` enforces this.

## Documentation

- User-facing behavior: update the relevant page under `docs/`.
- New device: README device table + docs as appropriate.
- Research notes may live under `docs/re/` (not part of the user-facing nav).

## Updating this site

Pages are plain markdown under `docs/` with Docusaurus-style frontmatter (`id`, `title`). There is no separate npm docs build in this repository; edit markdown in place and keep structure consistent with sibling pages.
