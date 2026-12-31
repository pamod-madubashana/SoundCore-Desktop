//! Baked window content: HyperGlass-style frosted navy wash with soft
//! cyan/blue glows, vertical glass sheen and subtle grain, masked to a
//! rounded rect (transparent outside). The OS HWND stays a full transparent
//! host; the GPU paint is the custom rounded window without a DWM glass
//! backdrop, so the rounded corners remain intact.
//!
//! The PNG is rendered at build time (`bake_background` in build.rs) and
//! embedded via OUT_DIR, so the first paint only decodes static bytes.

use std::sync::OnceLock;

/// PNG baked by build.rs (400x560 logical @ scale 1.8, rounded-rect masked).
static BACKGROUND_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/background.png"));

/// Cached GPUI image for the root window paint (frosted navy glass).
pub fn image() -> &'static std::sync::Arc<gpui::Image> {
    static CACHE: OnceLock<std::sync::Arc<gpui::Image>> = OnceLock::new();
    CACHE.get_or_init(|| {
        std::sync::Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::PNG,
            BACKGROUND_PNG.to_vec(),
        ))
    })
}
