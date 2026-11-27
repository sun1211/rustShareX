//! Pixel helpers shared by the legacy effects 18..34: box blur, convolution, gradient fill and default values.
//!
//! Original: `SkiaImageHelpers.BoxBlur`, `ConvolutionMatrix`, `SkiaConvolutionMatrixManager`, `SkiaDrawing.Gradient`.
//! Ported from: `$TS image-effects/legacy/filters.ts` (`boxBlur`) and `color/{matrices,gradient}.ts`.

use crate::drawings::{DrawingHost, drawing_effects};
use crate::filters::common::{empty_image, new_image, to_byte};
use crate::helpers::{Gradient, GradientMode, read_pair};
use crate::{EffectContext, EffectError, ImageEffect, number_value, resolve_values};
use std::sync::Arc;
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value, read_json};

/// The editor drawing effect of an id, built with the host that supplies fonts to the text effects.
pub(super) fn editor_effect(host: &Arc<dyn DrawingHost>, id: &str) -> Option<Arc<dyn ImageEffect>> {
    drawing_effects(Arc::clone(host))
        .into_iter()
        .find(|e| e.id() == id)
}

/// Runs an editor effect over raw values mapped from the legacy properties (the picture stays if the effect is missing).
///
/// The legacy classes and the editor effects are the same ports of the original (`DrawImage`, `DrawParticles`,
/// `DrawCheckerboard`, `DrawText`, `DrawTextEx`); only the stored property names and forms differ.
pub(super) fn run_editor(
    effect: Option<&Arc<dyn ImageEffect>>,
    image: &RgbaImage,
    raw: &Object,
    context: &EffectContext,
) -> Result<RgbaImage, EffectError> {
    // Without the editor effect there is nothing to run
    let Some(effect) = effect else {
        return Ok(image.clone());
    };
    let values = resolve_values(effect.parameters(), Some(raw));
    effect.apply(image, &values, context)
}

/// A stored legacy `x, y` pair as the two integer raw values of the editor effect.
pub(super) fn put_pair(raw: &mut Object, values: &Object, key: &str, keys: [&str; 2], fallback: (f64, f64)) {
    let (x, y) = read_pair(values, key, fallback);
    raw.insert(keys[0], number_value(x.trunc()));
    raw.insert(keys[1], number_value(y.trunc()));
}

/// The stored default of a property written as JSON text (a malformed text would be a programming error: null).
pub(super) fn default_value(text: &str) -> Value {
    read_json(text).unwrap_or(Value::Null)
}

/// Original: `GradientInfo.Sort` is stable and ascending; the stops as `(location, colour)` for the shader.
fn sorted_stops(gradient: &Gradient) -> Vec<(f32, [f32; 4])> {
    let mut stops: Vec<(f32, [f32; 4])> = gradient
        .colors
        .iter()
        .map(|stop| {
            (
                // Skia takes the positions as single-precision fractions
                (stop.location / 100.0) as f32,
                [
                    f32::from(stop.color.r),
                    f32::from(stop.color.g),
                    f32::from(stop.color.b),
                    f32::from(stop.color.a),
                ],
            )
        })
        .collect();
    // `sort_by` is stable like the original's list sort
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    stops
}

/// The colour of a sorted stop list at a position of the gradient line (clamped beyond both ends).
fn color_at(stops: &[(f32, [f32; 4])], t: f32) -> [f32; 4] {
    // An empty gradient has no colour to return.
    let Some(first) = stops.first() else {
        // No stops: transparent
        return [0.0; 4];
    };
    // Before the first stop the first colour continues
    if t <= first.0 {
        return first.1;
    }
    // The first segment whose end lies beyond the position
    for pair in stops.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        // Equal positions make a hard step: the segment has no width
        if t < to.0 && to.0 > from.0 {
            let k = (t - from.0) / (to.0 - from.0);
            // Straight (unpremultiplied) interpolation of every channel
            // Interpolate each channel between the two surrounding stops.
            let mix = |i: usize| from.1[i] + (to.1[i] - from.1[i]) * k;
            // The first matching segment decides the colour.
            return [mix(0), mix(1), mix(2), mix(3)];
        }
    }
    // Beyond the last stop its colour continues
    stops.last().map_or([0.0; 4], |last| last.1)
}

/// The gradient painted over a `width` x `height` rectangle: the pixels of the original's Skia linear shader.
///
/// Zero stops give transparent pixels and one stop a solid colour; the line runs corner to corner, except Horizontal
/// (top right), Vertical (bottom left) and BackwardDiagonal (from the top right to the bottom left).
pub(super) fn gradient_pixels(
    width: usize,
    height: usize,
    gradient: &Gradient,
) -> Result<RgbaImage, EffectError> {
    let stops = sorted_stops(gradient);
    let (w, h) = (width as f32, height as f32);
    // 1. The line of the mode, from the default corner to corner
    let ((x0, y0), (x1, y1)) = match gradient.mode {
        GradientMode::Horizontal => ((0.0, 0.0), (w, 0.0)),
        GradientMode::Vertical => ((0.0, 0.0), (0.0, h)),
        GradientMode::ForwardDiagonal => ((0.0, 0.0), (w, h)),
        GradientMode::BackwardDiagonal => ((w, 0.0), (0.0, h)),
    };
    let (dx, dy) = (x1 - x0, y1 - y0);
    let length_squared = dx * dx + dy * dy;
    let mut data = Vec::with_capacity(width.saturating_mul(height).saturating_mul(4));
    // 2. Every pixel centre is projected onto the line
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // A degenerate line (an empty rectangle) has no direction
            let t = if length_squared > 0.0 {
                (((px - x0) * dx + (py - y0) * dy) / length_squared).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // Zero, one or many stops need different handling.
            let color = match stops.as_slice() {
                // One stop is a solid fill
                [(_, only)] => *only,
                _ => color_at(&stops, t),
            };
            // 3. Rounded to the nearest byte
            data.extend(color.map(|c| c.round().clamp(0.0, 255.0) as u8));
        }
    }
    new_image(width, height, data)
}

/// Original: `AddCanvas` — a transparent frame of `size` pixels around the picture.
pub(super) fn pad_transparent(image: &RgbaImage, size: usize) -> Result<RgbaImage, EffectError> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    let (new_w, new_h) = (w + size * 2, h + size * 2);
    let mut data = vec![0u8; new_w * new_h * 4];
    // Copy each source row into the padded canvas
    for (y, row) in image.data().chunks_exact(w.max(1) * 4).enumerate() {
        let start = ((y + size) * new_w + size) * 4;
        // Copy the row into the padded buffer when the target range exists.
        if let Some(target) = data.get_mut(start..start + row.len()) {
            target.copy_from_slice(row);
        }
    }
    new_image(new_w, new_h, data)
}

/// One running-sum pass along every row (`horizontal`) or column; each output is the integer average of its window.
fn box_blur_pass(data: &mut [u8], width: usize, height: usize, half: i64, horizontal: bool) {
    // Rows when blurring horizontally, columns otherwise.
    let (lines, length) = if horizontal {
        (height, width)
    } else {
        (width, height)
    };
    let mut next = vec![0u8; length * 4];
    // Every row (or column) is blurred on its own
    for line in 0..lines {
        // The byte index of position `p` along this line
        let index = |p: usize| {
            // Horizontal passes index along the row, vertical ones down the column.
            (if horizontal {
                line * width + p
            } else {
                p * width + line
            }) * 4
        };
        let (mut hits, mut sums) = (0i64, [0i64; 4]);
        // The window slides from `-half`, so the first outputs only see the pixels inside the picture
        for p in -half..length as i64 {
            let old = p - half - 1;
            // 1. The pixel that leaves the window on the left
            if old >= 0 {
                let i = index(old as usize);
                // Subtract each channel of the leaving pixel.
                for (c, sum) in sums.iter_mut().enumerate() {
                    *sum -= i64::from(data.get(i + c).copied().unwrap_or(0));
                }
                hits -= 1;
            }
            let new = p + half;
            // 2. The pixel that enters on the right
            if new < length as i64 {
                let i = index(new as usize);
                // Add each channel of the entering pixel.
                for (c, sum) in sums.iter_mut().enumerate() {
                    *sum += i64::from(data.get(i + c).copied().unwrap_or(0));
                }
                hits += 1;
            }
            // 3. Truncating integer average once the window overlaps the picture
            if p >= 0 && hits > 0 {
                // Average each channel of the window.
                for (c, sum) in sums.iter().enumerate() {
                    // Guard the output slot against the buffer bounds.
                    if let Some(slot) = next.get_mut(p as usize * 4 + c) {
                        *slot = (sum / hits) as u8;
                    }
                }
            }
        }
        // 4. Write the blurred line back
        for p in 0..length {
            let i = index(p);
            // Copy only when both the target and the averaged source exist.
            if let (Some(target), Some(source)) = (data.get_mut(i..i + 4), next.get(p * 4..p * 4 + 4)) {
                target.copy_from_slice(source);
            }
        }
    }
}

/// Original: `SkiaImageHelpers.BoxBlur(bmp, range)` — ranges of 1 or less change nothing and an even range becomes odd.
///
/// Two rounds of a horizontal then a vertical pass, all four channels.
pub(super) fn box_blur(image: &RgbaImage, range: i64) -> Result<RgbaImage, EffectError> {
    // A radius of 1 or less leaves the picture alone
    if range <= 1 {
        return Ok(image.clone());
    }
    // The window size must be odd so it centres on the pixel.
    let odd = if range % 2 == 0 { range + 1 } else { range };
    let (w, h) = (image.width() as usize, image.height() as usize);
    let mut data = image.data().to_vec();
    // Two rounds of horizontal then vertical approximate a smooth blur
    for _ in 0..2 {
        box_blur_pass(&mut data, w, h, odd / 2, true);
        box_blur_pass(&mut data, w, h, odd / 2, false);
    }
    new_image(w, h, data)
}

/// Original: `ConvolutionMatrix` — weights in row-major order, an offset and whether alpha takes part.
pub(super) struct Kernel {
    /// Columns.
    pub width: usize,
    /// Rows.
    pub height: usize,
    /// Row-major weights.
    pub values: Vec<f64>,
    /// Added to every sum before it is clamped.
    pub offset: f64,
    /// Only the Gaussian kernel blurs alpha; the others copy it.
    pub consider_alpha: bool,
}

impl Kernel {
    /// A 3x3 kernel with every cell `fill`.
    pub(super) fn filled(fill: f64) -> Self {
        Self {
            width: 3,
            height: 3,
            values: vec![fill; 9],
            offset: 0.0,
            consider_alpha: false,
        }
    }

    /// Sets the cell of a row and a column.
    pub(super) fn with_cell(mut self, row: usize, column: usize, value: f64) -> Self {
        // Ignore cells outside the matrix.
        if let Some(cell) = self.values.get_mut(row * self.width + column) {
            *cell = value;
        }
        self
    }
}

/// Original: `SkiaConvolutionMatrixManager.EdgeDetect` (offset 127).
pub(super) fn edge_detect_kernel() -> Kernel {
    Kernel {
        values: vec![-1.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        offset: 127.0,
        ..Kernel::filled(0.0)
    }
}

/// Original: `SkiaConvolutionMatrixManager.Emboss` (offset 127): the centre is 4, its four neighbours 0, the rest -1.
pub(super) fn emboss_kernel() -> Kernel {
    let mut kernel = Kernel::filled(-1.0)
        .with_cell(1, 1, 4.0)
        .with_cell(1, 0, 0.0)
        .with_cell(0, 1, 0.0)
        .with_cell(2, 1, 0.0)
        .with_cell(1, 2, 0.0);
    kernel.offset = 127.0;
    kernel
}

/// Original: `SkiaConvolutionMatrixManager.MeanRemoval(weight = 9)`.
pub(super) fn mean_removal_kernel() -> Kernel {
    let weight = 9.0;
    // The weights sum to the factor, so flat areas keep their value
    let factor = weight - 8.0;
    Kernel::filled(-1.0 / factor).with_cell(1, 1, weight / factor)
}

/// The Gaussian function of the original's `GaussianBlur` kernel.
fn gaussian(x: f64, sigma: f64) -> f64 {
    (1.0 / ((2.0 * std::f64::consts::PI).sqrt() * sigma)) * (-x * x / (2.0 * sigma * sigma)).exp()
}

/// Original: `ConvolutionMatrix.GaussianBlur(height, width, sigma)` — separable product normalised to sum 1, alpha included.
pub(super) fn gaussian_kernel(height: usize, width: usize, sigma: f64) -> Kernel {
    // The centre falls between cells for even sizes, hence the half-step midpoints
    let mid_x = (width as f64 - 1.0) / 2.0;
    let mid_y = (height as f64 - 1.0) / 2.0;
    let mut values = Vec::with_capacity(width * height);
    let mut sum = 0.0;
    // Each cell is the product of the horizontal and the vertical weight
    for y in 0..height {
        for x in 0..width {
            let weight = gaussian(x as f64 - mid_x, sigma) * gaussian(y as f64 - mid_y, sigma);
            values.push(weight);
            sum += weight;
        }
    }
    Kernel {
        width,
        height,
        // Normalised so the blur keeps the overall brightness
        values: values.into_iter().map(|v| v / sum).collect(),
        offset: 0.0,
        consider_alpha: true,
    }
}

/// Original: `ConvolutionMatrix.Apply`. Border pixels reuse the nearest edge pixel; sums are clamped to 0..255 and truncated.
pub(super) fn convolve(image: &RgbaImage, kernel: &Kernel) -> Result<RgbaImage, EffectError> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    // An empty picture has nothing to convolve
    if w == 0 || h == 0 {
        return empty_image(w, h);
    }
    let source = image.data();
    let mut out = vec![0u8; source.len()];
    // The kernel centre sits on the pixel being computed
    let origin_x = (kernel.width as i64 - 1) / 2;
    let origin_y = (kernel.height as i64 - 1) / 2;
    // Every pixel is computed independently from the source
    for y in 0..h {
        for x in 0..w {
            let mut sums = [0.0f64; 4];
            // 1. Weighted sum of the neighbourhood; coordinates clamp at the edges
            for fy in 0..kernel.height {
                let sy = (y as i64 + fy as i64 - origin_y).clamp(0, h as i64 - 1) as usize;
                // Walk the kernel columns for this row.
                for fx in 0..kernel.width {
                    let sx = (x as i64 + fx as i64 - origin_x).clamp(0, w as i64 - 1) as usize;
                    let weight = kernel.values.get(fy * kernel.width + fx).copied().unwrap_or(0.0);
                    let i = (sy * w + sx) * 4;
                    // Alpha takes part only for kernels that blur it
                    let channels = if kernel.consider_alpha { 4 } else { 3 };
                    // Accumulate the weighted channels.
                    for (c, sum) in sums.iter_mut().enumerate().take(channels) {
                        *sum += weight * f64::from(source.get(i + c).copied().unwrap_or(0));
                    }
                }
            }
            // 2. Offset, clamp and truncate (the original's `(byte)` cast); alpha is copied unless the kernel uses it
            let o = (y * w + x) * 4;
            // Finish each channel of this pixel.
            for (c, sum) in sums.iter().enumerate() {
                // Alpha is copied through when the kernel ignores it.
                let value = if c == 3 && !kernel.consider_alpha {
                    source.get(o + 3).copied().unwrap_or(0)
                } else {
                    to_byte((sum + kernel.offset).clamp(0.0, 255.0))
                };
                // Skip channels that fall outside the buffer.
                if let Some(slot) = out.get_mut(o + c) {
                    *slot = value;
                }
            }
        }
    }
    new_image(w, h, out)
}
