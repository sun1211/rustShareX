//! Image thumbnailer rules (original: `ImageThumbnailerViewModel` + `SkiaImageHelpers.CreateThumbnail`): every image is
//! scaled to cover width x height (cropping the overflow around the center) and saved as JPEG.

use crate::batch::batch_output_path;
use crate::geometry::Rect;

/// Original: `CanGenerate`.
pub fn can_generate_thumbnails(
    is_busy: bool,
    image_count: usize,
    width: i64,
    height: i64,
    output_folder_exists: bool,
    output_file_name: &str,
) -> bool {
    !is_busy
        && image_count > 0
        && width > 0
        && height > 0
        && output_folder_exists
        && !output_file_name.trim().is_empty()
}

/// Original: `CreateThumbnail`: the centered crop of the source with the target's aspect ratio (single precision like the
/// original). `None` for a target below 1 or an empty source (the original throws).
pub fn thumbnail_source_rect(
    source_width: u32,
    source_height: u32,
    width: u32,
    height: u32,
) -> Option<Rect<f32>> {
    // Sizes below 1 are programming errors in the original
    if width < 1 || height < 1 || source_width < 1 || source_height < 1 {
        return None;
    }
    let (sw, sh) = (source_width as f32, source_height as f32);
    // The larger ratio makes the scaled source cover the target
    let scale = (width as f32 / sw).max(height as f32 / sh);
    let crop_width = width as f32 / scale;
    let crop_height = height as f32 / scale;
    Some(Rect {
        x: (sw - crop_width) / 2.0,
        y: (sh - crop_height) / 2.0,
        width: crop_width,
        height: crop_height,
    })
}

/// Original: the output path of one thumbnail (always `.jpg`).
pub fn thumbnailer_output_path(output_folder: &str, output_file_name: &str, source_path: &str) -> String {
    batch_output_path(output_folder, output_file_name, source_path, "jpg")
}
