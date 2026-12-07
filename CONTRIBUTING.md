# Contributing to SoundCore-Desktop

Thanks for helping improve SoundCore-Desktop. This guide covers how to propose changes that get merged quickly.

## Ways to contribute

- Report bugs and request features via [GitHub Issues](https://github.com/pamod-madubashana/SoundCore-Desktop/issues).
- Open pull requests for fixes and features.
- Improve documentation under `docs/` and this file.

For security-sensitive reports, prefer a private channel over a public issue when possible.

## Development setup

### Prerequisites

- Rust stable toolchain (with `rustfmt`)
- Git

**Linux (Debian/Ubuntu/Mint):**

```bash
sudo apt-get install -y \
  pkg-config build-essential \
  libglib2.0-dev libgtk-3-dev \
  libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libasound2-dev \
  libxcb1-dev libx11-dev libsqlite3-dev
```

**Windows:** Visual Studio Build Tools (MSVC) and a working Rust MSVC toolchain.

### Clone and build

```bash
git clone --recurse-submodules https://github.com/pamod-madubashana/SoundCore-Desktop.git
cd SoundCore-Desktop
cargo build
cargo run
```

Release build:

```bash
cargo build --release
```

> **Note:** Protocol code lives in `crates/soundcore-protocol` (vendored under `crates/soundcore-protocol-vendor`). Do not edit the `OpenSCQ30/` submodule for app changes.

## Project layout

| Path | Purpose |
|------|---------|
| `src/` | GPUI tray application (UI + backend) |
| `src/ui/` | Screens, theme, data helpers, root view routing |
| `src/platform/` | OS shell, tray, single-instance IPC |
| `src/services/` | Worker, Bluetooth session, updater |
| `src/config/` | Config load/save, autostart |
| `crates/` | Protocol library and wrapper |
| `assets/` | Icons and embedded device images |
| `docs/` | Documentation pages (markdown) |
| `packaging/` | Linux packaging assets |

## Before you open a PR

Run the same checks CI runs on every pull request:

```bash
cargo fmt --all -- --check
cargo test
cargo test --manifest-path crates/soundcore-protocol-vendor/lib/Cargo.toml --lib
cargo test --manifest-path crates/soundcore-protocol/Cargo.toml
```

On Linux, also ensure a release build succeeds if you touch build deps or platform code:

```bash
cargo build --release
```

### Platform rules

- **Windows-only APIs** must stay behind `#[cfg(windows)]` (or target-gated deps in `Cargo.toml`). Linux must keep compiling and running.
- **Linux display:** the app enables both `wayland` and `x11` `gpui_platform` features. X11 sessions (e.g. Linux Mint/Cinnamon) need `libxkbcommon-x11-dev`.
- **glibc:** release Linux binaries are built on Ubuntu 24.04 and must not require glibc newer than **2.39** (Mint 22 floor). The release workflow enforces this.
- Prefer deterministic lifecycle/state-machine fixes over retries or platform workarounds.

## Pull request workflow

1. Branch from `main`:

   ```bash
   git checkout main
   git pull
   git checkout -b fix/short-description
   ```

2. Make focused commits. One logical change per PR when practical.

3. **Sign off every commit (DCO) — CI enforces this:**

   ```bash
   git commit -s -m "fix(ui): describe the change"
   ```

   This adds:

   ```text
   Signed-off-by: Your Name <your.email@example.com>
   ```

   Use the same identity as your Git `user.name` / `user.email` (and ideally your GitHub noreply or verified email).

   Every commit in the PR must carry a valid `Signed-off-by: Name <email>` trailer. Commits without it fail the **Commit rules** CI job. To fix an existing commit:

   ```bash
   git rebase main
   # or amend a single tip commit:
   git commit --amend -s --no-edit
   ```

4. **No `Co-authored-by` trailers on PR commits.**

   CI rejects any commit message that contains a `Co-authored-by:` line. Do not add co-author trailers via `--trailer`, `-c`, GitHub’s “Add co-author” UI, or squash-merge suggestions. Authorship is a single `Signed-off-by` only.

5. Push and open a PR against `main`:

   ```bash
   git push -u origin fix/short-description
   ```

6. Wait for **all** CI checks to pass (Commit rules, Rustfmt, Test ubuntu, Test windows). Do not merge on red.

7. Maintainers squash-merge and delete the branch. Keep the PR description accurate — it becomes the squash commit message.

### Commit message style

Conventional Commits, as used in this repo:

```text
type(scope): short summary

Optional body: why the change is needed, what was verified.
```

Common types: `fix`, `feat`, `docs`, `ci`, `chore`, `refactor`, `test`, `build`.

Scopes seen in history: `ui`, `linux`, `protocol`, `config`, `app`, `platform`.

Examples:

```text
fix(ui): open Control on first paint when a device is already connected
feat(protocol): parse serial and firmware TLVs for D1204
ci: pin Linux runner to ubuntu-24.04 and add X11/sqlite build deps
```

## Coding conventions

- Match surrounding style; run `cargo fmt` before committing.
- No drive-by refactors in a bugfix PR.
- Do not add dependencies without a clear need.
- Do not commit secrets, API keys, or machine-specific paths.
- PR commits must not include `Co-authored-by` trailers (enforced in CI). Use `Signed-off-by` only.
- UI changes: keep the existing screen structure under `src/ui/screens/`.
- Protocol/wire changes: keep device byte order stable unless intentionally fixing a bug; add regression tests that pin the behavior.

## Documentation

- User-facing behavior changes: update the relevant page under `docs/`.
- New supported device: add a row to the README device table and docs as appropriate.
- Keep this file accurate when the build, CI, or contribution process changes.

## Questions

Open an issue if the setup steps fail on your machine or the contribution rules are unclear. Include OS, Rust version (`rustc -V`), and the exact command that failed.
