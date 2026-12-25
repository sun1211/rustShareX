//! Pixel helpers the native capturers share: row conversion, exact crop and cursor compositing (R5-02).
//!
//! Original: `Screenshot.CaptureRectangle` crops a bitmap the same way (no resampling, whole pixels).
//! Pure code with no OS call, so it is tested on every OS even though only some capturers use it.

use std::sync::Arc;
use sx_contracts::image::{ImageFormat, RgbaImage};

/// Wraps owned RGBA bytes; `None` when the byte count is not `width * height * 4`.
pub fn rgba_image(width: u32, height: u32, data: Vec<u8>) -> Option<RgbaImage> {
    // The product is computed in u64 so a hostile size cannot wrap
    let expected = u64::from(width) * u64::from(height) * 4;
    // A short or long buffer is not a picture
    if data.len() as u64 != expected {
        return None;
    }
    Some(RgbaImage {
        width,
        height,
        data: Arc::from(data),
    })
}

/// Checks that `src` holds `height` rows of `width` 4-byte pixels at a stride of `row_bytes`; the last row needs only its
/// pixels, not the padding after them. `None` for a stride that is too small or a buffer that is too short.
fn rows_fit(src: &[u8], width: u32, height: u32, row_bytes: usize) -> Option<()> {
    let (w, h) = (width as usize, height as usize);
    // One row needs `w * 4` bytes of the stride
    if row_bytes < w.checked_mul(4)? {
        return None;
    }
    // The last row only needs its pixels, not the padding after them
    let needed = if h == 0 {
        0
    } else {
        row_bytes.checked_mul(h - 1)?.checked_add(w * 4)?
    };
    // Not enough source bytes for the claimed geometry
    if src.len() < needed {
        return None;
    }
    Some(())
}

/// Writes the pixels of `src` into `out` (`width * height * 4` bytes) with the channels reordered as `order` says; the one loop
/// behind `to_rgba` and `rgba_image_from_rows`. With `opaque` the alpha byte is forced to 255.
fn convert_rows(
    src: &[u8],
    width: usize,
    row_bytes: usize,
    order: [usize; 4],
    opaque: bool,
    out: &mut [u8],
) -> Option<()> {
    // A picture without pixels has no rows to convert (and `chunks_exact_mut(0)` would panic)
    if width == 0 {
        return Some(());
    }
    // Row by row so the padding at the end of each source row is skipped
    for (row, target) in out.chunks_exact_mut(width * 4).enumerate() {
        let line = src.get(row * row_bytes..row * row_bytes + width * 4)?;
        // Four bytes per pixel, reordered into R, G, B, A
        for (px, dst) in line.as_chunks::<4>().0.iter().zip(target.as_chunks_mut::<4>().0) {
            let channel = |i: usize| px.get(order[i]).copied().unwrap_or(0);
            // A screen is opaque whatever the unused byte held
            let alpha = if opaque { 255 } else { channel(3) };
            *dst = [channel(0), channel(1), channel(2), alpha];
        }
    }
    Some(())
}

/// Converts rows of 4-byte pixels with the channels in `order` (index of R, G, B, A inside one source pixel) to
/// RGBA. `row_bytes` may exceed `width * 4` (row padding). With `opaque` the alpha byte is forced to 255, which is
/// what a screen grab means even when the source says "skip" for that byte. `None` for a buffer that is too short.
pub fn to_rgba(
    src: &[u8],
    width: u32,
    height: u32,
    row_bytes: usize,
    order: [usize; 4],
    opaque: bool,
) -> Option<Vec<u8>> {
    // The geometry must fit the bytes before anything is allocated
    rows_fit(src, width, height, row_bytes)?;
    let (w, h) = (width as usize, height as usize);
    // The output is `width * height * 4` bytes, computed with overflow checks
    let mut out = vec![0_u8; w.checked_mul(h)?.checked_mul(4)?];
    // The shared loop fills it row by row
    convert_rows(src, w, row_bytes, order, opaque, &mut out)?;
    Some(out)
}

/// `len` zero bytes in the shared buffer a picture keeps.
#[allow(unsafe_code)]
fn zeroed_bytes(len: usize) -> Arc<[u8]> {
    // SAFETY: an all-zero byte is a valid `u8`, so the zero-filled slice is fully initialised
    unsafe { Arc::<[u8]>::new_zeroed_slice(len).assume_init() }
}

/// Like `to_rgba`, but the result is the shared picture itself: the converted pixels are written straight into the
/// `Arc<[u8]>` it keeps, so a grab never holds a second full-size copy of them (row K-01). With `straighten` the colours of a
/// premultiplied source are divided by their alpha before the picture is returned.
pub fn rgba_image_from_rows(
    src: &[u8],
    width: u32,
    height: u32,
    row_bytes: usize,
    order: [usize; 4],
    opaque: bool,
    straighten: bool,
) -> Option<RgbaImage> {
    // The geometry must fit the bytes before anything is allocated
    rows_fit(src, width, height, row_bytes)?;
    let (w, h) = (width as usize, height as usize);
    // The picture's own buffer, `width * height * 4` bytes, computed with overflow checks
    let mut data = zeroed_bytes(w.checked_mul(h)?.checked_mul(4)?);
    // The buffer is not shared yet, so it can be written
    let out = Arc::get_mut(&mut data)?;
    convert_rows(src, w, row_bytes, order, opaque, out)?;
    // Premultiplied sources (cursors) become straight alpha, which is what `RgbaImage` holds
    if straighten {
        unpremultiply(out);
    }
    Some(RgbaImage { width, height, data })
}

/// The pixels of `image` inside the rectangle `(x, y, w, h)`, copied exactly (no resampling).
/// `None` for an empty rectangle or one that leaves the image.
pub fn crop(image: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> Option<RgbaImage> {
    // Zero-size regions have no pixels to return
    if w == 0 || h == 0 {
        return None;
    }
    // The rectangle must lie fully inside; u64 sums cannot overflow
    if u64::from(x) + u64::from(w) > u64::from(image.width)
        || u64::from(y) + u64::from(h) > u64::from(image.height)
    {
        // Leaves the image
        return None;
    }
    let stride = image.width as usize * 4;
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    // Copy one row slice per output row
    for row in 0..h as usize {
        let start = (y as usize + row) * stride + x as usize * 4;
        out.extend_from_slice(image.data.get(start..start + w as usize * 4)?);
    }
    rgba_image(w, h, out)
}

/// Turns premultiplied RGBA into straight alpha in place: `c = c * 255 / a` (rounded, clamped); alpha 0 keeps 0 colour.
pub fn unpremultiply(rgba: &mut [u8]) {
    // Four bytes per pixel
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        // Fully opaque pixels are already straight, and transparent ones carry no colour
        if a == 255 {
            continue;
        }
        // A zero alpha cannot be divided out; its colour is meaningless anyway
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            continue;
        }
        // Straighten each colour channel
        for c in px.iter_mut().take(3) {
            *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
        }
    }
}

/// Draws `overlay` (straight alpha) over `frame` with its top-left corner at `(left, top)`; parts outside the frame
/// are clipped. The frame stays opaque.
pub fn blend_over(frame: &RgbaImage, overlay: &RgbaImage, left: i64, top: i64) -> RgbaImage {
    let mut data = frame.data.to_vec();
    // Visit every overlay pixel and map it into the frame
    for oy in 0..overlay.height {
        for ox in 0..overlay.width {
            let (fx, fy) = (left + i64::from(ox), top + i64::from(oy));
            // Pixels outside the frame are clipped
            if fx < 0 || fy < 0 || fx >= i64::from(frame.width) || fy >= i64::from(frame.height) {
                continue;
            }
            let o = (oy as usize * overlay.width as usize + ox as usize) * 4;
            let f = (fy as usize * frame.width as usize + fx as usize) * 4;
            // Both slices exist for well-formed images
            let (Some(src), Some(dst)) = (overlay.data.get(o..o + 4), data.get_mut(f..f + 4)) else {
                // Unreachable for well-formed images; skip rather than panic
                continue;
            };
            let alpha = u32::from(src[3]);
            // out = (src * a + dst * (255 - a)) / 255, rounded, per colour channel
            for c in 0..3 {
                let mixed = u32::from(src[c]) * alpha + u32::from(dst[c]) * (255 - alpha);
                dst[c] = ((mixed + 127) / 255) as u8;
            }
        }
    }
    RgbaImage {
        width: frame.width,
        height: frame.height,
        data: Arc::from(data),
    }
}

/// The format of `bytes` by magic number, `None` for anything the app does not encode.
pub fn sniff(bytes: &[u8]) -> Option<ImageFormat> {
    // Each format starts with a fixed signature
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF8") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `w` by `h` image whose pixel (x, y) is `[x, y, x ^ y, 255]`.
    fn pattern(w: u32, h: u32) -> RgbaImage {
        // Rows then columns, so the buffer is in row-major order
        let mut data = Vec::new();
        // One row per y
        for y in 0..h {
            // One pixel per x
            for x in 0..w {
                data.extend_from_slice(&[x as u8, y as u8, (x ^ y) as u8, 255]);
            }
        }
        rgba_image(w, h, data).unwrap()
    }

    /// Covers: [F-NATIVE-FRAME-CROP] exact copy of an inner rectangle.
    #[test]
    fn crop_copies_the_inner_rectangle_exactly() {
        let img = pattern(8, 6);
        let c = crop(&img, 2, 1, 3, 4).unwrap();
        assert_eq!((c.width, c.height), (3, 4));
        // Every pixel equals the source pixel at the shifted position
        for y in 0..4u32 {
            for x in 0..3u32 {
                let i = (y as usize * 3 + x as usize) * 4;
                assert_eq!(
                    &c.data[i..i + 4],
                    &[(x + 2) as u8, (y + 1) as u8, ((x + 2) ^ (y + 1)) as u8, 255]
                );
            }
        }
    }

    /// Covers: [F-NATIVE-FRAME-CROP] zero-size, off-image and overflowing rectangles.
    #[test]
    fn crop_rejects_empty_and_outside_rectangles() {
        let img = pattern(8, 6);
        assert!(crop(&img, 0, 0, 0, 3).is_none());
        assert!(crop(&img, 0, 0, 3, 0).is_none());
        // One pixel past the right edge, past the bottom, and a start beyond the image
        assert!(crop(&img, 6, 0, 3, 1).is_none());
        assert!(crop(&img, 0, 5, 1, 2).is_none());
        assert!(crop(&img, 9, 0, 1, 1).is_none());
        // The whole image is a valid crop, and u32 overflow does not wrap into validity
        assert_eq!(crop(&img, 0, 0, 8, 6).unwrap(), img);
        assert!(crop(&img, u32::MAX, 0, 2, 1).is_none());
    }

    /// Covers: [F-NATIVE-FRAME-ROWS] BGRA to RGBA with row padding and forced alpha.
    #[test]
    fn to_rgba_reorders_channels_and_skips_row_padding() {
        // Two 2-pixel rows with 4 bytes of padding each; pixels are B, G, R, X
        let src = [
            1, 2, 3, 0, 4, 5, 6, 0, 9, 9, 9, 9, //
            7, 8, 9, 0, 10, 11, 12, 0, 9, 9, 9, 9,
        ];
        let out = to_rgba(&src, 2, 2, 12, [2, 1, 0, 3], true).unwrap();
        assert_eq!(
            out,
            vec![3, 2, 1, 255, 6, 5, 4, 255, 9, 8, 7, 255, 12, 11, 10, 255]
        );
        // Without `opaque` the source alpha byte is kept
        let kept = to_rgba(&src, 1, 1, 12, [2, 1, 0, 3], false).unwrap();
        assert_eq!(kept, vec![3, 2, 1, 0]);
        // A stride below the pixel row, or too little data, is refused
        assert!(to_rgba(&src, 2, 2, 7, [2, 1, 0, 3], true).is_none());
        // 20 bytes hold the last row's pixels; one byte less does not
        assert!(to_rgba(&src[..19], 2, 2, 12, [2, 1, 0, 3], true).is_none());
        assert!(to_rgba(&src[..20], 2, 2, 12, [2, 1, 0, 3], true).is_some());
        // An empty picture converts to no bytes
        assert_eq!(
            to_rgba(&[], 0, 0, 0, [0, 1, 2, 3], true).unwrap(),
            Vec::<u8>::new()
        );
    }

    /// Covers: [F-CAP-14] premultiplied cursor pixels become straight alpha.
    #[test]
    fn unpremultiply_divides_colour_by_alpha() {
        // Half-alpha grey 64 (premultiplied) is 128 straight; opaque stays; zero alpha clears colour; overflow clamps
        let mut px = vec![64, 32, 0, 128, 10, 20, 30, 255, 9, 9, 9, 0, 200, 0, 0, 100];
        unpremultiply(&mut px);
        assert_eq!(
            px,
            vec![128, 64, 0, 128, 10, 20, 30, 255, 0, 0, 0, 0, 255, 0, 0, 100]
        );
    }

    /// Covers: [F-CAP-14] opaque, transparent, half and clipped overlays.
    #[test]
    fn blend_over_mixes_by_alpha_and_clips() {
        let frame = rgba_image(2, 1, vec![100, 100, 100, 255, 100, 100, 100, 255]).unwrap();
        let overlay = rgba_image(2, 1, vec![200, 0, 0, 255, 0, 0, 0, 0]).unwrap();
        let out = blend_over(&frame, &overlay, 0, 0);
        // Opaque overlay pixel replaces; transparent one leaves the frame as is
        assert_eq!(&out.data[..], &[200, 0, 0, 255, 100, 100, 100, 255]);
        // Half alpha: (200*128 + 100*127 + 127) / 255 = 150
        let half = rgba_image(1, 1, vec![200, 200, 200, 128]).unwrap();
        assert_eq!(blend_over(&frame, &half, 1, 0).data[4], 150);
        // An overlay wholly outside leaves the frame untouched
        assert_eq!(blend_over(&frame, &overlay, 5, 5), frame);
        assert_eq!(blend_over(&frame, &overlay, -2, 0), frame);
    }
}
