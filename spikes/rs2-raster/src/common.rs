//! Shared pieces of the RS2 spike: the image type, deterministic inputs, the annotation scene and a pure-Rust blur.
//! Throwaway code (R0-11): spikes are exempt from the repository checks but keep the step comments.

use sx_test_support::images::Rgba;

/// Straight (non-premultiplied) RGBA8, row-major, like `RgbaImage` of `$TS`.
#[derive(Clone, Debug, PartialEq)]
pub struct Img {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

impl Img {
    /// A transparent image.
    pub fn blank(w: u32, h: u32) -> Img {
        Img { w, h, data: vec![0; (w as usize) * (h as usize) * 4] }
    }

    /// Converts to the harness type (the size is valid by construction).
    pub fn to_rgba(&self) -> Rgba {
        Rgba::new(self.w, self.h, self.data.clone()).expect("size matches data")
    }

    /// Converts from the harness type.
    pub fn from_rgba(r: &Rgba) -> Img {
        Img { w: r.width(), h: r.height(), data: r.data().to_vec() }
    }
}

/// Straight colour, channels 0..255; `a` is a float because `$TS` passes un-scaled alphas (see the gradient overlay).
#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8, a: f32) -> Color {
        Color { r, g, b, a }
    }
}

/// The 16x12 source of every oracle golden (`oracle/export` test): gradient, hard edge, transparent corner.
pub fn oracle_source() -> Img {
    let (w, h) = (16u32, 12u32);
    let mut data = vec![0u8; (w * h * 4) as usize];
    // Same formulas as `sourceImage()` of the exporter
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            data[i] = ((x * 17) & 255) as u8;
            data[i + 1] = ((y * 21) & 255) as u8;
            data[i + 2] = if x < 8 { 40 } else { 220 };
            data[i + 3] = if x < 2 && y < 2 { 0 } else { 255 };
        }
    }
    Img { w, h, data }
}

/// A screenshot-like picture of any size: smooth gradients, a grid of hard edges, 1 px noise, an opaque alpha channel.
pub fn synthetic(w: u32, h: u32) -> Img {
    let mut data = vec![0u8; (w as usize) * (h as usize) * 4];
    let mut seed = 12345u32;
    // Every pixel: gradient + grid lines + LCG noise
    for y in 0..h {
        for x in 0..w {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed >> 28) as i32;
            let i = ((y as usize) * (w as usize) + x as usize) * 4;
            let grid = if x % 64 == 0 || y % 64 == 0 { 60 } else { 0 };
            data[i] = ((x * 255 / w.max(1)) as i32 + noise + grid).clamp(0, 255) as u8;
            data[i + 1] = ((y * 255 / h.max(1)) as i32 + noise + grid).clamp(0, 255) as u8;
            data[i + 2] = (((x + y) * 255 / (w + h).max(1)) as i32 + noise).clamp(0, 255) as u8;
            data[i + 3] = 255;
        }
    }
    Img { w, h, data }
}

/// Premultiplies one straight pixel with Skia's rounding: `(c * a + 127) / 255` (`SkMulDiv255Round`).
pub fn premul_px(c: u8, a: u8) -> u8 {
    (((c as u32) * (a as u32) + 127) / 255) as u8
}

/// Un-premultiplies one channel like Skia (`round(c * 255 / a)`, clamped).
pub fn unpremul_px(c: u8, a: u8) -> u8 {
    // Transparent pixels have no colour
    if a == 0 {
        return 0;
    }
    (((c as u32) * 255 + (a as u32) / 2) / (a as u32)).min(255) as u8
}

// ---------------------------------------------------------------------------------------------------------------------
// Pure-Rust blur: the shipping shape of "blur" for an engine without an image-filter pipeline.

/// Gaussian kernel of radius `ceil(3 sigma)`, normalised (small sigma path of `$TS helpers/blur.ts`).
fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let radius = ((sigma * 3.0).ceil() as i32).max(1);
    let mut k: Vec<f32> = (-radius..=radius).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let sum: f32 = k.iter().sum();
    // Normalise so the weights add up to one
    k.iter_mut().for_each(|v| *v /= sum);
    k
}

/// One line of a 3-pass box blur with zero ("decal") samples outside `0..n`; `line` has `n` premultiplied samples
/// and the result has `n` samples too. The passes run on a copy padded by the total radius so energy leaving the
/// image is kept for the next pass (same as three passes with the combined kernel).
fn box3_line(line: &mut [f32], scratch: &mut Vec<f32>, size: usize) {
    let r = (size - 1) / 2;
    let pad = 3 * r;
    let n = line.len();
    let total = n + 2 * pad;
    scratch.clear();
    scratch.resize(total * 2, 0.0);
    let (a, b) = scratch.split_at_mut(total);
    a[pad..pad + n].copy_from_slice(line);
    let inv = 1.0 / size as f32;
    // Three sliding-window passes, ping-ponging between the two halves of the scratch buffer
    for pass in 0..3 {
        let (src, dst) = if pass % 2 == 0 { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
        let mut sum = 0.0f32;
        // Prime the window for position 0: samples 0..=r
        for s in src.iter().take(r + 1) {
            sum += *s;
        }
        // Slide: add the sample entering on the right, drop the one leaving on the left
        for i in 0..total {
            dst[i] = sum * inv;
            let enter = i + r + 1;
            if enter < total {
                sum += src[enter];
            }
            if i >= r {
                sum -= src[i - r];
            }
        }
    }
    // Three passes end in `b` (0:a→b, 1:b→a, 2:a→b)
    line.copy_from_slice(&b[pad..pad + n]);
}

/// Exact Gaussian along one line with zero samples outside.
fn gauss_line(line: &[f32], out: &mut [f32], k: &[f32]) {
    let r = (k.len() as i32 - 1) / 2;
    let n = line.len() as i32;
    // Every output sample is the weighted sum of the taps that fall inside the line
    for i in 0..n {
        let mut s = 0.0f32;
        for t in -r..=r {
            let at = i + t;
            if at >= 0 && at < n {
                s += line[at as usize] * k[(t + r) as usize];
            }
        }
        out[i as usize] = s;
    }
}

/// Blurs one axis of a premultiplied f32 RGBA buffer.
fn blur_axis(buf: &mut [f32], w: usize, h: usize, sigma: f32, horizontal: bool) {
    // No blur on this axis
    if sigma <= 0.0 {
        return;
    }
    let (len, lines) = if horizontal { (w, h) } else { (h, w) };
    let mut scratch = Vec::new();
    let mut tmp = vec![0.0f32; len];
    let mut col = vec![0.0f32; len];
    // Box width from the standard-deviation formula, forced odd so the window is centred
    let mut size = ((sigma * 3.0 * (2.0 * std::f32::consts::PI).sqrt() / 4.0 + 0.5).floor() as usize).max(1);
    if size % 2 == 0 {
        size += 1;
    }
    let kernel = gaussian_kernel(sigma);
    // Four channels, one line at a time
    for c in 0..4 {
        for line in 0..lines {
            // Gather the line (strided for columns)
            for i in 0..len {
                let idx = if horizontal { (line * w + i) * 4 + c } else { (i * w + line) * 4 + c };
                col[i] = buf[idx];
            }
            // Small sigma: exact kernel; otherwise three box passes
            if sigma < 2.0 {
                gauss_line(&col, &mut tmp, &kernel);
                col.copy_from_slice(&tmp);
            } else {
                box3_line(&mut col, &mut scratch, size);
            }
            for i in 0..len {
                let idx = if horizontal { (line * w + i) * 4 + c } else { (i * w + line) * 4 + c };
                buf[idx] = col[i];
            }
        }
    }
}

/// Premultiplied f32 working copy of a straight image (0..255 scale).
pub fn to_premul_f32(img: &Img) -> Vec<f32> {
    let mut out = vec![0.0f32; img.data.len()];
    // alpha first, colours scaled by it
    for (o, p) in out.chunks_exact_mut(4).zip(img.data.chunks_exact(4)) {
        let a = p[3] as f32 / 255.0;
        o[0] = p[0] as f32 * a;
        o[1] = p[1] as f32 * a;
        o[2] = p[2] as f32 * a;
        o[3] = p[3] as f32;
    }
    out
}

/// Straight bytes from a premultiplied f32 buffer (Skia rounding: round to the nearest premultiplied byte first).
pub fn from_premul_f32(buf: &[f32], w: u32, h: u32) -> Img {
    let mut data = vec![0u8; buf.len()];
    for (o, p) in data.chunks_exact_mut(4).zip(buf.chunks_exact(4)) {
        let a = p[3].round().clamp(0.0, 255.0) as u8;
        // Fully transparent result has no colour
        if a == 0 {
            continue;
        }
        o[0] = unpremul_px(p[0].round().clamp(0.0, 255.0) as u8, a);
        o[1] = unpremul_px(p[1].round().clamp(0.0, 255.0) as u8, a);
        o[2] = unpremul_px(p[2].round().clamp(0.0, 255.0) as u8, a);
        o[3] = a;
    }
    Img { w, h, data }
}

/// Gaussian blur with decal edges on a premultiplied f32 buffer, in place.
pub fn blur_premul_f32(buf: &mut [f32], w: u32, h: u32, sx: f32, sy: f32) {
    blur_axis(buf, w as usize, h as usize, sx, true);
    blur_axis(buf, w as usize, h as usize, sy, false);
}

/// The `$TS` `blurRgbaJs` in Rust: the engine-free blur.
pub fn blur_js(img: &Img, sx: f32, sy: f32) -> Img {
    let mut buf = to_premul_f32(img);
    blur_premul_f32(&mut buf, img.w, img.h, sx, sy);
    from_premul_f32(&buf, img.w, img.h)
}

/// `padClamped` of `$TS`: replicate the edge pixels by `pad`.
pub fn pad_clamped(img: &Img, pad: u32) -> Img {
    let (w, h) = (img.w + 2 * pad, img.h + 2 * pad);
    let mut data = vec![0u8; (w as usize) * (h as usize) * 4];
    // Every output pixel copies the nearest source pixel
    for y in 0..h {
        let sy = (y as i64 - pad as i64).clamp(0, img.h as i64 - 1) as usize;
        for x in 0..w {
            let sx = (x as i64 - pad as i64).clamp(0, img.w as i64 - 1) as usize;
            let from = (sy * img.w as usize + sx) * 4;
            let to = ((y as usize) * (w as usize) + x as usize) * 4;
            data[to..to + 4].copy_from_slice(&img.data[from..from + 4]);
        }
    }
    Img { w, h, data }
}

/// `cropPadding` of `$TS`.
pub fn crop_padding(img: &Img, pad: u32) -> Img {
    let (w, h) = (img.w - 2 * pad, img.h - 2 * pad);
    let mut data = vec![0u8; (w as usize) * (h as usize) * 4];
    // Row by row
    for y in 0..h as usize {
        let from = ((y + pad as usize) * img.w as usize + pad as usize) * 4;
        data[y * w as usize * 4..(y + 1) * w as usize * 4].copy_from_slice(&img.data[from..from + w as usize * 4]);
    }
    Img { w, h, data }
}

// ---------------------------------------------------------------------------------------------------------------------
// The annotation scene (arrow with shadow, text with outline, magnify), generated deterministically.

/// One annotation of the 4K scene.
#[derive(Clone, Debug)]
pub enum Annotation {
    /// Arrow from `from` to `to` with a drop shadow.
    Arrow { from: (f32, f32), to: (f32, f32), width: f32 },
    /// Outlined text at a baseline origin.
    Text { x: f32, y: f32, text: String, size: f32 },
    /// Magnifier: a circle showing `zoom` times the image under `centre`.
    Magnify { centre: (f32, f32), radius: f32, zoom: f32 },
    /// Plain stroked rectangle.
    Rect { x: f32, y: f32, w: f32, h: f32 },
}

/// `count` annotations spread over a `w` x `h` canvas: 40 % arrows, 40 % text, 10 % magnifiers, 10 % rectangles.
pub fn scene(w: u32, h: u32, count: usize) -> Vec<Annotation> {
    let mut seed = 99u32;
    let mut rnd = move |max: f32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 * max
    };
    let mut out = Vec::new();
    // One annotation per slot, kind by slot index
    for i in 0..count {
        let (x, y) = (rnd(w as f32 - 600.0) + 300.0, rnd(h as f32 - 600.0) + 300.0);
        out.push(match i % 10 {
            0..=3 => Annotation::Arrow { from: (x, y), to: (x + rnd(300.0) - 150.0, y + rnd(300.0) + 40.0), width: 10.0 + rnd(8.0) },
            4..=7 => Annotation::Text { x, y, text: format!("Annotation {i}: Hello, ShareX"), size: 40.0 + rnd(24.0) },
            8 => Annotation::Magnify { centre: (x, y), radius: 120.0 + rnd(60.0), zoom: 2.0 },
            _ => Annotation::Rect { x, y, w: 200.0 + rnd(200.0), h: 100.0 + rnd(100.0) },
        });
    }
    out
}

/// Arrow outline as a polygon: shaft of `width` from `from` to the head base, then a triangular head.
pub fn arrow_polygon(from: (f32, f32), to: (f32, f32), width: f32) -> Vec<(f32, f32)> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let (ux, uy) = (dx / len, dy / len);
    // Normal to the direction
    let (nx, ny) = (-uy, ux);
    let head = (width * 3.0).min(len * 0.6);
    let half = width / 2.0;
    let base = (to.0 - ux * head, to.1 - uy * head);
    vec![
        (from.0 + nx * half, from.1 + ny * half),
        (base.0 + nx * half, base.1 + ny * half),
        (base.0 + nx * width * 1.5, base.1 + ny * width * 1.5),
        to,
        (base.0 - nx * width * 1.5, base.1 - ny * width * 1.5),
        (base.0 - nx * half, base.1 - ny * half),
        (from.0 - nx * half, from.1 - ny * half),
    ]
}

/// Font used by text probes: the macOS system Arial (the repository has no `assets/fonts` yet).
pub const FONT_PATH: &str = "/System/Library/Fonts/Supplemental/Arial.ttf";

/// Reads the probe font.
pub fn font_bytes() -> Vec<u8> {
    std::fs::read(FONT_PATH).expect("Arial.ttf is part of macOS")
}
