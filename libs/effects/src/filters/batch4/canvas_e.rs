//! Filter batch 4, part C (drawn with the raster engine): OrnateScrollBorder, Pointillism, PolaroidFrame, PopArtGrid, RainbowBorder,
//! Reflection, RetroSunset, Scanline, Shadow.
//!
//! Original: `ImageEffects/Filters/{OrnateScrollBorder, Pointillism, PolaroidFrame, PopArtGrid, RainbowBorder, Reflection, RetroSunset,
//! Scanline, Shadow}ImageEffect.cs`. Ported from: `$TS .../image-effects/filters/canvas-filters-e.ts`.
//!
//! Deviations: the effect context carries no font source yet, so the polaroid caption is not drawn (the goldens were exported without
//! a font too). The raster gradient has evenly spaced stops, so the retro sunset gradient uses 0, 1/3, 2/3, 1 instead of 0, 0.33, 0.66, 1.
//! The raster engine has no `modulate` blend mode: the pop art tint multiplies the colours and the alpha in plain code (same result).

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use crate::error::EffectError;
use crate::params::text_param;
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::{
    BlendMode, ColorFilter, Image, ImageFilter, Paint, PaintStyle, Path, RgbaImage, Sampling, Shader,
    StrokeCap, StrokeJoin, Surface, TileMode,
};

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        ornate_scroll_border(),
        pointillism(),
        polaroid_frame(),
        pop_art_grid(),
        rainbow_border(),
        reflection(),
        retro_sunset(),
        scanline(),
        shadow(),
    ]
}

/// A colour from byte numbers.
fn color(r: f64, g: f64, b: f64, a: f64) -> Rgba {
    rgba_of(px(r, g, b, a))
}

/// The same colour with another alpha (`SKColor.WithAlpha`).
fn with_alpha(c: Px, a: f64) -> Rgba {
    color(c.r, c.g, c.b, a)
}

/// A filled anti-aliased paint.
fn fill(c: Rgba) -> Paint {
    Paint {
        color: c,
        ..Paint::default()
    }
}

/// A stroked anti-aliased paint with round caps and joins.
fn round_stroke(c: Rgba, width: f64) -> Paint {
    Paint {
        color: c,
        style: PaintStyle::Stroke,
        stroke_width: width,
        cap: StrokeCap::Round,
        join: StrokeJoin::Round,
        ..Paint::default()
    }
}

/// A one pixel wide stroke without anti-aliasing (scan lines).
fn hard_line(c: Rgba) -> Paint {
    Paint {
        color: c,
        style: PaintStyle::Stroke,
        stroke_width: 1.0,
        anti_alias: false,
        ..Paint::default()
    }
}

/// A closed diamond outline (narrower than tall) with a small dot in its centre.
fn diamond(canvas: &mut Canvas, cx: f64, cy: f64, size: f64, paint: &Paint) -> Result<(), EffectError> {
    // The outline runs top, right, bottom, left; 0.55 makes it narrower than tall.
    let mut path = Path::new();
    path.move_to(cx, cy - size);
    path.line_to(cx + size * 0.55, cy);
    path.line_to(cx, cy + size);
    path.line_to(cx - size * 0.55, cy);
    path.close();
    canvas.path(&path, paint)?;
    canvas.circle(cx, cy, size * 0.18, paint)
}

/// One corner scroll: two spirals from the anchor, mirrored by the corner signs (0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right).
fn scroll(
    canvas: &mut Canvas,
    (ax, ay): (f64, f64),
    size: f64,
    corner: u8,
    paint: &Paint,
) -> Result<(), EffectError> {
    // Left corners (0, 2) point the horizontal direction right, right corners left.
    let sx = if corner == 0 || corner == 2 { 1.0 } else { -1.0 };
    // Top corners (0, 1) point the vertical direction down, bottom corners up.
    let sy = if corner == 0 || corner == 1 { 1.0 } else { -1.0 };
    // The arm that starts horizontally and curls down
    let mut horizontal = Path::new();
    horizontal.move_to(ax, ay);
    horizontal.cubic_to(
        ax + sx * size * 0.4,
        ay,
        ax + sx * size * 0.7,
        ay + sy * size * 0.2,
        ax + sx * size * 0.8,
        ay + sy * size * 0.5,
    );
    horizontal.cubic_to(
        ax + sx * size * 0.85,
        ay + sy * size * 0.7,
        ax + sx * size * 0.65,
        ay + sy * size * 0.85,
        ax + sx * size * 0.45,
        ay + sy * size * 0.75,
    );
    canvas.path(&horizontal, paint)?;
    // The arm that starts vertically and curls sideways
    let mut vertical = Path::new();
    vertical.move_to(ax, ay);
    vertical.cubic_to(
        ax,
        ay + sy * size * 0.4,
        ax + sx * size * 0.2,
        ay + sy * size * 0.7,
        ax + sx * size * 0.5,
        ay + sy * size * 0.8,
    );
    vertical.cubic_to(
        ax + sx * size * 0.7,
        ay + sy * size * 0.85,
        ax + sx * size * 0.85,
        ay + sy * size * 0.65,
        ax + sx * size * 0.75,
        ay + sy * size * 0.45,
    );
    canvas.path(&vertical, paint)
}

fn ornate_scroll_border() -> Arc<dyn ImageEffect> {
    fx(
        "ornate_scroll_border",
        "Ornate scroll border",
        "scroll",
        "Adds an elegant Victorian-style ornate border with decorative corner scrollwork and double-line detailing.",
        vec![
            inum("border_size", "Border size", 10.0, 200.0, 48.0),
            cparam("frame_color", "Frame color", [245, 240, 220, 255]),
            cparam("ornament_color", "Ornament color", [160, 130, 60, 255]),
            fslider("line_thickness", "Line thickness", 0.5, 6.0, 2.0),
            bparam("fill_background", "Fill background", true),
            bparam("shadow", "Shadow", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 10.0, 200.0);
            let line_thick = clamp(n(v, "line_thickness"), 0.5, 6.0);
            let ornament = rgba_of(col(v, "ornament_color"));
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let (w, h) = (iw + border * 2.0, ih + border * 2.0);
            let mut canvas = Canvas::new(w as usize, h as usize)?;
            // 1. Soft drop shadow of the picture, slightly down and right
            if b(v, "shadow") {
                let mut paint = fill(color(0.0, 0.0, 0.0, 40.0));
                paint.image_filter = Some(ImageFilter::blur(border * 0.18, border * 0.18, TileMode::Decal)?);
                canvas.rect(border + 3.0, border + 4.0, iw, ih, &paint)?;
            }
            // 2. Frame background
            if b(v, "fill_background") {
                canvas.rect(0.0, 0.0, w, h, &fill(rgba_of(col(v, "frame_color"))))?;
            }
            // 3. The picture with a faint inner shadow in its top-left corner
            canvas.draw_picture(image, border, border)?;
            let mut inner_shadow = fill(color(0.0, 0.0, 0.0, 255.0));
            inner_shadow.shader = Some(Shader::linear_gradient(
                point(border, border),
                point(border + border * 0.15, border + border * 0.15),
                &[color(0.0, 0.0, 0.0, 45.0), color(0.0, 0.0, 0.0, 0.0)],
            )?);
            canvas.rect(border, border, iw, ih, &inner_shadow)?;
            // 4. Four nested rectangles: the outer edge, 30 percent in, the thin middle line, 70 percent in
            let inset = border * 0.3;
            let mut lines = |inset: f64, width: f64| -> Result<(), EffectError> {
                canvas.rect(
                    inset,
                    inset,
                    w - inset * 2.0,
                    h - inset * 2.0,
                    &round_stroke(ornament, width),
                )
            };
            lines(line_thick / 2.0, line_thick)?;
            lines(inset, line_thick)?;
            lines(border * 0.7, line_thick)?;
            lines(border * 0.5, line_thick * 0.5)?;
            // 5. Diamond ornaments at the corners and the middle of each side
            let ornament_fill = fill(ornament);
            let size = (border * 0.35).min(18.0);
            // The four corners
            for (cx, cy) in [
                (inset, inset),
                (w - inset, inset),
                (inset, h - inset),
                (w - inset, h - inset),
            ] {
                diamond(&mut canvas, cx, cy, size, &ornament_fill)?;
            }
            let small = size * 0.65;
            // The middle of each side
            for (cx, cy) in [
                (w * 0.5, inset),
                (w * 0.5, h - inset),
                (inset, h * 0.5),
                (w - inset, h * 0.5),
            ] {
                diamond(&mut canvas, cx, cy, small, &ornament_fill)?;
            }
            // 6. Corner scrollwork
            let scroll_paint = round_stroke(ornament, line_thick * 0.9);
            let scroll_size = border * 0.4;
            let half = line_thick * 0.5;
            scroll(&mut canvas, (half, half), scroll_size, 0, &scroll_paint)?;
            scroll(&mut canvas, (w - half, half), scroll_size, 1, &scroll_paint)?;
            scroll(&mut canvas, (half, h - half), scroll_size, 2, &scroll_paint)?;
            scroll(&mut canvas, (w - half, h - half), scroll_size, 3, &scroll_paint)?;
            canvas.finish()
        },
    )
}

const POINT_SEED: i64 = 2026;

fn pointillism() -> Arc<dyn ImageEffect> {
    fx(
        "pointillism",
        "Pointillism",
        "circle_dot",
        "Renders the image as a pointillist painting with colored dots.",
        vec![
            islider("dot_size", "Dot size", 2.0, 24.0, 7.0),
            fslider("density", "Density", 10.0, 100.0, 72.0),
            fslider("jitter", "Jitter", 0.0, 100.0, 65.0),
            fslider("color_boost", "Color boost", 0.0, 100.0, 20.0),
            fslider("background_mix", "Background mix", 0.0, 100.0, 20.0),
        ],
        |image, v, _| {
            let dot_size = clamp(n(v, "dot_size"), 2.0, 24.0);
            let density = clamp(n(v, "density"), 10.0, 100.0) / 100.0;
            let jitter = clamp(n(v, "jitter"), 0.0, 100.0) / 100.0;
            let boost = clamp(n(v, "color_boost"), 0.0, 100.0) / 100.0;
            let background_mix = clamp(n(v, "background_mix"), 0.0, 100.0) / 100.0;
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let step = dot_size.max(2.0);
            let jitter_amount = jitter * step * 0.6;
            let mut canvas = Canvas::new(w, h)?;
            // A faint copy of the picture underneath, with the background mix as its alpha
            if background_mix > 0.0 {
                let faint = fill(color(255.0, 255.0, 255.0, clamp_to_byte(background_mix * 255.0)));
                canvas.draw_picture_with(image, 0.0, 0.0, &faint)?;
            }
            let step_px = step as usize;
            // One candidate dot per grid cell
            for gy in (0..h).step_by(step_px) {
                // Cells of the row
                for gx in (0..w).step_by(step_px) {
                    let cell_x = (gx as f64 / step).trunc() as i64;
                    let cell_y = (gy as f64 / step).trunc() as i64;
                    // Sparse: only cells below the density threshold get a dot
                    if hash01(cell_x, cell_y, POINT_SEED) > density {
                        continue;
                    }
                    let cx = clamp(
                        gx as f64
                            + step * 0.5
                            + (hash01(cell_x, cell_y, POINT_SEED ^ 111) * 2.0 - 1.0) * jitter_amount,
                        0.0,
                        w as f64 - 1.0,
                    );
                    let cy = clamp(
                        gy as f64
                            + step * 0.5
                            + (hash01(cell_x, cell_y, POINT_SEED ^ 257) * 2.0 - 1.0) * jitter_amount,
                        0.0,
                        h as f64 - 1.0,
                    );
                    let mut sample = bilinear_sample(image, cx, cy);
                    // Colour boost pushes the channels away from their mean
                    if boost > 0.0 {
                        let gray = (sample.r + sample.g + sample.b) / 3.0;
                        let factor = 1.0 + boost;
                        sample = px(
                            clamp_to_byte(gray + (sample.r - gray) * factor),
                            clamp_to_byte(gray + (sample.g - gray) * factor),
                            clamp_to_byte(gray + (sample.b - gray) * factor),
                            sample.a,
                        );
                    }
                    let radius =
                        (dot_size * 0.36 * (0.6 + hash01(cell_x, cell_y, POINT_SEED ^ 509) * 0.9)).max(1.0);
                    canvas.circle(cx, cy, radius, &fill(rgba_of(sample)))?;
                }
            }
            canvas.finish()
        },
    )
}

fn polaroid_frame() -> Arc<dyn ImageEffect> {
    fx(
        "polaroid_frame",
        "Polaroid frame",
        "camera",
        "Wraps the image in a Polaroid-style instant photo frame.",
        vec![
            islider("border_size", "Border size", 5.0, 100.0, 30.0),
            islider("bottom_size", "Bottom size", 20.0, 200.0, 80.0),
            fslider("rotation", "Rotation", -30.0, 30.0, 0.0),
            cparam("frame_color", "Frame color", [250, 249, 245, 255]),
            text_param("caption", "Caption", "", None),
            islider("shadow_size", "Shadow size", 0.0, 60.0, 15.0),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 5.0, 100.0);
            let bottom = clamp(n(v, "bottom_size"), 20.0, 200.0);
            let shadow_size = clamp(n(v, "shadow_size"), 0.0, 60.0);
            let rotation = clamp(n(v, "rotation"), -30.0, 30.0);
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let (card_w, card_h) = (iw + border * 2.0, ih + border + bottom);
            // The canvas has to hold the rotated card plus the shadow and a margin
            let radians = rotation.abs().to_radians();
            let rotated_w = (card_w * radians.cos() + card_h * radians.sin()).ceil();
            let rotated_h = (card_w * radians.sin() + card_h * radians.cos()).ceil();
            let canvas_w = rotated_w.max(card_w) + shadow_size * 2.0 + 20.0;
            let canvas_h = rotated_h.max(card_h) + shadow_size * 2.0 + 20.0;
            let mut canvas = Canvas::new(canvas_w as usize, canvas_h as usize)?;
            canvas.surface.save();
            canvas.surface.translate(canvas_w / 2.0, canvas_h / 2.0)?;
            canvas.surface.rotate(rotation)?;
            canvas.surface.translate(-card_w / 2.0, -card_h / 2.0)?;
            // 1. Shadow
            if shadow_size > 0.0 {
                let mut paint = fill(color(0.0, 0.0, 0.0, 50.0));
                paint.image_filter = Some(ImageFilter::blur(
                    shadow_size / 2.0,
                    shadow_size / 2.0,
                    TileMode::Decal,
                )?);
                canvas.rect(0.0, 0.0, card_w, card_h, &paint)?;
            }
            // 2. Card and its faint edge
            canvas.rect(0.0, 0.0, card_w, card_h, &fill(rgba_of(col(v, "frame_color"))))?;
            let edge = Paint {
                color: color(200.0, 198.0, 190.0, 255.0),
                style: PaintStyle::Stroke,
                ..Paint::default()
            };
            canvas.rect(0.0, 0.0, card_w, card_h, &edge)?;
            // 3. The picture with a thin inner outline
            canvas.draw_picture(image, border, border)?;
            let inner = Paint {
                color: color(180.0, 175.0, 165.0, 100.0),
                style: PaintStyle::Stroke,
                ..Paint::default()
            };
            canvas.rect(border, border, iw, ih, &inner)?;
            // 4. The caption needs a font from the host, which the context does not carry yet
            canvas.surface.restore();
            canvas.finish()
        },
    )
}

/// The gray (equal 0.33 weights) version of a picture as a raster image.
fn gray_image(image: &RgbaImage) -> Result<Image, EffectError> {
    // Draw the picture through an equal-weight gray colour matrix.
    let mut surface = Surface::new(image.width(), image.height())?;
    #[rustfmt::skip]
    let matrix = ColorFilter::matrix(&[
        0.33, 0.33, 0.33, 0.0, 0.0,
        0.33, 0.33, 0.33, 0.0, 0.0,
        0.33, 0.33, 0.33, 0.0, 0.0,
        0.0, 0.0, 0.0, 1.0, 0.0,
    ])?;
    let paint = Paint {
        color_filter: Some(matrix),
        ..Paint::default()
    };
    surface.draw_image(&Image::from_rgba(image)?, 0.0, 0.0, Some(&paint))?;
    Ok(surface.snapshot())
}

fn pop_art_grid() -> Arc<dyn ImageEffect> {
    fx(
        "pop_art_grid",
        "Pop art grid",
        "grid_2x2",
        "Creates an Andy Warhol-style 2×2 pop art grid with color variations.",
        vec![
            cparam("color1", "Color 1", [255, 50, 50, 255]),
            cparam("color2", "Color 2", [50, 200, 50, 255]),
            cparam("color3", "Color 3", [50, 50, 255, 255]),
            cparam("color4", "Color 4", [255, 200, 50, 255]),
            fslider("strength", "Color strength", 0.0, 100.0, 60.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            let (half_w, half_h) = (w / 2, h / 2);
            let tint_alpha = f64::from((255.0 * clamp(n(v, "strength") / 100.0, 0.0, 1.0)).trunc() as u8);
            let tints = [
                col(v, "color1"),
                col(v, "color2"),
                col(v, "color3"),
                col(v, "color4"),
            ];
            let gray = gray_image(image)?;
            let mut surface = Surface::new(w as u32, h as u32)?;
            let cells = [
                (0, 0, half_w, half_h),
                (half_w, 0, w - half_w, half_h),
                (0, half_h, half_w, h - half_h),
                (half_w, half_h, w - half_w, h - half_h),
            ];
            // The gray picture scaled into each quarter
            for (cx, cy, cw, ch) in cells {
                // An empty quarter shows nothing
                if cw == 0 || ch == 0 {
                    continue;
                }
                surface.draw_image_rect(
                    &gray,
                    rect(0.0, 0.0, w as f64, h as f64),
                    rect(cx as f64, cy as f64, cw as f64, ch as f64),
                    Sampling::Nearest,
                    None,
                )?;
            }
            let drawn = surface.read_rgba()?;
            // Modulate with the quarter's tint: colours multiply, the alpha is scaled by the tint alpha
            map_pixels(&drawn, |c, p| {
                let (x, y) = (p % w, p / w);
                let tint = tints[usize::from(x >= half_w) + 2 * usize::from(y >= half_h)];
                let alpha = (c.a * tint_alpha / 255.0).round();
                // A fully transparent result has no colour (the engine stores premultiplied pixels)
                if alpha <= 0.0 {
                    return TRANSPARENT;
                }
                px(
                    c.r * tint.r / 255.0,
                    c.g * tint.g / 255.0,
                    c.b * tint.b / 255.0,
                    alpha,
                )
            })
        },
    )
}

fn rainbow_border() -> Arc<dyn ImageEffect> {
    fx(
        "rainbow_border",
        "Rainbow border",
        "rainbow",
        "Adds a vivid rainbow gradient border that cycles through the full color spectrum.",
        vec![
            inum("border_size", "Border size", 2.0, 300.0, 24.0),
            fslider("saturation", "Saturation", 0.0, 100.0, 100.0),
            fslider("brightness", "Brightness", 0.0, 100.0, 95.0),
            fslider("hue_offset", "Hue offset", 0.0, 360.0, 0.0),
            fslider("glow_strength", "Glow", 0.0, 100.0, 40.0),
            bparam("inner_line", "Inner line", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 2.0, 300.0);
            let sat = clamp(n(v, "saturation"), 0.0, 100.0);
            let brightness = clamp(n(v, "brightness"), 0.0, 100.0);
            let hue_offset = n(v, "hue_offset") % 360.0;
            let glow = clamp(n(v, "glow_strength"), 0.0, 100.0) / 100.0;
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (iw + border * 2.0, ih + border * 2.0);
            let total_perimeter = 2.0 * (new_w + new_h - 4.0);
            let bands = generate_image(new_w as usize, new_h as usize, |xu, yu| {
                let (x, y) = (xu as f64, yu as f64);
                // The picture area is not part of the frame
                if x >= border && x < border + iw && y >= border && y < border + ih {
                    return TRANSPARENT;
                }
                // Position along the outer perimeter (nearest outer edge, clockwise from the top-left) decides the hue
                let (dist_top, dist_bottom, dist_left, dist_right) = (y, new_h - 1.0 - y, x, new_w - 1.0 - x);
                let min_dist = dist_top.min(dist_bottom).min(dist_left).min(dist_right);
                // The nearest edge in the order top, right, bottom, left
                let along = if min_dist == dist_top {
                    x
                } else if min_dist == dist_right {
                    new_w + y
                } else if min_dist == dist_bottom {
                    new_w + new_h + (new_w - 1.0 - x)
                } else {
                    new_w + new_h + (new_w - 1.0) + (new_h - 1.0 - y)
                };
                let hue = ((along / total_perimeter) * 360.0 + hue_offset) % 360.0;
                let clamp_x = (border + iw - 1.0).min(border.max(x));
                let clamp_y = (border + ih - 1.0).min(border.max(y));
                let cross_ratio = clamp(
                    ((x - clamp_x) * (x - clamp_x) + (y - clamp_y) * (y - clamp_y)).sqrt() / border,
                    0.0,
                    1.0,
                );
                // The outer part of the band gets a little darker for a glow look
                let brightness_scale = if glow > 0.0 {
                    1.0 - smooth_step(0.6, 1.0, cross_ratio) * glow * 0.5
                } else {
                    1.0
                };
                let [r, g, bl] =
                    hsv_to_rgb(hue / 360.0, sat / 100.0, (brightness * brightness_scale) / 100.0);
                px(
                    clamp_to_byte(r * 255.0),
                    clamp_to_byte(g * 255.0),
                    clamp_to_byte(bl * 255.0),
                    255.0,
                )
            })?;
            let mut canvas = Canvas::from_image(&bands)?;
            canvas.draw_picture(image, border, border)?;
            // Translucent white line around the picture
            if b(v, "inner_line") {
                let line = Paint {
                    color: color(255.0, 255.0, 255.0, 120.0),
                    style: PaintStyle::Stroke,
                    stroke_width: 1.5,
                    ..Paint::default()
                };
                canvas.rect(border - 0.75, border - 0.75, iw + 1.5, ih + 1.5, &line)?;
            }
            canvas.finish()
        },
    )
}

fn reflection() -> Arc<dyn ImageEffect> {
    fx(
        "reflection",
        "Reflection",
        "flip_vertical_2",
        "Adds a reflection to the bottom of the image.",
        vec![
            islider("percentage", "Percentage", 1.0, 100.0, 20.0),
            islider("max_alpha", "Max Alpha", 0.0, 255.0, 255.0),
            islider("min_alpha", "Min Alpha", 0.0, 255.0, 0.0),
            islider("offset", "Offset", 0.0, 100.0, 0.0),
            bparam("skew", "Skew", false),
            islider("skew_size", "Skew Size", 1.0, 100.0, 25.0),
        ],
        |image, v, _| {
            let percentage = n(v, "percentage");
            // No reflection
            if percentage <= 0.0 {
                return Ok(image.clone());
            }
            let offset = n(v, "offset");
            let skew_size = n(v, "skew_size");
            let skew = b(v, "skew") && skew_size > 0.0;
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let reflection_height = (ih * percentage / 100.0).trunc();
            let new_height = ih + offset + reflection_height;
            // A skewed reflection needs extra width for the slanted copy.
            let new_width = if skew {
                iw + (reflection_height * (skew_size / 100.0)).trunc()
            } else {
                iw
            };
            let mut canvas = Canvas::new(new_width as usize, new_height as usize)?;
            canvas.draw_picture(image, 0.0, 0.0)?;
            // Nothing to reflect (a very small picture)
            if reflection_height <= 0.0 {
                return canvas.finish();
            }
            // 1. The flipped bottom part of the picture on its own surface, faded out by a DstIn gradient mask
            let mut strip = Surface::new(width_of(image) as u32, reflection_height as u32)?;
            strip.save();
            strip.translate(0.0, ih)?;
            strip.scale(1.0, -1.0)?;
            strip.draw_image(&Image::from_rgba(image)?, 0.0, 0.0, None)?;
            strip.restore();
            let mask = Paint {
                shader: Some(Shader::linear_gradient(
                    point(0.0, 0.0),
                    point(0.0, reflection_height),
                    &[
                        color(255.0, 255.0, 255.0, n(v, "max_alpha")),
                        color(255.0, 255.0, 255.0, n(v, "min_alpha")),
                    ],
                )?),
                blend_mode: BlendMode::DstIn,
                ..Paint::default()
            };
            strip.draw_rect(rect(0.0, 0.0, iw, reflection_height), &mask)?;
            let reflected = strip.snapshot();
            // 2. Below the picture, optionally sheared sideways (x' = x + skew * y)
            canvas.surface.save();
            canvas.surface.translate(0.0, ih + offset)?;
            // Skew shifts lower rows to the right
            if skew {
                canvas
                    .surface
                    .concat([1.0, skew_size / 100.0, 0.0, 0.0, 1.0, 0.0])?;
            }
            canvas.surface.draw_image(&reflected, 0.0, 0.0, None)?;
            canvas.surface.restore();
            canvas.finish()
        },
    )
}

fn retro_sunset() -> Arc<dyn ImageEffect> {
    fx(
        "retro_sunset",
        "Retro sunset",
        "sunset",
        "Overlays retro 80s-style sunset gradient bands.",
        vec![
            fslider("strength", "Strength", 0.0, 100.0, 50.0),
            bparam("horizontal_lines", "Horizontal lines", true),
        ],
        |image, v, _| {
            let alpha = clamp(n(v, "strength") / 100.0, 0.0, 1.0);
            // No overlay
            if alpha <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let mut canvas = Canvas::from_image(image)?;
            // 1. Vertical purple to yellow gradient blended with the overlay mode
            let gradient_alpha = (200.0 * alpha).trunc();
            let mut paint = fill(color(0.0, 0.0, 0.0, 255.0));
            paint.shader = Some(Shader::linear_gradient(
                point(0.0, 0.0),
                point(0.0, h as f64),
                &[
                    color(120.0, 0.0, 180.0, gradient_alpha),
                    color(220.0, 20.0, 80.0, gradient_alpha),
                    color(255.0, 100.0, 0.0, gradient_alpha),
                    color(255.0, 200.0, 0.0, gradient_alpha),
                ],
            )?);
            paint.blend_mode = BlendMode::Overlay;
            canvas.rect(0.0, 0.0, w as f64, h as f64, &paint)?;
            // 2. Optional dark scan lines, one every `spacing` rows
            if b(v, "horizontal_lines") {
                let line = hard_line(color(0.0, 0.0, 0.0, (60.0 * alpha).trunc()));
                let spacing = 3.max(h / 80);
                // Every spacing-th row
                for y in (0..h).step_by(spacing) {
                    canvas.line(0.0, y as f64, w as f64, y as f64, &line)?;
                }
            }
            canvas.finish()
        },
    )
}

fn scanline() -> Arc<dyn ImageEffect> {
    fx(
        "scanline",
        "Scanlines",
        "scan_line",
        "Adds retro CRT-style horizontal scanlines.",
        vec![
            islider("spacing", "Line spacing", 2.0, 20.0, 4.0),
            fslider("opacity", "Opacity", 0.0, 100.0, 50.0),
        ],
        |image, v, _| {
            let alpha = clamp(n(v, "opacity") / 100.0, 0.0, 1.0);
            // Invisible lines
            if alpha <= 0.0 {
                return Ok(image.clone());
            }
            let step = (n(v, "spacing").max(2.0)) as usize;
            let mut canvas = Canvas::from_image(image)?;
            let line = hard_line(color(0.0, 0.0, 0.0, (255.0 * alpha).trunc()));
            // One black line every `step` rows
            for y in (0..height_of(image)).step_by(step) {
                canvas.line(0.0, y as f64, width_of(image) as f64, y as f64, &line)?;
            }
            canvas.finish()
        },
    )
}

fn shadow() -> Arc<dyn ImageEffect> {
    fx(
        "shadow",
        "Shadow",
        "cloud_moon",
        "Adds a drop shadow to the image.",
        vec![
            fslider("opacity", "Opacity", 0.0, 100.0, 80.0),
            islider("size", "Size", 0.0, 100.0, 20.0),
            inum("offset_x", "Offset X", -1000.0, 1000.0, 5.0),
            inum("offset_y", "Offset Y", -1000.0, 1000.0, 5.0),
            cparam("color", "Color", [0, 0, 0, 255]),
            bparam("auto_resize", "Auto resize", true),
        ],
        |image, v, _| {
            let size = n(v, "size");
            let (offset_x, offset_y) = (n(v, "offset_x"), n(v, "offset_y"));
            let auto_resize = b(v, "auto_resize");
            // The canvas grows by the blur size and the offset on the side the shadow falls on
            let (left, right, top, bottom) = if auto_resize {
                (
                    (-offset_x).max(0.0) + size,
                    offset_x.max(0.0) + size,
                    (-offset_y).max(0.0) + size,
                    offset_y.max(0.0) + size,
                )
            } else {
                (0.0, 0.0, 0.0, 0.0)
            };
            let shadow_color = with_alpha(col(v, "color"), (255.0 * n(v, "opacity") / 100.0).trunc());
            let mut canvas = Canvas::new(
                (width_of(image) as f64 + left + right) as usize,
                (height_of(image) as f64 + top + bottom) as usize,
            )?;
            // The shadow is the picture's shape filled with the shadow colour (src-in), blurred with sigma = size / 2
            let mut paint = Paint {
                color_filter: Some(ColorFilter::blend(shadow_color, BlendMode::SrcIn)),
                ..Paint::default()
            };
            // A zero size means no blur at all
            if size > 0.0 {
                paint.image_filter = Some(ImageFilter::blur(size / 2.0, size / 2.0, TileMode::Decal)?);
            }
            canvas.draw_picture_with(image, left + offset_x, top + offset_y, &paint)?;
            // The sharp picture on top
            canvas.draw_picture(image, left, top)?;
            canvas.finish()
        },
    )
}
