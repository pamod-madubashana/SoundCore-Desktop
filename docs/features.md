---
id: features
title: Features
---

# Features

SoundCore-Desktop keeps Soundcore device settings at hand on desktop without the mobile app.

## Fetch-only on connect

- When a paired device connects, the app **reads** the current profile from the device.
- The stored profile is replaced with what the device reports — nothing is pushed back on connect.
- The popup always shows live device state (polled), not a stale local snapshot.

## Live tray controls

- Left-click tray icon: show/hide the control panel.
- Right-click tray icon: context menu (show/hide, quit).
- Quick toggles for ambient/ANC mode, sound modes, EQ, and related settings.
- Each change writes **only that setting** to the device and updates the local mirror.

## Soundcore presets and EQ

- Built-in and custom equalizer presets
- Per-device and global EQ preset storage
- Spatial audio and sound-effects controls where the device reports them

## Device management

- Auto-detect common Soundcore models from Bluetooth name (zero-config where possible)
- Manual pair with model selection for the rest
- My Devices list ordered by last connect
- Device info (serial, firmware, battery where available)
- Device settings screen for the full capability set the device exposes

## Protocol Lab (unsupported devices)

- Capture RFCOMM frame traffic while using the device
- Generate an encrypted shareable report for maintainers
- This is the supported path to request new model support

## Desktop integration

- System tray on Windows and Linux (Wayland and X11)
- Optional start-at-login (autostart)
- Windows toast notifications on connect/disconnect (configurable)
- Seasonal effects: falling snow in December (Settings → Seasonal effects)
- Single-instance: a second launch focuses the existing window
- In-app update check/download/install from GitHub releases

## Cross-platform architecture

- UI: GPUI (Rust) — no webview/Tauri layer
- Device protocol: `soundcore-protocol` crate wrapping vendored OpenSCQ30 (`soundcore-protocol-vendor`)
- Packaging: portable exe + NSIS (Windows), deb + rpm (Linux)
