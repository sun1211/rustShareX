//! Tile pictures of the task list: a small picture made once from the capture, so a task without a file does not keep the
//! whole capture for the session. Pure pixels (no drawing engine).
//!
//! Original: none (review PS-01 / PS-02, perf plan 02 PERF-01 of the `$TS` app). Ported from:
//! `$TS packages/core/src/features/thumbnails/tile.ts`.

use std::borrow::Cow;
use sx_raster::RgbaImage;

/// A box a tile picture must fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileBox {
    /// Box width.
    pub width: u32,
    /// Box height.
    pub height: u32,
}

/// The box a tile picture is made to fit: the same box the main window and the picture history already ask the scaler for.
pub const TILE_BOX: TileBox = TileBox {
    width: 320,
    height: 240,
};

/// The size of a picture scaled to fit a box with its proportions kept; never larger than the picture.
pub fn fit_within(width: u32, height: u32, tile: TileBox) -> (u32, u32) {
    // Only shrink: a picture that already fits keeps its size (a 0 side divides to infinity and never limits)
    let scale = 1.0_f64
        .min(f64::from(tile.width) / f64::from(width))
        .min(f64::from(tile.height) / f64::from(height));
    // A very thin picture must still be at least one pixel on each side
    let side = |v: u32| ((f64::from(v) * scale).round() as u32).max(1);
    (side(width), side(height))
}

/// A float stored in a JS `Uint8ClampedArray`: clamped, halves to even.
fn clamped_byte(value: f64) -> u8 {
    value.clamp(0.0, 255.0).round_ties_even() as u8
}

/// Area-average downscale: each output pixel is the mean of the source area it covers, with fractional weights at the edges.
/// Colours are averaged premultiplied by alpha, so a transparent pixel never tints its neighbours. Two separable passes:
/// columns first (per source row), then rows.
fn area_average(source: &RgbaImage, width: usize, height: usize) -> Option<RgbaImage> {
    let (sw, sh) = (source.width() as usize, source.height() as usize);
    let data = source.data();
    // 1. Horizontal pass: for every source row, each output column is the weighted mean of the source columns it covers
    // (premultiplied r, g, b and alpha 0..1); the per-row intermediate is stored as f32 like the original's Float32Array
    let mut rows = vec![0.0_f32; sh * width * 4];
    let x_scale = sw as f64 / width as f64;
    // Every source row, read in memory order
    for y in 0..sh {
        let row_at = y * sw * 4;
        // Every output column of this row
        for x in 0..width {
            let (from, to) = (x as f64 * x_scale, (x + 1) as f64 * x_scale);
            let first = from.floor() as usize;
            let last = sw.min(to.ceil() as usize).saturating_sub(1);
            let (mut r, mut g, mut b, mut a, mut covered) = (0.0_f64, 0.0, 0.0, 0.0, 0.0);
            // Each source column the output column touches, weighted by how much of it falls inside
            for sx in first..=last {
                let weight = ((sx + 1) as f64).min(to) - (sx as f64).max(from);
                let at = row_at + sx * 4;
                let alpha = f64::from(data[at + 3]) / 255.0 * weight;
                r += f64::from(data[at]) * alpha;
                g += f64::from(data[at + 1]) * alpha;
                b += f64::from(data[at + 2]) * alpha;
                a += alpha;
                covered += weight;
            }
            let out = (y * width + x) * 4;
            rows[out] = (r / covered) as f32;
            rows[out + 1] = (g / covered) as f32;
            rows[out + 2] = (b / covered) as f32;
            rows[out + 3] = (a / covered) as f32;
        }
    }
    // 2. Vertical pass: each output row is the weighted mean of the rows it covers, then colours are un-premultiplied
    let mut out = vec![0_u8; width * height * 4];
    let y_scale = sh as f64 / height as f64;
    // One output row at a time
    for y in 0..height {
        let (from, to) = (y as f64 * y_scale, (y + 1) as f64 * y_scale);
        let first = from.floor() as usize;
        let last = sh.min(to.ceil() as usize).saturating_sub(1);
        // Every output column of this row
        for x in 0..width {
            let (mut r, mut g, mut b, mut a, mut covered) = (0.0_f64, 0.0, 0.0, 0.0, 0.0);
            // Each source row the output row touches, weighted by its coverage
            for sy in first..=last {
                let weight = ((sy + 1) as f64).min(to) - (sy as f64).max(from);
                let at = (sy * width + x) * 4;
                r += f64::from(rows[at]) * weight;
                g += f64::from(rows[at + 1]) * weight;
                b += f64::from(rows[at + 2]) * weight;
                a += f64::from(rows[at + 3]) * weight;
                covered += weight;
            }
            let alpha = a / covered;
            let at = (y * width + x) * 4;
            // A fully transparent area stays black with alpha 0 (no colour to recover)
            if alpha > 0.0 {
                out[at] = clamped_byte(r / covered / alpha);
                out[at + 1] = clamped_byte(g / covered / alpha);
                out[at + 2] = clamped_byte(b / covered / alpha);
            }
            out[at + 3] = clamped_byte(alpha * 255.0);
        }
    }
    RgbaImage::new(width as u32, height as u32, out).ok()
}

/// The picture fitted into the box (proportions kept); a picture that already fits is returned as it is, never enlarged.
pub fn scale_to_fit(image: &RgbaImage, tile: TileBox) -> Cow<'_, RgbaImage> {
    let (width, height) = fit_within(image.width(), image.height(), tile);
    // Already small enough: nothing to scale
    if width == image.width() && height == image.height() {
        return Cow::Borrowed(image);
    }
    // The target is at least 1x1 and no larger than the source, so building it cannot fail; the source stands in if it did
    match area_average(image, width as usize, height as usize) {
        Some(scaled) => Cow::Owned(scaled),
        None => Cow::Borrowed(image),
    }
}
