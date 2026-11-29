//! The region overlay's egui side (S-CAP-01): painting the [`Op`](crate::overlay::draw::Op) list, translating input, and the
//! per-display windows. The decisions are in `overlay::{state, draw, layout, hub}`; nothing here decides (convention §8).

pub mod input;
pub mod magnifier;
pub mod overlay;
pub mod paint;
pub mod toolbar;
