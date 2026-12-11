//! PNG reading for E2E assertions (`$TS` `support/png.ts`); the codec is the golden harness of R3-02.

pub use sx_test_support::images::Rgba;

/// Decodes PNG bytes into RGBA pixels.
pub fn decode_png(bytes: &[u8]) -> Result<Rgba, String> {
    sx_test_support::images::decode_png(bytes).map_err(|e| e.to_string())
}

/// Encodes RGBA pixels as PNG bytes.
pub fn encode_png(image: &Rgba) -> Result<Vec<u8>, String> {
    sx_test_support::images::encode_png(image).map_err(|e| e.to_string())
}

/// The part of `image` that starts at (`x`, `y`) and is `width` x `height` pixels, clipped at the picture's edges.
pub fn crop(image: &Rgba, x: u32, y: u32, width: u32, height: u32) -> Result<Rgba, String> {
    // A start outside the picture leaves nothing to keep
    if x >= image.width() || y >= image.height() {
        return Err(format!(
            "crop starts at ({x}, {y}), outside {}x{}",
            image.width(),
            image.height()
        ));
    }
    // The kept size stops at the picture's right and bottom edges
    let (kept_w, kept_h) = (width.min(image.width() - x), height.min(image.height() - y));
    let mut data = Vec::with_capacity(kept_w as usize * kept_h as usize * 4);
    // Copy one row at a time: a row of the crop is one slice of the source row
    for row in y..y + kept_h {
        let start = (row as usize * image.width() as usize + x as usize) * 4;
        data.extend_from_slice(&image.data()[start..start + kept_w as usize * 4]);
    }
    Rgba::new(kept_w, kept_h, data).map_err(|e| e.to_string())
}

/// The RGBA of pixel (x, y), or an error when it lies outside the picture.
pub fn pixel_at(png: &Rgba, x: u32, y: u32) -> Result<[u8; 4], String> {
    // Outside the picture there is no pixel
    if x >= png.width() || y >= png.height() {
        return Err(format!("({x}, {y}) is outside {}x{}", png.width(), png.height()));
    }
    let at = (y as usize * png.width() as usize + x as usize) * 4;
    let data = png.data();
    Ok([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

/// The colour the display fixtures give virtual-screen pixel (x, y) on display `display_index`
/// (`$TS` `tools/gen-display-fixtures.mjs`).
pub fn fixture_pixel(x: u32, y: u32, display_index: u32) -> [u8; 4] {
    [
        (x.wrapping_mul(3) & 255) as u8,
        (y.wrapping_mul(5) & 255) as u8,
        ((100 * display_index + 50) & 255) as u8,
        255,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4x3 picture whose pixel (x, y) has red = x and green = y.
    fn grid() -> Rgba {
        let mut data = Vec::new();
        // Row by row, so the index of a pixel is y * 4 + x
        for y in 0..3u8 {
            for x in 0..4u8 {
                data.extend_from_slice(&[x, y, 0, 255]);
            }
        }
        Rgba::new(4, 3, data).expect("a 4x3 buffer")
    }

    /// A crop keeps exactly the asked pixels, and one that overhangs the picture is clipped, not padded.
    #[test]
    fn crop_keeps_the_asked_pixels_and_clips_at_the_edge() {
        let part = crop(&grid(), 1, 1, 2, 2).expect("inside");
        assert_eq!((part.width(), part.height()), (2, 2));
        assert_eq!(pixel_at(&part, 0, 0).expect("pixel"), [1, 1, 0, 255]);
        assert_eq!(pixel_at(&part, 1, 1).expect("pixel"), [2, 2, 0, 255]);
        // Asking for more than is left gives what is left
        let clipped = crop(&grid(), 3, 2, 10, 10).expect("clipped");
        assert_eq!((clipped.width(), clipped.height()), (1, 1));
    }

    /// A crop that starts outside the picture is an error.
    #[test]
    fn crop_outside_the_picture_is_an_error() {
        assert!(crop(&grid(), 4, 0, 1, 1).is_err());
    }
}
