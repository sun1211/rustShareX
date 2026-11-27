//! Filter batch 3 (R3-10).

mod canvas_d;
mod pixel_f;
mod pixel_g;
mod pixel_h;
mod pixel_i;

use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this batch.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    // Each part adds its effects in order
    let mut all = Vec::new();
    all.extend(pixel_f::effects());
    all.extend(pixel_g::effects());
    all.extend(pixel_h::effects());
    all.extend(pixel_i::effects());
    all.extend(canvas_d::effects());
    all
}
