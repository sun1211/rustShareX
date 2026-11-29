//! The scrolling capture window (S-CAP-03): pure view data in `model`, drawing in `render` (every branch one
//! `render_*` call, convention §8), the shell content in `window`.

pub mod model;
pub mod render;
pub mod window;
