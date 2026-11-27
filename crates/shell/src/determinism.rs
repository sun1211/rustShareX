//! Determinism for E2E and visual tests (plan R5-06, I13): no animation and a fixed pixel ratio, so two runs of a
//! script paint the same frames.
//!
//! Original: none. Ported from: `$TS` e2e flags (`--disable-animations`, fixed device scale). The shell applies
//! [`apply`] on start-up when built with the `e2e` feature; tests call it directly.

use eframe::egui::Context;

/// The pixel ratio E2E runs use, whatever the display says.
pub const FIXED_PIXELS_PER_POINT: f32 = 1.0;

/// Turns animations off and fixes the pixel ratio.
pub fn apply(ctx: &Context) {
    // Every style (dark and light) loses its transition time, so a state change lands in one frame
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx.set_pixels_per_point(FIXED_PIXELS_PER_POINT);
}
