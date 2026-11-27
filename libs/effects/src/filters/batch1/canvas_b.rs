//! Filter batch 1, part D: ChromeMetallicBorder, ChainLinkBorder, CircuitBoardBorder, ColorHalftone, CrimsonBorder, ASCIIArt.
//!
//! Original: `ImageEffects/Filters/{ChromeMetallicBorder, ChainLinkBorder, CircuitBoardBorder, ColorHalftone, CrimsonBorder,
//! ASCIIArt}ImageEffect.cs`. Ported from: `$TS .../image-effects/filters/canvas-filters-b.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use crate::error::EffectError;
use crate::params::text_param;
use std::sync::Arc;
use sx_raster::{BlendMode, ImageFilter, Paint, PaintStyle, Path, Shader, StrokeCap, StrokeJoin, TileMode};

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        chrome_metallic_border(),
        chain_link_border(),
        circuit_board_border(),
        color_halftone(),
        crimson_border(),
        ascii_art(),
    ]
}

/// The colour with another alpha (SKColor.WithAlpha).
fn with_alpha(color: Px, alpha: f64) -> Px {
    Px { a: alpha, ..color }
}

/// A stroked paint with round ends and the default (miter) joins.
fn round_stroke(color: Px, width: f64) -> Paint {
    Paint {
        cap: StrokeCap::Round,
        ..stroke_paint(color, width)
    }
}

/// A stroked paint with round ends and round joins.
fn round_join_stroke(color: Px, width: f64) -> Paint {
    Paint {
        cap: StrokeCap::Round,
        join: StrokeJoin::Round,
        ..stroke_paint(color, width)
    }
}

/// Chrome gradient stops (cross ratio 0..1 from outer to inner, value): the classic chrome banding.
const CHROME_STOPS: [(f64, f64); 9] = [
    (0.0, 0.15),
    (0.1, 0.8),
    (0.22, 0.48),
    (0.38, 0.12),
    (0.52, 0.72),
    (0.68, 0.9),
    (0.8, 0.55),
    (0.9, 0.22),
    (1.0, 0.35),
];

/// Original: EvaluateChromeGradient — piecewise linear through the stops, blended with mid gray by the reflectivity.
fn evaluate_chrome(t: f64, reflectivity: f64) -> f64 {
    // Find the segment that contains t
    for pair in CHROME_STOPS.windows(2) {
        let ((p0, v0), (p1, v1)) = (pair[0], pair[1]);
        // The first stop at or beyond t ends the search
        if t <= p1 {
            return lerp(0.5, lerp(v0, v1, (t - p0) / (p1 - p0)), reflectivity);
        }
    }
    0.5
}

fn chrome_metallic_border() -> Arc<dyn ImageEffect> {
    fx(
        "chrome_metallic_border",
        "Chrome metallic border",
        "sparkles",
        "Adds a shiny chrome metallic border with realistic specular highlights and reflections.",
        vec![
            inum("border_size", "Border size", 4.0, 300.0, 36.0),
            cparam("tint_color", "Tint color", [200, 205, 210, 255]),
            fslider("reflectivity", "Reflectivity", 0.0, 100.0, 80.0),
            fslider("bevel_strength", "Bevel strength", 0.0, 100.0, 70.0),
            bparam("inner_line", "Inner line", true),
            bparam("outer_line", "Outer line", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 4.0, 300.0);
            let reflectivity = clamp(n(v, "reflectivity"), 0.0, 100.0) / 100.0;
            let bevel = clamp(n(v, "bevel_strength"), 0.0, 100.0) / 100.0;
            let tint = col(v, "tint_color");
            let (img_w, img_h) = (width_of(image), height_of(image));
            let bsz = border as usize;
            let (new_w, new_h) = (img_w + bsz * 2, img_h + bsz * 2);
            // The tint is a ratio to a 200-gray base so the default tint keeps the stops' brightness
            let (t_r, t_g, t_b) = (tint.r / 200.0, tint.g / 200.0, tint.b / 200.0);
            let mut data = vec![0u8; new_w * new_h * 4];
            // Every canvas pixel of the four bands
            for y in 0..new_h {
                let inside_y = y >= bsz && y < bsz + img_h;
                // Every column of the row
                for x in 0..new_w {
                    let inside_x = x >= bsz && x < bsz + img_w;
                    // The picture area is not part of the frame
                    if inside_x && inside_y {
                        continue;
                    }
                    // Cross ratio: 0 at the inner edge, 1 at the outer edge
                    let clamp_x = x.clamp(bsz, bsz + img_w - 1) as f64;
                    let clamp_y = y.clamp(bsz, bsz + img_h - 1) as f64;
                    let (dx, dy) = (x as f64 - clamp_x, y as f64 - clamp_y);
                    let cross = clamp((dx * dx + dy * dy).sqrt() / border, 0.0, 1.0);
                    // Side variation: top brighter, bottom darker, left and right slightly different (corners have none)
                    let side = if inside_x && y < bsz {
                        bevel * 0.5
                    } else if inside_x && y >= bsz + img_h {
                        bevel * -0.4
                    } else if inside_y && x < bsz {
                        bevel * 0.2
                    } else if inside_y && x >= bsz + img_w {
                        bevel * -0.2
                    } else {
                        0.0
                    };
                    let brightness = clamp01(evaluate_chrome(cross, reflectivity) + side * 0.12) * 255.0;
                    put_pixel(
                        &mut data,
                        y * new_w + x,
                        px(brightness * t_r, brightness * t_g, brightness * t_b, 255.0),
                    );
                }
            }
            let mut canvas = Canvas::from_image(&new_image(new_w, new_h, data)?)?;
            canvas.draw_picture(image, border, border)?;
            // Dark hairline around the picture
            if b(v, "inner_line") {
                let paint = stroke_paint(px(40.0, 40.0, 45.0, 255.0), 1.0);
                canvas.rect(
                    border - 0.5,
                    border - 0.5,
                    img_w as f64 + 1.0,
                    img_h as f64 + 1.0,
                    &paint,
                )?;
            }
            // Darker line along the outer edge
            if b(v, "outer_line") {
                let paint = stroke_paint(px(20.0, 20.0, 22.0, 255.0), 1.5);
                canvas.rect(0.75, 0.75, new_w as f64 - 1.5, new_h as f64 - 1.5, &paint)?;
            }
            canvas.finish()
        },
    )
}

/// Original: LightenColor (ChainLink) — towards white, bytes via ClampToByte.
fn lighten_chain(c: Px, amount: f64) -> Px {
    let f = |v: f64| clamp_to_byte(v + (255.0 - v) * amount);
    px(f(c.r), f(c.g), f(c.b), c.a)
}

/// Original: DarkenColor (ChainLink) — towards black, bytes via ClampToByte.
fn darken_chain(c: Px, amount: f64) -> Px {
    let f = |v: f64| clamp_to_byte(v * (1.0 - amount));
    px(f(c.r), f(c.g), f(c.b), c.a)
}

/// A band of the chain-link frame: x, y, width, height.
type Band = (f64, f64, f64, f64);

/// Original: DrawChainMeshOnBand — a grid of diamonds clipped to one band of the frame.
fn draw_chain_mesh(
    canvas: &mut Canvas,
    (wire, highlight_paint): (&Paint, Option<&Paint>),
    cell: f64,
    (band_x, band_y, band_w, band_h): Band,
) -> Result<(), EffectError> {
    let half = cell * 0.5;
    canvas.surface.save();
    canvas
        .surface
        .clip_rect(rect(band_x, band_y, band_w, band_h), true)?;
    let (start_x, start_y) = (band_x - cell * 2.0, band_y - cell * 2.0);
    let (end_x, end_y) = (band_x + band_w + cell * 2.0, band_y + band_h + cell * 2.0);
    let mut y = start_y;
    // One row of diamonds per cell height; the extra margin covers the clipped partial diamonds
    while y <= end_y {
        let mut x = start_x;
        // One diamond per cell width
        while x <= end_x {
            let mut path = Path::new();
            path.move_to(x, y - half);
            path.line_to(x + half, y);
            path.line_to(x, y + half);
            path.line_to(x - half, y);
            path.line_to(x, y - half);
            canvas.path(&path, wire)?;
            // The upper two edges get a lighter line to look lit from the top
            if let Some(paint) = highlight_paint {
                let mut hl = Path::new();
                hl.move_to(x - half, y);
                hl.line_to(x, y - half);
                hl.line_to(x + half, y);
                canvas.path(&hl, paint)?;
            }
            x += cell;
        }
        y += cell;
    }
    canvas.surface.restore();
    Ok(())
}

fn chain_link_border() -> Arc<dyn ImageEffect> {
    fx(
        "chain_link_border",
        "Chain link border",
        "fence",
        "Adds a metallic chain-link fence border with interlocking wire loops and highlights.",
        vec![
            inum("border_size", "Border size", 16.0, 250.0, 52.0),
            cparam("wire_color", "Wire color", [170, 175, 180, 255]),
            cparam("bg_color", "Background color", [35, 40, 48, 255]),
            fslider("cell_size", "Cell size", 8.0, 60.0, 20.0),
            fslider("wire_width", "Wire width", 1.0, 8.0, 2.5),
            bparam("highlight", "Wire highlight", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 16.0, 250.0);
            let cell = clamp(n(v, "cell_size"), 8.0, 60.0);
            let wire_w = clamp(n(v, "wire_width"), 1.0, 8.0);
            let wire_color = col(v, "wire_color");
            let (img_w, img_h) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (img_w + border * 2.0, img_h + border * 2.0);
            let mut canvas = Canvas::new(new_w as usize, new_h as usize)?;
            canvas.clear(col(v, "bg_color"));
            let wire = round_stroke(wire_color, wire_w);
            let highlight = round_stroke(lighten_chain(wire_color, 0.4), wire_w * 0.5);
            let highlight = b(v, "highlight").then_some(&highlight);
            let paints = (&wire, highlight);
            // The four bands: top, bottom, left and right
            draw_chain_mesh(&mut canvas, paints, cell, (0.0, 0.0, new_w, border))?;
            draw_chain_mesh(&mut canvas, paints, cell, (0.0, border + img_h, new_w, border))?;
            draw_chain_mesh(&mut canvas, paints, cell, (0.0, border, border, img_h))?;
            draw_chain_mesh(&mut canvas, paints, cell, (border + img_w, border, border, img_h))?;
            // Darker outline around the picture, then the picture
            let outline = stroke_paint(darken_chain(wire_color, 0.3), wire_w * 1.5);
            canvas.rect(border - 1.0, border - 1.0, img_w + 2.0, img_h + 2.0, &outline)?;
            canvas.draw_picture(image, border, border)?;
            canvas.finish()
        },
    )
}

/// Seed of the circuit trace placement.
const CIRCUIT_SEED: i64 = 8157;

/// The paints and sizes shared by every circuit band.
struct CircuitKit {
    glow: Option<Paint>,
    trace: Paint,
    pad: Paint,
    hole: Paint,
    pad_radius: f64,
    grid_step: f64,
    density: f64,
}

/// Draws the traces of one band; the band is clipped so nothing spills over.
fn circuit_band(
    canvas: &mut Canvas,
    kit: &CircuitKit,
    (rx, ry, rw, rh): Band,
    horizontal: bool,
    seed: i64,
) -> Result<(), EffectError> {
    canvas.surface.save();
    canvas.surface.clip_rect(rect(rx, ry, rw, rh), true)?;
    // Horizontal bands run along x, vertical bands along y
    let primary_len = if horizontal { rw } else { rh };
    let cross_len = if horizontal { rh } else { rw };
    let traces = ((primary_len / kit.grid_step) * kit.density).trunc() as i64 + 1;
    // Maps (along, across) in band coordinates to a canvas point
    let place = |along: f64, across: f64| -> (f64, f64) {
        // Horizontal bands run along x, vertical bands along y
        if horizontal {
            (rx + along, ry + across)
        } else {
            (rx + across, ry + along)
        }
    };
    // One trace per iteration, placed by hashes of the index
    for i in 0..traces {
        let along = hash01(i, seed, seed ^ 0x7f) * primary_len;
        let across = hash01(i, seed ^ 0x13, seed) * cross_len * 0.85 + cross_len * 0.05;
        let hash3 = hash01(i, seed ^ 0x31, seed ^ 0x55);
        let length = (0.15 + hash3 * 0.65) * primary_len * 0.5;
        let end = (along + length).min(primary_len - 1.0);
        let (from, to) = (place(along, across), place(end, across));
        // Glow first so the trace sits on top of it
        if let Some(glow) = &kit.glow {
            canvas.line(from.0, from.1, to.0, to.1, glow)?;
        }
        canvas.line(from.0, from.1, to.0, to.1, &kit.trace)?;
        canvas.circle(from.0, from.1, kit.pad_radius, &kit.pad)?;
        // Via at the end: a pad with a hole in it
        let via = kit.pad_radius * 0.85;
        canvas.circle(to.0, to.1, via * 1.5, &kit.pad)?;
        canvas.circle(to.0, to.1, via * 0.65, &kit.hole)?;
        let hash4 = hash01(i, seed ^ 0x9a, seed ^ 0xcf);
        // Some long traces get a 90-degree elbow in the middle, to either side
        if hash4 < 0.4 && length > kit.grid_step * 1.5 {
            let elbow_at = along + length * 0.5;
            // The elbow bends to one side or the other by the hash
            let side = if hash4 < 0.2 { -1.0 } else { 1.0 };
            let elbow_cross = across + side * kit.grid_step * (0.5 + hash3 * 0.8);
            let (e1, e2) = (place(elbow_at, across), place(elbow_at, elbow_cross));
            canvas.line(e1.0, e1.1, e2.0, e2.1, &kit.trace)?;
            canvas.circle(e2.0, e2.1, kit.pad_radius * 0.9, &kit.pad)?;
        }
    }
    canvas.surface.restore();
    Ok(())
}

fn circuit_board_border() -> Arc<dyn ImageEffect> {
    fx(
        "circuit_board_border",
        "Circuit board border",
        "circuit_board",
        "Adds a PCB circuit board border with copper traces, vias, and pads on a dark substrate.",
        vec![
            inum("border_size", "Border size", 20.0, 300.0, 64.0),
            cparam("board_color", "Board color", [12, 58, 32, 255]),
            cparam("trace_color", "Trace color", [184, 115, 51, 255]),
            fslider("trace_density", "Trace density", 10.0, 100.0, 55.0),
            bparam("glow", "Trace glow", true),
            bparam("inner_line", "Inner line", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 20.0, 300.0);
            let density = clamp(n(v, "trace_density"), 10.0, 100.0) / 100.0;
            let (board, trace) = (col(v, "board_color"), col(v, "trace_color"));
            let (img_w, img_h) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (img_w + border * 2.0, img_h + border * 2.0);
            let trace_w = (border * 0.045).max(1.5);
            let mut canvas = Canvas::new(new_w as usize, new_h as usize)?;
            // 1. Board background in the four bands
            let board_paint = Paint {
                anti_alias: false,
                ..fill_paint(board)
            };
            canvas.rect(0.0, 0.0, new_w, border, &board_paint)?;
            canvas.rect(0.0, new_h - border, new_w, border, &board_paint)?;
            canvas.rect(0.0, border, border, img_h, &board_paint)?;
            canvas.rect(new_w - border, border, border, img_h, &board_paint)?;
            // 2. Paints shared by all traces; the glow is a wide translucent stroke blurred by half its width
            let glow = if b(v, "glow") {
                Some(Paint {
                    image_filter: Some(ImageFilter::blur(trace_w * 1.5, trace_w * 1.5, TileMode::Decal)?),
                    ..stroke_paint(with_alpha(trace, 45.0), trace_w * 3.5)
                })
            } else {
                None
            };
            let kit = CircuitKit {
                glow,
                trace: round_join_stroke(trace, trace_w),
                pad: fill_paint(trace),
                hole: fill_paint(board),
                pad_radius: trace_w * 1.8,
                grid_step: (border * 0.22).max(6.0).trunc(),
                density,
            };
            circuit_band(
                &mut canvas,
                &kit,
                (0.0, 0.0, new_w, border),
                true,
                CIRCUIT_SEED ^ 0x1a,
            )?;
            circuit_band(
                &mut canvas,
                &kit,
                (0.0, new_h - border, new_w, border),
                true,
                CIRCUIT_SEED ^ 0x2b,
            )?;
            circuit_band(
                &mut canvas,
                &kit,
                (0.0, border, border, img_h),
                false,
                CIRCUIT_SEED ^ 0x3c,
            )?;
            circuit_band(
                &mut canvas,
                &kit,
                (new_w - border, border, border, img_h),
                false,
                CIRCUIT_SEED ^ 0x4d,
            )?;
            // 3. The picture, then the optional translucent copper line around it
            canvas.draw_picture(image, border, border)?;
            // The optional line sits right outside the picture
            if b(v, "inner_line") {
                let line = stroke_paint(with_alpha(trace, 200.0), trace_w * 0.8);
                canvas.rect(
                    border - trace_w * 0.4,
                    border - trace_w * 0.4,
                    img_w + trace_w * 0.8,
                    img_h + trace_w * 0.8,
                    &line,
                )?;
            }
            canvas.finish()
        },
    )
}

/// CMYK screens; the angle is declared by the original but its rotated sampling is overridden, so only the colour matters.
const HALFTONE_INKS: [[f64; 3]; 4] = [
    [0.0, 255.0, 255.0],
    [255.0, 0.0, 255.0],
    [255.0, 255.0, 0.0],
    [0.0, 0.0, 0.0],
];

fn color_halftone() -> Arc<dyn ImageEffect> {
    fx(
        "color_halftone",
        "Color halftone",
        "circle_dot",
        "Simulates CMYK color halftone printing with rotated dot grids.",
        vec![islider("size", "Dot size", 4.0, 30.0, 8.0)],
        |image, v, _| {
            let size = n(v, "size").max(4.0);
            let (width, height) = (width_of(image), height_of(image));
            let mut canvas = Canvas::new(width, height)?;
            canvas.clear(px(255.0, 255.0, 255.0, 255.0));
            // One pass per ink; dots multiply into the paper so overlapping inks mix subtractively
            for ink in HALFTONE_INKS {
                let paint = Paint {
                    blend_mode: BlendMode::Multiply,
                    ..fill_paint(px(ink[0], ink[1], ink[2], 255.0))
                };
                let mut gy = -size;
                // The grid is not rotated in the effective original, so every pass uses the same grid
                while gy < height as f64 + size * 2.0 {
                    let mut gx = -size;
                    // One dot per grid point
                    while gx < width as f64 + size * 2.0 {
                        let p = pixel_clamped(image, gx as i64, gy as i64);
                        // The ink amount is the complement of the matching channel (black uses the luminance)
                        let value = if ink == [0.0, 0.0, 0.0] {
                            1.0 - (0.2126 * p.r + 0.7152 * p.g + 0.0722 * p.b) / 255.0
                        } else if ink[0] == 0.0 {
                            1.0 - p.r / 255.0
                        } else if ink[1] == 0.0 {
                            1.0 - p.g / 255.0
                        } else {
                            1.0 - p.b / 255.0
                        };
                        let dot_radius = size * 0.5 * value;
                        // Dots under half a pixel would not show
                        if dot_radius > 0.5 {
                            canvas.circle(gx, gy, dot_radius, &paint)?;
                        }
                        gx += size;
                    }
                    gy += size;
                }
            }
            canvas.finish()
        },
    )
}

/// Original: DarkenColor (Crimson) — byte truncation.
fn darken_crimson(c: Px, factor: f64) -> Px {
    px(
        (c.r * (1.0 - factor)).trunc(),
        (c.g * (1.0 - factor)).trunc(),
        (c.b * (1.0 - factor)).trunc(),
        c.a,
    )
}

/// Original: LightenColor (Crimson) — byte truncation, capped at 255.
fn lighten_crimson(c: Px, factor: f64) -> Px {
    let f = |v: f64| (v + (255.0 - v) * factor).min(255.0).trunc();
    px(f(c.r), f(c.g), f(c.b), c.a)
}

/// A strip fading from the colour (with the alpha) into the transparent base colour.
fn crimson_strip(
    canvas: &mut Canvas,
    base: Px,
    (from, to): ((f64, f64), (f64, f64)),
    (color, alpha): (Px, f64),
    (x, y, w, h): Band,
) -> Result<(), EffectError> {
    let shader = Shader::linear_gradient(
        point(from.0, from.1),
        point(to.0, to.1),
        &[
            rgba_of(with_alpha(color, alpha.trunc())),
            rgba_of(with_alpha(base, 0.0)),
        ],
    )?;
    let paint = Paint {
        shader: Some(shader),
        style: PaintStyle::Fill,
        ..Paint::default()
    };
    canvas.rect(x, y, w, h, &paint)
}

fn crimson_border() -> Arc<dyn ImageEffect> {
    fx(
        "crimson_border",
        "Crimson border",
        "sword",
        "Adds a rich crimson/dark red border with an inner glow effect.",
        vec![
            islider("size", "Size", 2.0, 60.0, 12.0),
            cparam("color", "Color", [153, 0, 18, 255]),
            fslider("glow_strength", "Glow strength", 0.0, 100.0, 50.0),
            bparam("inner_line", "Inner line", true),
            bparam("outer_line", "Outer line", true),
        ],
        |image, v, _| {
            let size = clamp(n(v, "size"), 2.0, 60.0);
            let glow = clamp(n(v, "glow_strength"), 0.0, 100.0) / 100.0;
            let base = col(v, "color");
            let dark = darken_crimson(base, 0.5);
            let light = lighten_crimson(base, 0.3);
            let (img_w, img_h) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (img_w + size * 2.0, img_h + size * 2.0);
            let mut canvas = Canvas::new(new_w as usize, new_h as usize)?;
            // 1. The whole canvas in the base colour; the picture covers the middle later
            canvas.rect(0.0, 0.0, new_w, new_h, &fill_paint(base))?;
            // 2. Inner glow: dark from the outer edges, light next to the picture
            if glow > 0.0 {
                let gw = size * 0.7;
                crimson_strip(
                    &mut canvas,
                    base,
                    ((0.0, 0.0), (0.0, gw)),
                    (dark, 200.0 * glow),
                    (0.0, 0.0, new_w, gw),
                )?;
                crimson_strip(
                    &mut canvas,
                    base,
                    ((0.0, new_h), (0.0, new_h - gw)),
                    (dark, 200.0 * glow),
                    (0.0, new_h - gw, new_w, gw),
                )?;
                crimson_strip(
                    &mut canvas,
                    base,
                    ((0.0, 0.0), (gw, 0.0)),
                    (dark, 180.0 * glow),
                    (0.0, 0.0, gw, new_h),
                )?;
                crimson_strip(
                    &mut canvas,
                    base,
                    ((new_w, 0.0), (new_w - gw, 0.0)),
                    (dark, 180.0 * glow),
                    (new_w - gw, 0.0, gw, new_h),
                )?;
                let inner = size * 0.4;
                crimson_strip(
                    &mut canvas,
                    base,
                    ((0.0, size), (0.0, size - inner)),
                    (light, 120.0 * glow),
                    (size, size - inner, img_w, inner),
                )?;
                crimson_strip(
                    &mut canvas,
                    base,
                    ((0.0, new_h - size), (0.0, new_h - size + inner)),
                    (light, 120.0 * glow),
                    (size, new_h - size, img_w, inner),
                )?;
            }
            // 3. The picture
            canvas.draw_picture(image, size, size)?;
            // 4. Optional lines
            if b(v, "inner_line") {
                let line = stroke_paint(with_alpha(light, 180.0), 1.0);
                canvas.rect(size - 0.5, size - 0.5, img_w + 1.0, img_h + 1.0, &line)?;
            }
            // Dark outline at the outer edge
            if b(v, "outer_line") {
                canvas.rect(0.5, 0.5, new_w - 1.0, new_h - 1.0, &stroke_paint(dark, 1.5))?;
            }
            canvas.finish()
        },
    )
}

/// The default ASCII ramp, dark to light.
const DEFAULT_CHARSET: &str = "@%#*+=-:. ";

fn ascii_art() -> Arc<dyn ImageEffect> {
    fx(
        "ascii_art",
        "ASCII art",
        "square_terminal",
        "Converts the image into ASCII character art.",
        vec![
            islider("cell_size", "Cell size", 4.0, 24.0, 8.0),
            fslider("contrast", "Contrast", 50.0, 200.0, 110.0),
            text_param("character_set", "Character set", DEFAULT_CHARSET, None),
            bparam("invert", "Invert", false),
            bparam("dark_background", "Dark background", true),
            bparam("use_source_color", "Use source color", true),
        ],
        // The effect context has no typefaces, so no glyph can be drawn: like `$TS` without a font (and the oracle
        // goldens, which equal the source for every case) the picture is returned unchanged.
        |image, _, _| Ok(image.clone()),
    )
}
