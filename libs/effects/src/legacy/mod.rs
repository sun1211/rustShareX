//! The 51 legacy `ImageEffectsLib` effects (R3-13), registered as `legacy.<Type>` with the original's property names.
//!
//! Original: `ShareX.ImageEffectsLib/{Adjustments,Drawings,Filters,Manipulations}`. Ported from: `$TS image-effects/legacy`.
//! Each part file lists the effects of one third of the sorted (directory, file) list.

mod part1_adjustments;
mod part1_background;
mod part1_catalog;
mod part1_define;
mod part1_matrices;
mod part2_catalog;
mod part2_composite;
mod part2_drawings;
mod part2_filters;
mod part2_support;
mod part2_text;
mod part3_catalog;
mod part3_edges;
mod part3_filters;
mod part3_manip_a;
mod part3_manip_b;
mod part3_support;

pub(crate) use part3_catalog::part3;

pub(crate) use part2_catalog::part2;
pub use part2_catalog::part2_with_host;

pub(crate) use part1_catalog::part1;
