//! What the windows need from the OS: file and folder pickers and "show in folder".
//!
//! Original: the Avalonia storage provider and `PathHelpers.OpenExplorer`. Ported from: `$TS` `videoTools.pick` /
//! `outputFor` / `reveal`.

use std::sync::Arc;
use sx_tools_data::video::VideoThumbnailOptions;

/// What a picker chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickKind {
    /// A video (or animation) file.
    Video,
    /// A folder.
    Folder,
    /// An animated GIF.
    Gif,
    /// An output file to write (the trimmers' save picker).
    SaveVideo,
    /// An output GIF to write.
    SaveGif,
}

/// The services of the video windows.
pub trait VideoHost: Send + Sync {
    /// Asks the user; `None` = cancelled.
    fn pick(&self, kind: PickKind) -> Option<String>;
    /// The suggested output folder and file name (without extension) for an input.
    fn output_for(&self, input: &str) -> (String, String);
    /// Shows a file in its folder.
    fn reveal(&self, path: &str);
    /// The thumbnailer options kept from the last session.
    fn thumbnail_options(&self) -> VideoThumbnailOptions {
        VideoThumbnailOptions::default()
    }
    /// Asks for image files to add to the GIF maker; empty = cancelled.
    fn pick_images(&self) -> Vec<String> {
        Vec::new()
    }
    /// The decoder of the player, when the build has one.
    fn frames(&self) -> Option<Arc<dyn FrameSource>> {
        None
    }
    /// Keeps the thumbnailer options and the last chosen video.
    fn save_thumbnail_options(&self, _options: &VideoThumbnailOptions, _last_video: &str) {}
}

/// One decoded video frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// RGBA bytes, `width * height * 4`.
    pub rgba: Vec<u8>,
}

/// Decodes video: the length and single frames (the player draws what this returns).
pub trait FrameSource: Send + Sync {
    /// The length of a video in seconds; `None` when it cannot be read.
    fn length(&self, path: &str) -> Option<f64>;
    /// The frame shown at a time; `None` when it cannot be decoded.
    fn frame(&self, path: &str, seconds: f64) -> Option<Frame>;
}

/// Joins a folder and a file name with the separator the folder itself uses.
pub fn join_path(folder: &str, name: &str) -> String {
    // A Windows folder keeps backslashes, everything else uses a slash
    let sep = if folder.contains('\\') && !folder.contains('/') {
        '\\'
    } else {
        '/'
    };
    // No doubled separator when the folder already ends with one
    if folder.ends_with(['/', '\\']) {
        format!("{folder}{name}")
    } else {
        format!("{folder}{sep}{name}")
    }
}
