//! Transparent window capture: the platform captures the window over white, black and white again; these pure
//! functions turn the captures into an image with real transparency.
//!
//! Original: `Screenshot_Transparent.cs`. Ported from: `$TS features/capture/transparent.ts`.

use crate::RgbaImage;
use sx_geometry::{Physical, Rect};

/// Options of the capture rectangle.
#[derive(Clone, Copy, Debug)]
pub struct TransparentCaptureOptions {
    /// Include the shadow.
    pub capture_shadow: bool,
    /// Shadow size in pixels.
    pub shadow_offset: f64,
    /// The window is maximised.
    pub is_maximized: bool,
    /// Desktop composition is on.
    pub dwm_enabled: bool,
}

/// The window rectangle grown by the shadow and clipped to the displays it touches.
pub fn transparent_capture_rect(
    window: Rect<Physical>,
    options: TransparentCaptureOptions,
    displays: &[Rect<Physical>],
) -> Rect<Physical> {
    // The shadow only exists for non-maximised windows with desktop composition
    if !options.capture_shadow || options.is_maximized || !options.dwm_enabled {
        return window;
    }
    let o = options.shadow_offset;
    let inflated = Rect::new(
        window.x - o,
        window.y - o,
        window.width + o * 2.0,
        window.height + o * 2.0,
    );
    // Union of the displays the inflated rectangle touches: the shadow must not reach empty desktop space
    let touched: Vec<Rect<Physical>> = displays
        .iter()
        .copied()
        .filter(|d| !d.intersect(&inflated).is_empty())
        .collect();
    // No display touched: keep the inflated rectangle
    if touched.is_empty() {
        return inflated;
    }
    inflated.intersect(&crate::coordinates::union_of(&touched))
}

/// C# `(byte)double` after truncation: values outside 0..255 wrap (the original never clamps).
fn to_byte(v: f64) -> u8 {
    (v.trunc() as i64 & 0xff) as u8
}

/// `CreateTransparentImage(white, black)`: alpha is `(black − white + 255) / 255` of the red channel; opaque pixels keep
/// the white capture, translucent ones are un-premultiplied from the black one, transparent ones stay `0,0,0,0`.
/// Captures of different sizes return the white one.
pub fn create_transparent_image(white: &RgbaImage, black: &RgbaImage) -> RgbaImage {
    // The window moved or resized between the captures
    if white.width != black.width || white.height != black.height {
        return white.clone();
    }
    let mut out = vec![0u8; white.data.len()];
    // Pixel by pixel (4 bytes each)
    let (out_px, _) = out.as_chunks_mut::<4>();
    let (white_px, _) = white.data.as_chunks::<4>();
    let (black_px, _) = black.data.as_chunks::<4>();
    // One iteration per pixel of the three images
    for ((dst, w), b) in out_px.iter_mut().zip(white_px).zip(black_px) {
        let alpha = (f64::from(b[0]) - f64::from(w[0]) + 255.0) / 255.0;
        // Opaque pixel: take it from the white capture as is
        if alpha == 1.0 {
            *dst = *w;
        } else if alpha > 0.0 {
            // Translucent: over black the pixel is colour × alpha, so colour = black / alpha
            dst[0] = to_byte(f64::from(b[0]) / alpha);
            dst[1] = to_byte(f64::from(b[1]) / alpha);
            dst[2] = to_byte(f64::from(b[2]) / alpha);
            dst[3] = to_byte(255.0 * alpha);
        }
    }
    RgbaImage {
        width: white.width,
        height: white.height,
        data: out,
    }
}

/// Bounding box of pixels with alpha above zero (what auto-crop keeps), `None` when there are none.
pub fn opaque_bounds(image: &RgbaImage) -> Option<Rect<Physical>> {
    let (mut left, mut top) = (image.width, image.height);
    let (mut right, mut bottom) = (None::<usize>, None::<usize>);
    // Scan every pixel; the extremes of those with any alpha form the box
    for y in 0..image.height {
        for x in 0..image.width {
            // Fully transparent pixels do not count
            if image
                .data
                .get((y * image.width + x) * 4 + 3)
                .copied()
                .unwrap_or(0)
                == 0
            {
                continue;
            }
            left = left.min(x);
            top = top.min(y);
            right = Some(right.map_or(x, |r| r.max(x)));
            bottom = Some(bottom.map_or(y, |b| b.max(y)));
        }
    }
    let (right, bottom) = (right?, bottom?);
    Some(Rect::new(
        left as f64,
        top as f64,
        (right - left + 1) as f64,
        (bottom - top + 1) as f64,
    ))
}

/// Size of the corner areas that are trimmed.
const CORNER_SIZE: usize = 10;

/// Clears pixels from `start_x` in direction `step` (up to the corner size) until the first one that stays.
fn trim_row(img: &mut RgbaImage, y: usize, start_x: usize, step: i64, threshold: u8) {
    // At most CORNER_SIZE pixels inward
    for n in 0..CORNER_SIZE as i64 {
        let x = start_x as i64 + n * step;
        // Outside the image (tiny crops)
        if x < 0 || x >= img.width as i64 || y >= img.height {
            return;
        }
        let at = (y * img.width + x as usize) * 4;
        // Dense enough: the corner shape ends here
        if img.data.get(at + 3).copied().unwrap_or(0) >= threshold {
            return;
        }
        // Clear the faint shadow pixel
        if let Some(px) = img.data.get_mut(at..at + 4) {
            px.fill(0);
        }
    }
}

/// `TrimShadow`: clears the faint shadow in the 10×10 corners (alpha below 75/123 on Windows 11, 200 before).
pub fn trim_shadow(image: &RgbaImage, windows11: bool) -> RgbaImage {
    let mut out = image.clone();
    let (width, height) = (image.width, image.height);
    // Windows 11 has larger radii: 75 for the top corners and 123 for the bottom ones, older versions 200 for all
    let top = if windows11 { 75 } else { 200 };
    let bottom = if windows11 { 123 } else { 200 };
    // An empty image has no corners
    if width == 0 || height == 0 {
        return out;
    }
    // Rows 0..9 from the top and from the bottom edge
    for i in 0..CORNER_SIZE {
        trim_row(&mut out, i, 0, 1, top);
        trim_row(&mut out, i, width - 1, -1, top);
        // The bottom row i counted from the bottom edge (skipped when the image is shorter)
        if let Some(y) = height.checked_sub(i + 1) {
            trim_row(&mut out, y, 0, 1, bottom);
            trim_row(&mut out, y, width - 1, -1, bottom);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
        [r, g, b, a]
    }

    fn img(w: usize, h: usize, pixels: &[[u8; 4]]) -> RgbaImage {
        RgbaImage {
            width: w,
            height: h,
            data: pixels.iter().flatten().copied().collect(),
        }
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect<Physical> {
        Rect::new(x, y, w, h)
    }

    const ON: TransparentCaptureOptions = TransparentCaptureOptions {
        capture_shadow: true,
        shadow_offset: 20.0,
        is_maximized: false,
        dwm_enabled: true,
    };

    /// Covers: [F-CAP-16]
    #[test]
    fn grows_the_capture_rect_by_the_shadow_within_the_displays() {
        // Ported: capture.test.ts "inflates by the shadow and clips to the touched displays"
        let screen = [rect(0.0, 0.0, 1920.0, 1080.0)];
        assert_eq!(
            transparent_capture_rect(rect(100.0, 100.0, 400.0, 300.0), ON, &screen),
            rect(80.0, 80.0, 440.0, 340.0)
        );
        // At the screen edge the shadow is clipped
        assert_eq!(
            transparent_capture_rect(rect(0.0, 0.0, 400.0, 300.0), ON, &screen),
            rect(0.0, 0.0, 420.0, 320.0)
        );
        // No shadow when maximised, off, or without composition
        let w = rect(100.0, 100.0, 400.0, 300.0);
        assert_eq!(
            transparent_capture_rect(
                w,
                TransparentCaptureOptions {
                    is_maximized: true,
                    ..ON
                },
                &screen
            ),
            w
        );
        assert_eq!(
            transparent_capture_rect(
                w,
                TransparentCaptureOptions {
                    capture_shadow: false,
                    ..ON
                },
                &screen
            ),
            w
        );
        assert_eq!(
            transparent_capture_rect(
                w,
                TransparentCaptureOptions {
                    dwm_enabled: false,
                    ..ON
                },
                &screen
            ),
            w
        );
        // No display touched keeps the inflated rectangle
        assert_eq!(
            transparent_capture_rect(w, ON, &[]),
            rect(80.0, 80.0, 440.0, 340.0)
        );
    }

    /// Covers: [F-CAP-16]
    #[test]
    fn reconstructs_alpha_from_the_white_and_black_captures() {
        // Ported: capture.test.ts "reconstructs alpha from the white and black captures"
        let white = img(
            3,
            1,
            &[
                px(200, 100, 50, 255),
                px(255, 255, 255, 255),
                px(255, 128, 0, 255),
            ],
        );
        let black = img(
            3,
            1,
            &[px(200, 100, 50, 255), px(0, 0, 0, 255), px(128, 64, 0, 255)],
        );
        let out = create_transparent_image(&white, &black);
        // Opaque pixel kept; fully transparent pixel stays zero; half-transparent pixel un-premultiplied
        assert_eq!(&out.data[0..4], &[200, 100, 50, 255]);
        assert_eq!(&out.data[4..8], &[0, 0, 0, 0]);
        // alpha = (128-255+255)/255 = 128/255; colour = black/alpha = 255.0 (trunc 254 or 255), 127, 0; alpha byte 128
        assert_eq!(out.data[11], 128);
        assert_eq!(out.data[10], 0);
        assert_eq!(out.data[9], 127);
        // Different sizes return the white capture
        let small = img(1, 1, &[px(0, 0, 0, 255)]);
        assert_eq!(create_transparent_image(&white, &small), white);
    }

    /// Covers: [F-CAP-16]
    #[test]
    fn finds_the_bounds_of_visible_pixels() {
        // Fully transparent: nothing; one faint pixel and one opaque: the box around both
        let mut pixels = vec![px(0, 0, 0, 0); 16];
        assert_eq!(opaque_bounds(&img(4, 4, &pixels)), None);
        pixels[5] = px(1, 1, 1, 9);
        pixels[10] = px(1, 1, 1, 255);
        assert_eq!(opaque_bounds(&img(4, 4, &pixels)), Some(rect(1.0, 1.0, 2.0, 2.0)));
        assert_eq!(opaque_bounds(&img(0, 0, &[])), None);
    }

    /// Covers: [F-CAP-16]
    #[test]
    fn trims_faint_corner_pixels_only() {
        // Ported: capture.test.ts "trims the faint shadow in the corners"
        let (w, h) = (30, 30);
        let mut image = img(w, h, &vec![px(9, 9, 9, 255); w * h]);
        // Top-left: two faint pixels then a dense one; the faint one beyond the dense one stays
        for (x, a) in [(0usize, 10u8), (1, 20), (3, 10)] {
            image.data[x * 4 + 3] = a;
        }
        let out = trim_shadow(&image, false);
        assert_eq!(&out.data[0..4], &[0, 0, 0, 0]);
        assert_eq!(&out.data[4..8], &[0, 0, 0, 0]);
        // Pixel 2 is dense (255 ≥ 200) so the scan stopped; pixel 3 is untouched
        assert_eq!(out.data[3 * 4 + 3], 10);
        // The input is not modified
        assert_eq!(image.data[3], 10);
        // Windows 11 uses 75 for the top: alpha 80 stays, 70 goes
        let mut a = img(w, h, &vec![px(9, 9, 9, 255); w * h]);
        a.data[3] = 70;
        a.data[7] = 80;
        let t = trim_shadow(&a, true);
        assert_eq!(t.data[3], 0);
        assert_eq!(t.data[7], 80);
        // Edge: images smaller than the corner never panic
        assert_eq!(trim_shadow(&img(0, 0, &[]), true).data.len(), 0);
        let _ = trim_shadow(&img(2, 2, &[px(1, 1, 1, 0); 4]), false);
    }
}
