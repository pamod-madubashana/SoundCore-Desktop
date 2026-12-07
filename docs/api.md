---
id: api
title: Architecture
---

# Architecture

SoundCore-Desktop is a native desktop tray application built with **GPUI (Rust)**. Device I/O goes through **`soundcore-protocol`**, which wraps the vendored OpenSCQ30 library (`soundcore-protocol-vendor`).

## Runtime shape

```
tray / GPUI popup (src/ui, src/main.rs)
        │  commands + polled snapshots (DTOs)
        ▼
services::worker  ──►  soundcore-protocol::SoundcoreSession
        │                      │
        │                      ▼
        │              RFCOMM / platform Bluetooth
        ▼
config.toml (devices, profiles mirror, EQ presets, flags)
```

- **UI thread / GPUI:** renders screens; sends single-setting writes; polls shared state (~900ms).
- **Worker (tokio):** one loop per configured device; connect → fetch profile read-only → publish snapshot; handles user `set_setting` commands.
- **Session:** OpenSCQ30 session + paired-device DB (default under OS config dir `openscq30/database.sqlite`, overridable via `OPENSCQ30_DATABASE_PATH`).

## Core folders

| Path | Role |
|------|------|
| `src/` | Application binary root |
| `src/main.rs` | Bootstrap, tray, window lifecycle, exported UI API, logging |
| `src/ui/` | GPUI `RootView`, routing, screens, theme, animation, notifications |
| `src/platform/` | Shell (position, acrylic, corners), single-instance IPC |
| `src/services/` | `worker` (device tasks), `updater` (GitHub releases) |
| `src/config/` | Config model, `config.toml` resolution, autostart |
| `src/device/` | Color codes, product image download/cache |
| `crates/soundcore-protocol/` | Capability model, session wrapper, frame analysis / Protocol Lab |
| `crates/soundcore-protocol-vendor/` | Vendored `openscq30-lib` (drivers, packets, transport) |
| `OpenSCQ30/` | Upstream submodule reference only |
| `assets/` | Icons and embedded images |
| `packaging/` | NSIS installer script, Linux desktop entry |
| `docs/` | Documentation markdown |

## Main Rust components

- `src/main.rs` — `AppState`, worker handle, tray setup, `show`/`hide` window, DTO builders for the UI.
- `src/services/worker.rs` — device spawn/diff, `device_loop`, connect/fetch, `set_setting`, scan, capture ring buffer.
- `src/services/updater.rs` — release check, SHA-256 verified download, elevated Windows installer path.
- `src/config/mod.rs` — `Config`, `DeviceConfig`, `SettingEntry` (profile mirror), EQ presets; path = explicit → next to exe → CWD `config.toml`.
- `src/platform/shell.rs` — Windows shell styling; Linux uses GPUI + tray (`ksni` via `tray-icon`).
- `src/platform/single_instance.rs` — second process signals the first to show the UI.

## Protocol layer (`crates/soundcore-protocol`)

- `session.rs` — pair, connect, list devices.
- `capability.rs` — `SettingCapability` / `SettingKind` for rendering controls generically.
- `device.rs` — connected device snapshot helpers.
- `analysis.rs` — Protocol Lab frame DTOs, field decode, encrypted report share.
- `transport.rs` / `native/` — capture hooks and native glue over the vendor crate.

Vendor crate owns wire framing, checksums, per-model drivers, and the OpenSCQ30 settings modules. App code should prefer the `soundcore-protocol` API rather than reaching into vendor internals.

## Configuration model

- **On connect:** device-reported settings **replace** the stored `profile` for that device (read-only fetch).
- **On UI change:** only the touched setting is written to the device; the profile entry is updated to mirror it.
- No cross-setting rules are invented in config; the profile is a plain id/value list.

## Deployment and packaging

- CI (`ci.yml`): DCO/commit rules, rustfmt, tests on Ubuntu + Windows.
- Release (`release.yml`, workflow_dispatch): builds on `windows-latest` and `ubuntu-24.04`.
  - Windows: portable `SoundCore-Desktop.exe` + NSIS `SoundCore-Desktop-x64-setup.exe`.
  - Linux: `.deb` and `.rpm`; glibc ceiling check (≤ 2.39).
  - Version must match `Cargo.toml`.
