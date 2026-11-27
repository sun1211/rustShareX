//! PNG reading for E2E assertions (`$TS` `support/png.ts`); the codec is the golden harness of R3-02.

pub use sx_test_support::images::Rgba;

/// Decodes PNG bytes into RGBA pixels.
pub fn decode_png(bytes: &[u8]) -> Result<Rgba, String> {
    sx_test_support::images::decode_png(bytes).map_err(|e| e.to_string())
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
