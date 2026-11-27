//! Filter batch 5 (R3-12).
//!
//! Ported from: `$TS .../image-effects/filters/{pixel-filters-l, pixel-filters-m, pixel-filters-n, canvas-filters-f}.ts`.

mod canvas_f;
mod pixel_l;
mod pixel_m;
mod pixel_n;

use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this batch.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    // Each part adds its effects in order
    let mut all = Vec::new();
    all.extend(pixel_l::effects());
    all.extend(pixel_m::effects());
    all.extend(pixel_n::effects());
    all.extend(canvas_f::effects());
    all
}
