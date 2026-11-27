//! The list of legacy effects 35..51 (Filters/Reflection..WaveEdge and Manipulations/*).

use crate::ImageEffect;
use std::sync::Arc;

/// Legacy effects 35..51 in the order of the sorted original file list.
pub(crate) fn part3() -> Vec<Arc<dyn ImageEffect>> {
    // Reflection, Shadow, Sharpen, Smooth, then Slice, TornEdge and WaveEdge, then the ten manipulations
    let mut all = super::part3_filters::effects();
    all.extend(super::part3_edges::effects());
    all.extend(super::part3_manip_a::effects());
    all.extend(super::part3_manip_b::effects());
    all
}
