//! Animated snowfall over the baked window background.
//!
//! Flakes are a fixed deterministic field (no RNG, no state): each flake's
//! position is a pure function of the animation phase, and every flake falls
//! a whole number of screen-heights and sways a whole number of cycles per
//! loop, so phase 1.0 lands exactly where phase 0.0 did - no visible jump at
//! the wrap.
//!
//! Purely decorative: the layer never occludes and never receives events, so
//! the glass background, the screens' hit-testing, and the existing
//! spring/nav animations are untouched. GPUI's animation element also
//! respects reduced-motion: with it on, the snow renders a single static
//! frame instead of animating.

use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, Bounds, Corners, Edges, IntoElement, PaintQuad, ParentElement,
    Pixels, Styled, canvas, div, hsla, point, px, size,
};

/// Flakes in the field. Small enough to stay cheap on the popup's GPU paint,
/// dense enough to read as snowfall.
pub const FLAKE_COUNT: usize = 36;

/// Loop length. Flakes complete a whole number of falls and sways per loop,
/// so any duration is seamless; 12 s keeps the slowest flake slow.
const LOOP: Duration = Duration::from_secs(12);

/// One snowflake. Every animation-relevant value is quantized so the loop
/// closes: `speed` whole screen-heights and `sway_freq` whole cycles per loop.
pub struct Flake {
    /// Starting x, normalized 0..1.
    x0: f32,
    /// Starting y offset, normalized 0..1.
    y0: f32,
    /// Whole screen-heights fallen per loop.
    speed: u8,
    /// Horizontal sway amplitude, normalized.
    sway_amp: f32,
    /// Whole sway cycles per loop.
    sway_freq: u8,
    /// Sway phase offset, radians.
    sway_phase: f32,
    /// Diameter in CSS px (scaled by `ui::scale` when painted).
    size: f32,
    /// Paint opacity 0..1.
    opacity: f32,
}

/// Deterministic 0..1 value from an index and salt - a cheap integer hash,
/// so the flake field is identical on every frame and every run.
fn hash01(i: u32, salt: u32) -> f32 {
    let h = i
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(salt.wrapping_mul(0x85EB_CA77));
    let h = (h ^ (h >> 16)).wrapping_mul(0x7FEB_352D);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// The fixed flake field, built once.
pub fn flakes() -> &'static [Flake] {
    static CACHE: OnceLock<Vec<Flake>> = OnceLock::new();
    CACHE.get_or_init(|| {
        (0..FLAKE_COUNT as u32)
            .map(|i| Flake {
                x0: hash01(i, 1),
                y0: hash01(i, 2),
                speed: 1 + (hash01(i, 3) * 2.0) as u8,
                sway_amp: 0.005 + hash01(i, 4) * 0.01,
                sway_freq: 1 + (hash01(i, 5) * 2.0) as u8,
                sway_phase: hash01(i, 6) * TAU,
                size: 1.0 + hash01(i, 7) * 2.0,
                opacity: 0.25 + hash01(i, 8) * 0.45,
            })
            .collect()
    })
}

/// Normalized position of a flake at an animation phase (0..1, wrapping).
pub fn flake_pos(f: &Flake, phase: f32) -> (f32, f32) {
    let y = (f.y0 + f.speed as f32 * phase).rem_euclid(1.0);
    let x = (f.x0 + (phase * f.sway_freq as f32 * TAU + f.sway_phase).sin() * f.sway_amp)
        .rem_euclid(1.0);
    (x, y)
}

/// Calendar month (1..=12) for a Unix timestamp in seconds, in UTC.
fn month_of(unix_secs: i64) -> u32 {
    let days = unix_secs.div_euclid(86_400);
    // Howard Hinnant's civil_from_days: days since 1970-01-01 -> y/m/d.
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    (if mp < 10 { mp + 3 } else { mp - 9 }) as u32
}

/// True during December (UTC) - the festive season the snow belongs to.
///
/// UTC rather than local time keeps this dependency-free and identical on
/// every platform; the boundary skew is at most hours, which is immaterial
/// for a cosmetic effect.
pub fn december_active(now: std::time::SystemTime) -> bool {
    let secs = now
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    month_of(secs) == 12
}

/// Animated snowfall, drawn between the baked background and the UI content.
/// Purely decorative: it never occludes and never receives events.
///
/// Runs on the compositor's frame clock (`repeat_synced`, no `with_max_fps`):
/// the fps-cap timer path spawns tasks that race window event handling in the
/// pinned GPUI build (`RefCell already borrowed` errors) and renders stepped,
/// choppy motion next to the spring animations. Frame-driven is smooth; the
/// cost only exists while the popup window is open.
pub fn layer() -> impl IntoElement {
    div().absolute().inset_0().with_animation(
        "snowfall-layer",
        Animation::new(LOOP).repeat_synced(),
        |this, phase| {
            let phase = phase.clamp(0.0, 1.0);
            this.child(
                canvas(
                    move |bounds, _window, _cx| flake_quads(bounds, phase),
                    |_bounds, quads, window, _cx| {
                        for quad in quads {
                            window.paint_quad(quad);
                        }
                    },
                )
                .size_full(),
            )
        },
    )
}

/// Whether a point lies inside a rounded rectangle - the glass shape the
/// background PNG's alpha defines. The window host itself is a full
/// transparent rect, so anything painted in a corner cutout would float
/// outside the popup.
fn inside_glass(x: f32, y: f32, w: f32, h: f32, r: f32) -> bool {
    let r = r.min(w * 0.5).min(h * 0.5);
    // Distance from the point to the inner rect; <= r means inside the shape.
    let cx = x.clamp(r, w - r);
    let cy = y.clamp(r, h - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// One round quad per flake, positioned in the layer's pixel bounds.
fn flake_quads(bounds: Bounds<Pixels>, phase: f32) -> Vec<PaintQuad> {
    let origin = bounds.origin;
    let w = bounds.size.width.as_f32();
    let h = bounds.size.height.as_f32();
    let corner = crate::platform::shell::CORNER_RADIUS;
    flakes()
        .iter()
        .filter_map(|f| {
            let (x, y) = flake_pos(f, phase);
            let cx = x * w;
            let cy = y * h;
            // Skip flakes in the transparent corner cutouts.
            if !inside_glass(cx, cy, w, h, corner) {
                return None;
            }
            // Diameter follows the popup's 0.9 zoom like every other UI length.
            let d = crate::ui::scale::px(f.size);
            let radius = d / 2.0;
            let center = point(origin.x + px(cx), origin.y + px(cy));
            Some(PaintQuad {
                bounds: Bounds::new(center - point(radius, radius), size(d, d)),
                corner_radii: Corners::all(radius),
                background: hsla(0.0, 0.0, 1.0, f.opacity).into(),
                border_widths: Edges::all(px(0.0)),
                border_color: gpui::transparent_black(),
                border_style: Default::default(),
            })
        })
        .collect()
}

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

    #[test]
    fn december_active_only_in_december_utc() {
        // Literal timestamps cross-checked against .NET's date library.
        let at = |secs: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        assert!(!december_active(at(1_767_225_600)), "Jan 1 is not December");
        assert!(
            !december_active(at(1_796_083_199)),
            "Nov 30 23:59:59 is not December"
        );
        assert!(
            december_active(at(1_796_083_200)),
            "Dec 1 00:00 starts the season"
        );
        assert!(
            december_active(at(1_798_761_599)),
            "Dec 31 23:59 is still the season"
        );
        assert!(!december_active(at(1_798_761_600)), "Jan 1 ends it");
    }

    #[test]
    fn month_of_handles_leap_day() {
        // 2028-02-29T12:00:00Z
        assert_eq!(month_of(1_835_438_400), 2);
    }

    #[test]
    fn flake_centers_stay_inside_the_rounded_glass() {
        // The transparent host window is shaped only by the baked PNG's
        // rounded-rect alpha, so a flake painted in a corner cutout shows as
        // a speck floating outside the popup.
        let (w, h, r) = (400.0, 560.0, 28.0);
        // Corner cutouts are outside.
        assert!(!inside_glass(2.0, 2.0, w, h, r));
        assert!(!inside_glass(w - 2.0, 2.0, w, h, r));
        assert!(!inside_glass(2.0, h - 2.0, w, h, r));
        assert!(!inside_glass(w - 2.0, h - 2.0, w, h, r));
        // The corner circle's center, edge midpoints and the middle are inside.
        assert!(inside_glass(r, r, w, h, r));
        assert!(inside_glass(0.0, h * 0.5, w, h, r));
        assert!(inside_glass(w * 0.5, h * 0.5, w, h, r));
        assert!(inside_glass(w * 0.5, 1.0, w, h, r));
    }
}
