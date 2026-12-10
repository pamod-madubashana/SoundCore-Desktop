---
id: intro
title: Introduction
slug: /
---

# Welcome to SoundCore-Desktop Documentation

SoundCore-Desktop is a lightweight cross-platform tray app for Soundcore headphones and earbuds. On connect it **reads** the device's current profile (fetch-only — it never overwrites settings on connect) and puts live controls — gaming mode, ANC, EQ — in the tray so you do not need the phone app.

Current release line: **2.2.0**. Platforms: **Windows** and **Linux**.

## What this project includes

- Fetch-only profile read on device connect (UI always reflects the device)
- Live single-setting controls from the tray popup (ANC, sound mode, EQ, spatial, device settings)
- Custom EQ presets (global and per-device)
- Protocol Lab: capture traffic for unsupported models and share a report
- In-app updater, connect/disconnect notifications, optional autostart
- GPUI (Rust) native tray UI; protocol via `crates/soundcore-protocol` over vendored OpenSCQ30

## What you will find here

- **Installation**: prerequisites, dependency setup, and running the app.
- **Features**: what SoundCore-Desktop supports today.
- **Usage**: tray workflow, live controls, and Protocol Lab.
- **Architecture**: project internals, modules, and folder structure.
- **Troubleshooting**: common problems and recovery steps.
- **Deployment**: release packaging (Windows NSIS/portable, Linux deb/rpm) and CI.
