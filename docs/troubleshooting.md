---
id: troubleshooting
title: Troubleshooting
---

# Troubleshooting

If SoundCore-Desktop does not behave as expected, work through the checks below.

## The app does not appear in the tray

- Confirm the process is running (Task Manager / `ps`).
- Check OS tray overflow / hidden icons.
- On Windows, check antivirus quarantine.
- On Linux without a working tray, a second launch should focus the single-instance window (recent builds also open the UI when no tray is available).

## Device is not detected

- Enable Bluetooth; pair the device in OS settings first.
- Power the device on and ensure it is connected to this computer (not only to the phone).
- Confirm the model is in the README supported table.
- If auto-detect fails, add the device manually and pick the correct model ID.
- Toggle Bluetooth off/on or restart the app after reconnecting.

## Settings do not match the device

- On connect the app **fetches** device state; it does not push a stored profile.
- Wait for the first poll after connect (UI refreshes about every 900ms).
- Change a single setting from Control and watch whether the device accepts it.
- If the session drops mid-change, reconnect and re-read.

## Protocol Lab / unsupported device

- Capture only while the device is actively changing settings (traffic must flow).
- Ensure you selected the connected device before start capture.
- Share the generated report via a GitHub issue — do not paste raw secrets; reports are encrypted for maintainers.

## Build failures

```bash
git submodule update --init --recursive
cargo check
cargo test
```

- Install the Linux packages listed under Installation (X11/Wayland/GTK/sqlite).
- X11-only sessions need `libxkbcommon-x11-dev`.
- Do not edit `OpenSCQ30/` or the vendored tree for app fixes; change `crates/soundcore-protocol` or `src/`.

## Update problems

- Updates require network access to GitHub releases.
- Windows elevated install may prompt UAC; portable builds replace the exe in a writable directory.
- If version check fails, compare `Cargo.toml` version with the latest release tag.

## Getting help

- Issues: https://github.com/pamod-madubashana/SoundCore-Desktop/issues
- Include: OS, app version (About screen), device model ID, Bluetooth adapter if relevant, and steps to reproduce.
