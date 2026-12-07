---
id: usage
title: Usage
---

# Usage

How to run SoundCore-Desktop and control your device from the tray.

## Launch the app

After installation (or `cargo run` from a build), the app appears in the system tray. Left-click opens the control panel; right-click opens the context menu.

## First run / device setup

1. Connect (or power on) your Soundcore device so it is paired with the OS.
2. Open the tray window.
   - If the model is auto-detected, the device appears once connected.
   - Otherwise open **My Devices**, add/pair the device, and select the model ID from the README table.
3. On first connect the app fetches the device profile read-only — it does not overwrite device settings.

## Control screen

- **Ambient / ANC**: switch noise-control modes; the device confirms and the UI follows live state.
- **EQ**: pick a built-in preset or open the custom EQ graph; changes write immediately.
- **Sound effects / spatial**: mode toggles where supported.
- **Header**: device image opens Device Information; gear opens App Settings; info opens About.
- Settings are polled (~900ms); optimistic UI holds your tap until the device reports the new value.

## App Settings

- **Start at login** — autostart on session start.
- **Notifications** — Windows toast on connect/disconnect.
- **Protocol Lab** — open the capture tool for unsupported devices.

## Protocol Lab (unsupported models)

1. Settings → Protocol Lab.
2. Select the active device and start capture.
3. Use the device normally (toggle ANC, EQ, etc.) so traffic is generated.
4. Stop capture and generate/share the report.
5. Attach the report to a GitHub issue requesting support.

## Typical workflow

1. Start SoundCore-Desktop (or let autostart launch it).
2. Connect your Soundcore device.
3. Adjust ANC, EQ, or other settings from the tray popup as needed.
4. On later connects the app re-reads device state so the popup matches reality.
5. Keep custom EQ presets for profiles you reuse across sessions.

## Notes

- Fetch-only on connect: the app never bulk-applies a stored profile over the device.
- Live changes are single-setting writes only.
- If the device is not detected, check Bluetooth pairing, radio power, and that the model is supported (or use Protocol Lab).
