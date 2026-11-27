//! Image resizer rules (original: `ImageResizerService` + view model): Fill (crop to cover), Fit (letterbox), Stretch.

use crate::batch::batch_output_path;
use crate::geometry::Rect;

/// Original: the resizer's output formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeFormat {
    /// PNG keeps the alpha.
    Png,
    /// JPEG is flattened on the background color first.
    Jpeg,
}

/// Original: `GetFillSourceRectangle`: the centered part of the source that has the target's aspect ratio.
pub fn fill_source_rect(source_width: f32, source_height: f32, width: f32, height: f32) -> Rect<f32> {
    let source_aspect = source_width / source_height;
    let destination_aspect = width / height;
    // The source is wider than the target: cut the sides
    if source_aspect > destination_aspect {
        let w = source_height * destination_aspect;
        return Rect {
            x: (source_width - w) / 2.0,
            y: 0.0,
            width: w,
            height: source_height,
        };
    }
    // Otherwise cut top and bottom
    let h = source_width / destination_aspect;
    Rect {
        x: 0.0,
        y: (source_height - h) / 2.0,
        width: source_width,
        height: h,
    }
}

/// Original: `GetFitDestinationRectangle`: the whole source scaled to fit, centered (integer sizes and offsets).
pub fn fit_destination_rect(source_width: i64, source_height: i64, width: i64, height: i64) -> Rect<i64> {
    // The smaller of the two ratios keeps the whole source inside the target
    let scale = (width as f64 / source_width as f64).min(height as f64 / source_height as f64);
    let w = ((source_width as f64 * scale).round() as i64).max(1);
    let h = ((source_height as f64 * scale).round() as i64).max(1);
    // Integer division truncates toward zero like the original
    Rect {
        x: (width - w) / 2,
        y: (height - h) / 2,
        width: w,
        height: h,
    }
}

/// Original: `CanResize`.
pub fn can_resize(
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

/// Original: the output path of one resized image.
pub fn resizer_output_path(
    output_folder: &str,
    output_file_name: &str,
    source_path: &str,
    format: ResizeFormat,
) -> String {
    // JPEG is "jpg", PNG "png"
    let extension = match format {
        ResizeFormat::Jpeg => "jpg",
        ResizeFormat::Png => "png",
    };
    batch_output_path(output_folder, output_file_name, source_path, extension)
}
