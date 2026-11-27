//! Filter batch 5, part D (drawn with the raster engine): StainedGlassBorder, StarfieldBorder, StripeOverlay, TornEdge,
//! TrianglePixelate, WaveEdge, Windows11, ZigZagBorder.
//!
//! Original: `ImageEffects/Filters/{StainedGlassBorder, StarfieldBorder, StripeOverlay, TornEdge, TrianglePixelate, WaveEdge,
//! Windows11, ZigZagBorder}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/canvas-filters-f.ts`.
//!
//! The effect context carries no font source yet, so the Windows 11 window draws no title, like the original without a font
//! (the golden exporter ran without a font as well).

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use crate::error::EffectError;
use crate::params::text_param;
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::{
    Image, ImageFilter, Paint, PaintStyle, Path, RgbaImage, Sampling, Shader, StrokeCap, TileMode,
};

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        stained_glass_border(),
        starfield_border(),
        stripe_overlay(),
        torn_edge(),
        triangle_pixelate(),
        wave_edge(),
        windows11_window(),
        zigzag_border(),
    ]
}

/// A colour from byte-range numbers (rounded and clamped).
fn color(r: f64, g: f64, b: f64, a: f64) -> Rgba {
    rgba_of(px(r, g, b, a))
}

/// The same colour with another alpha (`SKColor.WithAlpha`).
fn with_alpha(c: Px, a: f64) -> Rgba {
    color(c.r, c.g, c.b, a)
}

/// A fully opaque pixel colour.
fn opaque(r: f64, g: f64, b: f64) -> Px {
    px(r, g, b, 255.0)
}

/// A filled paint with a given colour and anti-aliasing.
fn fill(c: Rgba, anti_alias: bool) -> Paint {
    Paint {
        color: c,
        anti_alias,
        ..Paint::default()
    }
}

/// A stroked paint with a given colour, width and anti-aliasing.
fn stroke(c: Rgba, width: f64, anti_alias: bool) -> Paint {
    Paint {
        color: c,
        style: PaintStyle::Stroke,
        stroke_width: width,
        anti_alias,
        ..Paint::default()
    }
}

/// A picture the frame size with nothing in it.
fn blank_frame(image: &RgbaImage, border: usize) -> Result<Canvas, EffectError> {
    Canvas::new(width_of(image) + border * 2, height_of(image) + border * 2)
}

// ---------------------------------------------------------------------------------------------------------------------
// StainedGlassBorder

const JEWEL_HUES: [f64; 9] = [0.0, 30.0, 60.0, 120.0, 180.0, 210.0, 270.0, 300.0, 340.0];

/// The lead came colour.
fn lead() -> Px {
    opaque(14.0, 10.0, 8.0)
}

/// Original: LightenColor / DarkenColor — add or subtract a fixed amount per channel.
fn shift_color(c: Px, delta: f64) -> Px {
    px(
        clamp(c.r + delta, 0.0, 255.0),
        clamp(c.g + delta, 0.0, 255.0),
        clamp(c.b + delta, 0.0, 255.0),
        c.a,
    )
}

/// Original: DrawGlassPanel — a glow, a light-to-dark gradient fill and a specular highlight.
fn draw_glass_panel(
    canvas: &mut Canvas,
    (x1, y1, x2, y2): (f64, f64, f64, f64),
    base: Px,
    lead_t: f64,
    glow: bool,
) -> Result<(), EffectError> {
    let (w, h) = (x2 - x1, y2 - y1);
    // Too small to see
    if w < 1.0 || h < 1.0 {
        return Ok(());
    }
    // Glow bloom behind the glass
    if glow {
        let mut paint = fill(with_alpha(base, 60.0), true);
        paint.image_filter = Some(ImageFilter::blur(lead_t * 1.8, lead_t * 1.8, TileMode::Decal)?);
        canvas.rect(x1, y1, w, h, &paint)?;
    }
    // Glass fill, lit from the top-left
    let light = with_alpha(shift_color(base, (0.25f64 * 255.0).trunc()), 245.0);
    let dark = with_alpha(shift_color(base, -(0.15f64 * 255.0).trunc()), 235.0);
    let gradient = Shader::linear_gradient(point(x1, y1), point(x2, y2), &[light, dark])?;
    let mut glass = fill(light, true);
    glass.shader = Some(gradient);
    canvas.rect(x1, y1, w, h, &glass)?;
    // Specular highlight near the top-left corner
    let spec = Shader::radial_gradient(
        point(x1 + w * 0.2, y1 + h * 0.2),
        w.min(h) * 0.4,
        &[color(255.0, 255.0, 255.0, 90.0), color(0.0, 0.0, 0.0, 0.0)],
    )?;
    let mut spec_paint = fill(light, true);
    spec_paint.shader = Some(spec);
    canvas.rect(x1, y1, w, h, &spec_paint)
}

/// One band of glass panels; every panel gets a jewel hue and a slightly different width.
struct Band {
    /// Left, top, width and height of the band.
    area: (f64, f64, f64, f64),
    /// Panels run left to right (true) or top to bottom.
    horizontal: bool,
    /// Hash seed of the band.
    seed: i64,
}

/// Fills a band with rows of glass panels, clipped to the band.
fn glass_panels(
    canvas: &mut Canvas,
    band: &Band,
    panel_w: f64,
    lead_t: f64,
    brightness: f64,
    glow: bool,
) -> Result<(), EffectError> {
    let (rx, ry, rw, rh) = band.area;
    let seed = band.seed;
    // Horizontal bands run along the width, vertical ones along the height.
    let (primary_len, cross_len) = if band.horizontal { (rw, rh) } else { (rh, rw) };
    let rows = (cross_len / panel_w).max(1.0);
    let row_size = cross_len / rows;
    canvas.surface.save();
    canvas.surface.clip_rect(rect(rx, ry, rw, rh), true)?;
    let mut panel_index: i64 = 0;
    let mut cr = 0.0;
    // One row of panels across the band depth at a time
    while cr < rows {
        let cross_start = cr * row_size;
        let mut along = 0.0;
        // Panels along the row
        while along < primary_len {
            let length = panel_w * (0.65 + hash01(panel_index, seed, seed ^ 0x7f) * 0.75);
            let panel_end = (along + length).min(primary_len);
            let hue_index = (hash01(panel_index ^ (panel_index * 7), seed ^ 0x33, seed)
                * JEWEL_HUES.len() as f64)
                .trunc() as usize
                % JEWEL_HUES.len();
            let hue = JEWEL_HUES[hue_index];
            let saturation = 70.0 + hash01(panel_index, seed ^ 0x55, seed) * 30.0;
            let half = lead_t * 0.5;
            // Swap the endpoint axes for vertical bands.
            let (px1, py1, px2, py2) = if band.horizontal {
                (
                    rx + along + half,
                    ry + cross_start + half,
                    rx + panel_end - half,
                    ry + cross_start + row_size - half,
                )
            } else {
                (
                    rx + cross_start + half,
                    ry + along + half,
                    rx + cross_start + row_size - half,
                    ry + panel_end - half,
                )
            };
            // Panels thinner than a pixel are skipped
            if px2 > px1 + 1.0 && py2 > py1 + 1.0 {
                let [r, g, b] = hsv_to_rgb(hue / 360.0, saturation / 100.0, brightness / 100.0);
                let base = opaque(
                    clamp_to_byte(r * 255.0),
                    clamp_to_byte(g * 255.0),
                    clamp_to_byte(b * 255.0),
                );
                draw_glass_panel(canvas, (px1, py1, px2, py2), base, lead_t, glow)?;
            }
            along = panel_end;
            panel_index += 1;
        }
        cr += 1.0;
    }
    canvas.surface.restore();
    Ok(())
}

fn stained_glass_border() -> Arc<dyn ImageEffect> {
    fx(
        "stained_glass_border",
        "Stained glass border",
        "palette",
        "Adds a stained glass border with jewel-toned glass panels divided by dark lead came lines.",
        vec![
            inum("border_size", "Border size", 20.0, 300.0, 60.0),
            fslider("panel_width", "Panel width", 10.0, 120.0, 40.0),
            fslider("lead_thickness", "Lead thickness", 1.0, 12.0, 3.5),
            fslider("glass_brightness", "Glass brightness", 30.0, 100.0, 75.0),
            bparam("glow", "Glass glow", true),
            bparam("inner_line", "Inner line", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 20.0, 300.0);
            let panel_w = clamp(n(v, "panel_width"), 10.0, 120.0);
            let lead_t = clamp(n(v, "lead_thickness"), 1.0, 12.0);
            let brightness = clamp(n(v, "glass_brightness"), 30.0, 100.0);
            let glow = b(v, "glow");
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (iw + border * 2.0, ih + border * 2.0);
            let mut canvas = Canvas::new(new_w as usize, new_h as usize)?;
            // 1. The four bands in lead colour
            let lead_paint = fill(rgba_of(lead()), false);
            canvas.rect(0.0, 0.0, new_w, border, &lead_paint)?;
            canvas.rect(0.0, new_h - border, new_w, border, &lead_paint)?;
            canvas.rect(0.0, border, border, ih, &lead_paint)?;
            canvas.rect(new_w - border, border, border, ih, &lead_paint)?;
            // 2. Rows of glass panels in each band
            let bands = [
                Band {
                    area: (0.0, 0.0, new_w, border),
                    horizontal: true,
                    seed: 0x1a,
                },
                Band {
                    area: (0.0, new_h - border, new_w, border),
                    horizontal: true,
                    seed: 0x2b,
                },
                Band {
                    area: (0.0, border, border, ih),
                    horizontal: false,
                    seed: 0x3c,
                },
                Band {
                    area: (new_w - border, border, border, ih),
                    horizontal: false,
                    seed: 0x4d,
                },
            ];
            // Each band is filled on its own
            for band in &bands {
                glass_panels(&mut canvas, band, panel_w, lead_t, brightness, glow)?;
            }
            // 3. The picture and a thick lead line around it
            canvas.draw_picture(image, border, border)?;
            // Optional thick lead line around the picture
            if b(v, "inner_line") {
                canvas.rect(
                    border,
                    border,
                    iw,
                    ih,
                    &stroke(rgba_of(lead()), lead_t * 1.5, false),
                )?;
            }
            canvas.finish()
        },
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// StarfieldBorder

const STAR_SEED: i64 = 4207;

fn starfield_border() -> Arc<dyn ImageEffect> {
    fx(
        "starfield_border",
        "Starfield border",
        "orbit",
        "Adds a cosmic starfield border with scattered stars, nebula wisps, and subtle color tints.",
        vec![
            inum("border_size", "Border size", 12.0, 300.0, 60.0),
            cparam("bg_color", "Background color", [5, 5, 18, 255]),
            cparam("nebula_color", "Nebula tint", [40, 10, 80, 255]),
            fslider("star_density", "Star density", 10.0, 100.0, 65.0),
            fslider("nebula_intensity", "Nebula intensity", 0.0, 100.0, 45.0),
            bparam("bright_stars", "Bright star glow", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 12.0, 300.0);
            let star_dens = clamp(n(v, "star_density"), 10.0, 100.0) / 100.0;
            let nebula_str = clamp(n(v, "nebula_intensity"), 0.0, 100.0) / 100.0;
            let (bg, nebula) = (col(v, "bg_color"), col(v, "nebula_color"));
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (iw + border * 2.0, ih + border * 2.0);
            let nebula_scale = 0.012;
            // Pixels of the four bands; the picture area stays transparent
            let bands = generate_image(new_w as usize, new_h as usize, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                // The picture area is not part of the frame
                if xf >= border && xf < border + iw && yf >= border && yf < border + ih {
                    return TRANSPARENT;
                }
                let (mut r, mut g, mut bl) = (bg.r / 255.0, bg.g / 255.0, bg.b / 255.0);
                // Nebula: two slow noise fields tinted with the nebula colour
                let neb1 = fractal_noise(xf * nebula_scale, yf * nebula_scale, 4, 2.0, 0.5, STAR_SEED);
                let neb2 = fractal_noise(
                    xf * nebula_scale * 0.7 + 300.0,
                    yf * nebula_scale * 0.7 + 500.0,
                    3,
                    2.0,
                    0.5,
                    STAR_SEED ^ 0x33,
                );
                let neb_mask = clamp01((neb1 + 0.3) * 0.7) * nebula_str;
                let neb_mask2 = clamp01((neb2 + 0.2) * 0.5) * nebula_str * 0.5;
                r += (nebula.r / 255.0) * neb_mask + 0.1 * neb_mask2;
                g += (nebula.g / 255.0) * neb_mask + 0.15 * neb_mask2;
                bl += (nebula.b / 255.0) * neb_mask + 0.25 * neb_mask2;
                // Tiny faint stars: single pixels where a hash exceeds a high threshold
                let star_hash = hash01(x as i64, y as i64, STAR_SEED ^ 0xaa);
                let threshold = 1.0 - star_dens * 0.015;
                // Stars exist where the hash is above the threshold
                if star_hash > threshold {
                    let bright = ((star_hash - threshold) / (1.0 - threshold)).powi(2);
                    let hue_shift = hash01((x as i64) ^ 0x55, (y as i64) ^ 0x33, STAR_SEED ^ 0xbb);
                    r += bright * (0.7 + hue_shift * 0.3);
                    g += bright * (0.7 + (1.0 - hue_shift) * 0.3);
                    bl += bright * 0.9;
                }
                opaque(
                    clamp_to_byte(r * 255.0),
                    clamp_to_byte(g * 255.0),
                    clamp_to_byte(bl * 255.0),
                )
            })?;
            let mut canvas = Canvas::from_image(&bands)?;
            // Larger bright stars with a soft glow, only in the frame
            if b(v, "bright_stars") {
                let blur = ImageFilter::blur(3.0, 3.0, TileMode::Decal)?;
                let count = ((new_w + new_h) * 0.15 * star_dens).trunc() as i64;
                // One candidate star per index
                for i in 0..count {
                    let sx = hash01(i, 0, STAR_SEED ^ 0xde) * new_w;
                    let sy = hash01(0, i, STAR_SEED ^ 0xef) * new_h;
                    // Stars over the picture are skipped
                    if !(sx < border || sx >= border + iw || sy < border || sy >= border + ih) {
                        continue;
                    }
                    let brightness = hash01(i, i, STAR_SEED ^ 0xf1);
                    let size = 0.8 + brightness * 2.5;
                    let temp = hash01(i ^ 0x77, i ^ 0x99, STAR_SEED ^ 0xf2);
                    let (r, g, bl) = (
                        clamp_to_byte(200.0 + 55.0 * brightness),
                        clamp_to_byte(190.0 + 55.0 * brightness * (0.9 + temp * 0.1)),
                        clamp_to_byte(180.0 + 75.0 * brightness * (0.5 + temp * 0.5)),
                    );
                    let alpha = clamp_to_byte(160.0 + 95.0 * brightness);
                    let mut glow = fill(color(r, g, bl, (alpha / 2.0).trunc()), true);
                    glow.image_filter = Some(blur.clone());
                    canvas.circle(sx, sy, size * 2.5, &glow)?;
                    canvas.circle(sx, sy, size, &fill(color(r, g, bl, alpha), true))?;
                }
            }
            canvas.draw_picture(image, border, border)?;
            canvas.finish()
        },
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// StripeOverlay

fn stripe_overlay() -> Arc<dyn ImageEffect> {
    fx(
        "stripe_overlay",
        "Stripe overlay",
        "blinds",
        "Overlays diagonal stripes on the image.",
        vec![
            islider("width", "Stripe width", 2.0, 50.0, 10.0),
            islider("gap", "Gap width", 2.0, 50.0, 10.0),
            islider("angle", "Angle", 0.0, 180.0, 45.0),
            fslider("opacity", "Opacity", 0.0, 100.0, 40.0),
            cparam("color", "Color", [0, 0, 0, 255]),
        ],
        |image, v, _| {
            let alpha = clamp(n(v, "opacity") / 100.0, 0.0, 1.0);
            // Invisible stripes
            if alpha <= 0.0 {
                return Ok(image.clone());
            }
            let stripe_width = n(v, "width");
            let period = (stripe_width + n(v, "gap")).max(4.0);
            let (w, h) = (width_of(image) as f64, height_of(image) as f64);
            let c = col(v, "color");
            let diagonal = (w * w + h * h).sqrt();
            let count = (diagonal / period).trunc() as i64 + 2;
            let mut canvas = Canvas::from_image(image)?;
            let paint = fill(with_alpha(c, (c.a * alpha).trunc()), true);
            canvas.surface.save();
            // Rotate about the picture centre
            canvas.surface.translate(w / 2.0, h / 2.0)?;
            canvas.surface.rotate(n(v, "angle"))?;
            canvas.surface.translate(-w / 2.0, -h / 2.0)?;
            let (start_x, start_y) = (-diagonal / 2.0 + w / 2.0, -diagonal / 2.0 + h / 2.0);
            // Long thin rectangles side by side, rotated as a whole
            for i in 0..count {
                canvas.rect(
                    start_x + i as f64 * period,
                    start_y,
                    stripe_width,
                    diagonal * 2.0,
                    &paint,
                )?;
            }
            canvas.surface.restore();
            canvas.finish()
        },
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// TornEdge and WaveEdge (a polygon filled with the picture)

/// Draws the polygon `points` filled with the picture itself (image shader with clamped tiling), anti-aliased.
fn fill_polygon_with_picture(
    image: &RgbaImage,
    points: &[(f64, f64)],
    curved: bool,
) -> Result<RgbaImage, EffectError> {
    let mut canvas = Canvas::new(width_of(image), height_of(image))?;
    let shader = Shader::image(&Image::from_rgba(image)?, TileMode::Clamp, Sampling::Nearest)?;
    let paint = Paint {
        shader: Some(shader),
        ..Paint::default()
    };
    let mut path = Path::new();
    // An empty point list has nothing to draw
    if let (Some(first), Some(last)) = (points.first(), points.last()) {
        // Curved: quadratic curves through the edge midpoints with the polygon points as control points; otherwise straight segments
        if curved {
            path.move_to((last.0 + first.0) / 2.0, (last.1 + first.1) / 2.0);
            // Each point is the control point between two midpoints
            for (i, current) in points.iter().enumerate() {
                let next = points[(i + 1) % points.len()];
                path.quad_to(
                    current.0,
                    current.1,
                    (current.0 + next.0) / 2.0,
                    (current.1 + next.1) / 2.0,
                );
            }
        } else {
            path.move_to(first.0, first.1);
            // Straight edges
            for p in &points[1..] {
                path.line_to(p.0, p.1);
            }
        }
    }
    path.close();
    canvas.path(&path, &paint)?;
    canvas.finish()
}

fn torn_edge() -> Arc<dyn ImageEffect> {
    fx(
        "torn_edge",
        "Torn edge",
        "scissors_line_dashed",
        "Adds a torn edge border effect.",
        vec![
            islider("depth", "Depth", 1.0, 100.0, 20.0),
            islider("range", "Range", 1.0, 100.0, 20.0),
            bparam("top", "Top", true),
            bparam("right", "Right", true),
            bparam("bottom", "Bottom", true),
            bparam("left", "Left", true),
            bparam("curved", "Curved edges", false),
        ],
        |image, v, ctx| {
            let (depth, range) = (n(v, "depth"), n(v, "range"));
            let (top, right, bottom, left) = (b(v, "top"), b(v, "right"), b(v, "bottom"), b(v, "left"));
            // Nothing to tear
            if depth < 1.0 || range < 1.0 || (!top && !right && !bottom && !left) {
                return Ok(image.clone());
            }
            let (width, height) = (width_of(image) as f64, height_of(image) as f64);
            let horizontal_count = (width / range).trunc();
            let vertical_count = (height / range).trunc();
            // Too small to tear
            if horizontal_count < 2.0 && vertical_count < 2.0 {
                return Ok(image.clone());
            }
            let random = Rand::new(ctx);
            // Random.Next(0, depth + 1)
            let jitter = || (random.next() * (depth + 1.0)).floor();
            let mut points: Vec<(f64, f64)> = Vec::new();
            // Top edge, left to right (each torn edge needs room for at least two teeth); an untorn edge is a straight line
            if top && horizontal_count > 1.0 {
                let start_x = if left && vertical_count > 1.0 { depth } else { 0.0 };
                let end_x = if right && vertical_count > 1.0 {
                    width - depth
                } else {
                    width
                };
                let mut x = start_x;
                // One point per `range` along the top edge
                while x < end_x {
                    points.push((x, jitter()));
                    x += range;
                }
            } else {
                points.push((0.0, 0.0));
                points.push((width, 0.0));
            }
            // Right edge, top to bottom
            if right && vertical_count > 1.0 {
                let start_y = if top && horizontal_count > 1.0 { depth } else { 0.0 };
                let end_y = if bottom && horizontal_count > 1.0 {
                    height - depth
                } else {
                    height
                };
                let mut y = start_y;
                // One point per `range` down the right edge
                while y < end_y {
                    points.push((width - depth + jitter(), y));
                    y += range;
                }
            } else {
                points.push((width, 0.0));
                points.push((width, height));
            }
            // Bottom edge, right to left
            if bottom && horizontal_count > 1.0 {
                let start_x = if right && vertical_count > 1.0 {
                    width - depth
                } else {
                    width
                };
                // Only the first column starts the torn edge inset when several columns exist.
                let end_x = if left && vertical_count > 1.0 { depth } else { 0.0 };
                let mut x = start_x;
                // One point per `range` along the bottom edge, going left
                while x >= end_x {
                    points.push((x, height - depth + jitter()));
                    x -= range;
                }
            } else {
                points.push((width, height));
                points.push((0.0, height));
            }
            // Left edge, bottom to top
            if left && vertical_count > 1.0 {
                let start_y = if bottom && horizontal_count > 1.0 {
                    height - depth
                } else {
                    height
                };
                // Only the first row starts the torn edge inset when several rows exist.
                let end_y = if top && horizontal_count > 1.0 { depth } else { 0.0 };
                let mut y = start_y;
                // One point per `range` up the left edge
                while y >= end_y {
                    points.push((jitter(), y));
                    y -= range;
                }
            } else {
                points.push((0.0, height));
                points.push((0.0, 0.0));
            }
            // Drop consecutive duplicates
            let mut distinct: Vec<(f64, f64)> = Vec::new();
            // Compare each point with those before it to drop duplicates.
            for (i, p) in points.iter().enumerate() {
                // The first point always stays; later ones only when they differ from the previous one
                if i == 0 || *p != points[i - 1] {
                    distinct.push(*p);
                }
            }
            // A closing point equal to the first one is dropped
            if distinct.len() > 1 && distinct.last() == distinct.first() {
                distinct.pop();
            }
            // A polygon needs three points
            if distinct.len() <= 2 {
                return fill_polygon_with_picture(image, &[(0.0, 0.0), (0.0, 0.0)], false);
            }
            fill_polygon_with_picture(image, &distinct, b(v, "curved"))
        },
    )
}

fn wave_edge() -> Arc<dyn ImageEffect> {
    fx(
        "wave_edge",
        "Wave edge",
        "waves_ladder",
        "Adds a wavy edge to the image.",
        vec![
            islider("depth", "Depth", 1.0, 100.0, 15.0),
            islider("range", "Range", 1.0, 100.0, 20.0),
            bparam("top", "Top", true),
            bparam("right", "Right", true),
            bparam("bottom", "Bottom", true),
            bparam("left", "Left", true),
        ],
        |image, v, _| {
            let (depth, range) = (n(v, "depth"), n(v, "range"));
            let (top, right, bottom, left) = (b(v, "top"), b(v, "right"), b(v, "bottom"), b(v, "left"));
            // Nothing to wave
            if depth < 1.0 || range < 1.0 || (!top && !right && !bottom && !left) {
                return Ok(image.clone());
            }
            let (width, height) = (width_of(image) as f64, height_of(image) as f64);
            // An odd number of waves fits each side (at least one)
            let horizontal_waves = ((((width / range).trunc() + 1.0) / 2.0).trunc() * 2.0).max(2.0) - 1.0;
            let vertical_waves = ((((height / range).trunc() + 1.0) / 2.0).trunc() * 2.0).max(2.0) - 1.0;
            let horizontal_range = (width / horizontal_waves).trunc();
            let vertical_range = (height / vertical_waves).trunc();
            let step = (range / depth).trunc().clamp(1.0, 10.0);
            // Original: WaveFunction — a cosine half-wave scaled to the depth
            let wave = |t: f64, max: f64| (1.0 - (t * std::f64::consts::PI / max).cos()) * depth / 2.0;
            let mut points: Vec<(f64, f64)> = Vec::new();
            // Top edge, left to right
            if top {
                let start_x = if left { depth } else { 0.0 };
                let end_x = if right { width - depth } else { width };
                let mut x = start_x;
                // Points along the top wave
                while x < end_x {
                    points.push((x, wave(x, horizontal_range)));
                    x += step;
                }
                points.push((end_x, wave(end_x, horizontal_range)));
            } else {
                points.push((0.0, 0.0));
            }
            // Right edge, top to bottom
            if right {
                let start_y = if top { depth } else { 0.0 };
                let end_y = if bottom { height - depth } else { height };
                let mut y = start_y;
                // Points down the right wave
                while y < end_y {
                    points.push((width - depth + wave(y, vertical_range), y));
                    y += step;
                }
                points.push((width - depth + wave(end_y, vertical_range), end_y));
            } else {
                let last_y = points.last().map_or(0.0, |p| p.1);
                points.push((width, last_y));
            }
            // Bottom edge, right to left
            if bottom {
                let start_x = if right { width - depth } else { width };
                let end_x = if left { depth } else { 0.0 };
                let mut x = start_x;
                // Points along the bottom wave, going left
                while x >= end_x {
                    points.push((x, height - depth + wave(x, horizontal_range)));
                    x -= step;
                }
                points.push((end_x, height - depth + wave(end_x, horizontal_range)));
            } else {
                let last_x = points.last().map_or(0.0, |p| p.0);
                points.push((last_x, height));
            }
            // Left edge, bottom to top
            if left {
                let start_y = if bottom { height - depth } else { height };
                let end_y = if top { depth } else { 0.0 };
                let mut y = start_y;
                // Points up the left wave
                while y >= end_y {
                    points.push((wave(y, vertical_range), y));
                    y -= step;
                }
                points.push((wave(end_y, vertical_range), end_y));
            } else {
                let last_y = points.last().map_or(0.0, |p| p.1);
                points.push((0.0, last_y));
            }
            // Without a top edge the first point continues the left side
            if !top {
                let last_x = points.last().map_or(0.0, |p| p.0);
                points[0] = (last_x, 0.0);
            }
            // A polygon needs three points
            if points.len() <= 2 {
                return Ok(image.clone());
            }
            fill_polygon_with_picture(image, &points, false)
        },
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// TrianglePixelate

fn triangle_pixelate() -> Arc<dyn ImageEffect> {
    fx(
        "triangle_pixelate",
        "Triangle pixelate",
        "triangle",
        "Pixelates the image using triangular tiles.",
        vec![islider("size", "Size", 8.0, 100.0, 24.0)],
        |image, v, _| {
            let size = n(v, "size").max(8.0);
            let (w, h) = (width_of(image), height_of(image));
            let half = size / 2.0;
            let mut canvas = Canvas::new(w, h)?;
            let mut row: i64 = 0;
            // Rows of triangles half a tile high; every other cell is flipped so up and down triangles alternate
            while (row as f64) * half < h as f64 + size {
                let mut col: i64 = 0;
                // Columns of the row
                while (col as f64) * size < w as f64 + size {
                    let (x, y) = (col as f64 * size, row as f64 * half);
                    let flipped = (row + col) % 2 == 0;
                    // Alternate the triangle diagonal on a checkerboard.
                    let (p1, p2, p3) = if flipped {
                        ((x, y), (x + size, y), (x + size / 2.0, y + half))
                    } else {
                        ((x, y + half), (x + size, y + half), (x + size / 2.0, y))
                    };
                    // The tile takes the colour of the pixel at its centroid (clamped; the cast truncates)
                    let cx = clamp(((p1.0 + p2.0 + p3.0) / 3.0).trunc(), 0.0, w as f64 - 1.0) as usize;
                    let cy = clamp(((p1.1 + p2.1 + p3.1) / 3.0).trunc(), 0.0, h as f64 - 1.0) as usize;
                    let c = pixel_at(image, cy * w + cx);
                    let mut path = Path::new();
                    path.move_to(p1.0, p1.1)
                        .line_to(p2.0, p2.1)
                        .line_to(p3.0, p3.1)
                        .close();
                    canvas.path(&path, &fill(rgba_of(c), false))?;
                    col += 1;
                }
                row += 1;
            }
            canvas.finish()
        },
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// Windows11

const WIN_TITLE_BAR: f64 = 32.0;
const WIN_BUTTON_WIDTH: f64 = 46.0;
const WIN_BUTTON_HEIGHT: f64 = 32.0;

/// The glyph of a window control button.
#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Close,
    Maximize,
    Minimize,
}

/// One window control: its background and a 10 px icon.
fn window_button(
    canvas: &mut Canvas,
    (x, y): (f64, f64),
    background: Px,
    icon: Px,
    glyph: Glyph,
) -> Result<(), EffectError> {
    canvas.rect(
        x,
        y,
        WIN_BUTTON_WIDTH,
        WIN_BUTTON_HEIGHT,
        &fill(rgba_of(background), true),
    )?;
    let (cx, cy) = (x + WIN_BUTTON_WIDTH / 2.0, y + WIN_BUTTON_HEIGHT / 2.0);
    let mut pen = stroke(rgba_of(icon), 1.0, true);
    // The square keeps butt caps, the strokes are round
    pen.cap = if glyph == Glyph::Maximize {
        StrokeCap::Butt
    } else {
        StrokeCap::Round
    };
    // Icon: a cross, a square or a dash, 10 px in size
    match glyph {
        Glyph::Close => {
            canvas.line(cx - 5.0, cy - 5.0, cx + 5.0, cy + 5.0, &pen)?;
            canvas.line(cx + 5.0, cy - 5.0, cx - 5.0, cy + 5.0, &pen)
        }
        Glyph::Maximize => canvas.rect(cx - 5.0, cy - 5.0, 10.0, 10.0, &pen),
        Glyph::Minimize => canvas.line(cx - 5.0, cy, cx + 5.0, cy, &pen),
    }
}

fn windows11_window() -> Arc<dyn ImageEffect> {
    fx(
        "windows11_window",
        "Windows 11",
        "monitor",
        "Wraps the image in a Windows 11-style window frame with a title bar and window controls.",
        vec![
            text_param("title", "Title", "", None),
            islider("corner_radius", "Corner radius", 0.0, 16.0, 8.0),
            bparam("dark_mode", "Dark mode", false),
            islider("shadow_size", "Shadow size", 0.0, 60.0, 16.0),
            islider("padding", "Padding", 0.0, 100.0, 20.0),
        ],
        |image, v, _| {
            let corner = clamp(n(v, "corner_radius"), 0.0, 16.0);
            let shadow_size = clamp(n(v, "shadow_size"), 0.0, 60.0);
            let padding = clamp(n(v, "padding"), 0.0, 100.0);
            let dark = b(v, "dark_mode");
            let (window_w, window_h) = (width_of(image) as f64, WIN_TITLE_BAR + height_of(image) as f64);
            let total_w = window_w + padding * 2.0 + shadow_size * 2.0;
            let total_h = window_h + padding * 2.0 + shadow_size * 2.0;
            let (wx, wy) = (padding + shadow_size, padding + shadow_size);
            let mut canvas = Canvas::new(total_w as usize, total_h as usize)?;
            // 1. Soft shadow
            if shadow_size > 0.0 {
                let mut shadow = fill(color(0.0, 0.0, 0.0, 40.0), true);
                let sigma = shadow_size / 2.5;
                shadow.image_filter = Some(ImageFilter::blur(sigma, sigma, TileMode::Decal)?);
                canvas.round_rect(wx, wy, window_w, window_h, corner, &shadow)?;
            }
            // 2. Everything else is clipped to the rounded window
            let mut window_path = Path::new();
            window_path.add_round_rect(rect(wx, wy, window_w, window_h), corner, corner);
            canvas.surface.save();
            canvas.surface.clip_path(&window_path, true)?;
            // Dark and light themes use different title-bar colours.
            let bar_color = if dark {
                opaque(32.0, 32.0, 32.0)
            } else {
                opaque(243.0, 243.0, 243.0)
            };
            canvas.rect(wx, wy, window_w, WIN_TITLE_BAR, &fill(rgba_of(bar_color), true))?;
            // Dark and light themes use different separator colours.
            let rule = if dark {
                opaque(50.0, 50.0, 50.0)
            } else {
                opaque(229.0, 229.0, 229.0)
            };
            canvas.line(
                wx,
                wy + WIN_TITLE_BAR,
                wx + window_w,
                wy + WIN_TITLE_BAR,
                &stroke(rgba_of(rule), 1.0, true),
            )?;
            // 3. Window controls on the right: close (red), maximize and minimize
            let icon_color = if dark {
                opaque(200.0, 200.0, 200.0)
            } else {
                opaque(90.0, 90.0, 90.0)
            };
            let right = wx + window_w;
            window_button(
                &mut canvas,
                (right - WIN_BUTTON_WIDTH, wy),
                opaque(196.0, 43.0, 28.0),
                opaque(255.0, 255.0, 255.0),
                Glyph::Close,
            )?;
            window_button(
                &mut canvas,
                (right - WIN_BUTTON_WIDTH * 2.0, wy),
                bar_color,
                icon_color,
                Glyph::Maximize,
            )?;
            window_button(
                &mut canvas,
                (right - WIN_BUTTON_WIDTH * 3.0, wy),
                bar_color,
                icon_color,
                Glyph::Minimize,
            )?;
            // 4. The title text needs a font, which the context does not supply (see the module note)
            // 5. The picture below the title bar, then leave the clip
            canvas.draw_picture(image, wx, wy + WIN_TITLE_BAR)?;
            canvas.surface.restore();
            // 6. Window outline and, in light mode, a faint mica highlight along the top
            let outline = if dark {
                px(60.0, 60.0, 60.0, 160.0)
            } else {
                px(200.0, 200.0, 200.0, 160.0)
            };
            canvas.round_rect(
                wx,
                wy,
                window_w,
                window_h,
                corner,
                &stroke(rgba_of(outline), 1.0, true),
            )?;
            // The mica highlight exists in light mode only
            if !dark {
                let shader = Shader::linear_gradient(
                    point(wx, wy),
                    point(wx, wy + 2.0),
                    &[color(255.0, 255.0, 255.0, 80.0), color(255.0, 255.0, 255.0, 0.0)],
                )?;
                let mut mica = fill(color(0.0, 0.0, 0.0, 255.0), true);
                mica.shader = Some(shader);
                canvas.surface.save();
                canvas.surface.clip_path(&window_path, true)?;
                canvas.rect(wx, wy, window_w, 2.0, &mica)?;
                canvas.surface.restore();
            }
            canvas.finish()
        },
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// ZigZagBorder

/// The outline of the picture area with teeth pointing into it, walked clockwise from the top-left.
fn zigzag_path(border: f64, new_w: f64, new_h: f64, teeth_h: f64, teeth_w: f64) -> Path {
    let mut path = Path::new();
    let (left, top, right, bottom) = (border, border, new_w - border, new_h - border);
    path.move_to(left, top);
    let mut x = left;
    // Top: left to right, teeth point down
    while x < right {
        let next = (x + teeth_w).min(right);
        let mid = x + teeth_w * 0.5;
        // A full tooth needs its tip inside the edge
        if mid < right {
            path.line_to(mid, top + teeth_h);
        }
        path.line_to(next, top);
        x = next;
    }
    let mut y = top;
    // Right: top to bottom, teeth point left
    while y < bottom {
        let next = (y + teeth_w).min(bottom);
        let mid = y + teeth_w * 0.5;
        // A full tooth needs its tip before the end of the edge
        if mid < bottom {
            path.line_to(right - teeth_h, mid);
        }
        path.line_to(right, next);
        y = next;
    }
    x = right;
    // Bottom: right to left, teeth point up
    while x > left {
        let next = (x - teeth_w).max(left);
        let mid = x - teeth_w * 0.5;
        // A full tooth needs its tip before the end of the edge
        if mid > left {
            path.line_to(mid, bottom - teeth_h);
        }
        path.line_to(next, bottom);
        x = next;
    }
    y = bottom;
    // Left: bottom to top, teeth point right
    while y > top {
        let next = (y - teeth_w).max(top);
        let mid = y - teeth_w * 0.5;
        // A full tooth needs its tip before the end of the edge
        if mid > top {
            path.line_to(left + teeth_h, mid);
        }
        path.line_to(left, next);
        y = next;
    }
    path.close();
    path
}

fn zigzag_border() -> Arc<dyn ImageEffect> {
    fx(
        "zigzag_border",
        "Zigzag border",
        "waves",
        "Adds a border with decorative jagged zigzag inner teeth that bite into the image edges.",
        vec![
            inum("border_size", "Border size", 8.0, 200.0, 36.0),
            fslider("teeth_height", "Teeth height", 5.0, 80.0, 40.0),
            fslider("teeth_width", "Teeth width", 4.0, 80.0, 24.0),
            cparam("frame_color", "Frame color", [40, 40, 50, 255]),
            cparam("accent_color", "Accent color", [220, 180, 60, 255]),
            bparam("accent_stripe", "Accent stripe", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 8.0, 200.0);
            let teeth_h = clamp(n(v, "teeth_height"), 5.0, 80.0);
            let teeth_w = clamp(n(v, "teeth_width"), 4.0, 80.0);
            let (new_w, new_h) = (
                width_of(image) as f64 + border * 2.0,
                height_of(image) as f64 + border * 2.0,
            );
            let mut canvas = blank_frame(image, border as usize)?;
            // 1. The whole canvas in the frame colour
            canvas.clear(col(v, "frame_color"));
            // 2. The picture, clipped to the zigzag shape
            let shape = zigzag_path(border, new_w, new_h, teeth_h, teeth_w);
            canvas.surface.save();
            canvas.surface.clip_path(&shape, true)?;
            canvas.draw_picture(image, border, border)?;
            canvas.surface.restore();
            // 3. Accent stripe along the zigzag
            if b(v, "accent_stripe") {
                let accent = stroke(rgba_of(col(v, "accent_color")), (border * 0.1).max(2.0), true);
                canvas.path(&shape, &accent)?;
            }
            canvas.finish()
        },
    )
}
