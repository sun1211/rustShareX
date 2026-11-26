//! Annotation models, geometry and renderers of the image editor.
//!
//! Original: `ShareX.ImageEditor/Core/Annotations/**` and `Views/Annotations/**`. Ported from:
//! `$TS packages/core/src/features/editor/annotations/**` and `.../editor/render/**`. The 19 annotation types are plain data
//! ([`Annotation`] with a [`Kind`]); behaviour (bounds, hit tests, curves, tails, cut-out, smart eraser) is in the sibling
//! modules; the renderers draw on `sx-raster` and never touch the OS.
#![forbid(unsafe_code)]

mod arrow;
mod assets;
mod behavior;
mod colors;
mod context;
mod curved;
mod cut_out;
mod defaults;
mod draw;
mod effects;
mod geometry;
mod paints;
mod pixels;
mod region;
mod shapes;
mod smart_eraser;
mod step_type;
mod tail;
mod text;
mod types;

pub use arrow::*;
pub use assets::*;
pub use behavior::*;
pub use colors::*;
pub use context::{
    FALLBACK_FONT_FAMILIES, FontFaceInfo, RenderCache, RenderContext, TypefaceResolver, pick_font_face,
};
pub use curved::*;
pub use cut_out::*;
pub use defaults::*;
pub use draw::*;
pub use effects::*;
pub use geometry::*;
pub use paints::*;
pub use region::*;
pub use shapes::*;
pub use smart_eraser::*;
pub use step_type::*;
pub use tail::*;
pub use text::*;
pub use types::*;
