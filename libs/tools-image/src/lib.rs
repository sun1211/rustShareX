//! Image tools: the pure logic of the combiner, splitter, resizer, converter, thumbnailer and comparer windows.
//!
//! Original: `ImageCombinerViewModel`, `ImageSplitterViewModel`, `ImageResizerViewModel`, `ImageConverterViewModel`,
//! `ImageThumbnailerViewModel`, `ImageComparisonService`. Ported from `$TS packages/core/src/features/tools/image/**` and
//! `image-comparer/compare.ts`. No file system access: the host passes `exists` and does the reading and writing.
#![forbid(unsafe_code)]

mod background_removal;
mod batch;
mod combiner;
mod comparer;
mod converter;
mod draw;
mod encode;
mod error;
mod geometry;
mod icon;
mod render;
mod resizer;
mod run;
mod splitter;
mod thumbnailer;

pub use background_removal::{
    BackgroundRemovalDevice, BackgroundRemovalModel, InputShape, LoadedSession, MODEL_MEAN,
    MODEL_STANDARD_DEVIATION, MlDevice, MlError, MlRuntime, MlSession, OutputShape, RemovalInput, Tensor,
    apply_alpha_mask, create_input_tensor, create_mask, format_file_size, load_session, model_display_name,
    remove_background, resize_for_model, resolve_input_shape, resolve_output_shape,
};
pub use draw::{draw_image_rect, render_surface, with_raster_image};
pub use encode::encode_converted;
pub use error::ToolError;
pub use icon::convert_to_icon;
pub use render::{
    ResizeMode, combine_images, create_tool_thumbnail, encode_resizer_output, encode_tool_thumbnail,
    render_split_tiles, resize_for_tool,
};
pub use run::{ImageToolOutput, ImageToolRequest, ToolFile, run_image_tool};

pub use batch::{
    MAX_PREVIEW_DIMENSION, add_existing_files, batch_output_path, combine_path, directory_of,
    file_name_without_extension, move_item, remove_selected, tool_preview_size, with_extension,
};
pub use combiner::{
    CombinePlan, CombinerAlignment, CombinerOptions, CombinerOrientation, can_combine, plan_combine,
};
pub use comparer::{
    DEFAULT_DIFF_PREVIEW_DIMENSION, ImageComparison, compare_images, comparer_preview_size, is_identical,
};
pub use converter::{
    ConverterFormat, ConverterOptions, can_convert, converter_extension, converter_output_path,
    has_background_color, has_quality,
};
pub use geometry::{Rect, Size};
pub use resizer::{ResizeFormat, can_resize, fill_source_rect, fit_destination_rect, resizer_output_path};
pub use splitter::{
    can_split, default_split_output_folder, grid_size, split_image, split_output_paths, tile_size,
};
pub use thumbnailer::{can_generate_thumbnails, thumbnail_source_rect, thumbnailer_output_path};
