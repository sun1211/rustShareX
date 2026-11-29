//! The recorder windows (S-REC-01): the bar next to the region and the border around it. Pure view data lives in
//! `model`, drawing in `render` (every branch one `render_*` call, convention §8).

pub mod ffmpeg_options;
pub mod ffmpeg_prompt;
pub mod model;
pub mod render;
pub mod setup;
pub mod window;
