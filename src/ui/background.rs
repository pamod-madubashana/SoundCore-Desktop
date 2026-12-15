//! Baked window content: opaque diagonal gradient + two radial glows and
//! vertical white sheen, masked to a rounded rect (transparent outside).
//! The OS HWND stays a full transparent host; the GPU paint is the custom
//! rounded window (matches *_window.svg without a drawn edge outline).
//!
//! The PNG is rendered at build time (`bake_background` in build.rs) and
//! embedded via OUT_DIR, so the first paint only decodes static bytes —
//! previously the 800x1120 gradient/glow/mask loops plus PNG encoding ran
//! synchronously on the UI thread during the first frame.

use std::sync::OnceLock;

/// PNG baked by build.rs (400x560 logical @ scale 2, rounded-rect masked).
static BACKGROUND_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/background.png"));

/// Cached GPUI image for the root window paint (gradient + glows).
pub fn image() -> &'static std::sync::Arc<gpui::Image> {
    static CACHE: OnceLock<std::sync::Arc<gpui::Image>> = OnceLock::new();
    CACHE.get_or_init(|| {
        std::sync::Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Png,
            BACKGROUND_PNG.to_vec(),
        ))
    })
}
