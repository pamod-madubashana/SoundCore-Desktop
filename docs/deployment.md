---
id: deployment
title: Deployment
---

# Deployment

Release artifacts are produced by GitHub Actions, not by a separate marketing site in this repository.

## Release workflow

`.github/workflows/release.yml` (manual `workflow_dispatch`):

1. Checkout with recursive submodules.
2. Install stable Rust; on Linux install native build deps (X11/Wayland/GTK/sqlite/rpm/elfutils).
3. Verify version: optional input tag must match `Cargo.toml` `version`.
4. `cargo build --release`.
5. **Linux glibc gate:** highest `GLIBC_*` symbol in the binary must be ≤ **2.39** (Ubuntu 24.04 / Linux Mint 22). Runner is pinned to `ubuntu-24.04` for this reason.
6. Package:
   - **Windows:** copy portable exe; build NSIS installer via `packaging/windows/installer.nsi`.
   - **Linux:** build `.deb` and `.rpm` under `packaging/linux/`.
7. Publish assets to the GitHub release (names consumed by the README download table and in-app updater).

## Artifact names

| Platform | Artifact |
|----------|----------|
| Windows portable | `SoundCore-Desktop.exe` |
| Windows installer | `SoundCore-Desktop-x64-setup.exe` |
| Debian/Ubuntu | `SoundCore-Desktop-amd64.deb` |
| Fedora/RHEL-style | `SoundCore-Desktop-x86_64.rpm` |

## In-app updates

`src/services/updater.rs` checks the latest GitHub release, downloads the matching asset with SHA-256 verification, and on Windows can launch the elevated installer. `update_restart` in `config.toml` coordinates restart-after-update.

## CI on pull requests

`.github/workflows/ci.yml`:

- Commit rules: every PR commit needs `Signed-off-by`; no `Co-authored-by`.
- `cargo fmt --all -- --check`
- `cargo test` on Ubuntu and Windows (with shared Rust cache)

## Alternative hosts

If you mirror binaries yourself, host the same asset names the updater and README expect. There is **no** `.site/` npm project in the current tree; docs are the markdown files under `docs/`.
