//! Video tools: the converter and thumbnailer (R8-07, `video_tools`) and the other tools of phase R8 in their own
//! modules.

pub mod converter;
pub mod gif;
pub mod handles;
pub mod player;
pub mod run;
pub mod thumbnailer;
pub mod trimmer;
pub mod video_tools;

#[cfg(feature = "ui")]
pub mod ui;

/// The strings of the video tool windows.
pub const VIDEO_TOOLS_EN: &str = include_str!("../i18n/en.ftl");
