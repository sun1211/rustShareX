//! Filter batch 2 (R3-09).

mod canvas_c;
mod pixel_c;
mod pixel_d;
mod pixel_e;

use crate::effect::ImageEffect;
use std::sync::Arc;

/// The effects of this batch, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    // The four parts in the `$TS` catalog order
    let mut all = Vec::new();
    all.extend(pixel_c::effects());
    all.extend(pixel_d::effects());
    all.extend(pixel_e::effects());
    all.extend(canvas_c::effects());
    all
}
