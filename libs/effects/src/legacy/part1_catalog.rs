//! The list of legacy effects 1..17 (Adjustments/* and Drawings/DrawBackground, DrawBackgroundImage).

use crate::ImageEffect;
use std::sync::Arc;

/// Legacy effects 1..17 in the order of the sorted original file list.
pub(crate) fn part1() -> Vec<Arc<dyn ImageEffect>> {
    let mut all = super::part1_adjustments::effects();
    all.extend(super::part1_background::effects());
    all
}
