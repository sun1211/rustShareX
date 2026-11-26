//! Small helpers on straight-RGBA pictures.

use sx_raster::{RasterError, RgbaImage};

/// A fully transparent picture of the given size.
pub(crate) fn transparent(width: u32, height: u32) -> Result<RgbaImage, RasterError> {
    let len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or(RasterError::TooLarge { width, height })?;
    RgbaImage::new(width, height, vec![0; len])
}

/// An `i64` as a pixel count; negative or huge values are refused.
pub(crate) fn to_u32(value: i64) -> Result<u32, RasterError> {
    u32::try_from(value).map_err(|_| RasterError::InvalidArgument("pixel size out of range"))
}

/// The part of `image` at `(x, y)` of the given size, or `None` when it is empty or not inside the picture.
pub(crate) fn crop_rect(image: &RgbaImage, x: i64, y: i64, width: i64, height: i64) -> Option<RgbaImage> {
    let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
    // Empty, or not entirely inside the picture
    if width <= 0 || height <= 0 || x < 0 || y < 0 || x + width > iw || y + height > ih {
        return None;
    }
    let (x, y, width, height) = (x as usize, y as usize, width as usize, height as usize);
    let stride = image.width() as usize * 4;
    let mut data = Vec::with_capacity(width * height * 4);
    // Copy the rows of the part
    for row in y..y + height {
        let from = row * stride + x * 4;
        // A row inside the picture always exists; a short buffer ends the copy with `None` instead of panicking
        let slice = image.data().get(from..from + width * 4)?;
        data.extend_from_slice(slice);
    }
    RgbaImage::new(width as u32, height as u32, data).ok()
}
