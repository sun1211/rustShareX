//! Filter batch 1 (R3-08).

mod canvas_a;
mod canvas_b;
mod pixel_a;
mod pixel_b;

use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this batch.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let mut all = Vec::new();
    // The parts in the `$TS` batch order
    all.extend(pixel_a::effects());
    all.extend(canvas_a::effects());
    all.extend(pixel_b::effects());
    all.extend(canvas_b::effects());
    all
}
