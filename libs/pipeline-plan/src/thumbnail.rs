//! Thumbnail rules (`$ORIG TaskHelpers.CreateThumbnail`, flow 06 §11) and the drop-window placement
//! (`$ORIG DragDropUploadWindow`).

/// Pixel size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// The thumbnail settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbnailSettings {
    /// Target width, 0 keeps the aspect ratio.
    pub width: u32,
    /// Target height, 0 keeps the aspect ratio.
    pub height: u32,
    /// Name suffix.
    pub name: String,
    /// Only shrink images larger than both dimensions.
    pub check_size: bool,
}

/// Thumbnails are always JPEG at this quality on a white background.
pub const THUMBNAIL_JPEG_QUALITY: u8 = 90;

/// A thumbnail is made when a size is set and, with the check, the image is larger than both dimensions.
#[must_use]
pub fn should_create_thumbnail(settings: &ThumbnailSettings, image: Size) -> bool {
    // No size set: nothing to make
    if settings.width == 0 && settings.height == 0 {
        return false;
    }
    !settings.check_size || (image.width > settings.width && image.height > settings.height)
}

/// The thumbnail's file name: stem, suffix, `.jpg` (a leading dot belongs to the stem).
#[must_use]
pub fn thumbnail_file_name(file_name: &str, suffix: &str) -> String {
    // Cut at the last dot unless it is the first character
    let stem = match file_name.rfind('.') {
        Some(dot) if dot > 0 => &file_name[..dot],
        _ => file_name,
    };
    format!("{stem}{suffix}.jpg")
}

/// `value * numerator / denominator` rounded, at least 1; a zero denominator gives 1.
fn scaled(value: u32, numerator: u32, denominator: u32) -> u32 {
    // A degenerate image cannot divide
    if denominator == 0 {
        return 1;
    }
    let exact = u64::from(value) * u64::from(numerator);
    let rounded = (exact + u64::from(denominator) / 2) / u64::from(denominator);
    u32::try_from(rounded).unwrap_or(u32::MAX).max(1)
}

/// The target size: a zero dimension keeps the aspect ratio of the other.
#[must_use]
pub fn thumbnail_size(width: u32, height: u32, image: Size) -> Size {
    // Both set: use them as given
    if width > 0 && height > 0 {
        return Size { width, height };
    }
    // Width only: derive the height
    if width > 0 {
        return Size {
            width,
            height: scaled(image.height, width, image.width),
        };
    }
    // Height only: derive the width
    Size {
        width: scaled(image.width, height, image.height),
        height,
    }
}

/// A rectangle in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropRect {
    /// Left.
    pub x: i32,
    /// Top.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// Half of `value`, rounded up like `Math.round`.
const fn half_up(value: i32) -> i32 {
    (value + 1).div_euclid(2)
}

/// The drop window: a square of `size` pixels, `offset` from the edge or corner named by `alignment`, inside `area`.
#[must_use]
pub fn drop_window_bounds(area: DropRect, size: i32, offset: i32, alignment: &str) -> DropRect {
    let size = size.max(1);
    // Horizontal: the Left / Right suffix of the alignment name, else centred
    let x = if alignment.ends_with("Left") {
        area.x + offset
    } else if alignment.ends_with("Right") {
        area.x + area.width - size - offset
    } else {
        area.x + half_up(area.width - size)
    };
    // Vertical: the Top / Bottom prefix, else centred
    let y = if alignment.starts_with("Top") {
        area.y + offset
    } else if alignment.starts_with("Bottom") {
        area.y + area.height - size - offset
    } else {
        area.y + half_up(area.height - size)
    };
    DropRect {
        x,
        y,
        width: size,
        height: size,
    }
}

/// Settings opacity runs 0-255, windows take 0-1.
#[must_use]
pub fn drop_opacity_of(value: f64) -> f64 {
    (value / 255.0).clamp(0.0, 1.0)
}
