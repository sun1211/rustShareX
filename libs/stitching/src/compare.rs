//! Row and frame comparison for scrolling capture.
//!
//! Original: `ScrollingCaptureManager.CompareRows` and `SkiaImageHelpers.CompareImages`, which compared raw memory of
//! BGRA bitmaps; here the same bytes of RGBA data. Ported from `$TS` `scrolling-capture/compare.ts`.

use sx_raster::RgbaImage;

/// Bytes per pixel of an [`RgbaImage`].
pub const BYTES_PER_PIXEL: usize = 4;

/// Original: `CompareRows(first, second, count) == 0`: do `count` bytes at the two offsets match? Ranges outside the data
/// never match (the original read unchecked memory there).
pub fn rows_equal(a: &RgbaImage, a_offset: i64, b: &RgbaImage, b_offset: i64, count: usize) -> bool {
    // A negative offset cannot be compared
    let (Ok(a_start), Ok(b_start)) = (usize::try_from(a_offset), usize::try_from(b_offset)) else {
        return false;
    };
    // The ranges must lie inside both buffers (checked arithmetic: a huge count must not wrap)
    let (Some(a_end), Some(b_end)) = (a_start.checked_add(count), b_start.checked_add(count)) else {
        return false;
    };
    // Compare the two slices; a missing slice means out of range
    match (a.data().get(a_start..a_end), b.data().get(b_start..b_end)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

/// Original: `CompareImages`: same size and identical pixels (the page stopped scrolling).
pub fn images_equal(a: Option<&RgbaImage>, b: Option<&RgbaImage>) -> bool {
    // A missing frame is never equal to anything
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    // Different sizes differ; the bytes decide otherwise
    a.width() == b.width() && a.height() == b.height() && a.data() == b.data()
}
