//! The list of legacy effects 18..34: Drawings/{DrawBorder..DrawTextEx} and Filters/{Blur..RGBSplit}.

use super::{part2_composite, part2_drawings, part2_filters, part2_text};
use crate::ImageEffect;
use crate::drawings::{DrawingHost, NoHost};
use std::sync::Arc;

/// Legacy effects 18..34 in the order of the sorted original file list; the text effects get fonts from `host`.
pub fn part2_with_host(host: Arc<dyn DrawingHost>) -> Vec<Arc<dyn ImageEffect>> {
    let mut all = part2_drawings::effects(&host);
    all.extend(part2_text::effects(&host));
    all.extend(part2_filters::effects());
    // Glow sorts between GaussianBlur and MatrixConvolution, Outline after MeanRemoval
    let (glow, outline) = {
        let mut pair = part2_composite::effects();
        let outline = pair.pop();
        (pair.pop(), outline)
    };
    all.extend(glow);
    let mut tail = part2_filters::tail_effects().into_iter();
    // MatrixConvolution, MeanRemoval, then Outline, then Pixelate and RGBSplit
    all.extend(tail.by_ref().take(2));
    all.extend(outline);
    all.extend(tail);
    all
}

/// Legacy effects 18..34 for the built-in catalog: the text effects have no host and leave the picture alone.
pub(crate) fn part2() -> Vec<Arc<dyn ImageEffect>> {
    part2_with_host(Arc::new(NoHost))
}
