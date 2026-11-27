//! Filter batch 2, part D: the drawn effects DiamondPixelate, DotMatrix, Embroidery, Engraving, FakeHair,
//! FilmStripFrame, FrostIceBorder, Glare, Glow, GoldenBorder, GradientFadeBorder.
//!
//! Original: `ImageEffects/Filters/{DiamondPixelate, DotMatrix, Embroidery, Engraving, FakeHair, FilmStripFrame,
//! FrostIceBorder, Glare, Glow, GoldenBorder, GradientFadeBorder}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/canvas-filters-c.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use crate::error::EffectError;
use std::collections::HashMap;
use std::sync::Arc;
use sx_color::{Rgba, round_half_even};
use sx_raster::{
    BlendMode, ColorFilter, ImageFilter, Paint, PaintStyle, Path, RgbaImage, Shader, StrokeCap, StrokeJoin,
    TileMode,
};

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        diamond_pixelate(),
        dot_matrix(),
        embroidery(),
        engraving(),
        fake_hair(),
        film_strip_frame(),
        frost_ice_border(),
        glare(),
        glow(),
        golden_border(),
        gradient_fade_border(),
    ]
}

/// The same colour with another alpha (SKColor.WithAlpha).
fn with_alpha(color: Px, a: f64) -> Rgba {
    Rgba {
        r: to_byte(color.r),
        g: to_byte(color.g),
        b: to_byte(color.b),
        a: to_byte(a),
    }
}

/// A fill paint with the anti-aliasing switched as asked.
fn fill_aa(color: Px, anti_alias: bool) -> Paint {
    Paint {
        anti_alias,
        ..fill_paint(color)
    }
}

/// Fills `rect` with a two colour linear gradient from `from` (colour `near`) to `to` (colour `far`).
fn fill_fade(
    canvas: &mut Canvas,
    from: (f64, f64),
    to: (f64, f64),
    near: Rgba,
    far: Rgba,
    area: (f64, f64, f64, f64),
) -> Result<(), EffectError> {
    let shader = Shader::linear_gradient(point(from.0, from.1), point(to.0, to.1), &[near, far])?;
    let paint = Paint {
        shader: Some(shader),
        ..Paint::default()
    };
    canvas.rect(area.0, area.1, area.2, area.3, &paint)
}

/// The mean colour of the cell `[x0, x1) x [y0, y1)` as truncated bytes, or `None` for an empty cell.
fn cell_average(image: &RgbaImage, x0: usize, y0: usize, x1: usize, y1: usize) -> Option<[f64; 3]> {
    let width = width_of(image);
    let (mut sum_r, mut sum_g, mut sum_b, mut count) = (0.0, 0.0, 0.0, 0.0);
    // Rows of the cell
    for py in y0..y1 {
        // Pixels of the row
        for pxx in x0..x1 {
            let c = pixel_at(image, py * width + pxx);
            sum_r += c.r;
            sum_g += c.g;
            sum_b += c.b;
            count += 1.0;
        }
    }
    // Empty cell
    if count == 0.0 {
        return None;
    }
    Some([
        (sum_r / count).trunc(),
        (sum_g / count).trunc(),
        (sum_b / count).trunc(),
    ])
}

fn diamond_pixelate() -> Arc<dyn ImageEffect> {
    fx(
        "diamond_pixelate",
        "Diamond pixelate",
        "diamond",
        "Pixelates the image using diamond-shaped blocks.",
        vec![islider("size", "Size", 4.0, 100.0, 16.0)],
        |image, v, _| {
            let size = n(v, "size").max(4.0);
            let (width, height) = (width_of(image), height_of(image));
            let half = (size / 2.0).trunc();
            let mut canvas = Canvas::new(width, height)?;
            let mut cy = 0.0;
            // Rows of diamonds half a block apart; every second row is shifted by half a block (brick pattern)
            while cy < height as f64 + size {
                let mut cx = 0.0;
                // One diamond per block across the row
                while cx < width as f64 + size {
                    // Even rows stay, odd rows move by half a block
                    let shift = if (cy / half).trunc() % 2.0 == 0.0 {
                        0.0
                    } else {
                        half
                    };
                    let dx = cx + shift;
                    // The diamond takes the colour of the pixel at its centre (clamped to the picture)
                    let row = clamp(cy, 0.0, height as f64 - 1.0) as usize;
                    let column = clamp(dx, 0.0, width as f64 - 1.0) as usize;
                    let color = pixel_at(image, row * width + column);
                    let mut path = Path::new();
                    path.move_to(dx, cy - half);
                    path.line_to(dx + half, cy);
                    path.line_to(dx, cy + half);
                    path.line_to(dx - half, cy);
                    path.close();
                    // No anti-aliasing: the blocks keep hard edges like pixels
                    canvas.path(&path, &fill_aa(color, false))?;
                    cx += size;
                }
                cy += half;
            }
            canvas.finish()
        },
    )
}

fn dot_matrix() -> Arc<dyn ImageEffect> {
    fx(
        "dot_matrix",
        "Dot Matrix",
        "printer",
        "Simulates a vintage dot matrix printer output.",
        vec![
            islider("cell_size", "Cell Size", 3.0, 30.0, 8.0),
            fslider("dot_scale", "Dot Scale", 0.1, 1.0, 0.85),
            bparam("color_mode", "Color", false),
            cparam("dot_color", "Dot Color", [20, 20, 20, 255]),
            cparam("paper_color", "Paper Color", [250, 245, 235, 255]),
        ],
        |image, v, _| {
            let (width, height) = (width_of(image), height_of(image));
            let size = clamp(n(v, "cell_size"), 2.0, 100.0);
            let max_radius = size * 0.5 * clamp(n(v, "dot_scale"), 0.05, 1.0);
            let color_mode = b(v, "color_mode");
            let mut canvas = Canvas::new(width, height)?;
            canvas.clear(col(v, "paper_color"));
            let rows = ((height as f64 + size - 1.0) / size).trunc() as usize;
            let columns = ((width as f64 + size - 1.0) / size).trunc() as usize;
            // One dot per grid cell
            for gy in 0..rows {
                // Cells of the row
                for gx in 0..columns {
                    let x0 = gx as f64 * size;
                    let y0 = gy as f64 * size;
                    let x1 = (x0 + size).min(width as f64);
                    let y1 = (y0 + size).min(height as f64);
                    // Average colour of the cell (an empty cell has no dot)
                    let Some([avg_r, avg_g, avg_b]) =
                        cell_average(image, x0 as usize, y0 as usize, x1 as usize, y1 as usize)
                    else {
                        continue;
                    };
                    // Darker cells get bigger dots
                    let radius = (1.0 - (0.299 * avg_r + 0.587 * avg_g + 0.114 * avg_b) / 255.0) * max_radius;
                    // Dots below 0.3 px would not show
                    if radius < 0.3 {
                        continue;
                    }
                    // Colour mode uses the cell average, otherwise the dot colour
                    let color = if color_mode {
                        px(avg_r, avg_g, avg_b, 255.0)
                    } else {
                        col(v, "dot_color")
                    };
                    canvas.circle(x0 + size * 0.5, y0 + size * 0.5, radius, &fill_paint(color))?;
                }
            }
            canvas.finish()
        },
    )
}

/// Original: QuantizeChannel (Embroidery) — snaps a byte to the nearest of `levels` levels.
fn stitch_level(value: f64, levels: f64) -> f64 {
    let step = 255.0 / (levels - 1.0);
    clamp(round_half_even(round_half_even(value / step) * step), 0.0, 255.0)
}

fn embroidery() -> Arc<dyn ImageEffect> {
    fx(
        "embroidery",
        "Embroidery",
        "stamp",
        "Simulates a cross-stitch embroidery pattern.",
        vec![
            islider("stitch_size", "Stitch Size", 4.0, 40.0, 10.0),
            islider("color_count", "Color Count", 2.0, 64.0, 16.0),
            bparam("show_grid", "Show Grid", true),
            cparam("fabric_color", "Fabric Color", [240, 235, 220, 255]),
        ],
        |image, v, _| {
            let (width, height) = (width_of(image), height_of(image));
            let size = clamp(n(v, "stitch_size"), 2.0, 100.0);
            let color_count = clamp(n(v, "color_count"), 2.0, 256.0);
            let fabric = col(v, "fabric_color");
            // The palette is a cube with this many levels per channel (single precision cube root like the original)
            let cube_root = f64::from(1.0_f32 / 3.0_f32);
            let levels = f64::from((color_count.powf(cube_root) as f32).ceil()).max(2.0);
            let grid_cols = ((width as f64 + size - 1.0) / size).trunc() as usize;
            let grid_rows = ((height as f64 + size - 1.0) / size).trunc() as usize;
            let mut canvas = Canvas::new(width, height)?;
            canvas.clear(fabric);
            // One X per cell
            for gy in 0..grid_rows {
                // Cells of the row
                for gx in 0..grid_cols {
                    let x0 = gx as f64 * size;
                    let y0 = gy as f64 * size;
                    let x1 = (x0 + size).min(width as f64);
                    let y1 = (y0 + size).min(height as f64);
                    // Average colour of the cell (an empty cell has no stitch)
                    let Some([r, g, bl]) =
                        cell_average(image, x0 as usize, y0 as usize, x1 as usize, y1 as usize)
                    else {
                        continue;
                    };
                    let color = px(
                        stitch_level(r, levels),
                        stitch_level(g, levels),
                        stitch_level(bl, levels),
                        255.0,
                    );
                    let margin = size * 0.1;
                    let paint = Paint {
                        cap: StrokeCap::Round,
                        join: StrokeJoin::Round,
                        ..stroke_paint(color, (size * 0.15).max(1.0))
                    };
                    // The two diagonals of the X; the second is drawn on top
                    canvas.line(x0 + margin, y0 + margin, x1 - margin, y1 - margin, &paint)?;
                    canvas.line(x0 + margin, y1 - margin, x1 - margin, y0 + margin, &paint)?;
                }
            }
            // Fabric hole grid
            if b(v, "show_grid") {
                let shade = px(
                    clamp(fabric.r - 30.0, 0.0, 255.0),
                    clamp(fabric.g - 30.0, 0.0, 255.0),
                    clamp(fabric.b - 30.0, 0.0, 255.0),
                    80.0,
                );
                let grid = Paint {
                    anti_alias: false,
                    ..stroke_paint(shade, 1.0)
                };
                // Vertical lines
                for gx in 0..=grid_cols {
                    let x = (gx as f64 * size).min(width as f64 - 1.0);
                    canvas.line(x, 0.0, x, height as f64, &grid)?;
                }
                // Horizontal lines
                for gy in 0..=grid_rows {
                    let y = (gy as f64 * size).min(height as f64 - 1.0);
                    canvas.line(0.0, y, width as f64, y, &grid)?;
                }
            }
            canvas.finish()
        },
    )
}

fn engraving() -> Arc<dyn ImageEffect> {
    fx(
        "engraving",
        "Engraving",
        "pen_line",
        "Simulates a line engraving effect like banknote illustrations.",
        vec![
            fslider("line_spacing", "Line Spacing", 2.0, 20.0, 5.0),
            fslider("angle", "Angle", 0.0, 180.0, 45.0),
            fslider("line_width_max", "Max Line Width", 0.5, 8.0, 2.5),
            cparam("line_color", "Line Color", [20, 20, 40, 255]),
            cparam("paper_color", "Paper Color", [245, 240, 230, 255]),
        ],
        |image, v, _| {
            let (width, height) = (width_of(image), height_of(image));
            let spacing = clamp(n(v, "line_spacing"), 1.0, 50.0);
            let max_width = clamp(n(v, "line_width_max"), 0.1, 20.0);
            let angle = n(v, "angle") * std::f64::consts::PI / 180.0;
            let (sin_a, cos_a) = angle.sin_cos();
            let diagonal = ((width * width + height * height) as f64).sqrt();
            let line_count = (diagonal / spacing).ceil() as i64 + 1;
            let (cx, cy) = (width as f64 * 0.5, height as f64 * 0.5);
            let mut canvas = Canvas::new(width, height)?;
            canvas.clear(col(v, "paper_color"));
            // Paints are cached by stroke width: neighbouring segments often share a luminance
            let mut paints: HashMap<u64, Paint> = HashMap::new();
            // Every engraving line, offset perpendicular to the line direction
            for i in -line_count..=line_count {
                let offset = i as f64 * spacing;
                let base_x = cx + cos_a * offset;
                let base_y = cy + sin_a * offset;
                // The line is long enough to cross the whole picture
                let (x0, y0) = (base_x - sin_a * diagonal, base_y + cos_a * diagonal);
                let (x1, y1) = (base_x + sin_a * diagonal, base_y - cos_a * diagonal);
                let steps = ((diagonal * 2.0) / spacing).trunc() as i64 + 1;
                let (mut prev_x, mut prev_y) = (x0, y0);
                // Walk along the line; each short segment is as thick as the picture is dark under it
                for s in 1..=steps {
                    let t = s as f64 / steps as f64;
                    let px_x = x0 + (x1 - x0) * t;
                    let px_y = y0 + (y1 - y0) * t;
                    let sx = round_half_even(px_x);
                    let sy = round_half_even(px_y);
                    // Only positions inside the picture are inked
                    if sx >= 0.0 && sx < width as f64 && sy >= 0.0 && sy < height as f64 {
                        let c = pixel_at(image, sy as usize * width + sx as usize);
                        let stroke_width =
                            (1.0 - (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255.0) * max_width;
                        // White areas get no line
                        if stroke_width > 0.05 {
                            let paint = paints.entry(stroke_width.to_bits()).or_insert_with(|| Paint {
                                cap: StrokeCap::Round,
                                ..stroke_paint(col(v, "line_color"), stroke_width)
                            });
                            canvas.line(prev_x, prev_y, px_x, px_y, paint)?;
                        }
                    }
                    prev_x = px_x;
                    prev_y = px_y;
                }
            }
            canvas.finish()
        },
    )
}

/// Original: NextFloat — xorshift32 on a signed int, scaled to 0..1 (state is updated in place).
struct HairRandom {
    state: i32,
}

impl HairRandom {
    /// A generator; a zero seed would stay zero, so it becomes 1.
    fn new(seed: i32) -> Self {
        Self {
            // Zero is the one state xorshift never leaves
            state: if seed == 0 { 1 } else { seed },
        }
    }

    /// The next number in 0..=1.
    fn next(&mut self) -> f64 {
        self.state ^= self.state.wrapping_shl(13);
        // C# `>>` on int is an arithmetic shift, as in Rust
        self.state ^= self.state >> 17;
        self.state ^= self.state.wrapping_shl(5);
        f64::from(self.state & 0x7fff_ffff) / 2_147_483_647.0
    }
}

fn fake_hair() -> Arc<dyn ImageEffect> {
    fx(
        "fake_hair",
        "Fake Hair",
        "scissors",
        "Scatters realistic hair strands over the image to annoy your friends.",
        vec![
            islider("count", "Hair Count", 1.0, 100.0, 1.0),
            fslider("length", "Length", 20.0, 600.0, 180.0),
            fslider("thickness", "Thickness", 0.5, 4.0, 1.0),
            fslider("curliness", "Curliness", 0.0, 100.0, 30.0),
            cparam("hair_color", "Hair Color", [20, 15, 10, 220]),
        ],
        |image, v, context| {
            let count = clamp(n(v, "count"), 0.0, 1000.0) as usize;
            // No hair
            if count == 0 {
                return Ok(image.clone());
            }
            let length = clamp(n(v, "length"), 5.0, 2000.0);
            let thickness = clamp(n(v, "thickness"), 0.2, 20.0);
            let curliness = clamp(n(v, "curliness"), 0.0, 100.0) / 100.0;
            let hair = col(v, "hair_color");
            let (width, height) = (width_of(image) as f64, height_of(image) as f64);
            // The original seeds with the tick count; the context random source stands in for it
            let seed = (Rand::new(context).next() * 2_147_483_646.0).floor() as i32 + 1;
            let mut random = HairRandom::new(seed);
            let mut canvas = Canvas::from_image(image)?;
            // One strand per iteration
            for _ in 0..count {
                let start_x = random.next() * width;
                let start_y = random.next() * height;
                let base_angle = random.next() * std::f64::consts::PI * 2.0;
                // Each strand varies a little in brightness, opacity, thickness and length
                let variation = (random.next() - 0.5) * 0.3;
                let h_r = clamp_to_byte(hair.r + hair.r * variation);
                let h_g = clamp_to_byte(hair.g + hair.g * variation);
                let h_b = clamp_to_byte(hair.b + hair.b * variation);
                let h_a = clamp_to_byte(180.0 + random.next() * 75.0);
                let hair_thickness = thickness * (0.6 + random.next() * 0.8);
                let hair_length = length * (0.5 + random.next() * 0.7);
                let segments = ((hair_length / 6.0).trunc()).max(8.0);
                let segment_length = hair_length / segments;
                let max_turn = curliness * 0.35;
                let mut path = Path::new();
                let (mut x, mut y) = (start_x, start_y);
                path.move_to(x, y);
                let mut angle = base_angle;
                // Each segment turns by a small random angle, more curliness means more turning
                for _ in 0..segments as usize {
                    angle += (random.next() - 0.5) * 2.0 * max_turn;
                    x += angle.cos() * segment_length;
                    y += angle.sin() * segment_length;
                    path.line_to(x, y);
                }
                let strand = Paint {
                    cap: StrokeCap::Round,
                    join: StrokeJoin::Round,
                    ..stroke_paint(px(h_r, h_g, h_b, h_a), hair_thickness)
                };
                canvas.path(&path, &strand)?;
                // Thicker strands get a faint offset sheen
                if hair_thickness > 0.8 {
                    let sheen = Paint {
                        cap: StrokeCap::Round,
                        join: StrokeJoin::Round,
                        ..stroke_paint(
                            px(
                                clamp_to_byte(h_r + 60.0),
                                clamp_to_byte(h_g + 50.0),
                                clamp_to_byte(h_b + 40.0),
                                (h_a / 4.0).trunc(),
                            ),
                            hair_thickness * 0.3,
                        )
                    };
                    canvas.surface.save();
                    canvas.surface.translate(0.3, -0.3)?;
                    canvas.path(&path, &sheen)?;
                    canvas.surface.restore();
                }
            }
            canvas.finish()
        },
    )
}

fn film_strip_frame() -> Arc<dyn ImageEffect> {
    fx(
        "film_strip_frame",
        "Film strip frame",
        "film",
        "Wraps the image in a cinema film strip frame with sprocket holes.",
        vec![
            islider("border_size", "Border size", 10.0, 120.0, 40.0),
            fslider("hole_size", "Hole size", 20.0, 80.0, 55.0),
            cparam("frame_color", "Frame color", [15, 15, 15, 255]),
            bparam("side_strips", "Side strips", false),
            bparam("scratches", "Scratches", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 10.0, 120.0);
            let hole_fraction = clamp(n(v, "hole_size"), 20.0, 80.0) / 100.0;
            let (image_w, image_h) = (width_of(image) as f64, height_of(image) as f64);
            let new_width = image_w + border * 2.0;
            let new_height = image_h + border * 2.0;
            let mut canvas = Canvas::new(new_width as usize, new_height as usize)?;
            // 1. The four bands (the side bands are always drawn so the corners are filled)
            let frame = fill_aa(col(v, "frame_color"), false);
            canvas.rect(0.0, 0.0, new_width, border, &frame)?;
            canvas.rect(0.0, new_height - border, new_width, border, &frame)?;
            canvas.rect(0.0, border, border, image_h, &frame)?;
            canvas.rect(new_width - border, border, border, image_h, &frame)?;
            // 2. The picture in the middle
            canvas.draw_picture(image, border, border)?;
            // 3. Faint vertical scratches over the whole canvas, positions from a small linear congruential generator
            if b(v, "scratches") {
                let mut seed: i32 = 7391;
                // Ten scratches
                for _ in 0..10 {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let x = f64::from((seed as u32) % new_width as u32);
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let alpha = f64::from((seed as u32) % 100) / 100.0 * 0.35 + 0.07;
                    let paint = Paint {
                        anti_alias: false,
                        ..stroke_paint(px(140.0, 140.0, 140.0, (alpha * 255.0).trunc()), 0.7)
                    };
                    canvas.line(x, 0.0, x, new_height, &paint)?;
                }
            }
            // 4. Sprocket holes are punched out with the clear blend mode
            let hole_h = border * hole_fraction;
            let hole_w = hole_h;
            let hole_radius = hole_h * 0.15;
            let margin_v = (border - hole_h) / 2.0;
            let step = hole_w * 1.75;
            let hole = Paint {
                blend_mode: BlendMode::Clear,
                ..Paint::default()
            };
            let mut x = step * 0.4;
            // Top and bottom rows
            while x + hole_w <= new_width - step * 0.2 {
                canvas.round_rect(x, margin_v, hole_w, hole_h, hole_radius, &hole)?;
                canvas.round_rect(
                    x,
                    new_height - border + margin_v,
                    hole_w,
                    hole_h,
                    hole_radius,
                    &hole,
                )?;
                x += step;
            }
            // Optional columns on the left and right
            if b(v, "side_strips") {
                let margin_h = (border - hole_w) / 2.0;
                let mut y = border + step * 0.4;
                // One hole per step, between the top and bottom bands
                while y + hole_h <= new_height - border - step * 0.2 {
                    canvas.round_rect(margin_h, y, hole_w, hole_h, hole_radius, &hole)?;
                    canvas.round_rect(
                        new_width - border + margin_h,
                        y,
                        hole_w,
                        hole_h,
                        hole_radius,
                        &hole,
                    )?;
                    y += step;
                }
            }
            // 5. Thin gray line around the picture
            let line = stroke_paint(px(60.0, 60.0, 60.0, 255.0), 1.2);
            canvas.rect(border - 0.6, border - 0.6, image_w + 1.2, image_h + 1.2, &line)?;
            canvas.finish()
        },
    )
}

fn frost_ice_border() -> Arc<dyn ImageEffect> {
    const SEED: i64 = 4519;
    fx(
        "frost_ice_border",
        "Frost ice border",
        "snowflake",
        "Adds a frosted ice crystal border with rime buildup and icy blue highlights.",
        vec![
            inum("border_size", "Border size", 10.0, 300.0, 55.0),
            cparam("ice_color", "Ice color", [200, 225, 255, 255]),
            fslider("crystallization", "Crystallization", 0.0, 100.0, 65.0),
            fslider("transparency", "Transparency", 0.0, 80.0, 25.0),
            bparam("sparkle", "Ice sparkle", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 10.0, 300.0);
            let crystal = clamp(n(v, "crystallization"), 0.0, 100.0) / 100.0;
            let transparency = clamp(n(v, "transparency"), 0.0, 80.0) / 100.0;
            let ice = col(v, "ice_color");
            let (image_w, image_h) = (width_of(image) as f64, height_of(image) as f64);
            let new_width = (image_w + border * 2.0) as usize;
            let new_height = (image_h + border * 2.0) as usize;
            let bands = generate_image(new_width, new_height, |x, y| {
                let (fx_, fy_) = (x as f64, y as f64);
                // The picture area is not part of the frame
                if fx_ >= border && fx_ < border + image_w && fy_ >= border && fy_ < border + image_h {
                    return TRANSPARENT;
                }
                // Cross ratio: 0 at the inner edge, 1 at the outer edge
                let clamp_x = (border + image_w - 1.0).min(border.max(fx_));
                let clamp_y = (border + image_h - 1.0).min(border.max(fy_));
                let cross_ratio = clamp(
                    ((fx_ - clamp_x).powi(2) + (fy_ - clamp_y).powi(2)).sqrt() / border,
                    0.0,
                    1.0,
                );
                // The ice is thicker towards the outer edge
                let ice_thickness = smooth_step(0.0, 0.5, cross_ratio);
                let coarse = fractal_noise(fx_ * 0.02, fy_ * 0.02, 4, 2.5, 0.45, SEED);
                let fine = fractal_noise(fx_ * 0.08, fy_ * 0.08, 3, 2.0, 0.5, SEED ^ 0x3f);
                let pattern = coarse + fine * 0.5;
                // Crystallization sharpens the noise with a power below 1
                let crystallized = if crystal > 0.0 {
                    clamp(pattern, 0.0, 1.0).powf(1.0 - crystal * 0.7)
                } else {
                    pattern
                };
                let highlight = smooth_step(0.55, 0.75, crystallized);
                let vein = smooth_step(0.2, 0.35, pattern);
                let r = lerp(ice.r / 255.0, 1.0, highlight * 0.6) - vein * 0.12;
                let g = lerp(ice.g / 255.0, 1.0, highlight * 0.5) - vein * 0.06;
                let bl = lerp(ice.b / 255.0, 1.0, highlight * 0.35);
                let alpha =
                    clamp01(lerp(1.0 - transparency, 1.0, ice_thickness) * (0.85 + crystallized * 0.15));
                px(r * 255.0, g * 255.0, bl * 255.0, alpha * 255.0)
            })?;
            let mut canvas = Canvas::from_image(&bands)?;
            canvas.draw_picture(image, border, border)?;
            // Sparkles only in the frame
            if b(v, "sparkle") {
                let count = ((new_width + new_height) / 12) as i64;
                // One sparkle per index
                for i in 0..count {
                    let sx = (hash01(i, SEED ^ 0xaa, SEED) * new_width as f64).trunc();
                    let sy = (hash01(i, SEED ^ 0xbb, SEED ^ 0x11) * new_height as f64).trunc();
                    let hs = hash01(i, SEED ^ 0xcc, SEED ^ 0x22);
                    // Positions over the picture are skipped
                    if !(sx < border || sx >= border + image_w || sy < border || sy >= border + image_h) {
                        continue;
                    }
                    let radius = 0.8 + hs * 2.2;
                    let dot = fill_paint(px(255.0, 255.0, 255.0, (140.0 + hs * 115.0).trunc()));
                    canvas.circle(sx, sy, radius, &dot)?;
                    // Bigger sparkles also get a small cross-shaped star
                    if hs > 0.5 {
                        let star_length = radius * 2.5;
                        let star = stroke_paint(px(255.0, 255.0, 255.0, (80.0 + hs * 80.0).trunc()), 0.5);
                        canvas.line(sx - star_length, sy, sx + star_length, sy, &star)?;
                        canvas.line(sx, sy - star_length, sx, sy + star_length, &star)?;
                    }
                }
            }
            canvas.finish()
        },
    )
}

fn glare() -> Arc<dyn ImageEffect> {
    fx(
        "glare",
        "Glare",
        "sparkle",
        "Adds a bright glare/light flare at a specified position.",
        vec![
            fslider("position_x", "Position X (%)", 0.0, 100.0, 50.0),
            fslider("position_y", "Position Y (%)", 0.0, 100.0, 30.0),
            fslider("radius", "Radius", 5.0, 100.0, 30.0),
            fslider("intensity", "Intensity", 0.0, 100.0, 80.0),
            islider("ray_count", "Ray count", 0.0, 12.0, 6.0),
            fslider("ray_length", "Ray length", 0.0, 100.0, 50.0),
            cparam("color", "Color", [255, 255, 255, 255]),
        ],
        |image, v, _| {
            let intensity = clamp(n(v, "intensity"), 0.0, 100.0) / 100.0;
            // No glare
            if intensity <= 0.0 {
                return Ok(image.clone());
            }
            let (width, height) = (width_of(image) as f64, height_of(image) as f64);
            let cx = width * clamp(n(v, "position_x"), 0.0, 100.0) / 100.0;
            let cy = height * clamp(n(v, "position_y"), 0.0, 100.0) / 100.0;
            let diagonal = (width * width + height * height).sqrt();
            let radius_px = diagonal * clamp(n(v, "radius"), 5.0, 100.0) / 200.0;
            let ray_length_px = diagonal * clamp(n(v, "ray_length"), 0.0, 100.0) / 200.0;
            let color = col(v, "color");
            let glare_alpha = (255.0 * intensity).trunc();
            let center = with_alpha(color, glare_alpha);
            let edge = with_alpha(color, 0.0);
            let mut canvas = Canvas::from_image(image)?;
            // 1. The main glow: a radial gradient fading to transparent, screened onto the picture. The engine
            // takes evenly spaced stops, so the 0 / 0.4 / 1 stops become eleven tenths of the same polyline
            let mid_alpha = (glare_alpha * 0.4).trunc();
            let stops: Vec<Rgba> = (0..=10)
                .map(|k| {
                    let t = f64::from(k) / 10.0;
                    // Up to the middle stop the alpha falls to 40 %, then to nothing
                    let alpha = if t <= 0.4 {
                        lerp(glare_alpha, mid_alpha, t / 0.4)
                    } else {
                        lerp(mid_alpha, 0.0, (t - 0.4) / 0.6)
                    };
                    with_alpha(color, alpha)
                })
                .collect();
            let glow_paint = Paint {
                shader: Some(Shader::radial_gradient(point(cx, cy), radius_px, &stops)?),
                blend_mode: BlendMode::Screen,
                ..Paint::default()
            };
            canvas.rect(0.0, 0.0, width, height, &glow_paint)?;
            let ray_count = clamp(n(v, "ray_count"), 0.0, 12.0) as usize;
            // 2. Rays: round-capped strokes with a gradient along them
            if ray_count > 0 && ray_length_px > 1.0 {
                let ray_width = radius_px * 0.15;
                // Evenly spaced directions
                for i in 0..ray_count {
                    let angle = (i as f64 * (360.0 / ray_count as f64)).to_radians();
                    let end_x = cx + angle.cos() * ray_length_px;
                    let end_y = cy + angle.sin() * ray_length_px;
                    let paint = Paint {
                        style: PaintStyle::Stroke,
                        stroke_width: ray_width,
                        cap: StrokeCap::Round,
                        shader: Some(Shader::linear_gradient(
                            point(cx, cy),
                            point(end_x, end_y),
                            &[center, edge],
                        )?),
                        blend_mode: BlendMode::Screen,
                        ..Paint::default()
                    };
                    canvas.line(cx, cy, end_x, end_y, &paint)?;
                }
            }
            canvas.finish()
        },
    )
}

fn glow() -> Arc<dyn ImageEffect> {
    fx(
        "glow",
        "Glow",
        "lightbulb",
        "Applies a glowing effect.",
        vec![
            islider("size", "Size", 1.0, 100.0, 20.0),
            fslider("strength", "Strength", 1.0, 100.0, 80.0),
            islider("offset_x", "Offset X", -100.0, 100.0, 0.0),
            islider("offset_y", "Offset Y", -100.0, 100.0, 0.0),
            cparam("color", "Color", [255, 255, 255, 255]),
            bparam("auto_resize", "Auto resize", true),
        ],
        |image, v, _| {
            let size = n(v, "size");
            let offset_x = n(v, "offset_x");
            let offset_y = n(v, "offset_y");
            let auto_resize = b(v, "auto_resize");
            // With auto resize the canvas grows by the blur size plus the offset on the side the glow moves to
            let pad = if auto_resize { size } else { 0.0 };
            let side = |offset: f64| if auto_resize { offset.max(0.0) + pad } else { 0.0 };
            let left = if auto_resize {
                (-offset_x).max(0.0) + pad
            } else {
                0.0
            };
            // The top margin only exists with auto resize
            let top = if auto_resize {
                (-offset_y).max(0.0) + pad
            } else {
                0.0
            };
            let new_width = width_of(image) as f64 + left + side(offset_x);
            let new_height = height_of(image) as f64 + top + side(offset_y);
            let glow_color = with_alpha(col(v, "color"), (255.0 * n(v, "strength") / 100.0).trunc());
            let mut canvas = Canvas::new(new_width as usize, new_height as usize)?;
            // The glow is the picture's shape filled with the glow colour (src-in), then blurred with sigma = size
            let paint = Paint {
                color_filter: Some(ColorFilter::blend(glow_color, BlendMode::SrcIn)),
                image_filter: Some(ImageFilter::blur(size, size, TileMode::Decal)?),
                ..Paint::default()
            };
            canvas.draw_picture_with(image, left + offset_x, top + offset_y, &paint)?;
            // The sharp picture on top
            canvas.draw_picture(image, left, top)?;
            canvas.finish()
        },
    )
}

/// Original: DarkenColor (Golden) — byte truncation.
fn darken_gold(c: Px, factor: f64) -> Px {
    px(
        (c.r * (1.0 - factor)).trunc(),
        (c.g * (1.0 - factor)).trunc(),
        (c.b * (1.0 - factor)).trunc(),
        c.a,
    )
}

/// Original: LightenColor (Golden) — byte truncation, capped at 255.
fn lighten_gold(c: Px, factor: f64) -> Px {
    let channel = |v: f64| (255.0_f64).min(v + (255.0 - v) * factor).trunc();
    px(channel(c.r), channel(c.g), channel(c.b), c.a)
}

fn golden_border() -> Arc<dyn ImageEffect> {
    fx(
        "golden_border",
        "Golden border",
        "crown",
        "Adds a luxurious picture frame border to the image.",
        vec![
            islider("size", "Size", 5.0, 80.0, 25.0),
            fslider("bevel_strength", "Bevel strength", 0.0, 100.0, 60.0),
            cparam("color", "Color", [212, 175, 55, 255]),
            bparam("inner_border", "Inner border", true),
            bparam("outer_border", "Outer border", true),
        ],
        |image, v, _| {
            let size = clamp(n(v, "size"), 5.0, 80.0);
            let bevel = clamp(n(v, "bevel_strength"), 0.0, 100.0) / 100.0;
            let base = col(v, "color");
            let dark = darken_gold(base, 0.55);
            let light = lighten_gold(base, 0.35);
            let highlight = lighten_gold(base, 0.6);
            let (image_w, image_h) = (width_of(image) as f64, height_of(image) as f64);
            let width = image_w + size * 2.0;
            let height = image_h + size * 2.0;
            let mut canvas = Canvas::new(width as usize, height as usize)?;
            let base_fade = with_alpha(base, 0.0);
            // 1. Base fill of the four bands
            let base_paint = fill_paint(base);
            canvas.rect(0.0, 0.0, width, size, &base_paint)?;
            canvas.rect(0.0, height - size, width, size, &base_paint)?;
            canvas.rect(0.0, 0.0, size, height, &base_paint)?;
            canvas.rect(width - size, 0.0, size, height, &base_paint)?;
            // 2. Bevel: highlights on the top and left, shadows on the bottom and right, then the inner bevel and grooves
            if bevel > 0.0 {
                let bevel_width = size * 0.35 * bevel;
                let c = &mut canvas;
                fill_fade(
                    c,
                    (0.0, 0.0),
                    (0.0, bevel_width),
                    with_alpha(highlight, (200.0 * bevel).trunc()),
                    base_fade,
                    (0.0, 0.0, width, bevel_width),
                )?;
                fill_fade(
                    c,
                    (0.0, 0.0),
                    (bevel_width, 0.0),
                    with_alpha(highlight, (180.0 * bevel).trunc()),
                    base_fade,
                    (0.0, 0.0, bevel_width, height),
                )?;
                fill_fade(
                    c,
                    (0.0, height),
                    (0.0, height - bevel_width),
                    with_alpha(dark, (200.0 * bevel).trunc()),
                    base_fade,
                    (0.0, height - bevel_width, width, bevel_width),
                )?;
                fill_fade(
                    c,
                    (width, 0.0),
                    (width - bevel_width, 0.0),
                    with_alpha(dark, (200.0 * bevel).trunc()),
                    base_fade,
                    (width - bevel_width, 0.0, bevel_width, height),
                )?;
                let inner = size * 0.25 * bevel;
                fill_fade(
                    c,
                    (0.0, size),
                    (0.0, size - inner),
                    with_alpha(dark, (160.0 * bevel).trunc()),
                    base_fade,
                    (size, size - inner, width - size * 2.0, inner),
                )?;
                fill_fade(
                    c,
                    (size, 0.0),
                    (size - inner, 0.0),
                    with_alpha(dark, (140.0 * bevel).trunc()),
                    base_fade,
                    (size - inner, size, inner, height - size * 2.0),
                )?;
                fill_fade(
                    c,
                    (0.0, height - size),
                    (0.0, height - size + inner),
                    with_alpha(light, (140.0 * bevel).trunc()),
                    base_fade,
                    (size, height - size, width - size * 2.0, inner),
                )?;
                fill_fade(
                    c,
                    (width - size, 0.0),
                    (width - size + inner, 0.0),
                    with_alpha(light, (140.0 * bevel).trunc()),
                    base_fade,
                    (width - size, size, inner, height - size * 2.0),
                )?;
                // Groove: a dark line with a light line one pixel behind it, in the middle of each band
                let groove = size * 0.5;
                let dim = Paint {
                    color: with_alpha(dark, (120.0 * bevel).trunc()),
                    ..stroke_paint(dark, 1.0)
                };
                canvas.line(0.0, groove, width, groove, &dim)?;
                canvas.line(0.0, height - groove, width, height - groove, &dim)?;
                canvas.line(groove, 0.0, groove, height, &dim)?;
                canvas.line(width - groove, 0.0, width - groove, height, &dim)?;
                let bright = Paint {
                    color: with_alpha(highlight, (80.0 * bevel).trunc()),
                    ..stroke_paint(highlight, 1.0)
                };
                canvas.line(0.0, groove + 1.0, width, groove + 1.0, &bright)?;
                canvas.line(0.0, height - groove + 1.0, width, height - groove + 1.0, &bright)?;
                canvas.line(groove + 1.0, 0.0, groove + 1.0, height, &bright)?;
                canvas.line(width - groove + 1.0, 0.0, width - groove + 1.0, height, &bright)?;
            }
            // 3. The picture
            canvas.draw_picture(image, size, size)?;
            // 4. Optional dark outlines
            if b(v, "inner_border") {
                let line = stroke_paint(dark, 1.5);
                canvas.rect(size - 1.0, size - 1.0, image_w + 2.0, image_h + 2.0, &line)?;
            }
            // Outer outline
            if b(v, "outer_border") {
                let line = stroke_paint(dark, 1.5);
                canvas.rect(0.5, 0.5, width - 1.0, height - 1.0, &line)?;
            }
            canvas.finish()
        },
    )
}

/// Original: LerpColor (GradientFadeBorder) — per channel with ClampToByte.
fn lerp_fade(a: Px, b: Px, t: f64) -> Px {
    px(
        clamp_to_byte(a.r + (b.r - a.r) * t),
        clamp_to_byte(a.g + (b.g - a.g) * t),
        clamp_to_byte(a.b + (b.b - a.b) * t),
        clamp_to_byte(a.a + (b.a - a.a) * t),
    )
}

fn gradient_fade_border() -> Arc<dyn ImageEffect> {
    fx(
        "gradient_fade_border",
        "Gradient fade border",
        "blend",
        "Adds a multi-stop gradient border that smoothly fades between configurable colors.",
        vec![
            inum("border_size", "Border size", 10.0, 300.0, 50.0),
            cparam("outer_color", "Outer color", [10, 10, 35, 255]),
            cparam("mid_color", "Mid color", [60, 20, 120, 255]),
            cparam("inner_color", "Inner color", [180, 80, 200, 255]),
            fslider("mid_position", "Mid-color position %", 10.0, 90.0, 50.0),
            bparam("glow_edge", "Inner glow edge", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 10.0, 300.0);
            let mid_t = clamp(n(v, "mid_position"), 10.0, 90.0) / 100.0;
            let outer = col(v, "outer_color");
            let mid = col(v, "mid_color");
            let inner = col(v, "inner_color");
            let (image_w, image_h) = (width_of(image) as f64, height_of(image) as f64);
            let new_width = (image_w + border * 2.0) as usize;
            let new_height = (image_h + border * 2.0) as usize;
            let bands = generate_image(new_width, new_height, |x, y| {
                let (fx_, fy_) = (x as f64, y as f64);
                let left_band = fx_ < border;
                let right_band = fx_ >= border + image_w;
                let top_band = fy_ < border;
                let bottom_band = fy_ >= border + image_h;
                // The picture area is not part of the frame
                if !left_band && !right_band && !top_band && !bottom_band {
                    return TRANSPARENT;
                }
                // Distance from the picture edge: the largest of the four possible distances
                // (a band the pixel is not in contributes nothing)
                let within = |inside: bool, distance: f64| if inside { distance } else { 0.0 };
                let dist = within(left_band, border - fx_)
                    .max(within(right_band, fx_ - border - image_w + 1.0))
                    .max(within(top_band, border - fy_))
                    .max(within(bottom_band, fy_ - border - image_h + 1.0));
                let t = clamp(dist / border, 0.0, 1.0);
                // Two-segment gradient inner → mid → outer with smooth easing on each segment
                if t < mid_t {
                    lerp_fade(inner, mid, smooth_step(0.0, 1.0, t / mid_t))
                } else {
                    lerp_fade(mid, outer, smooth_step(0.0, 1.0, (t - mid_t) / (1.0 - mid_t)))
                }
            })?;
            let mut canvas = Canvas::from_image(&bands)?;
            canvas.draw_picture(image, border, border)?;
            // A blurred inner-colour outline around the picture
            if b(v, "glow_edge") {
                let paint = Paint {
                    color: with_alpha(inner, 120.0),
                    image_filter: Some(ImageFilter::blur(4.0, 4.0, TileMode::Decal)?),
                    ..stroke_paint(inner, 3.0)
                };
                canvas.rect(border, border, image_w, image_h, &paint)?;
            }
            canvas.finish()
        },
    )
}
