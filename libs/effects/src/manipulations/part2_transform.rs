//! Geometry helpers of the manipulation effects: affine matrices, nearest-neighbour drawing (what `SKCanvas.DrawBitmap` does by
//! default, without anti-aliasing), rectangle drawing, Catmull-Rom resizing and rounded-corner coverage.
//! Ported from: `$TS image-effects/helpers/transform.ts`.

use crate::EffectError;
use crate::adjustments::pixels::{clamp, clamp_to_byte};
use sx_raster::RgbaImage;

/// `x' = a·x + c·y + e`, `y' = b·x + d·y + f`, stored as `[a, b, c, d, e, f]`.
pub(crate) type Affine = [f64; 6];

/// A translation.
pub(crate) fn translation(tx: f64, ty: f64) -> Affine {
    [1.0, 0.0, 0.0, 1.0, tx, ty]
}

/// A skew by the tangents `kx` and `ky`.
pub(crate) fn skewing(kx: f64, ky: f64) -> Affine {
    [1.0, ky, kx, 1.0, 0.0, 0.0]
}

/// Snaps values within rounding error of 0 or ±1 so quarter turns stay exact (Skia's `SkScalarSinSnapToZero`).
fn snap(value: f64) -> f64 {
    // Near zero
    if value.abs() < 1e-12 {
        return 0.0;
    }
    // Near plus or minus one
    if (value.abs() - 1.0).abs() < 1e-12 {
        return value.signum();
    }
    value
}

/// Clockwise rotation (y axis down) by `degrees` around (`px`, `py`).
pub(crate) fn rotation(degrees: f64, px: f64, py: f64) -> Affine {
    let radians = (degrees * std::f64::consts::PI) / 180.0;
    let cos = snap(radians.cos());
    let sin = snap(radians.sin());
    [
        cos,
        sin,
        -sin,
        cos,
        px - cos * px + sin * py,
        py - sin * px - cos * py,
    ]
}

/// `first` followed by `second`: the matrix that applies `first` to a point and `second` to the result.
pub(crate) fn compose(first: &Affine, second: &Affine) -> Affine {
    [
        second[0] * first[0] + second[2] * first[1],
        second[1] * first[0] + second[3] * first[1],
        second[0] * first[2] + second[2] * first[3],
        second[1] * first[2] + second[3] * first[3],
        second[0] * first[4] + second[2] * first[5] + second[4],
        second[1] * first[4] + second[3] * first[5] + second[5],
    ]
}

/// Inverse matrix, or `None` when the matrix is singular.
fn invert(m: &Affine) -> Option<Affine> {
    let det = m[0] * m[3] - m[1] * m[2];
    // Collapsed matrices cannot be inverted
    if det.abs() < 1e-12 {
        return None;
    }
    let a = m[3] / det;
    let b = -m[1] / det;
    let c = -m[2] / det;
    let d = m[0] / det;
    Some([a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])])
}

/// A point through the matrix.
fn map_point(m: &Affine, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

/// Bounding box `(min_x, min_y, max_x, max_y)` of the transformed rectangle (0, 0, width, height) — Original: `SKMatrix.MapRect`.
pub(crate) fn map_bounds(m: &Affine, width: f64, height: f64) -> (f64, f64, f64, f64) {
    let corners = [
        map_point(m, 0.0, 0.0),
        map_point(m, width, 0.0),
        map_point(m, width, height),
        map_point(m, 0.0, height),
    ];
    let fold = |pick: fn(&(f64, f64)) -> f64, join: fn(f64, f64) -> f64, start: f64| {
        corners.iter().map(pick).fold(start, join)
    };
    (
        fold(|p| p.0, f64::min, f64::INFINITY),
        fold(|p| p.1, f64::min, f64::INFINITY),
        fold(|p| p.0, f64::max, f64::NEG_INFINITY),
        fold(|p| p.1, f64::max, f64::NEG_INFINITY),
    )
}

/// A mutable straight-alpha RGBA canvas the draw operations paint on.
pub(crate) struct Canvas {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl Canvas {
    /// A canvas filled with one colour.
    pub(crate) fn filled(width: usize, height: usize, color: [u8; 4]) -> Self {
        let mut data = Vec::with_capacity(width * height * 4);
        // One copy of the colour per pixel
        for _ in 0..width * height {
            data.extend_from_slice(&color);
        }
        Self { width, height, data }
    }

    /// A copy of a picture.
    pub(crate) fn from_image(image: &RgbaImage) -> Self {
        Self {
            width: image.width() as usize,
            height: image.height() as usize,
            data: image.data().to_vec(),
        }
    }

    /// The finished picture.
    pub(crate) fn into_image(self) -> Result<RgbaImage, EffectError> {
        Ok(RgbaImage::new(self.width as u32, self.height as u32, self.data)?)
    }

    /// Source-over of a straight-alpha pixel onto the pixel at (`x`, `y`).
    fn blend_over(&mut self, x: usize, y: usize, source: [u8; 4]) {
        let at = (y * self.width + x) * 4;
        let [r, g, b, a] = source;
        // Opaque source pixels replace the destination
        if a == 255 {
            self.data[at..at + 4].copy_from_slice(&source);
            return;
        }
        // Transparent source pixels leave it alone
        if a == 0 {
            return;
        }
        let sa = f64::from(a) / 255.0;
        let da = f64::from(self.data[at + 3]) / 255.0;
        let out_a = sa + da * (1.0 - sa);
        let mix = |s: u8, d: u8| clamp_to_byte((f64::from(s) * sa + f64::from(d) * da * (1.0 - sa)) / out_a);
        self.data[at] = mix(r, self.data[at]);
        self.data[at + 1] = mix(g, self.data[at + 1]);
        self.data[at + 2] = mix(b, self.data[at + 2]);
        self.data[at + 3] = clamp_to_byte(out_a * 255.0);
    }
}

/// A rectangle by its edges (`left` may exceed `right`, which mirrors the sampling).
#[derive(Clone, Copy)]
pub(crate) struct RectF {
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) right: f64,
    pub(crate) bottom: f64,
}

/// The pixel at an in-range position of a picture.
fn source_pixel(source: &RgbaImage, x: usize, y: usize) -> [u8; 4] {
    let from = (y * source.width() as usize + x) * 4;
    let d = source.data();
    [d[from], d[from + 1], d[from + 2], d[from + 3]]
}

/// Draws `source` into a new `width` x `height` picture through the affine `matrix` (source → output), sampling the nearest source
/// pixel at each output pixel center and leaving the background where nothing lands (Original: canvas matrix + `DrawBitmap`).
pub(crate) fn draw_transformed(
    source: &RgbaImage,
    matrix: &Affine,
    width: usize,
    height: usize,
    background: [u8; 4],
) -> Result<RgbaImage, EffectError> {
    // 1. Start from the background color
    let mut canvas = Canvas::filled(width, height, background);
    // A collapsed matrix draws nothing
    let Some(inverse) = invert(matrix) else {
        return canvas.into_image();
    };
    // 2. For every output pixel center find the source pixel that covers it
    for y in 0..height {
        for x in 0..width {
            let (sx, sy) = map_point(&inverse, x as f64 + 0.5, y as f64 + 0.5);
            let (ix, iy) = (sx.floor(), sy.floor());
            // Outside the source image: keep the background
            if ix < 0.0 || iy < 0.0 || ix >= f64::from(source.width()) || iy >= f64::from(source.height()) {
                continue;
            }
            canvas.blend_over(x, y, source_pixel(source, ix as usize, iy as usize));
        }
    }
    canvas.into_image()
}

/// Draws `src` of `source` scaled into `dst` of the `target`, nearest sampling, source-over, covering the output pixels whose
/// centers lie inside the destination rectangle (Original: `DrawBitmap(bitmap, src, dst)`).
pub(crate) fn draw_rect(target: &mut Canvas, source: &RgbaImage, src: RectF, dst: RectF) {
    let dst_w = dst.right - dst.left;
    let dst_h = dst.bottom - dst.top;
    // An empty destination covers no pixel
    if dst_w <= 0.0 || dst_h <= 0.0 {
        return;
    }
    let first_x = (dst.left - 0.5).ceil().max(0.0) as usize;
    let first_y = (dst.top - 0.5).ceil().max(0.0) as usize;
    // The last covered column and row; a rectangle left of or above the canvas covers none
    let last_x = (dst.right - 0.5).ceil().min(target.width as f64) - 1.0;
    let last_y = (dst.bottom - 0.5).ceil().min(target.height as f64) - 1.0;
    // Nothing to draw when the rectangle lies outside the canvas
    if last_x < 0.0 || last_y < 0.0 {
        // Nothing is covered
        return;
    }
    // Every covered row, then every covered column
    // One row of the destination
    for y in first_y..=(last_y as usize) {
        let sy = (src.top + ((y as f64 + 0.5 - dst.top) / dst_h) * (src.bottom - src.top)).floor();
        // One pixel of the row
        for x in first_x..=(last_x as usize) {
            let sx = (src.left + ((x as f64 + 0.5 - dst.left) / dst_w) * (src.right - src.left)).floor();
            // Source positions outside the image draw nothing
            if sx < 0.0 || sy < 0.0 || sx >= f64::from(source.width()) || sy >= f64::from(source.height()) {
                continue;
            }
            target.blend_over(x, y, source_pixel(source, sx as usize, sy as usize));
        }
    }
}

/// Catmull-Rom weights (B = 0, C = 0.5) for the four taps around a fractional position `t` in [0, 1).
fn catmull_rom(t: f64) -> [f64; 4] {
    [
        ((-0.5 * t + 1.0) * t - 0.5) * t,
        ((1.5 * t - 2.5) * t) * t + 1.0,
        ((-1.5 * t + 2.0) * t + 0.5) * t,
        ((0.5 * t - 0.5) * t) * t,
    ]
}

/// Resizes with bicubic Catmull-Rom sampling on premultiplied colors and clamped edges (Original: `SKBitmap.Resize` with
/// `SKCubicResampler.CatmullRom`): each output pixel center is mapped into the source and sampled from the 4x4 neighbourhood.
#[allow(clippy::chunks_exact_to_as_chunks)]
pub(crate) fn resize_catmull_rom(
    source: &RgbaImage,
    width: usize,
    height: usize,
) -> Result<RgbaImage, EffectError> {
    let (src_w, src_h) = (source.width() as usize, source.height() as usize);
    let mut out = vec![0u8; width * height * 4];
    // 1. Premultiplied single-precision copy of the source (the script keeps it in a Float32Array)
    let mut premul = Vec::with_capacity(source.data().len());
    // Convert each pixel to premultiplied floats
    for px in source.data().chunks_exact(4) {
        let a = f64::from(px[3]) / 255.0;
        premul.push((f64::from(px[0]) * a) as f32);
        premul.push((f64::from(px[1]) * a) as f32);
        premul.push((f64::from(px[2]) * a) as f32);
        premul.push((a * 255.0) as f32);
    }
    // 2. Per-column taps are the same for every row: the four clamped source columns and weights once
    let mut columns = Vec::with_capacity(width);
    // One entry per output column
    for x in 0..width {
        let fx = ((x as f64 + 0.5) * src_w as f64) / width as f64 - 0.5;
        let x0 = fx.floor();
        let weights = catmull_rom(fx - x0);
        let index = |i: usize| clamp(x0 - 1.0 + i as f64, 0.0, src_w as f64 - 1.0) as usize * 4;
        columns.push(([index(0), index(1), index(2), index(3)], weights));
    }
    // 3. Every output pixel, accumulated in scalars
    for y in 0..height {
        let fy = ((y as f64 + 0.5) * src_h as f64) / height as f64 - 0.5;
        let y0 = fy.floor();
        let wy = catmull_rom(fy - y0);
        let row_base = |j: usize| clamp(y0 - 1.0 + j as f64, 0.0, src_h as f64 - 1.0) as usize * src_w * 4;
        // Every output column of this row
        for (x, (index, weights)) in columns.iter().enumerate() {
            let mut sums = [0.0f64; 4];
            // Weighted sum over the 4x4 taps
            for (j, wyj) in wy.iter().enumerate() {
                let base = row_base(j);
                // Four columns per tap row
                for (i, wxi) in weights.iter().enumerate() {
                    let weight = wxi * wyj;
                    let at = base + index[i];
                    // The four channels of the tap
                    for (channel, sum) in sums.iter_mut().enumerate() {
                        *sum += f64::from(premul[at + channel]) * weight;
                    }
                }
            }
            // Cubic overshoot is clamped to the valid premultiplied range, then un-premultiplied
            let alpha = clamp(sums[3], 0.0, 255.0);
            // Fully transparent output has no color
            if alpha <= 0.0 {
                continue;
            }
            let at = (y * width + x) * 4;
            out[at] = clamp_to_byte(clamp(sums[0], 0.0, alpha) * (255.0 / alpha));
            out[at + 1] = clamp_to_byte(clamp(sums[1], 0.0, alpha) * (255.0 / alpha));
            out[at + 2] = clamp_to_byte(clamp(sums[2], 0.0, alpha) * (255.0 / alpha));
            out[at + 3] = clamp_to_byte(alpha);
        }
    }
    Ok(RgbaImage::new(width as u32, height as u32, out)?)
}

/// Fraction (0..1) of the pixel square [x, x+1] x [y, y+1] inside the rounded rectangle (0, 0, width, height) with `radius`.
pub(crate) fn rounded_rect_coverage(x: f64, y: f64, width: f64, height: f64, radius: f64) -> f64 {
    let r = radius.min(width / 2.0).min(height / 2.0);
    // A pixel touching the left or right band belongs to that corner column (centered at r or width - r); likewise vertically
    let corner = |position: f64, size: f64| {
        // Inside the first band of the axis
        if position < r {
            Some(r)
        } else if position + 1.0 > size - r {
            Some(size - r)
        } else {
            None
        }
    };
    // Away from every corner square the pixel is fully inside
    let (Some(corner_x), Some(corner_y)) = (corner(x, width), corner(y, height)) else {
        return 1.0;
    };
    let samples = 8;
    let mut inside = 0;
    // Supersample the pixel against the corner circle
    for j in 0..samples {
        for i in 0..samples {
            let px = x + (f64::from(i) + 0.5) / f64::from(samples);
            let py = y + (f64::from(j) + 0.5) / f64::from(samples);
            // A sample counts when it is within the radius of the corner circle's center
            if (px - corner_x).powi(2) + (py - corner_y).powi(2) <= r * r {
                inside += 1;
            }
        }
    }
    f64::from(inside) / f64::from(samples * samples)
}
