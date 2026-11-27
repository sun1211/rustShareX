//! Manipulations (R3-06): 32 geometry and distortion effects, in two halves by id: part 1 (auto_crop_image .. pinch_bulge) and
//! part 2 (polar_warp .. wave_distortion). Original: `ImageEffects/Manipulations`. Ported from: `$TS image-effects/manipulations`.

mod part1_geometry;
mod part1_lens;
mod part1_pixels;
mod part1_warp;
mod part2_layout;
mod part2_transform;
mod part2_warp;

use crate::ImageEffect;
use std::sync::Arc;

pub(crate) use part2_warp::part2;

/// The first 16 manipulations (alphabetical by id), in id order.
pub(crate) fn part1() -> Vec<Arc<dyn ImageEffect>> {
    // The two halves of the list are joined and ordered by id
    let mut all = part1_geometry::effects();
    // Then the radial distortions and the warps
    all.extend(part1_lens::effects());
    all.extend(part1_warp::effects());
    // Alphabetical by id, the order of the split
    all.sort_by(|a, b| a.id().cmp(b.id()));
    all
}
