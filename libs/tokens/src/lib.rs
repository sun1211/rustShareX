//! The `$`/`%` token formatters of the original: upload-info text (`UploadInfoParser`), action argv
//! (`CodeMenuEntryActions`) and colour/pixel text (`CodeMenuEntryPixelInfo`).
//!
//! Everything is pure text in, text out: no file or process access, and external program arguments are built as an
//! argv vector, never as a shell line.

mod action_args;
mod color_names;
mod pixel_info;
mod upload_info;

pub use action_args::{
    ActionArgsInput, action_output_path, build_action_argv, matches_action_extension, tokenize_args,
};
pub use color_names::{KNOWN_COLORS, get_color_name, get_proper_name};
pub use pixel_info::{PixelColor, PixelPosition, format_pixel_info};
pub use upload_info::{
    FORUM_IMAGE, FORUM_LINK, FORUM_LINKED_IMAGE, HTML_IMAGE, HTML_LINK, HTML_LINKED_IMAGE, MARKDOWN_IMAGE,
    MARKDOWN_LINK, MARKDOWN_LINKED_IMAGE, UploadInfoInput, UploadResult, WIKI_IMAGE, WIKI_LINKED_IMAGE,
    format_upload_info,
};
