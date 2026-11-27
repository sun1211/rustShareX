//! Filter batch 1, part C: the canvas borders ArtDecoBorder, Border, BrickWallBorder and CelticKnotBorder.
//!
//! Original: `ImageEffects/Filters/{ArtDecoBorder, Border, BrickWallBorder, CelticKnotBorder}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/canvas-borders-a.ts`. The picture is placed inside a bigger canvas and the
//! decoration is painted around it with the raster engine.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use crate::error::EffectError;
use std::f64::consts::PI;
use std::sync::Arc;
use sx_raster::{Paint, Path, RgbaImage, StrokeCap, StrokeJoin};

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        art_deco_border(),
        border(),
        brick_wall_border(),
        celtic_knot_border(),
    ]
}

/// The colour with another alpha (SKColor.WithAlpha).
fn with_alpha(color: Px, alpha: f64) -> Px {
    Px { a: alpha, ..color }
}

/// A stroked paint with a width, cap and join.
fn line_paint(color: Px, width: f64, cap: StrokeCap, join: StrokeJoin) -> Paint {
    Paint {
        cap,
        join,
        ..stroke_paint(color, width)
    }
}

/// Original: DrawFanRow — fans of rays and an arc along the top or bottom edge.
#[allow(clippy::too_many_arguments)]
fn draw_fan_row(
    canvas: &mut Canvas,
    stroke: &Paint,
    fill: &Paint,
    (spacing, radius, rays): (f64, f64, i64),
    (start_x, center_y, end_x): (f64, f64, f64),
    flip: bool,
) -> Result<(), EffectError> {
    // Fans on the top edge open downwards, those on the bottom edge upwards
    let angle0 = if flip { 0.0 } else { PI };
    let mut cx = start_x;
    // One fan every `spacing` pixels
    while cx <= end_x {
        let mut path = Path::new();
        // The rays: from the fan center to points on the half circle
        for i in 0..=rays {
            let a = angle0 + (PI * i as f64) / rays as f64;
            path.move_to(cx, center_y);
            path.line_to(cx + a.cos() * radius, center_y + a.sin() * radius);
        }
        // The arc outline closes the fan
        path.arc_to(
            rect(cx - radius, center_y - radius, radius * 2.0, radius * 2.0),
            // The arc starts where the rays do
            if flip { 0.0 } else { 180.0 },
            180.0,
            true,
        );
        canvas.path(&path, fill)?;
        canvas.path(&path, stroke)?;
        cx += spacing;
    }
    Ok(())
}

/// Original: DrawFanColumn — the same along the left or right edge.
#[allow(clippy::too_many_arguments)]
fn draw_fan_column(
    canvas: &mut Canvas,
    stroke: &Paint,
    fill: &Paint,
    (spacing, radius, rays): (f64, f64, i64),
    (center_x, start_y, end_y): (f64, f64, f64),
    flip: bool,
) -> Result<(), EffectError> {
    // Fans point inwards: the rays start at 90 degrees on the left edge and at -90 on the right edge
    let angle0 = if flip { -PI / 2.0 } else { PI / 2.0 };
    let mut cy = start_y;
    // One fan every `spacing` pixels
    while cy <= end_y {
        let mut path = Path::new();
        // The rays
        for i in 0..=rays {
            let a = angle0 + (PI * i as f64) / rays as f64;
            path.move_to(center_x, cy);
            path.line_to(center_x + a.cos() * radius, cy + a.sin() * radius);
        }
        // The arc outline
        path.arc_to(
            rect(center_x - radius, cy - radius, radius * 2.0, radius * 2.0),
            // The arc starts where the rays do
            if flip { 270.0 } else { 90.0 },
            180.0,
            true,
        );
        canvas.path(&path, fill)?;
        canvas.path(&path, stroke)?;
        cy += spacing;
    }
    Ok(())
}

/// A diamond: the four points one `size` away from the center.
fn draw_corner_diamond(
    canvas: &mut Canvas,
    paint: &Paint,
    cx: f64,
    cy: f64,
    size: f64,
) -> Result<(), EffectError> {
    // Four points around the center joined into a closed shape
    let mut path = Path::new();
    path.move_to(cx, cy - size);
    path.line_to(cx + size, cy);
    path.line_to(cx, cy + size);
    path.line_to(cx - size, cy);
    path.close();
    canvas.path(&path, paint)
}

fn art_deco_border() -> Arc<dyn ImageEffect> {
    fx(
        "art_deco_border",
        "Art deco border",
        "trophy",
        "Adds a bold Art Deco border with geometric fan motifs, stepped lines, and metallic gold accents.",
        vec![
            inum("border_size", "Border size", 20.0, 300.0, 64.0),
            cparam("bg_color", "Background color", [15, 15, 25, 255]),
            cparam("accent_color", "Accent color", [212, 175, 55, 255]),
            fslider("fan_spacing", "Fan spacing", 30.0, 200.0, 80.0),
            islider("fan_rays", "Fan rays", 3.0, 12.0, 7.0),
            bparam("inner_lines", "Inner stepped lines", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 20.0, 300.0);
            let spacing = clamp(n(v, "fan_spacing"), 30.0, 200.0);
            let rays = clamp(n(v, "fan_rays"), 3.0, 12.0) as i64;
            let (bg, accent) = (col(v, "bg_color"), col(v, "accent_color"));
            let (img_w, img_h) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (img_w + border * 2.0, img_h + border * 2.0);
            let mut canvas = Canvas::new(new_w as usize, new_h as usize)?;
            canvas.clear(bg);
            let accent_paint = stroke_paint(accent, 1.5);
            let accent_fill = fill_paint(with_alpha(accent, 40.0));
            let fan = (spacing, border * 0.65, rays);
            // 1. Fans along the four edges
            draw_fan_row(
                &mut canvas,
                &accent_paint,
                &accent_fill,
                fan,
                (border, border * 0.5, new_w - border),
                false,
            )?;
            draw_fan_row(
                &mut canvas,
                &accent_paint,
                &accent_fill,
                fan,
                (border, new_h - border * 0.5, new_w - border),
                true,
            )?;
            draw_fan_column(
                &mut canvas,
                &accent_paint,
                &accent_fill,
                fan,
                (border * 0.5, border, new_h - border),
                false,
            )?;
            draw_fan_column(
                &mut canvas,
                &accent_paint,
                &accent_fill,
                fan,
                (new_w - border * 0.5, border, new_h - border),
                true,
            )?;
            // 2. Double outer line and the inner line around the picture
            let line = stroke_paint(accent, 2.0);
            canvas.rect(2.0, 2.0, new_w - 4.0, new_h - 4.0, &line)?;
            canvas.rect(6.0, 6.0, new_w - 12.0, new_h - 12.0, &line)?;
            canvas.rect(border - 2.0, border - 2.0, img_w + 4.0, img_h + 4.0, &line)?;
            // 3. Optional stepped hairlines at a quarter and three quarters of the border
            if b(v, "inner_lines") {
                let thin = stroke_paint(with_alpha(accent, 100.0), 1.0);
                let inset = border * 0.25;
                canvas.rect(inset, inset, new_w - inset * 2.0, new_h - inset * 2.0, &thin)?;
                let inset2 = border * 0.75;
                canvas.rect(inset2, inset2, new_w - inset2 * 2.0, new_h - inset2 * 2.0, &thin)?;
            }
            // 4. Corner diamonds, then the picture
            for (cx, cy) in [
                (4.0, 4.0),
                (new_w - 4.0, 4.0),
                (4.0, new_h - 4.0),
                (new_w - 4.0, new_h - 4.0),
            ] {
                draw_corner_diamond(&mut canvas, &accent_paint, cx, cy, border * 0.3)?;
            }
            canvas.draw_picture(image, border, border)?;
            canvas.finish()
        },
    )
}

/// Skia's dash effect on a closed rectangle contour (clockwise from the top-left corner): the "on" stretches as polylines
/// that keep the corners they span; a final stretch that reaches the end continues into the first one.
fn dashed_rectangle(left: f64, top: f64, w: f64, h: f64, intervals: &[f64]) -> Vec<Vec<(f64, f64)>> {
    let length = 2.0 * (w + h);
    // The contour corners as (distance, point), ending at the start point again
    let corners = [
        (0.0, (left, top)),
        (w, (left + w, top)),
        (w + h, (left + w, top + h)),
        (2.0 * w + h, (left, top + h)),
        (length, (left, top)),
    ];
    // The point at a distance along the contour
    let point_at = |d: f64| -> (f64, f64) {
        // The side the distance falls on, then the linear position inside it
        for pair in corners.windows(2) {
            let ((d0, p0), (d1, p1)) = (pair[0], pair[1]);
            // The first side whose end is at or beyond the distance holds the point
            if d <= d1 {
                let t = if d1 > d0 { (d - d0) / (d1 - d0) } else { 0.0 };
                return (p0.0 + (p1.0 - p0.0) * t, p0.1 + (p1.1 - p0.1) * t);
            }
        }
        (left, top)
    };
    // The polyline between two distances: both end points and every corner strictly between them
    let segment = |from: f64, to: f64| -> Vec<(f64, f64)> {
        let mut points = vec![point_at(from)];
        // Corners inside the stretch keep the turn
        for &(distance, point) in &corners {
            // Only corners strictly inside the stretch
            if distance > from && distance < to {
                points.push(point);
            }
        }
        points.push(point_at(to));
        points
    };
    let mut result: Vec<Vec<(f64, f64)>> = Vec::new();
    let (mut distance, mut index, mut skip_first) = (0.0, 0usize, true);
    let mut added_segment = false;
    // Walk the pattern around the contour; the first "on" stretch is held back to be appended at the end
    while distance < length {
        added_segment = false;
        let dash = intervals.get(index % intervals.len()).copied().unwrap_or(0.0);
        // Even entries are "on" stretches
        if index % 2 == 0 && !skip_first {
            added_segment = true;
            // A stretch with no extent draws nothing
            if distance + dash > distance {
                result.push(segment(distance, (distance + dash).min(length)));
            }
        }
        distance += dash;
        skip_first = false;
        index += 1;
        // A pattern without extent would never reach the end
        if dash <= 0.0 && intervals.iter().all(|d| *d <= 0.0) {
            break;
        }
    }
    let first = intervals.first().copied().unwrap_or(0.0);
    // The held-back first stretch: joined to the last one when that ended on the contour end, else on its own
    if first > 0.0 {
        let head = segment(0.0, first.min(length));
        // Continue the last stretch through the start point
        if added_segment {
            // The last stretch exists whenever the flag is set
            if let Some(last) = result.last_mut() {
                last.extend(head.into_iter().skip(1));
            }
        } else {
            result.push(head);
        }
    }
    result
}

fn border() -> Arc<dyn ImageEffect> {
    fx(
        "border",
        "Border",
        "frame",
        "Adds a border to the image.",
        vec![
            eparam(
                "type",
                "Type",
                "Outside",
                &[("Outside", "Outside"), ("Inside", "Inside")],
            ),
            islider("size", "Size", 1.0, 100.0, 5.0),
            eparam(
                "dash_style",
                "Dash style",
                "Solid",
                &[
                    ("Solid", "Solid"),
                    ("Dash", "Dash"),
                    ("Dot", "Dot"),
                    ("Dash Dot", "DashDot"),
                ],
            ),
            cparam("color", "Color", [0, 0, 0, 255]),
        ],
        |image, v, _| {
            let size = n(v, "size");
            // No border
            if size <= 0.0 {
                return Ok(image.clone());
            }
            let outside = s(v, "type") == "Outside";
            let (img_w, img_h) = (width_of(image) as f64, height_of(image) as f64);
            // An outside border grows the canvas; an inside one paints over the picture
            let (new_w, new_h) = if outside {
                (img_w + size * 2.0, img_h + size * 2.0)
            } else {
                (img_w, img_h)
            };
            // Dash lengths are multiples of the border size
            let intervals: Option<Vec<f64>> = match s(v, "dash_style").as_str() {
                "Dash" => Some(vec![size * 3.0, size]),
                "Dot" => Some(vec![size, size]),
                "DashDot" => Some(vec![size * 3.0, size, size, size]),
                _ => None,
            };
            let mut canvas = Canvas::new(new_w as usize, new_h as usize)?;
            // The picture is shifted by the border only when the canvas grew
            let offset = if outside { size } else { 0.0 };
            canvas.draw_picture(image, offset, offset)?;
            let paint = stroke_paint(col(v, "color"), size);
            let half = size / 2.0;
            // The stroke is centered on a rectangle inset by half its width, so it stays inside the canvas
            let (rect_w, rect_h) = (new_w - size, new_h - size);
            // Dashed styles draw the stretches, the solid style the plain rectangle
            match &intervals {
                // A dashed stroke is drawn stretch by stretch
                Some(intervals) => {
                    // Every "on" stretch becomes an open polyline of one combined path (like Skia's dash effect)
                    let mut path = Path::new();
                    // One subpath per stretch
                    for stretch in dashed_rectangle(half, half, rect_w, rect_h, intervals) {
                        // The first point starts the line, the others continue it
                        // Walk the stretch's points
                        for (index, (x, y)) in stretch.into_iter().enumerate() {
                            // The first point starts the subpath
                            if index == 0 {
                                path.move_to(x, y);
                            } else {
                                path.line_to(x, y);
                            }
                        }
                    }
                    canvas.path(&path, &paint)?;
                }
                // A solid stroke is the plain rectangle
                None => canvas.rect(half, half, rect_w, rect_h, &paint)?,
            }
            canvas.finish()
        },
    )
}

/// Seed of the brick colour variation.
const BRICK_SEED: i64 = 3271;

/// The brick wall pixels of the four bands around a picture of `image` size; the middle stays empty.
fn brick_wall_bands(
    image: &RgbaImage,
    border: f64,
    mortar_t: f64,
    (brick, mortar): (Px, Px),
    (color_var, bevel): (f64, f64),
) -> Result<RgbaImage, EffectError> {
    let (img_w, img_h) = (width_of(image), height_of(image));
    let b = border as usize;
    let (new_w, new_h) = (img_w + b * 2, img_h + b * 2);
    // A standard brick is about 2.4 times as wide as it is high
    let brick_h = (border * 0.45).max(mortar_t * 2.0 + 4.0);
    let brick_w = brick_h * 2.4;
    let mut data = vec![0u8; new_w * new_h * 4];
    // Paint the brick wall into the four bands around the picture
    for py in 0..new_h {
        let top_band = py < b;
        let bottom_band = py >= b + img_h;
        // Every column of this row
        for pxl in 0..new_w {
            let left_band = pxl < b;
            let right_band = pxl >= b + img_w;
            // The middle (picture area) stays empty
            if !top_band && !bottom_band && !left_band && !right_band {
                continue;
            }
            // Band coordinates: bricks run along the band, mirrored so they look continuous around the corners
            let (local_x, local_y) = if top_band {
                (pxl as f64, py as f64)
            } else if bottom_band {
                ((new_w - 1 - pxl) as f64, (new_h - 1 - py) as f64)
            } else if left_band {
                (py as f64, pxl as f64)
            } else {
                ((new_h - 1 - py) as f64, (new_w - 1 - pxl) as f64)
            };
            // Brick row and column; odd rows are shifted by half a brick
            let row = (local_y / brick_h).trunc() as i64;
            let row_frac = (local_y % brick_h) / brick_h;
            // Odd rows are shifted by half a brick
            let offset = if row % 2 == 0 { 0.0 } else { brick_w * 0.5 };
            let col_index = ((local_x + offset) / brick_w).trunc() as i64;
            let col_frac = ((local_x + offset) % brick_w) / brick_w;
            let mortar_frac_h = mortar_t / brick_h;
            let mortar_frac_w = mortar_t / brick_w;
            let at = py * new_w + pxl;
            // Mortar joints use the flat mortar color
            if row_frac < mortar_frac_h || col_frac < mortar_frac_w {
                put_pixel(&mut data, at, mortar);
                continue;
            }
            // Per-brick color variation, darker bevel near the joints, fine surface noise
            let var_hash = hash01(col_index, row ^ (row * 31 + BRICK_SEED), BRICK_SEED);
            let var_hash2 = hash01(col_index ^ (col_index * 13), row, BRICK_SEED ^ 0x5a);
            let red_var = (var_hash - 0.5) * color_var * 0.5;
            let green_var = (var_hash2 - 0.5) * color_var * 0.25;
            let bevel_frac = (row_frac - mortar_frac_h)
                .min(1.0 - row_frac)
                .min((col_frac - mortar_frac_w).min(1.0 - col_frac));
            // The bevel only darkens when it has some strength
            let bevel_shade = if bevel > 0.0 {
                (1.0 - smooth_step(0.0, 0.18, bevel_frac)) * bevel * 0.35
            } else {
                0.0
            };
            let surface_noise = hash01(
                (local_x * 2.0).trunc() as i64,
                (local_y * 2.0).trunc() as i64,
                BRICK_SEED ^ 0x99,
            ) * 0.08
                - 0.04;
            let r = brick.r / 255.0 + red_var + surface_noise - bevel_shade;
            let g = brick.g / 255.0 + green_var * 0.5 + surface_noise * 0.4 - bevel_shade;
            let bl = brick.b / 255.0 - red_var * 0.2 - bevel_shade;
            put_pixel(&mut data, at, px(r * 255.0, g * 255.0, bl * 255.0, 255.0));
        }
    }
    new_image(new_w, new_h, data)
}

fn brick_wall_border() -> Arc<dyn ImageEffect> {
    fx(
        "brick_wall_border",
        "Brick wall border",
        "brick_wall",
        "Adds a procedural brick wall texture border with mortar lines, shading, and color variation.",
        vec![
            inum("border_size", "Border size", 10.0, 300.0, 56.0),
            cparam("brick_color", "Brick color", [178, 90, 62, 255]),
            cparam("mortar_color", "Mortar color", [195, 188, 175, 255]),
            fslider("mortar_thickness", "Mortar thickness", 1.0, 20.0, 4.0),
            fslider("color_variation", "Color variation", 0.0, 100.0, 40.0),
            fslider("bevel_strength", "Bevel strength", 0.0, 100.0, 50.0),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 10.0, 300.0);
            let mortar_t = clamp(n(v, "mortar_thickness"), 1.0, 20.0);
            let color_var = clamp(n(v, "color_variation"), 0.0, 100.0) / 100.0;
            let bevel = clamp(n(v, "bevel_strength"), 0.0, 100.0) / 100.0;
            let mortar = col(v, "mortar_color");
            // 1. The brick wall in the four bands around the picture
            let wall = brick_wall_bands(
                image,
                border,
                mortar_t,
                (col(v, "brick_color"), mortar),
                (color_var, bevel),
            )?;
            // 2. The picture goes in the middle and a mortar line frames it (not anti-aliased)
            let mut canvas = Canvas::from_image(&wall)?;
            canvas.draw_picture(image, border, border)?;
            let line = Paint {
                anti_alias: false,
                ..stroke_paint(mortar, mortar_t)
            };
            canvas.rect(
                border - mortar_t * 0.5,
                border - mortar_t * 0.5,
                width_of(image) as f64 + mortar_t,
                height_of(image) as f64 + mortar_t,
                &line,
            )?;
            canvas.finish()
        },
    )
}

/// Original: DrawBandKnots — two sine strands per band, outlined first so the second appears to cross over.
fn draw_band_knots(
    canvas: &mut Canvas,
    (knot, outline): (&Paint, Option<&Paint>),
    (rx, ry, rw, rh): (f64, f64, f64, f64),
    horizontal: bool,
    cell_size: f64,
) -> Result<(), EffectError> {
    canvas.surface.save();
    canvas.surface.clip_rect(rect(rx, ry, rw, rh), true)?;
    // Horizontal bands run along x, vertical bands along y
    let primary_length = if horizontal { rw } else { rh };
    let mid = if horizontal { ry + rh * 0.5 } else { rx + rw * 0.5 };
    let amplitude = if horizontal { rh * 0.25 } else { rw * 0.25 };
    let num_cells = 2.max((primary_length / cell_size).trunc() as i64 + 1);
    let segments = num_cells * 8;
    let seg_length = primary_length / segments as f64;
    // Two strands half a period apart
    for strand in 0..2 {
        let phase = f64::from(strand) * PI;
        let mut path = Path::new();
        // Polyline along the band following the sine wave
        for step in 0..=segments {
            let along = step as f64 * seg_length;
            let wave = ((along / cell_size) * PI * 2.0 + phase).sin() * amplitude;
            // The wave runs across the band, the position along it
            let (x, y) = if horizontal {
                (rx + along, mid + wave)
            } else {
                (mid + wave, ry + along)
            };
            // The first point starts the line
            if step == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        // The outline first, so the next strand seems to pass over it
        if let Some(outline) = outline {
            canvas.path(&path, outline)?;
        }
        canvas.path(&path, knot)?;
    }
    canvas.surface.restore();
    Ok(())
}

fn celtic_knot_border() -> Arc<dyn ImageEffect> {
    fx(
        "celtic_knot_border",
        "Celtic knot border",
        "clover",
        "Adds an interweaving Celtic knot pattern border inspired by Insular art manuscripts.",
        vec![
            inum("border_size", "Border size", 16.0, 200.0, 52.0),
            cparam("knot_color", "Knot color", [180, 140, 60, 255]),
            cparam("bg_color", "Background color", [35, 55, 25, 255]),
            fslider("strand_width", "Strand width", 10.0, 80.0, 35.0),
            bparam("outline_strands", "Outline strands", true),
            bparam("inner_line", "Inner line", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 16.0, 200.0);
            let strand_fraction = clamp(n(v, "strand_width"), 10.0, 80.0) / 100.0;
            let (knot_color, bg_color) = (col(v, "knot_color"), col(v, "bg_color"));
            let (img_w, img_h) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (img_w + border * 2.0, img_h + border * 2.0);
            let mut canvas = Canvas::new(new_w as usize, new_h as usize)?;
            // 1. Background bands (top, bottom, left, right)
            let bg_paint = Paint {
                anti_alias: false,
                ..fill_paint(bg_color)
            };
            canvas.rect(0.0, 0.0, new_w, border, &bg_paint)?;
            canvas.rect(0.0, new_h - border, new_w, border, &bg_paint)?;
            canvas.rect(0.0, border, border, img_h, &bg_paint)?;
            canvas.rect(new_w - border, border, border, img_h, &bg_paint)?;
            // 2. Knots in every band; the outline color is the background darkened by 30 % (truncated, like the original)
            let strand_width = border * strand_fraction;
            let knot = line_paint(knot_color, strand_width, StrokeCap::Round, StrokeJoin::Round);
            let outline = b(v, "outline_strands").then(|| {
                let darker = |c: f64| (c * 0.7).trunc().max(0.0);
                line_paint(
                    px(
                        darker(bg_color.r),
                        darker(bg_color.g),
                        darker(bg_color.b),
                        bg_color.a,
                    ),
                    strand_width + 3.0,
                    StrokeCap::Round,
                    StrokeJoin::Round,
                )
            });
            let cell_size = border * 1.2;
            let paints = (&knot, outline.as_ref());
            draw_band_knots(&mut canvas, paints, (0.0, 0.0, new_w, border), true, cell_size)?;
            draw_band_knots(
                &mut canvas,
                paints,
                (0.0, new_h - border, new_w, border),
                true,
                cell_size,
            )?;
            draw_band_knots(
                &mut canvas,
                paints,
                (0.0, border, border, img_h),
                false,
                cell_size,
            )?;
            draw_band_knots(
                &mut canvas,
                paints,
                (new_w - border, border, border, img_h),
                false,
                cell_size,
            )?;
            // 3. The picture, the optional inner line, and the outer line
            canvas.draw_picture(image, border, border)?;
            // The inner line hugs the picture
            if b(v, "inner_line") {
                let inner = stroke_paint(knot_color, 2.5);
                canvas.rect(border - 1.25, border - 1.25, img_w + 2.5, img_h + 2.5, &inner)?;
            }
            let outer = stroke_paint(knot_color, 2.0);
            canvas.rect(1.0, 1.0, new_w - 2.0, new_h - 2.0, &outer)?;
            canvas.finish()
        },
    )
}
