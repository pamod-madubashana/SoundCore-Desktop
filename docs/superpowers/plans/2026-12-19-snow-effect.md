# Snow Effect Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A falling-snow overlay in the SoundCore popup, switchable in Settings and persisted in `config.toml`.

**Architecture:** A new `src/ui/snow.rs` draws flakes on a GPUI `canvas` driven by a repeating, fps-capped animation, inserted in `RootView::render` between the baked background image and the screen content. A `snow: bool` field on `Config` gates it and a toggle row in Settings flips it. Nothing existing is modified beyond those insertion points.

**Tech Stack:** Rust 2024, GPUI (Zed git dependency), the project's existing `Config`/TOML persistence.

**Spec:** The short design agreed in conversation: snow overlay + Settings toggle, default off, purely additive (glass background, sheen, rounded mask, springs and hit-testing stay untouched).

## Global Constraints

- **Purely additive:** do not modify `src/ui/theme.rs`, `src/ui/background.rs`, or `build.rs`. The glass background, gradient, sheen, rounded mask, and existing spring/nav animations must look and behave exactly as today.
- **No hit-testing:** the snow layer must never occlude or intercept mouse events (no `.occlude()`, no event handlers on it).
- No new dependencies.
- Default **off**; existing `config.toml` files without the field must keep parsing.
- Same code path for Windows and Linux (GPUI handles both).
- Match repo style: plain `pub fn` token helpers, module-level doc comments, inline `#[cfg(test)] mod tests`.

## File Structure

- `src/ui/snow.rs` (new) — flake field generation, normalized position math (pure, testable), and the `layer()` element that paints it.
- `src/ui/mod.rs` (modify) — `pub mod snow;` plus one gated `.when(...)` child in `RootView::render`.
- `src/config/mod.rs` (modify) — `snow: bool` on `Config` + default + tests.
- `src/ui/screens/settings.rs` (modify) — one toggle row under GENERAL.
- `docs/features.md` (modify) — one bullet.

## Review Focus

- Phase wrap seam: flakes must not visibly jump when the 12 s animation loops. (Pinned by a test in Task 2.)
- Clicks through snow: tray popup controls must stay clickable with snow on. (Manual check, Task 5.)
- Glass intact: no visual change when snow is off. (Manual check, Task 5.)
- Old-config compatibility: a `config.toml` without `snow` loads fine. (Test in Task 1.)
- CPU while open: animation capped at 30 fps; no config clone per frame. (Code review + manual check.)

---

### Task 0: Get the repository

**Files:** none (workspace setup)

- [x] **Step 1: Clone with submodules**

```bash
git clone --recurse-submodules https://github.com/pamod-madubashana/SoundCore-Desktop.git .
```

- [ ] **Step 2: Verify it builds**

Run: `cargo build`
Expected: compiles (needs the VS C++ toolchain on Windows).

- [ ] **Step 3: Verify the test suite is green before any change**

Run: `cargo test`
Expected: all tests pass.

---

### Task 1: `snow` flag on Config

**Files:**
- Modify: `src/config/mod.rs` (Config struct, `Default` impl, tests module)

**Interfaces:**
- Produces: `Config { snow: bool, ... }` consumed by Task 3 and Task 4.

- [ ] **Step 1: Write the failing test** (in the existing `tests` module)

```rust
#[test]
fn snow_defaults_to_false_and_roundtrips() {
    let cfg: Config = toml::from_str("[[devices]]\nmac_address = \"34:09:C9:B9:EC:30\"\nmodel = \"SoundcoreA3959\"\n").unwrap();
    assert!(!cfg.snow, "old configs without the field must load as off");
    assert!(!Config::default().snow);

    let mut cfg = Config::default();
    cfg.snow = true;
    let text = toml::to_string_pretty(&cfg).unwrap();
    assert!(text.contains("snow = true"));
    let back: Config = toml::from_str(&text).unwrap();
    assert!(back.snow);
}
```

- [ ] **Step 2: Run it, expect failure**

Run: `cargo test snow_defaults_to_false`
Expected: FAIL to compile (`no field snow`).

- [ ] **Step 3: Add the field**

In the `Config` struct, after `notify_connect`:

```rust
/// Falling snow overlay in the popup (Settings → Snow effect).
#[serde(default)]
pub snow: bool,
```

And `snow: false` in `Config::default()`.

- [ ] **Step 4: Run tests**

Run: `cargo test config`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/config/mod.rs && git commit -m "feat(config): add snow effect flag"
```

---

### Task 2: Snow module (pure math + painted layer)

**Files:**
- Create: `src/ui/snow.rs`
- Modify: `src/ui/mod.rs` (module list at the top: add `pub mod snow;`)

**Interfaces:**
- Produces: `snow::layer() -> impl IntoElement`, consumed by Task 4. Internally: `flake_pos(flake: &Flake, phase: f32) -> (f32, f32)` (normalized x, y in `0..1`).

- [ ] **Step 1: Write the failing tests** (in `snow.rs`)

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flakes_are_deterministic() {
        assert_eq!(flakes().len(), FLAKE_COUNT);
        let a = flake_pos(&flakes()[3], 0.42);
        let b = flake_pos(&flakes()[3], 0.42);
        assert_eq!(a, b);
    }

    #[test]
    fn loop_is_seamless() {
        // Position at phase 1.0 must equal phase 0.0 or the wrap is visible.
        for f in flakes() {
            let (x0, y0) = flake_pos(f, 0.0);
            let (x1, y1) = flake_pos(f, 1.0);
            assert!((x0 - x1).abs() < 1e-4, "x jumps at wrap");
            assert!((y0 - y1).abs() < 1e-4, "y jumps at wrap");
        }
    }

    #[test]
    fn positions_stay_normalized() {
        for f in flakes() {
            for step in 0..100 {
                let (x, y) = flake_pos(f, step as f32 / 100.0);
                assert!((0.0..1.0).contains(&x));
                assert!((0.0..1.0).contains(&y));
            }
        }
    }
}
```

- [ ] **Step 2: Run them, expect failure**

Run: `cargo test snow::`
Expected: FAIL to compile (`flakes`, `flake_pos` missing).

- [ ] **Step 3: Implement the math**

In `snow.rs`:

```rust
pub const FLAKE_COUNT: usize = 36;
const LOOP: Duration = Duration::from_secs(12);

pub struct Flake {
    x0: f32,        // starting x, 0..1
    y0: f32,        // starting y offset, 0..1
    speed: u8,      // whole screen-heights fallen per loop (>= 1 keeps the wrap seamless)
    sway_amp: f32,  // horizontal sway in normalized units
    sway_freq: u8,  // whole sway cycles per loop
    sway_phase: f32,
    size: f32,      // diameter in px
    opacity: f32,
}

fn hash01(i: u32, salt: u32) -> f32 {
    let h = i.wrapping_mul(0x9E3779B1).wrapping_add(salt.wrapping_mul(0x85EBCA77));
    let h = (h ^ (h >> 16)).wrapping_mul(0x7FEB352D);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

pub fn flakes() -> &'static [Flake] { /* OnceLock; build FLAKE_COUNT flakes from hash01:
    x0 = hash01(i,1), y0 = hash01(i,2), speed = 1 + (hash01(i,3)*2.0) as u8 (1..=2),
    sway_amp = 0.005 + hash01(i,4)*0.01, sway_freq = 1 + (hash01(i,5)*2.0) as u8,
    sway_phase = hash01(i,6) * TAU, size = 1.0 + hash01(i,7)*2.0, opacity = 0.25 + hash01(i,8)*0.45 */ }

pub fn flake_pos(f: &Flake, phase: f32) -> (f32, f32) {
    let phase = phase.rem_euclid(1.0);
    let y = (f.y0 + f.speed as f32 * phase).fract();
    let x = (f.x0 + (phase * f.sway_freq as f32 * TAU + f.sway_phase).sin() * f.sway_amp)
        .rem_euclid(1.0);
    (x, y)
}
```

The seamless-loop property comes from `speed` and `sway_freq` being whole numbers per loop: at phase 1.0 every term has advanced by an integer number of periods, so the value equals phase 0.0.

- [ ] **Step 4: Run tests**

Run: `cargo test snow::`
Expected: PASS.

- [ ] **Step 5: Add the painted layer**

In the same file:

```rust
/// Animated snowfall, drawn between the baked background and the UI content.
/// Purely decorative: it never occludes and never receives events.
pub fn layer() -> impl IntoElement {
    let animation = Animation::new(LOOP).repeat_synced().with_max_fps(30.0);
    div()
        .absolute()
        .inset_0()
        .with_animation("snowfall-layer", animation, |this, phase| {
            let phase = phase.clamp(0.0, 1.0);
            this.child(canvas(
                move |bounds, _window, _cx| flake_quads(bounds, phase),
                |_bounds, quads, window, _cx| {
                    for quad in quads {
                        window.paint_quad(quad);
                    }
                },
            ))
        })
}

fn flake_quads(bounds: Bounds<Pixels>, phase: f32) -> Vec<PaintQuad> {
    // For each flake: (x, y) = flake_pos; center = bounds.origin + (x * width, y * height);
    // square of `size` px centered there; PaintQuad {
    //   bounds: Bounds::new(point(cx - s/2., cy - s/2.), size(s, s)),
    //   background: hsla(0., 0., 1., f.opacity),
    //   border_widths: Edges::all(px(0.)),
    //   border_color: transparent_black(),
    //   corner_radii: Corners::all(px(s / 2.)), // circle
    // }
}
```

Imports: `gpui::{Animation, AnimationExt as _, Bounds, Corners, Edges, Hsla, IntoElement, PaintQuad, ParentElement, Pixels, Styled, Window, canvas, div, hsla, point, prelude::*, px, size, transparent_black}`, `std::time::Duration`, `std::sync::OnceLock`.

- [ ] **Step 6: Compile and commit**

Run: `cargo build`
Expected: compiles.

```bash
git add src/ui/snow.rs src/ui/mod.rs && git commit -m "feat(ui): animated snow layer"
```

---

### Task 3: Settings toggle

**Files:**
- Modify: `src/ui/screens/settings.rs` (the `general` vec in `render`)

**Interfaces:**
- Consumes: `Config { snow: bool }` from Task 1; `toggle_row(&view, label, on, set)` already exists in this file.

- [ ] **Step 1: Add the row**

In `render`, inside `let general = vec![ ... ]`, after the connection-notifications row:

```rust
toggle_row(&view, "Snow effect", cfg.snow, |c, v| c.snow = v),
```

- [ ] **Step 2: Compile and test**

Run: `cargo build && cargo test`
Expected: compiles; tests pass (the toggle reuses the already-tested config save path).

- [ ] **Step 3: Commit**

```bash
git add src/ui/screens/settings.rs && git commit -m "feat(settings): snow effect toggle"
```

---

### Task 4: Wire the layer into the root view

**Files:**
- Modify: `src/ui/mod.rs` (`RootView::render`, the chain after the background-image child and before the content-layers child)

**Interfaces:**
- Consumes: `snow::layer()` (Task 2), `Config::snow` (Task 1).

- [ ] **Step 1: Insert the gated child**

Between the background-image `.child(...)` and the `.child(div().size_full()...children(layers))`:

```rust
// Snow paints above the glass but below every screen, so text and
// controls stay crisp and clickable. Cheap flag read: no config clone
// per animation frame.
.when(crate::state().config.lock().unwrap().snow, |el| {
    el.child(snow::layer())
})
```

- [ ] **Step 2: Confirm nothing else changed**

Run: `git diff src/ui/mod.rs`
Expected: only `pub mod snow;` and the `.when(...)` block.

- [ ] **Step 3: Build, test, commit**

Run: `cargo build && cargo test`

```bash
git add src/ui/mod.rs && git commit -m "feat(ui): render snow layer behind content"
```

---

### Task 4b: Docs

**Files:**
- Modify: `docs/features.md` (one bullet)

- [ ] **Step 1:** Add: `- Optional falling-snow effect (Settings → Snow effect).`
- [ ] **Step 2:** Commit: `git commit -am "docs: mention snow effect"`

---

### Task 5: Verification

- [ ] **Step 1: Format and lint**

Run: `cargo fmt --check && cargo clippy --all-targets -- -D warnings`
Expected: clean.

- [ ] **Step 2: Full tests**

Run: `cargo test`
Expected: all pass.

- [ ] **Step 3: Visual check**

Run: `cargo run` (or `$env:SOUNDCORE_AUTOSHOW=1; cargo run` to open the window immediately), then:
- Snow off by default → popup looks identical to before (glass, gradient, sheen, animations intact).
- Settings → enable "Snow effect" → flakes fall smoothly, no jump at the 12 s loop, controls still clickable underneath.
- Disable it → snow disappears immediately.
- Confirm `config.toml` gained `snow = true/false`.
