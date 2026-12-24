//! Background panel ("beautify"), watermark and thumbnails of captures, drawn through `sx-raster`.
//!
//! Original: `ShareX.ImageEditor` Background panel (`MainViewModel.BackgroundState` / `CanvasState`), `ShareX.Tools`
//! `ImageWatermarkService`, `TaskHelpers.CreateThumbnail`. Ported from: `$TS packages/core/src/features/{beautifier,watermark,
//! thumbnails}/` (card R3-14).
//!
//! Reading and writing files, encoding the thumbnail as JPEG (quality [`THUMBNAIL_JPEG_QUALITY`]) and the typeface are the
//! caller's job; every function here takes and returns straight-RGBA [`sx_raster::RgbaImage`] pixels.
#![forbid(unsafe_code)]

mod options;
mod presets;
mod render;
mod smart_padding;
mod thumbnail;
mod tile;
mod watermark;

pub use options::{
    BackgroundType, BeautifyOptions, CANVAS_SHADOW_OFFSET_Y, EditorBackgroundFields, OUTPUT_RATIOS,
    Thickness, WallpaperLayout, beautify_options_from_editor, calculate_output_padding, canvas_shadow_color,
    parse_aspect_ratio, parse_background_color, parse_background_type,
};
pub use presets::{GRADIENT_PRESETS, GradientPreset};
pub use render::{BackgroundSources, BeautifyLayout, beautify_image, draw_background, plan_beautify};
pub use smart_padding::{Insets, detect_smart_padding_insets};
pub use thumbnail::{
    THUMBNAIL_JPEG_QUALITY, ThumbnailSettings, create_thumbnail, should_create_thumbnail,
    thumbnail_file_name, thumbnail_size,
};
pub use tile::{TILE_BOX, TileBox, fit_within, scale_to_fit};
pub use watermark::{
    MAX_PREVIEW_DIMENSION, WatermarkOptions, WatermarkPosition, WatermarkResources, WatermarkType,
    apply_watermark, scale_watermark_options_for_preview, watermark_location, watermark_preview_size,
};
