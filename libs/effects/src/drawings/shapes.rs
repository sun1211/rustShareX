//! Drawing effects that paint shapes and patterns: confetti, background, checkerboard, line, shape, fake cursor, gradient
//! overlay and snowflakes.
//!
//! Original: `ImageEffects/Drawings/{Confetti, DrawBackground, DrawCheckerboard, DrawLine, DrawShape, FakeCursor,
//! GradientOverlay, Snowflakes}`. Ported from: `$TS drawings/shape-effects.ts`.

use super::common::{Placement, composite_over, get_position, placement_param};
use super::{define, draw_on_surface, rotate_about, with_alpha};
use crate::adjustments::pixels::{clamp, fround, map_pixels};
use crate::filters::common::{Rand, point, rect};
use crate::filters::dsl::{bparam, cparam, fslider, inum, islider};
use crate::helpers::{bool_of, color_of, num, str_of};
use crate::{EffectError, ImageEffect, SliderOptions, float_slider};
use std::f64::consts::PI;
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::{BlendMode, ImageFilter, Paint, PaintStyle, Path, Shader, StrokeCap, StrokeJoin, TileMode};

/// The confetti palette.
const CONFETTI_COLORS: [(u8, u8, u8); 10] = [
    (255, 56, 96),
    (255, 165, 0),
    (255, 215, 0),
    (0, 200, 83),
    (0, 176, 255),
    (156, 39, 176),
    (255, 64, 129),
    (0, 230, 118),
    (255, 234, 0),
    (29, 233, 182),
];

/// The Windows arrow cursor outline, normalised to about 21 x 25.
const CURSOR_OUTLINE: [(f64, f64); 7] = [
    (0.0, 0.0),
    (0.0, 20.4),
    (5.7, 15.6),
    (9.6, 23.4),
    (12.6, 22.2),
    (8.7, 14.4),
    (15.3, 14.4),
];

/// The eight shape effects in the order of `$TS`.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        confetti(),
        draw_background(),
        draw_checkerboard(),
        draw_line(),
        draw_shape(),
        fake_cursor(),
        gradient_overlay(),
        snowflakes(),
    ]
}

/// A flat anti-aliased fill.
fn fill(color: Rgba) -> Paint {
    Paint {
        color,
        ..Paint::default()
    }
}

/// The (min, max) piece size of confetti and snowflakes: the minimum is at least 2 and never above the maximum.
fn size_range(values: &sx_sharex_json::Object) -> (i64, i64) {
    let min_size = 2.0_f64.max(num(values, "min_size").min(num(values, "max_size")));
    let max_size = min_size.max(num(values, "max_size"));
    (min_size as i64, max_size as i64)
}

/// Original: Confetti — random coloured pieces; with "background" they go behind the picture.
fn confetti() -> Arc<dyn ImageEffect> {
    define(
        "confetti",
        "Confetti",
        "party_popper",
        "Scatters colorful confetti pieces over the image.",
        vec![
            islider("count", "Count", 10.0, 1000.0, 150.0),
            islider("min_size", "Min size", 2.0, 40.0, 4.0),
            islider("max_size", "Max size", 4.0, 80.0, 12.0),
            fslider("opacity", "Opacity", 0.0, 100.0, 90.0),
            bparam("background", "Background", false),
        ],
        |image, values, context| {
            let count = num(values, "count") as i64;
            let alpha = clamp(num(values, "opacity") / 100.0, 0.0, 1.0);
            // Nothing to draw
            if count <= 0 || alpha <= 0.0 {
                return Ok(image.clone());
            }
            let (min_size, max_size) = size_range(values);
            let background = bool_of(values, "background");
            let random = Rand::new(context);
            let (width, height) = (i64::from(image.width()), i64::from(image.height()));
            // With "background" the pieces are drawn on an empty canvas and the picture goes on top afterwards
            draw_on_surface(image, !background, |surface, source| {
                // One piece per count; the draw order of the random numbers is part of the contract
                for _ in 0..count {
                    let x = random.next_int(0, width) as f64;
                    let y = random.next_int(0, height) as f64;
                    let w = random.next_int(min_size, max_size + 1) as f64;
                    let h = random.next_int(min_size, max_size + 1) as f64;
                    let angle = random.next_int(0, 360) as f64;
                    let (r, g, b) =
                        CONFETTI_COLORS[random.next_int(0, CONFETTI_COLORS.len() as i64) as usize];
                    let paint = fill(with_alpha(Rgba { r, g, b, a: 255 }, alpha));
                    surface.save();
                    surface.translate(x, y)?;
                    surface.rotate(angle)?;
                    let shape = random.next_int(0, 3);
                    // Rectangle, ellipse or triangle, centred on the piece's origin
                    if shape == 0 {
                        surface.draw_rect(rect(-w / 2.0, -h / 2.0, w, h), &paint)?;
                    } else if shape == 1 {
                        surface.draw_oval(rect(-w / 2.0, -h / 2.0, w, h), &paint)?;
                    } else {
                        let mut path = Path::new();
                        path.move_to(0.0, -h / 2.0)
                            .line_to(w / 2.0, h / 2.0)
                            .line_to(-w / 2.0, h / 2.0)
                            .close();
                        surface.draw_path(&path, &paint)?;
                    }
                    surface.restore();
                }
                // Background mode: the picture covers the pieces it overlaps
                if background {
                    surface.draw_image(source, 0.0, 0.0, None)?;
                }
                Ok(())
            })
        },
    )
}

/// Original: DrawBackground — a solid colour behind the picture.
fn draw_background() -> Arc<dyn ImageEffect> {
    define(
        "draw_background",
        "Background",
        "paint_bucket",
        "Draws a solid color background behind the image.",
        vec![cparam("color", "Color", [0, 0, 0, 255])],
        |image, values, _| {
            let color = color_of(values, "color");
            let below = [
                f64::from(color.r),
                f64::from(color.g),
                f64::from(color.b),
                f64::from(color.a),
            ];
            // The colour is painted over the whole canvas first and the picture goes over it
            map_pixels(image, |r, g, b, a, _| composite_over(below, [r, g, b, a]))
        },
    )
}

/// Original: DrawCheckerboard — two colours behind the picture.
fn draw_checkerboard() -> Arc<dyn ImageEffect> {
    define(
        "draw_checkerboard",
        "Checkerboard",
        "grid_2x2_check",
        "Draws a checkerboard pattern behind the image.",
        vec![
            inum("size", "Size", 1.0, 100.0, 10.0),
            cparam("color", "Color", [211, 211, 211, 255]),
            cparam("color2", "Color 2", [255, 255, 255, 255]),
        ],
        |image, values, _| {
            let size = num(values, "size").max(1.0) as usize;
            let colors = [color_of(values, "color"), color_of(values, "color2")]
                .map(|c| [f64::from(c.r), f64::from(c.g), f64::from(c.b), f64::from(c.a)]);
            let width = image.width() as usize;
            // A cell is "color" when the sum of its column and row index is even
            map_pixels(image, |r, g, b, a, p| {
                let (x, y) = (p % width, p / width);
                composite_over(colors[(x / size + y / size) % 2], [r, g, b, a])
            })
        },
    )
}

/// Original: DrawLine — a round-capped line.
fn draw_line() -> Arc<dyn ImageEffect> {
    define(
        "draw_line",
        "Line",
        "minus",
        "Draws a line on the image.",
        vec![
            inum("start_x", "Start X", -10000.0, 10000.0, 0.0),
            inum("start_y", "Start Y", -10000.0, 10000.0, 0.0),
            inum("end_x", "End X", -10000.0, 10000.0, 200.0),
            inum("end_y", "End Y", -10000.0, 10000.0, 0.0),
            cparam("color", "Color", [255, 255, 255, 255]),
            fslider("thickness", "Thickness", 0.5, 100.0, 4.0),
        ],
        |image, values, _| {
            let color = color_of(values, "color");
            let thickness = num(values, "thickness");
            // Invisible line
            if thickness <= 0.0 || color.a == 0 {
                return Ok(image.clone());
            }
            draw_on_surface(image, true, |surface, _| {
                let paint = Paint {
                    color,
                    style: PaintStyle::Stroke,
                    stroke_width: thickness,
                    cap: StrokeCap::Round,
                    join: StrokeJoin::Round,
                    ..Paint::default()
                };
                let from = point(num(values, "start_x"), num(values, "start_y"));
                let to = point(num(values, "end_x"), num(values, "end_y"));
                Ok(surface.draw_line(from, to, &paint)?)
            })
        },
    )
}

/// Original: DrawShape — a filled shape in the placement rectangle.
fn draw_shape() -> Arc<dyn ImageEffect> {
    define(
        "draw_shape",
        "Shape",
        "shapes",
        "Draws a shape on the image.",
        vec![
            super::common::enum_of(
                "shape",
                "Shape",
                "Rectangle",
                &[
                    ("Rectangle", "Rectangle"),
                    ("Rounded rectangle", "RoundedRectangle"),
                    ("Ellipse", "Ellipse"),
                    ("Triangle", "Triangle"),
                    ("Diamond", "Diamond"),
                ],
            ),
            placement_param("TopLeft"),
            inum("offset_x", "Offset X", -10000.0, 10000.0, 0.0),
            inum("offset_y", "Offset Y", -10000.0, 10000.0, 0.0),
            inum("size_width", "Size width", -1.0, 10000.0, 100.0),
            inum("size_height", "Size height", -1.0, 10000.0, 100.0),
            cparam("color", "Color", [255, 255, 255, 255]),
        ],
        |image, values, _| {
            let color = color_of(values, "color");
            // A size of -1 means the full image dimension
            let mut width = num(values, "size_width") as i64;
            let mut height = num(values, "size_height") as i64;
            // Full width
            if width == -1 {
                width = i64::from(image.width());
            }
            // Full height
            if height == -1 {
                height = i64::from(image.height());
            }
            // Nothing visible
            if width <= 0 || height <= 0 || color.a == 0 {
                return Ok(image.clone());
            }
            let (left, top) = get_position(
                Placement::from_name(&str_of(values, "placement")),
                num(values, "offset_x") as i64,
                num(values, "offset_y") as i64,
                i64::from(image.width()),
                i64::from(image.height()),
                width,
                height,
            );
            let shape = str_of(values, "shape");
            draw_on_surface(image, true, |surface, _| {
                let paint = fill(color);
                let (l, t, w, h) = (left as f64, top as f64, width as f64, height as f64);
                let bounds = rect(l, t, w, h);
                // Each shape fills the placement rectangle
                match shape.as_str() {
                    "RoundedRectangle" => {
                        let radius = 1.0_f64.max(w.min(h) * 0.2);
                        surface.draw_round_rect(bounds, radius, radius, &paint)?;
                    }
                    "Ellipse" => surface.draw_oval(bounds, &paint)?,
                    "Triangle" | "Diamond" => {
                        let mut path = Path::new();
                        let (mid_x, mid_y) = (l + w / 2.0, t + h / 2.0);
                        // Triangle: apex top centre; diamond: the four edge midpoints
                        if shape == "Triangle" {
                            path.move_to(mid_x, t).line_to(l + w, t + h).line_to(l, t + h);
                        } else {
                            path.move_to(mid_x, t)
                                .line_to(l + w, mid_y)
                                .line_to(mid_x, t + h)
                                .line_to(l, mid_y);
                        }
                        path.close();
                        surface.draw_path(&path, &paint)?;
                    }
                    _ => surface.draw_rect(bounds, &paint)?,
                }
                Ok(())
            })
        },
    )
}

/// Original: FakeCursor — arrow cursors at random places.
fn fake_cursor() -> Arc<dyn ImageEffect> {
    let half_steps = SliderOptions {
        tick_frequency: Some(0.5),
        ..SliderOptions::default()
    };
    define(
        "fake_cursor",
        "Fake cursor",
        "mouse_pointer",
        "Draws fake mouse cursors at random positions on the image.",
        vec![
            islider("count", "Count", 1.0, 200.0, 1.0),
            float_slider("scale", "Scale", 0.5, 5.0, 1.0, &half_steps),
            bparam("random_size", "Random size", false),
            float_slider("random_size_min", "Random size min", 0.5, 5.0, 0.5, &half_steps),
            float_slider("random_size_max", "Random size max", 0.5, 5.0, 2.0, &half_steps),
            bparam("random_angle", "Random angle", false),
            inum("random_angle_min", "Random angle min", 0.0, 360.0, 0.0),
            inum("random_angle_max", "Random angle max", 0.0, 360.0, 360.0),
            cparam("fill_color", "Fill color", [255, 255, 255, 255]),
            cparam("border_color", "Border color", [0, 0, 0, 255]),
        ],
        |image, values, context| {
            let count = clamp(num(values, "count"), 1.0, 200.0) as i64;
            let random = Rand::new(context);
            let random_size = bool_of(values, "random_size");
            let random_angle = bool_of(values, "random_angle");
            let (width, height) = (i64::from(image.width()), i64::from(image.height()));
            draw_on_surface(image, true, |surface, _| {
                // The arrow outline is the same for every cursor
                let mut path = Path::new();
                path.move_to(CURSOR_OUTLINE[0].0, CURSOR_OUTLINE[0].1);
                // The remaining outline points are straight segments
                for (px, py) in &CURSOR_OUTLINE[1..] {
                    path.line_to(*px, *py);
                }
                path.close();
                let border = Paint {
                    color: color_of(values, "border_color"),
                    style: PaintStyle::Stroke,
                    stroke_width: 1.5,
                    join: StrokeJoin::Round,
                    ..Paint::default()
                };
                let inside = fill(color_of(values, "fill_color"));
                // One cursor per count
                for _ in 0..count {
                    // 1. Scale: random between the limits, or fixed; always within 0.5..5
                    let min_scale = num(values, "random_size_min");
                    // A random scale consumes one draw; a fixed one none
                    let wanted = if random_size {
                        let span = min_scale.max(num(values, "random_size_max")) - min_scale;
                        min_scale + random.next() * span
                    } else {
                        num(values, "scale")
                    };
                    let scale = clamp(wanted, 0.5, 5.0);
                    let (cursor_width, cursor_height) = (15.3 * scale, 23.4 * scale);
                    let x = random.next_int(0, 1.max(width - cursor_width.trunc() as i64)) as f64;
                    let y = random.next_int(0, 1.max(height - cursor_height.trunc() as i64)) as f64;
                    surface.save();
                    surface.translate(x, y)?;
                    // 2. Optional random rotation around the cursor's middle
                    if random_angle {
                        let (first, second) =
                            (num(values, "random_angle_min"), num(values, "random_angle_max"));
                        let (low, high) = (first.min(second) as i64, first.max(second) as i64);
                        // Equal limits are a fixed angle and draw nothing
                        let degrees = if low == high {
                            low as f64
                        } else {
                            random.next_int(low, high) as f64
                        };
                        rotate_about(surface, degrees, cursor_width / 2.0, cursor_height / 2.0)?;
                    }
                    surface.scale(scale, scale)?;
                    // 3. The outline, stroked then filled
                    surface.draw_path(&path, &border)?;
                    surface.draw_path(&path, &inside)?;
                    surface.restore();
                }
                Ok(())
            })
        },
    )
}

/// Original: GradientOverlay — a two colour linear gradient blended with the overlay mode.
fn gradient_overlay() -> Arc<dyn ImageEffect> {
    define(
        "gradient_overlay",
        "Gradient overlay",
        "paintbrush",
        "Blends a two-color gradient overlay on the image.",
        vec![
            cparam("color1", "Start color", [255, 0, 128, 255]),
            cparam("color2", "End color", [0, 128, 255, 255]),
            islider("angle", "Angle", 0.0, 360.0, 0.0),
            fslider("opacity", "Opacity", 0.0, 100.0, 50.0),
        ],
        |image, values, _| {
            let alpha = clamp(num(values, "opacity") / 100.0, 0.0, 1.0);
            // Fully transparent overlay
            if alpha <= 0.0 {
                return Ok(image.clone());
            }
            let (width, height) = (f64::from(image.width()), f64::from(image.height()));
            let radians = fround(num(values, "angle") * PI / 180.0);
            let diagonal = (width * width + height * height).sqrt() / 2.0;
            let (cx, cy) = (width / 2.0, height / 2.0);
            draw_on_surface(image, true, |surface, _| {
                // The gradient axis runs through the centre at the given angle, half a diagonal each way
                let shader = Shader::linear_gradient(
                    point(cx - radians.cos() * diagonal, cy - radians.sin() * diagonal),
                    point(cx + radians.cos() * diagonal, cy + radians.sin() * diagonal),
                    &[
                        with_alpha(color_of(values, "color1"), alpha),
                        with_alpha(color_of(values, "color2"), alpha),
                    ],
                )?;
                let paint = Paint {
                    shader: Some(shader),
                    blend_mode: BlendMode::Overlay,
                    anti_alias: false,
                    ..Paint::default()
                };
                Ok(surface.draw_rect(rect(0.0, 0.0, width, height), &paint)?)
            })
        },
    )
}

/// The six arms of a flake, each with two side branches on flakes of at least 6 px.
fn draw_flake(
    surface: &mut sx_raster::Surface,
    center: (f64, f64),
    size: f64,
    line: &Paint,
) -> Result<(), EffectError> {
    let (cx, cy) = center;
    let half_size = size / 2.0;
    // Six arms every 60 degrees
    for b in 0..6 {
        let angle = fround(f64::from(b) * 60.0 * PI / 180.0);
        let (cos, sin) = (angle.cos(), angle.sin());
        surface.draw_line(
            point(cx, cy),
            point(cx + cos * half_size, cy + sin * half_size),
            line,
        )?;
        // Small flakes have no side branches
        if size >= 6.0 {
            let branch_length = half_size * 0.35;
            let mid_x = cx + cos * half_size * 0.55;
            let mid_y = cy + sin * half_size * 0.55;
            // One branch on each side of the arm
            for side in [-1.0_f64, 1.0] {
                let side_angle = angle + side * PI / 3.0;
                let tip = point(
                    mid_x + side_angle.cos() * branch_length,
                    mid_y + side_angle.sin() * branch_length,
                );
                surface.draw_line(point(mid_x, mid_y), tip, line)?;
            }
        }
    }
    Ok(())
}

/// Original: Snowflakes — soft glow, six branches and a centre dot, at random places.
fn snowflakes() -> Arc<dyn ImageEffect> {
    define(
        "snowflakes",
        "Snowflakes",
        "snowflake",
        "Scatters snowflakes over the image.",
        vec![
            islider("count", "Count", 10.0, 500.0, 80.0),
            islider("min_size", "Min size", 2.0, 20.0, 3.0),
            islider("max_size", "Max size", 4.0, 60.0, 14.0),
            fslider("opacity", "Opacity", 0.0, 100.0, 85.0),
            bparam("random_angle", "Random angle", true),
            bparam("background", "Background", false),
        ],
        |image, values, context| {
            let count = num(values, "count") as i64;
            let alpha = clamp(num(values, "opacity") / 100.0, 0.0, 1.0);
            // Nothing to draw
            if count <= 0 || alpha <= 0.0 {
                return Ok(image.clone());
            }
            let (min_size, max_size) = size_range(values);
            let background = bool_of(values, "background");
            let random_angle = bool_of(values, "random_angle");
            let random = Rand::new(context);
            let (width, height) = (i64::from(image.width()), i64::from(image.height()));
            draw_on_surface(image, !background, |surface, source| {
                // One flake per count; the draw order of the random numbers is part of the contract
                for _ in 0..count {
                    let cx = random.next_int(0, width) as f64;
                    let cy = random.next_int(0, height) as f64;
                    let size = random.next_int(min_size, max_size + 1) as f64;
                    let flake_alpha = alpha * (0.5 + random.next() * 0.5);
                    // The rotation draw happens only for random angles
                    let degrees = if random_angle { random.next() * 360.0 } else { 0.0 };
                    let a = ((255.0 * flake_alpha).trunc() as i64 & 255) as u8;
                    surface.save();
                    rotate_about(surface, degrees, cx, cy)?;
                    // 1. A soft glow behind the flake (a blurred circle)
                    let glow = Paint {
                        color: Rgba {
                            r: 200,
                            g: 220,
                            b: 255,
                            a: (f64::from(a) * 0.3).trunc() as u8,
                        },
                        image_filter: Some(ImageFilter::blur(size * 0.4, size * 0.4, TileMode::Decal)?),
                        ..Paint::default()
                    };
                    surface.draw_oval(
                        rect(cx - size * 0.6, cy - size * 0.6, size * 1.2, size * 1.2),
                        &glow,
                    )?;
                    // 2. Six branches with their side branches
                    let line = Paint {
                        color: Rgba {
                            r: 240,
                            g: 248,
                            b: 255,
                            a,
                        },
                        style: PaintStyle::Stroke,
                        stroke_width: 1.0_f64.max(size * 0.1),
                        cap: StrokeCap::Round,
                        ..Paint::default()
                    };
                    draw_flake(surface, (cx, cy), size, &line)?;
                    // 3. The centre dot
                    let dot = fill(Rgba {
                        r: 255,
                        g: 255,
                        b: 255,
                        a,
                    });
                    let radius = 1.0_f64.max(size * 0.08);
                    surface.draw_oval(rect(cx - radius, cy - radius, radius * 2.0, radius * 2.0), &dot)?;
                    surface.restore();
                }
                // Background mode: the picture covers the flakes
                if background {
                    surface.draw_image(source, 0.0, 0.0, None)?;
                }
                Ok(())
            })
        },
    )
}
