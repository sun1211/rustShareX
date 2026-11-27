//! Image splitter (original: `SkiaImageHelpers.SplitImage` + view model): a grid of equal tiles, extra pixels at the right
//! and bottom edge are dropped, tiles are saved as `<name><n>.png`.

use crate::batch::{combine_path, file_name_without_extension};
use crate::geometry::Size;
use sx_raster::RgbaImage;

/// Original: `CanProcess`: not busy, a source and a folder that exist, and more than one tile.
pub fn can_split(is_busy: bool, image_exists: bool, folder_exists: bool, rows: i64, columns: i64) -> bool {
    !is_busy && image_exists && folder_exists && (rows > 1 || columns > 1)
}

/// Original: the grid size numbers (rows, columns), counts truncated to int.
pub fn grid_size(rows: f64, columns: f64) -> (i64, i64) {
    (rows.trunc() as i64, columns.trunc() as i64)
}

/// The tile size of a grid (integer division: the remainder pixels are not part of any tile); counts below 1 act as 1.
pub fn tile_size(image_width: u32, image_height: u32, rows: i64, columns: i64) -> Size {
    // The original would divide by zero below one tile
    let rows = u32::try_from(rows.max(1)).unwrap_or(u32::MAX);
    let columns = u32::try_from(columns.max(1)).unwrap_or(u32::MAX);
    Size {
        width: image_width / columns,
        height: image_height / rows,
    }
}

/// Original: `SplitImage`: row by row, left to right. Tiles are exact crops (the tile size is integral). A grid finer than
/// the picture gives no tiles.
pub fn split_image(image: &RgbaImage, rows: i64, columns: i64) -> Vec<RgbaImage> {
    let rows = rows.max(1);
    let columns = columns.max(1);
    let size = tile_size(image.width(), image.height(), rows, columns);
    // A zero-sized tile cannot exist
    if size.width == 0 || size.height == 0 {
        return Vec::new();
    }
    let stride = image.width() as usize * 4;
    let tile_row_bytes = size.width as usize * 4;
    let mut tiles = Vec::new();
    // Tiles are numbered row by row
    for tile_row in 0..rows as usize {
        for tile_column in 0..columns as usize {
            let mut data = Vec::with_capacity(tile_row_bytes * size.height as usize);
            // Copy the rows of this tile out of the source
            for y in 0..size.height as usize {
                let start = (tile_row * size.height as usize + y) * stride + tile_column * tile_row_bytes;
                // Copy the row when it lies inside the image
                if let Some(row) = image.data().get(start..start + tile_row_bytes) {
                    data.extend_from_slice(row);
                }
            }
            // Keep the tile when it builds
            if let Ok(tile) = RgbaImage::new(size.width, size.height, data) {
                tiles.push(tile);
            }
        }
    }
    tiles
}

/// Original: the output names `<original name><index starting at 1>.png` in the output folder.
pub fn split_output_paths(source_path: &str, output_folder: &str, tile_count: usize) -> Vec<String> {
    let name = file_name_without_extension(source_path);
    (1..=tile_count)
        .map(|i| combine_path(output_folder, &format!("{name}{i}.png")))
        .collect()
}

/// Original: `SetImageFile`: the output folder defaults to the image's folder when it is empty.
pub fn default_split_output_folder(current_output_folder: &str, image_directory: &str) -> String {
    // Blank means "not chosen yet"
    if current_output_folder.trim().is_empty() {
        image_directory.to_owned()
    } else {
        current_output_folder.to_owned()
    }
}
