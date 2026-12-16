//! The egui content of the image effects window (S-FX-01..03), behind the `ui` feature (plan R6-05, convention §8).
//!
//! Original: `ImageEffectsForm`, `ImageEffectPackager`. Ported from: `$TS packages/ui-dom/src/image-effects/*.tsx`.
//! Order of the pieces: `model` (what the screen shows), `render` (drawing, one `render_*` call per branch), `window`
//! (the shell's window content, the preview texture and the debounce).

pub mod model;
pub mod render;
pub mod window;

pub use model::{EffectsView, build_view};
pub use render::{Draw, get_window_title, show_effects};
pub use window::EffectsWindow;
