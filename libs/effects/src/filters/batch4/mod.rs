//! Filter batch 4 (R3-11).

mod canvas_e;
mod pixel_j;
mod pixel_k;

use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this batch.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    // Each part adds its effects in order
    let mut all = Vec::new();
    all.extend(pixel_j::effects());
    all.extend(pixel_k::effects());
    all.extend(canvas_e::effects());
    all
}
