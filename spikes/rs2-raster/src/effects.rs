//! The effect cases of the spike, ported from `$TS` (`packages/core/src/features/image-effects/`) and run on both engines.

use crate::common::{Annotation, Img, blur_js, crop_padding, pad_clamped};

/// What the effects need from a raster engine: the operations `$TS` calls on `Raster`.
pub trait Engine {
    /// Engine name for reports.
    fn name(&self) -> &'static str;
    /// Gaussian blur, decal edges, straight RGBA in and out.
    fn blur(&mut self, img: &Img, sx: f32, sy: f32) -> Img;
    /// Tint + blur + offset + sharp picture on top (shadow and glow).
    fn shadow_glow(&mut self, img: &Img, out: (u32, u32), at: (i32, i32), shift: (i32, i32), sigma: f32, color: (u8, u8, u8, u8)) -> Img;
    /// Linear gradient drawn with the overlay blend mode.
    fn gradient_overlay(&mut self, img: &Img, p0: (f32, f32), p1: (f32, f32), c0: (u8, u8, u8, f32), c1: (u8, u8, u8, f32)) -> Img;
    /// Round-capped anti-aliased stroke.
    fn line(&mut self, img: &Img, a: (f32, f32), b: (f32, f32), color: (u8, u8, u8, u8), width: f32) -> Img;
    /// 4x5 colour matrix, offsets on the 0..1 scale.
    fn color_matrix(&mut self, img: &Img, m: &[f32; 20]) -> Img;
    /// Anti-aliased rounded-rectangle clip.
    fn rounded_corners(&mut self, img: &Img, radius: f32) -> Img;
    /// Nearest down/up sampling.
    fn pixelate(&mut self, img: &Img, size: u32) -> Img;
    /// Polygon filled with the picture (image shader, clamp).
    fn torn_polygon(&mut self, img: &Img, points: &[(f32, f32)], curved: bool) -> Img;
    /// Text box with background, border and text.
    fn text_watermark(&mut self, img: &Img, text: &str, size: f32) -> Img;
    /// Annotation renderers on top of `base`.
    fn scene(&mut self, base: &Img, anns: &[Annotation]) -> Img;
}

/// `blurredClamp` of `$TS`: edge-extended Gaussian; the exact-kernel path is shared by both engines (sigma < 2).
pub fn gaussian_blur<E: Engine + ?Sized>(e: &mut E, img: &Img, radius: f32) -> Img {
    // Tiny radius: nothing to blur
    if radius <= 0.01 {
        return img.clone();
    }
    let pad = ((radius * 2.0).ceil() as u32).max(2);
    let sigma = (radius / 3.0).max(0.001);
    let padded = pad_clamped(img, pad);
    // Below sigma 2 `$TS` blurs in TypeScript (exact kernel) for both backends
    let blurred = if sigma < 2.0 { blur_js(&padded, sigma, sigma) } else { e.blur(&padded, sigma, sigma) };
    crop_padding(&blurred, pad)
}

/// Parameters of shadow and glow.
#[derive(Clone, Copy)]
pub struct ShadowParams {
    pub size: i32,
    pub offset: (i32, i32),
    pub color: (u8, u8, u8),
    /// 0..255 byte alpha of the shadow colour.
    pub alpha: u8,
    pub auto_resize: bool,
    /// Blur sigma = size / divisor (shadow 2, glow 1).
    pub sigma_div: f32,
    /// Extra canvas padding on every side when auto-resizing (glow: the size; shadow: also the size).
    pub pad: i32,
}

/// Shadow / glow: grows the canvas, draws the tinted blurred copy then the picture.
pub fn shadow_or_glow<E: Engine + ?Sized>(e: &mut E, img: &Img, p: ShadowParams) -> Img {
    let (ox, oy) = p.offset;
    let (left, right, top, bottom) = if p.auto_resize {
        ((-ox).max(0) + p.pad, ox.max(0) + p.pad, (-oy).max(0) + p.pad, oy.max(0) + p.pad)
    } else {
        (0, 0, 0, 0)
    };
    let out = (img.w + (left + right) as u32, img.h + (top + bottom) as u32);
    e.shadow_glow(img, out, (left, top), (ox, oy), p.size as f32 / p.sigma_div, (p.color.0, p.color.1, p.color.2, p.alpha))
}

/// Gradient overlay with the `$TS` axis (through the centre, half a diagonal each way).
pub fn gradient_overlay_effect<E: Engine + ?Sized>(e: &mut E, img: &Img, c1: (u8, u8, u8), c2: (u8, u8, u8), angle: f32, opacity: f32) -> Img {
    let alpha = (opacity / 100.0).clamp(0.0, 1.0);
    // Fully transparent overlay returns the picture
    if alpha <= 0.0 {
        return img.clone();
    }
    let radians = (angle * std::f64::consts::PI as f32 / 180.0) as f32;
    let (w, h) = (img.w as f32, img.h as f32);
    let diagonal = (w * w + h * h).sqrt() / 2.0;
    let (cx, cy) = (w / 2.0, h / 2.0);
    // `$TS` passes the 0..1 opacity as a 0..255 alpha (an inherited quirk, kept for parity)
    e.gradient_overlay(
        img,
        (cx - radians.cos() * diagonal, cy - radians.sin() * diagonal),
        (cx + radians.cos() * diagonal, cy + radians.sin() * diagonal),
        (c1.0, c1.1, c1.2, alpha),
        (c2.0, c2.1, c2.2, alpha),
    )
}

/// Matrix keys min / max / default in the order of `matrixKeys` of `$TS`.
pub fn matrix_case(case: &str) -> [f32; 20] {
    let mut m = [0.0f32; 20];
    // Row-major 4x5: diagonal 1 by default
    for row in 0..4 {
        for col in 0..5 {
            let is_offset = col == 4;
            m[row * 5 + col] = match case {
                "min" => if is_offset { -255.0 } else { -5.0 },
                "max" => if is_offset { 255.0 } else { 5.0 },
                _ => if row == col { 1.0 } else { 0.0 },
            };
        }
    }
    m
}

/// One golden-backed case: `(effect, case)` → the image produced with engine `e`.
pub fn run_case<E: Engine + ?Sized>(e: &mut E, effect: &str, case: &str, src: &Img) -> Option<Img> {
    let black = (0u8, 0u8, 0u8);
    Some(match (effect, case) {
        // Gaussian blur: radius 15 default, 1 min, 200 max
        ("gaussian_blur", "default") => gaussian_blur(e, src, 15.0),
        ("gaussian_blur", "min") => gaussian_blur(e, src, 1.0),
        ("gaussian_blur", "max") => gaussian_blur(e, src, 200.0),
        // Shadow: opacity 80 %, size 20, offset 5/5, black
        ("shadow", "default") => shadow_or_glow(e, src, ShadowParams { size: 20, offset: (5, 5), color: black, alpha: 204, auto_resize: true, sigma_div: 2.0, pad: 20 }),
        ("shadow", "auto_resize=false") => shadow_or_glow(e, src, ShadowParams { size: 20, offset: (5, 5), color: black, alpha: 204, auto_resize: false, sigma_div: 2.0, pad: 20 }),
        ("shadow", "min") => shadow_or_glow(e, src, ShadowParams { size: 0, offset: (-1000, -1000), color: black, alpha: 0, auto_resize: true, sigma_div: 2.0, pad: 0 }),
        ("shadow", "max") => shadow_or_glow(e, src, ShadowParams { size: 100, offset: (1000, 1000), color: black, alpha: 255, auto_resize: true, sigma_div: 2.0, pad: 100 }),
        // Glow: size 20, strength 80 %, white
        ("glow", "default") => shadow_or_glow(e, src, ShadowParams { size: 20, offset: (0, 0), color: (255, 255, 255), alpha: 204, auto_resize: true, sigma_div: 1.0, pad: 20 }),
        ("glow", "auto_resize=false") => shadow_or_glow(e, src, ShadowParams { size: 20, offset: (0, 0), color: (255, 255, 255), alpha: 204, auto_resize: false, sigma_div: 1.0, pad: 20 }),
        ("glow", "min") => shadow_or_glow(e, src, ShadowParams { size: 1, offset: (-100, -100), color: (255, 255, 255), alpha: 2, auto_resize: true, sigma_div: 1.0, pad: 1 }),
        ("glow", "max") => shadow_or_glow(e, src, ShadowParams { size: 100, offset: (100, 100), color: (255, 255, 255), alpha: 255, auto_resize: true, sigma_div: 1.0, pad: 100 }),
        // Gradient overlay: default pink to blue, angle 0, opacity 50
        ("gradient_overlay", "default") => gradient_overlay_effect(e, src, (255, 0, 128), (0, 128, 255), 0.0, 50.0),
        ("gradient_overlay", "min") => gradient_overlay_effect(e, src, (255, 0, 128), (0, 128, 255), 0.0, 0.0),
        ("gradient_overlay", "max") => gradient_overlay_effect(e, src, (255, 0, 128), (0, 128, 255), 360.0, 100.0),
        // Line: white, thickness 4 default (0,0)-(200,0); min and max put both ends on one point
        ("draw_line", "default") => e.line(src, (0.0, 0.0), (200.0, 0.0), (255, 255, 255, 255), 4.0),
        ("draw_line", "min") => e.line(src, (-10000.0, -10000.0), (-10000.0, -10000.0), (255, 255, 255, 255), 0.5),
        ("draw_line", "max") => e.line(src, (10000.0, 10000.0), (10000.0, 10000.0), (255, 255, 255, 255), 100.0),
        // Colour matrix: identity, every entry at its minimum, at its maximum
        ("color_matrix", c) => e.color_matrix(src, &matrix_case(c)),
        // Rounded corners: radius 20, 0, 500
        ("rounded_corners", "default") => e.rounded_corners(src, 20.0),
        ("rounded_corners", "min") => src.clone(),
        ("rounded_corners", "max") => e.rounded_corners(src, 500.0),
        // Pixelate: size 10, 1 (identity), 200
        ("pixelate", "default") => e.pixelate(src, 10),
        ("pixelate", "min") => src.clone(),
        ("pixelate", "max") => e.pixelate(src, 200),
        _ => return None,
    })
}

/// Every golden-backed case of the spike.
pub const CASES: &[(&str, &str)] = &[
    ("gaussian_blur", "default"),
    ("gaussian_blur", "min"),
    ("gaussian_blur", "max"),
    ("shadow", "default"),
    ("shadow", "auto_resize=false"),
    ("shadow", "min"),
    ("shadow", "max"),
    ("glow", "default"),
    ("glow", "auto_resize=false"),
    ("glow", "min"),
    ("glow", "max"),
    ("gradient_overlay", "default"),
    ("gradient_overlay", "min"),
    ("gradient_overlay", "max"),
    ("draw_line", "default"),
    ("draw_line", "min"),
    ("draw_line", "max"),
    ("color_matrix", "default"),
    ("color_matrix", "min"),
    ("color_matrix", "max"),
    ("rounded_corners", "default"),
    ("rounded_corners", "min"),
    ("rounded_corners", "max"),
    ("pixelate", "default"),
    ("pixelate", "min"),
    ("pixelate", "max"),
];

#[cfg(feature = "skia")]
pub struct SkiaEngine {
    pub tf: skia_safe::Typeface,
}

#[cfg(feature = "skia")]
impl Engine for SkiaEngine {
    fn name(&self) -> &'static str {
        "skia-safe"
    }
    fn blur(&mut self, img: &Img, sx: f32, sy: f32) -> Img {
        crate::skia::blur(img, sx, sy)
    }
    fn shadow_glow(&mut self, img: &Img, out: (u32, u32), at: (i32, i32), shift: (i32, i32), sigma: f32, color: (u8, u8, u8, u8)) -> Img {
        crate::skia::shadow_glow(img, out, at, shift, sigma, color)
    }
    fn gradient_overlay(&mut self, img: &Img, p0: (f32, f32), p1: (f32, f32), c0: (u8, u8, u8, f32), c1: (u8, u8, u8, f32)) -> Img {
        crate::skia::gradient_overlay(img, p0, p1, c0, c1)
    }
    fn line(&mut self, img: &Img, a: (f32, f32), b: (f32, f32), color: (u8, u8, u8, u8), width: f32) -> Img {
        crate::skia::line(img, a, b, color, width)
    }
    fn color_matrix(&mut self, img: &Img, m: &[f32; 20]) -> Img {
        crate::skia::color_matrix(img, m)
    }
    fn rounded_corners(&mut self, img: &Img, radius: f32) -> Img {
        crate::skia::rounded_corners(img, radius)
    }
    fn pixelate(&mut self, img: &Img, size: u32) -> Img {
        crate::skia::pixelate(img, size)
    }
    fn torn_polygon(&mut self, img: &Img, points: &[(f32, f32)], curved: bool) -> Img {
        crate::skia::torn_polygon(img, points, curved)
    }
    fn text_watermark(&mut self, img: &Img, text: &str, size: f32) -> Img {
        crate::skia::text_watermark(img, &self.tf, text, size)
    }
    fn scene(&mut self, base: &Img, anns: &[Annotation]) -> Img {
        let image = crate::skia::image_of(base);
        let mut s = crate::skia::render_scene(&image, base.w, base.h, anns, &self.tf);
        crate::skia::read(&mut s, base.w, base.h)
    }
}

#[cfg(feature = "tiny")]
pub struct TinyEngine {
    pub text: crate::tiny::Text,
}

#[cfg(feature = "tiny")]
impl Engine for TinyEngine {
    fn name(&self) -> &'static str {
        "tiny-skia"
    }
    fn blur(&mut self, img: &Img, sx: f32, sy: f32) -> Img {
        crate::tiny::blur(img, sx, sy)
    }
    fn shadow_glow(&mut self, img: &Img, out: (u32, u32), at: (i32, i32), shift: (i32, i32), sigma: f32, color: (u8, u8, u8, u8)) -> Img {
        crate::tiny::shadow_glow(img, out, at, shift, sigma, color)
    }
    fn gradient_overlay(&mut self, img: &Img, p0: (f32, f32), p1: (f32, f32), c0: (u8, u8, u8, f32), c1: (u8, u8, u8, f32)) -> Img {
        crate::tiny::gradient_overlay(img, p0, p1, c0, c1)
    }
    fn line(&mut self, img: &Img, a: (f32, f32), b: (f32, f32), color: (u8, u8, u8, u8), width: f32) -> Img {
        crate::tiny::line(img, a, b, color, width)
    }
    fn color_matrix(&mut self, img: &Img, m: &[f32; 20]) -> Img {
        crate::tiny::color_matrix(img, m)
    }
    fn rounded_corners(&mut self, img: &Img, radius: f32) -> Img {
        crate::tiny::rounded_corners(img, radius)
    }
    fn pixelate(&mut self, img: &Img, size: u32) -> Img {
        crate::tiny::pixelate(img, size)
    }
    fn torn_polygon(&mut self, img: &Img, points: &[(f32, f32)], curved: bool) -> Img {
        crate::tiny::torn_polygon(img, points, curved)
    }
    fn text_watermark(&mut self, img: &Img, text: &str, size: f32) -> Img {
        crate::tiny::text_watermark(img, &mut self.text, text, size)
    }
    fn scene(&mut self, base: &Img, anns: &[Annotation]) -> Img {
        let pm = crate::tiny::pixmap_of(base);
        let out = crate::tiny::render_scene(&pm, anns, &mut self.text);
        crate::tiny::read(&out)
    }
}
