//! Filter batch 3, part E (drawn with the raster engine): HexagonalPixelate, LavaMoltenBorder, LightLeak, MacOSWindow, MarbleBorder,
//! MatrixDigitalRain, MinecraftGrass, MosaicPolygon, MosaicTileBorder, NeonGlowBorder.
//!
//! Original: `ImageEffects/Filters/{HexagonalPixelate, LavaMoltenBorder, LightLeak, MacOSWindow, MarbleBorder, MatrixDigitalRain,
//! MinecraftGrass, MosaicPolygon, MosaicTileBorder, NeonGlowBorder}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/canvas-filters-d.ts`.
//!
//! The effect context carries no font source yet, so the two text effects behave like the original without a font: the macOS window
//! draws no title and the digital rain returns the picture as it is (the golden exporter ran without a font as well).

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use crate::error::EffectError;
use crate::params::text_param;
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::{BlendMode, ImageFilter, Paint, PaintStyle, Path, RgbaImage, Shader, StrokeJoin, TileMode};

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        hexagonal_pixelate(),
        lava_molten_border(),
        light_leak(),
        macos_window(),
        marble_border(),
        matrix_digital_rain(),
        minecraft_grass(),
        mosaic_polygon(),
        mosaic_tile_border(),
        neon_glow_border(),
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

/// The same paint through a decal Gaussian blur.
fn blurred(mut paint: Paint, sigma: f64) -> Result<Paint, EffectError> {
    paint.image_filter = Some(ImageFilter::blur(sigma, sigma, TileMode::Decal)?);
    Ok(paint)
}

/// A closed polygon path.
fn polygon(points: &[(f64, f64)]) -> Path {
    let mut path = Path::new();
    // The first point starts the outline, the others extend it
    for (i, (x, y)) in points.iter().enumerate() {
        // The first point moves, the rest draw lines
        if i == 0 {
            path.move_to(*x, *y);
        } else {
            path.line_to(*x, *y);
        }
    }
    path.close();
    path
}

/// Whether (x, y) lies inside the picture that sits at `border` in a frame.
fn inside_picture(x: f64, y: f64, border: f64, image: &RgbaImage) -> bool {
    x >= border
        && x < border + f64::from(image.width())
        && y >= border
        && y < border + f64::from(image.height())
}

/// A picture of the frame size where the bands around the picture come from `pixel` and the middle is transparent.
fn bands(
    image: &RgbaImage,
    border: usize,
    mut pixel: impl FnMut(usize, usize) -> Px,
) -> Result<RgbaImage, EffectError> {
    let (w, h) = (width_of(image) + border * 2, height_of(image) + border * 2);
    generate_image(w, h, |x, y| {
        // The picture area is not part of the frame
        if inside_picture(x as f64, y as f64, border as f64, image) {
            return TRANSPARENT;
        }
        pixel(x, y)
    })
}

fn hexagonal_pixelate() -> Arc<dyn ImageEffect> {
    fx(
        "hexagonal_pixelate",
        "Hexagonal pixelate",
        "hexagon",
        "Pixelates the image using hexagonal tiles.",
        vec![islider("size", "Size", 4.0, 100.0, 16.0)],
        |image, v, _| {
            let size = n(v, "size").max(4.0);
            let (w, h) = (width_of(image), height_of(image));
            let hex_w = size * 2.0;
            let hex_h = size * 3f64.sqrt();
            let mut canvas = Canvas::new(w, h)?;
            let mut row: i64 = -1;
            // Rows of hexagons half a tile height apart; odd rows are shifted by 1.5 sizes (C# keeps the sign of -1 % 2, so row -1 is odd)
            while (row as f64 * hex_h) / 2.0 < h as f64 + hex_h {
                let y_center = (row as f64 * hex_h) / 2.0;
                // Odd rows are shifted sideways
                let x_offset = if row % 2 == 0 { 0.0 } else { size * 1.5 };
                let mut col: i64 = -1;
                // Columns of the row
                while (col as f64) * hex_w * 0.75 < w as f64 + hex_w {
                    let x_center = col as f64 * size * 3.0 + x_offset;
                    // The tile takes the colour of the pixel at its centre (clamped; the cast truncates)
                    let (cx, cy) = (
                        x_center.trunc().clamp(0.0, w as f64 - 1.0),
                        y_center.trunc().clamp(0.0, h as f64 - 1.0),
                    );
                    let c = pixel_at(image, cy as usize * w + cx as usize);
                    // Six corners, the first one at -30 degrees
                    let corners: Vec<(f64, f64)> = (0..6)
                        .map(|i| {
                            let angle =
                                (std::f64::consts::PI / 3.0) * f64::from(i) - std::f64::consts::PI / 6.0;
                            (x_center + size * angle.cos(), y_center + size * angle.sin())
                        })
                        .collect();
                    canvas.path(&polygon(&corners), &fill(rgba_of(c), false))?;
                    col += 1;
                }
                row += 1;
            }
            canvas.finish()
        },
    )
}

const LAVA_SEED: i64 = 8371;

fn lava_molten_border() -> Arc<dyn ImageEffect> {
    fx(
        "lava_molten_border",
        "Lava molten border",
        "flame",
        "Adds a volcanic border with dark cracked rock and glowing molten lava seams.",
        vec![
            inum("border_size", "Border size", 12.0, 300.0, 56.0),
            cparam("rock_color", "Rock color", [30, 25, 22, 255]),
            cparam("lava_color", "Lava color", [255, 80, 10, 255]),
            fslider("crack_density", "Crack density", 10.0, 100.0, 60.0),
            fslider("glow_intensity", "Glow intensity", 10.0, 100.0, 70.0),
            bparam("ember_sparks", "Ember sparks", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 12.0, 300.0);
            let density = clamp(n(v, "crack_density"), 10.0, 100.0) / 100.0;
            let glow_str = clamp(n(v, "glow_intensity"), 10.0, 100.0) / 100.0;
            let (rock, lava) = (col(v, "rock_color"), col(v, "lava_color"));
            let (new_w, new_h) = (
                width_of(image) as f64 + border * 2.0,
                height_of(image) as f64 + border * 2.0,
            );
            let noise_scale = 0.04 + density * 0.06;
            let frame = bands(image, border as usize, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                // Cracks are where one of two noise fields is close to zero
                let n1 = fractal_noise(xf * noise_scale, yf * noise_scale, 4, 2.0, 0.5, LAVA_SEED);
                let n2 = fractal_noise(
                    xf * noise_scale * 1.7 + 100.0,
                    yf * noise_scale * 1.7 + 200.0,
                    3,
                    2.0,
                    0.5,
                    LAVA_SEED ^ 0x55,
                );
                let crack_width = 0.08 + density * 0.12;
                let crack_mask = (1.0 - smooth_step(0.0, crack_width, n1.abs()))
                    .max(1.0 - smooth_step(0.0, crack_width, n2.abs()));
                let lava_blend = crack_mask * glow_str;
                let rock_noise = hash01(x as i64, y as i64, LAVA_SEED ^ 0x77) * 0.15 - 0.075;
                let mut rr =
                    (rock.r / 255.0 + rock_noise) * (1.0 - lava_blend) + (lava.r / 255.0) * lava_blend;
                let mut rg =
                    (rock.g / 255.0 + rock_noise) * (1.0 - lava_blend) + (lava.g / 255.0) * lava_blend;
                let mut rb =
                    (rock.b / 255.0 + rock_noise) * (1.0 - lava_blend) + (lava.b / 255.0) * lava_blend;
                // The very centre of a crack is white-hot
                if crack_mask > 0.7 {
                    let boost = ((crack_mask - 0.7) / 0.3) * glow_str;
                    rr += boost * 0.6;
                    rg += boost * 0.3;
                    rb += boost * 0.05;
                }
                px(rr * 255.0, rg * 255.0, rb * 255.0, 255.0)
            })?;
            let mut canvas = Canvas::from_image(&frame)?;
            // 1. Ember sparks in the frame near cracks, softened by a blur
            if b(v, "ember_sparks") {
                let count = ((new_w + new_h) / 8.0).trunc() as i64;
                // One candidate spark per index
                for i in 0..count {
                    let sx = hash01(i, 0, LAVA_SEED ^ 0xab) * new_w;
                    let sy = hash01(0, i, LAVA_SEED ^ 0xcd) * new_h;
                    // Only in the frame, and only close to a crack
                    if inside_picture(sx, sy, border, image) {
                        continue;
                    }
                    // Far from every crack
                    if fractal_noise(sx * noise_scale, sy * noise_scale, 4, 2.0, 0.5, LAVA_SEED).abs() > 0.15
                    {
                        continue;
                    }
                    let brightness = hash01(i, i, LAVA_SEED ^ 0xef);
                    let spark = color(
                        255.0 * (0.8 + brightness * 0.2),
                        180.0 * brightness,
                        40.0 * brightness,
                        150.0 + brightness * 100.0,
                    );
                    canvas.circle(sx, sy, 1.0 + brightness * 2.0, &blurred(fill(spark, true), 2.0)?)?;
                }
            }
            // 2. Glow around the picture edge (drawn before the picture, so only its outer half shows)
            let glow = blurred(
                stroke(with_alpha(lava, (60.0 * glow_str).trunc()), 4.0, true),
                6.0,
            )?;
            canvas.rect(
                border,
                border,
                width_of(image) as f64,
                height_of(image) as f64,
                &glow,
            )?;
            // 3. The picture
            canvas.draw_picture(image, border, border)?;
            canvas.finish()
        },
    )
}

fn light_leak() -> Arc<dyn ImageEffect> {
    fx(
        "light_leak",
        "Light leak",
        "sun",
        "Adds a warm film light leak effect.",
        vec![
            fslider("intensity", "Intensity", 0.0, 100.0, 50.0),
            cparam("color", "Color", [255, 160, 50, 255]),
            eparam(
                "position",
                "Position",
                "TopRight",
                &[
                    ("Top left", "TopLeft"),
                    ("Top right", "TopRight"),
                    ("Bottom left", "BottomLeft"),
                    ("Bottom right", "BottomRight"),
                    ("Left", "Left"),
                    ("Right", "Right"),
                ],
            ),
        ],
        |image, v, _| {
            let alpha = clamp(n(v, "intensity") / 100.0, 0.0, 1.0);
            // No leak
            if alpha <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image) as f64, height_of(image) as f64);
            // The gradient centre sits at a corner or at the middle of a side
            let (cx, cy) = match s(v, "position").as_str() {
                "TopLeft" => (0.0, 0.0),
                "BottomLeft" => (0.0, h),
                "BottomRight" => (w, h),
                "Left" => (0.0, h / 2.0),
                "Right" => (w, h / 2.0),
                _ => (w, 0.0),
            };
            let radius = (w * w + h * h).sqrt() * 0.8;
            let leak = col(v, "color");
            let mut canvas = Canvas::from_image(image)?;
            // Radial gradient from the leak colour to transparent, screened over the picture
            let shader = Shader::radial_gradient(
                point(cx, cy),
                radius,
                &[
                    with_alpha(leak, (255.0 * alpha).trunc()),
                    color(0.0, 0.0, 0.0, 0.0),
                ],
            )?;
            let paint = Paint {
                shader: Some(shader),
                blend_mode: BlendMode::Screen,
                ..Paint::default()
            };
            canvas.rect(0.0, 0.0, w, h, &paint)?;
            canvas.finish()
        },
    )
}

const TITLE_BAR_HEIGHT: f64 = 38.0;
const BUTTON_RADIUS: f64 = 6.0;
const BUTTON_SPACING: f64 = 20.0;
const BUTTON_LEFT_MARGIN: f64 = 14.0;

fn macos_window() -> Arc<dyn ImageEffect> {
    fx(
        "macos_window",
        "macOS",
        "monitor",
        "Wraps the image in a macOS-style window frame with a title bar and traffic light buttons.",
        vec![
            text_param("title", "Title", "", None),
            islider("corner_radius", "Corner radius", 0.0, 30.0, 10.0),
            bparam("dark_mode", "Dark mode", false),
            islider("shadow_size", "Shadow size", 0.0, 60.0, 20.0),
            islider("padding", "Padding", 0.0, 100.0, 20.0),
        ],
        |image, v, _| {
            let corner = clamp(n(v, "corner_radius"), 0.0, 30.0);
            let shadow_size = clamp(n(v, "shadow_size"), 0.0, 60.0);
            let padding = clamp(n(v, "padding"), 0.0, 100.0);
            let dark = b(v, "dark_mode");
            let (window_w, window_h) = (width_of(image) as f64, TITLE_BAR_HEIGHT + height_of(image) as f64);
            let total_w = window_w + padding * 2.0 + shadow_size * 2.0;
            let total_h = window_h + padding * 2.0 + shadow_size * 2.0;
            let (window_x, window_y) = (padding + shadow_size, padding + shadow_size);
            let mut canvas = Canvas::new(total_w as usize, total_h as usize)?;
            // 1. Soft shadow (blur sigma is half the shadow size)
            if shadow_size > 0.0 {
                let shadow = blurred(fill(color(0.0, 0.0, 0.0, 60.0), true), shadow_size / 2.0)?;
                canvas.round_rect(window_x, window_y, window_w, window_h, corner, &shadow)?;
            }
            // 2. Everything else is clipped to the rounded window shape
            canvas.surface.save();
            let mut clip = Path::new();
            clip.add_round_rect(rect(window_x, window_y, window_w, window_h), corner, corner);
            canvas.surface.clip_path(&clip, true)?;
            // Bar colours of the dark and the light theme
            let (bar_color, bar_border) = if dark {
                (color(56.0, 55.0, 57.0, 255.0), color(45.0, 44.0, 46.0, 255.0))
            } else {
                (
                    color(232.0, 232.0, 232.0, 255.0),
                    color(208.0, 208.0, 208.0, 255.0),
                )
            };
            canvas.rect(
                window_x,
                window_y,
                window_w,
                TITLE_BAR_HEIGHT,
                &fill(bar_color, true),
            )?;
            canvas.line(
                window_x,
                window_y + TITLE_BAR_HEIGHT,
                window_x + window_w,
                window_y + TITLE_BAR_HEIGHT,
                &stroke(bar_border, 1.0, true),
            )?;
            // 3. Traffic light buttons: close, minimize, maximize
            let button_y = window_y + TITLE_BAR_HEIGHT / 2.0;
            let button_x = window_x + BUTTON_LEFT_MARGIN + BUTTON_RADIUS;
            // One filled circle with a thin darker rim per button
            for (i, (r, g, bl)) in [(255.0, 95.0, 87.0), (255.0, 189.0, 46.0), (39.0, 201.0, 63.0)]
                .into_iter()
                .enumerate()
            {
                let centre_x = button_x + BUTTON_SPACING * i as f64;
                canvas.circle(
                    centre_x,
                    button_y,
                    BUTTON_RADIUS,
                    &fill(color(r, g, bl, 255.0), true),
                )?;
                let rim = color(
                    (r * 0.8f64).trunc(),
                    (g * 0.8f64).trunc(),
                    (bl * 0.8f64).trunc(),
                    200.0,
                );
                canvas.circle(centre_x, button_y, BUTTON_RADIUS, &stroke(rim, 0.5, true))?;
            }
            // 4. The title text needs a font, which the context does not supply (see the module note)
            // 5. The picture below the title bar, then leave the clip
            canvas.draw_picture(image, window_x, window_y + TITLE_BAR_HEIGHT)?;
            canvas.surface.restore();
            // 6. Thin window outline on top
            let outline = if dark {
                color(70.0, 70.0, 70.0, 180.0)
            } else {
                color(180.0, 180.0, 180.0, 180.0)
            };
            canvas.round_rect(
                window_x,
                window_y,
                window_w,
                window_h,
                corner,
                &stroke(outline, 1.0, true),
            )?;
            canvas.finish()
        },
    )
}

/// Original: ShadeColor — adds `amount` to every channel on the 0..1 scale.
fn shade_color(c: Px, amount: f64) -> Px {
    px(
        clamp_to_byte((c.r / 255.0 + amount) * 255.0),
        clamp_to_byte((c.g / 255.0 + amount) * 255.0),
        clamp_to_byte((c.b / 255.0 + amount) * 255.0),
        c.a,
    )
}

/// Distance of a coordinate to the picture span `[lo, lo + len)` along one axis, infinite while inside it.
fn edge_distance(v: f64, lo: f64, len: f64) -> f64 {
    // Before the span, after the span, or inside it
    if v < lo {
        lo - v
    } else if v >= lo + len {
        v - (lo + len - 1.0)
    } else {
        f64::INFINITY
    }
}

fn marble_border() -> Arc<dyn ImageEffect> {
    fx(
        "marble_border",
        "Marble border",
        "gem",
        "Adds a procedural marble-veined texture border around the image.",
        vec![
            inum("border_size", "Border size", 2.0, 300.0, 50.0),
            cparam("base_color", "Base color", [235, 230, 220, 255]),
            cparam("vein_color", "Vein color", [90, 80, 70, 255]),
            fslider("vein_strength", "Vein strength", 0.0, 100.0, 60.0),
            fslider("vein_scale", "Vein scale", 5.0, 100.0, 30.0),
            bparam("inner_bevel", "Inner bevel", true),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 2.0, 300.0);
            let vein_str = clamp(n(v, "vein_strength"), 0.0, 100.0) / 100.0;
            let scale = clamp(n(v, "vein_scale"), 5.0, 100.0) / 1000.0;
            let (base, vein) = (col(v, "base_color"), col(v, "vein_color"));
            let bevel = b(v, "inner_bevel");
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let frame = bands(image, border as usize, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                // Classic marble: turbulence perturbs a sine along the diagonal, emphasized by a power
                let turbulence = fractal_noise(xf * scale, yf * scale, 6, 2.0, 0.5, 42);
                let marble = (((xf + yf) * scale * 2.0 + vein_str * turbulence * 20.0).sin() + 1.0)
                    .mul_add(0.5, 0.0)
                    .powf(1.5);
                let mut c = px(
                    clamp_to_byte(base.r + (vein.r - base.r) * marble),
                    clamp_to_byte(base.g + (vein.g - base.g) * marble),
                    clamp_to_byte(base.b + (vein.b - base.b) * marble),
                    255.0,
                );
                // Inner bevel: pixels close to the picture edge are darkened
                if bevel {
                    // Distance to the picture edge on each axis where the pixel lies outside it; the nearest one counts
                    let d_from_inner = edge_distance(xf, border, iw).min(edge_distance(yf, border, ih));
                    let bevel_depth =
                        smooth_step(0.0, 1.0, 1.0 - clamp(d_from_inner / (border * 0.4), 0.0, 1.0));
                    // Only pixels inside the bevel zone are darkened
                    if bevel_depth > 0.0 {
                        c = shade_color(c, -bevel_depth * 0.25);
                    }
                }
                c
            })?;
            let mut canvas = Canvas::from_image(&frame)?;
            // The picture goes in the middle, framed by a thin dark vein-coloured line
            canvas.draw_picture(image, border, border)?;
            let line = stroke(rgba_of(shade_color(vein, -0.3)), 1.5, true);
            canvas.rect(border - 0.75, border - 0.75, iw + 1.5, ih + 1.5, &line)?;
            canvas.finish()
        },
    )
}

const RAIN_DEFAULT_CHARS: &str = "01<>[]{}*+-/\\=#$%&";

fn matrix_digital_rain() -> Arc<dyn ImageEffect> {
    fx(
        "matrix_digital_rain",
        "Matrix digital rain",
        "terminal",
        "Overlays a Matrix-style digital rain effect using source luminance.",
        vec![
            islider("cell_size", "Cell size", 6.0, 24.0, 12.0),
            fslider("density", "Density", 0.0, 100.0, 85.0),
            islider("trail_length", "Trail length", 3.0, 50.0, 12.0),
            fslider("glow_amount", "Glow amount", 0.0, 100.0, 40.0),
            fslider("source_blend", "Source blend", 0.0, 100.0, 22.0),
            fslider("rain_offset", "Rain offset", 0.0, 100.0, 0.0),
            fslider("luminance_influence", "Luminance influence", 0.0, 100.0, 65.0),
            text_param("character_set", "Character set", RAIN_DEFAULT_CHARS, None),
        ],
        // The glyphs need a font from the host; the context supplies none, so the picture is left alone like the original without a font
        |image, _, _| Ok(image.clone()),
    )
}

fn minecraft_grass() -> Arc<dyn ImageEffect> {
    fx(
        "minecraft_grass",
        "Minecraft grass",
        "flower",
        "Adds a Minecraft-style pixelated grass border to the top or bottom of the image.",
        vec![
            islider("block_size", "Block size", 4.0, 64.0, 16.0),
            islider("grass_rows", "Grass rows", 1.0, 8.0, 2.0),
            islider("dirt_rows", "Dirt rows", 1.0, 16.0, 4.0),
            bparam("top_edge", "Top edge", false),
            islider("overlap", "Overlap", 0.0, 8.0, 1.0),
            cparam("grass_color", "Grass color", [89, 176, 48, 255]),
            cparam("dirt_color", "Dirt color", [134, 96, 67, 255]),
        ],
        |image, v, _| {
            let block = clamp(n(v, "block_size"), 4.0, 64.0);
            let grass_rows = clamp(n(v, "grass_rows"), 1.0, 8.0);
            let dirt_rows = clamp(n(v, "dirt_rows"), 1.0, 16.0);
            let top_edge = b(v, "top_edge");
            let (grass, dirt) = (col(v, "grass_color"), col(v, "dirt_color"));
            let total_rows = grass_rows + dirt_rows;
            let border_height = total_rows * block;
            let overlap_px = clamp(n(v, "overlap"), 0.0, 8.0) * block;
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let new_height = ih + border_height - overlap_px;
            // The picture and the blocks swap places with the top edge
            let image_y = if top_edge { border_height - overlap_px } else { 0.0 };
            // (second line: where the block band starts)
            let border_y = if top_edge { 0.0 } else { ih - overlap_px };
            let cols = ((iw + block - 1.0) / block).trunc() as i64;
            let mut canvas = Canvas::new(width_of(image), new_height as usize)?;
            canvas.draw_picture(image, 0.0, image_y)?;
            // One column of blocks per iteration
            for c in 0..cols {
                // The top row of some columns is left out, which makes the edge jagged
                let jagged = hash01(c, 0, 42) > 0.5;
                // Blocks of the column
                for row in 0..total_rows as i64 {
                    let x = c as f64 * block;
                    // Blocks stack away from the picture: bottom edge downwards, top edge upwards
                    let y = if top_edge {
                        border_height - (row + 1) as f64 * block
                    } else {
                        border_y + row as f64 * block
                    };
                    // Row counted from the outer edge of the band
                    let row_from_top = if top_edge {
                        total_rows as i64 - 1 - row
                    } else {
                        row
                    };
                    // Skip blocks above the jagged edge
                    if row_from_top == 0 && jagged {
                        continue;
                    }
                    let variation = hash01(c, row, 137);
                    // Grass rows vary red/blue and green separately, dirt rows share one variation; casts truncate towards zero
                    let base = if (row_from_top as f64) < grass_rows {
                        let r_var = (variation * 20.0 - 10.0).trunc();
                        let g_var = (variation * 30.0 - 15.0).trunc();
                        px(
                            clamp(grass.r + r_var, 0.0, 255.0),
                            clamp(grass.g + g_var, 0.0, 255.0),
                            clamp(grass.b + r_var, 0.0, 255.0),
                            255.0,
                        )
                    } else {
                        let d_var = (variation * 24.0 - 12.0).trunc();
                        px(
                            clamp(dirt.r + d_var, 0.0, 255.0),
                            clamp(dirt.g + d_var, 0.0, 255.0),
                            clamp(dirt.b + d_var + 4.0, 0.0, 255.0),
                            255.0,
                        )
                    };
                    let draw_width = block.min(iw - x);
                    // Blocks beyond the right edge
                    if draw_width <= 0.0 {
                        continue;
                    }
                    canvas.rect(x, y, draw_width, block, &fill(rgba_of(base), false))?;
                    // Some blocks get a darker speckle
                    if hash01(c, row + 100, 271) > 0.6 {
                        let speckle = ((block / 4.0).trunc()).max(1.0);
                        let dark = px(
                            clamp(base.r - 25.0, 0.0, 255.0),
                            clamp(base.g - 20.0, 0.0, 255.0),
                            clamp(base.b - 20.0, 0.0, 255.0),
                            255.0,
                        );
                        canvas.rect(
                            x + hash01(c, row, 311) * (block - speckle),
                            y + hash01(c, row, 419) * (block - speckle),
                            speckle,
                            speckle,
                            &fill(rgba_of(dark), false),
                        )?;
                    }
                }
            }
            canvas.finish()
        },
    )
}

const MOSAIC_SEED: i64 = 9031;

/// Fills one polygon with the picture colour at its centre and outlines it when a border is wanted.
fn tile(
    canvas: &mut Canvas,
    image: &RgbaImage,
    points: &[(f64, f64)],
    centre: (f64, f64),
    border: Option<&Paint>,
) -> Result<(), EffectError> {
    let c = bilinear_sample(image, centre.0, centre.1);
    let path = polygon(points);
    canvas.path(&path, &fill(rgba_of(c), true))?;
    // A border needs width and opacity
    if let Some(paint) = border {
        canvas.path(&path, paint)?;
    }
    Ok(())
}

fn mosaic_polygon() -> Arc<dyn ImageEffect> {
    fx(
        "mosaic_polygon",
        "Mosaic polygon",
        "hexagon",
        "Creates a mosaic using hexagonal or triangular polygon tiles.",
        vec![
            islider("cell_size", "Cell size", 8.0, 80.0, 24.0),
            eparam(
                "shape",
                "Shape",
                "Hexagon",
                &[("Hexagon", "Hexagon"), ("Triangle", "Triangle")],
            ),
            fslider("border_width", "Border width", 0.0, 6.0, 1.0),
            fslider("border_opacity", "Border opacity", 0.0, 100.0, 45.0),
            fslider("randomness", "Randomness", 0.0, 100.0, 18.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image) as f64, height_of(image) as f64);
            // Empty picture
            if w == 0.0 || h == 0.0 {
                return Ok(image.clone());
            }
            let cell_size = clamp(n(v, "cell_size"), 8.0, 80.0);
            let border_width = clamp(n(v, "border_width"), 0.0, 6.0);
            let randomness = clamp(n(v, "randomness"), 0.0, 100.0) / 100.0;
            let stroke_alpha = clamp_to_byte(255.0 * (clamp(n(v, "border_opacity"), 0.0, 100.0) / 100.0));
            let outline = Paint {
                color: color(0.0, 0.0, 0.0, stroke_alpha),
                style: PaintStyle::Stroke,
                join: StrokeJoin::Round,
                stroke_width: border_width,
                ..Paint::default()
            };
            // The outline is drawn only with width and opacity
            let border = if border_width > 0.0 && stroke_alpha > 0.0 {
                Some(&outline)
            } else {
                None
            };
            let mut canvas = Canvas::new(width_of(image), height_of(image))?;
            // Hexagons: flat-topped, columns spaced 1.5 radii apart, odd columns shifted down by half a cell
            if s(v, "shape") == "Hexagon" {
                let radius = cell_size * 0.5;
                let vertical = 1.7320508 * radius;
                let horizontal = 1.5 * radius;
                let jitter = randomness * radius * 0.45;
                let mut col: i64 = -1;
                // Columns until the right edge is passed
                loop {
                    let centre_x = radius + col as f64 * horizontal;
                    // Past the right edge: done
                    if centre_x > w + radius {
                        break;
                    }
                    // Odd columns are shifted down by half a cell
                    let start_y = radius + if (col & 1) != 0 { vertical * 0.5 } else { 0.0 };
                    let mut centre_y = start_y - vertical;
                    // Hexagons down the column
                    while centre_y < h + radius {
                        let gx = col + 4096;
                        let gy = ((centre_y + vertical) / vertical.max(0.0001)).floor() as i64;
                        let cx = centre_x + (hash01(gx, gy, MOSAIC_SEED ^ 17) * 2.0 - 1.0) * jitter;
                        let cy = centre_y + (hash01(gx, gy, MOSAIC_SEED ^ 73) * 2.0 - 1.0) * jitter;
                        let corners: Vec<(f64, f64)> = (0..6)
                            .map(|i| {
                                let angle =
                                    (std::f64::consts::PI / 3.0) * f64::from(i) - std::f64::consts::PI / 6.0;
                                (cx + angle.cos() * radius, cy + angle.sin() * radius)
                            })
                            .collect();
                        tile(&mut canvas, image, &corners, (cx, cy), border)?;
                        centre_y += vertical;
                    }
                    col += 1;
                }
            } else {
                // Triangles: alternating up and down triangles on a grid
                let side = cell_size;
                let tri_height = side * 0.8660254;
                let half_side = side * 0.5;
                let jitter = randomness * side * 0.3;
                let rows = (h / tri_height).ceil() as i64 + 2;
                let cols = (w / half_side).ceil() as i64 + 2;
                // Rows then columns of triangles
                for row in -1..rows {
                    let base_y = row as f64 * tri_height;
                    // Each cell holds one triangle
                    for col in -1..cols {
                        let base_x = col as f64 * half_side;
                        let up = ((row + col) & 1) == 0;
                        // Up triangles have the apex on top, down triangles on the bottom
                        let p1 = if up {
                            (base_x, base_y + tri_height)
                        } else {
                            (base_x, base_y)
                        };
                        // Second corner
                        let p2 = if up {
                            (base_x + half_side, base_y)
                        } else {
                            (base_x + side, base_y)
                        };
                        // Third corner
                        let p3 = if up {
                            (base_x + side, base_y + tri_height)
                        } else {
                            (base_x + half_side, base_y + tri_height)
                        };
                        let cx = (p1.0 + p2.0 + p3.0) / 3.0
                            + (hash01(col, row, MOSAIC_SEED ^ 173) * 2.0 - 1.0) * jitter;
                        let cy = (p1.1 + p2.1 + p3.1) / 3.0
                            + (hash01(col, row, MOSAIC_SEED ^ 719) * 2.0 - 1.0) * jitter;
                        tile(&mut canvas, image, &[p1, p2, p3], (cx, cy), border)?;
                    }
                }
            }
            canvas.finish()
        },
    )
}

const TILE_SEED: i64 = 5923;

fn mosaic_tile_border() -> Arc<dyn ImageEffect> {
    fx(
        "mosaic_tile_border",
        "Mosaic tile border",
        "grid_3x3",
        "Adds a colorful mosaic tile border with individual square tiles, grout lines, and subtle per-tile variation.",
        vec![
            inum("border_size", "Border size", 12.0, 300.0, 48.0),
            fslider("tile_size", "Tile size", 4.0, 60.0, 14.0),
            cparam("grout_color", "Grout color", [210, 205, 195, 255]),
            fslider("grout_width", "Grout width", 0.5, 8.0, 2.0),
            fslider("color_variety", "Color variety", 0.0, 100.0, 70.0),
            fslider("saturation", "Saturation", 0.0, 100.0, 85.0),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 12.0, 300.0);
            let tile_sz = clamp(n(v, "tile_size"), 4.0, 60.0);
            let grout_w = clamp(n(v, "grout_width"), 0.5, 8.0);
            let variety = clamp(n(v, "color_variety"), 0.0, 100.0) / 100.0;
            let sat = clamp(n(v, "saturation"), 0.0, 100.0);
            let grout = col(v, "grout_color");
            let grout_half = grout_w * 0.5;
            let frame = bands(image, border as usize, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let tile_col = (xf / tile_sz).floor() as i64;
                let tile_row = (yf / tile_sz).floor() as i64;
                let (within_x, within_y) = (xf % tile_sz, yf % tile_sz);
                // Grout near the tile edges
                if within_x < grout_half
                    || within_x > tile_sz - grout_half
                    || within_y < grout_half
                    || within_y > tile_sz - grout_half
                {
                    // Grout pixel
                    return grout;
                }
                // Tile colour from a hash: hue, and brightness between 55 and 95 percent
                let hue = hash01(tile_col, tile_row, TILE_SEED) * 360.0 * variety;
                let brightness = 55.0 + hash01(tile_col ^ 0x55, tile_row ^ 0xaa, TILE_SEED ^ 0x17) * 40.0;
                let [tr, tg, tb] = hsv_to_rgb(hue / 360.0, sat / 100.0, brightness / 100.0);
                // Darken near the grout (bevel) and add very fine ceramic noise
                let dist_from_edge = (within_x - grout_half)
                    .min(tile_sz - grout_half - within_x)
                    .min((within_y - grout_half).min(tile_sz - grout_half - within_y));
                let bevel_shade = smooth_step(tile_sz * 0.15, 0.0, dist_from_edge) * 0.2;
                let noise = (hash01(x as i64, y as i64, TILE_SEED ^ 0x99) - 0.5) * 0.06;
                let channel = |t: f64| ((t * 255.0).round_ties_even() / 255.0 - bevel_shade + noise) * 255.0;
                px(channel(tr), channel(tg), channel(tb), 255.0)
            })?;
            let mut canvas = Canvas::from_image(&frame)?;
            canvas.draw_picture(image, border, border)?;
            // Grout line around the picture, not anti-aliased
            canvas.rect(
                border - grout_w * 0.5,
                border - grout_w * 0.5,
                width_of(image) as f64 + grout_w,
                height_of(image) as f64 + grout_w,
                &stroke(rgba_of(grout), grout_w, false),
            )?;
            canvas.finish()
        },
    )
}

fn neon_glow_border() -> Arc<dyn ImageEffect> {
    fx(
        "neon_glow_border",
        "Neon glow border",
        "zap",
        "Adds a vibrant neon light tube border with a diffused outer glow on a dark background.",
        vec![
            inum("border_size", "Border size", 10.0, 200.0, 50.0),
            cparam("neon_color", "Neon color", [0, 255, 200, 255]),
            fslider("glow_intensity", "Glow intensity", 10.0, 100.0, 75.0),
            fslider("tube_width", "Tube width", 1.0, 20.0, 4.0),
            cparam("bg_color", "Background color", [10, 10, 18, 255]),
            bparam("double_tube", "Double tube", false),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 10.0, 200.0);
            let glow = clamp(n(v, "glow_intensity"), 10.0, 100.0) / 100.0;
            let tube = clamp(n(v, "tube_width"), 1.0, 20.0);
            let neon = col(v, "neon_color");
            let (new_w, new_h) = (
                width_of(image) as f64 + border * 2.0,
                height_of(image) as f64 + border * 2.0,
            );
            let mut canvas = Canvas::new(new_w as usize, new_h as usize)?;
            canvas.clear(col(v, "bg_color"));
            canvas.draw_picture(image, border, border)?;
            // The tube runs along the middle of the border band
            let tube_offset = border * 0.5;
            let tube_rect = (
                tube_offset,
                tube_offset,
                new_w - tube_offset * 2.0,
                new_h - tube_offset * 2.0,
            );
            let glow_sigma = border * 0.35 * glow;
            // One stroke of the given width, colour and optional blur sigma (the blur is the image filter stand-in for the mask filter)
            let mut draw = |r: (f64, f64, f64, f64),
                            width: f64,
                            c: Rgba,
                            sigma: Option<f64>|
             -> Result<(), EffectError> {
                let paint = stroke(c, width, true);
                // Blur filter only when a sigma is given
                let paint = match sigma {
                    Some(sigma) => blurred(paint, sigma)?,
                    None => paint,
                };
                canvas.rect(r.0, r.1, r.2, r.3, &paint)
            };
            // Outer glow, mid glow, white core, then the coloured tube on top
            draw(
                tube_rect,
                tube * 5.0,
                with_alpha(neon, (120.0 * glow).trunc()),
                Some(glow_sigma),
            )?;
            draw(
                tube_rect,
                tube * 3.0,
                with_alpha(neon, (180.0 * glow).trunc()),
                Some(glow_sigma * 0.35),
            )?;
            draw(
                tube_rect,
                tube,
                color(255.0, 255.0, 255.0, (220.0 * glow).trunc()),
                None,
            )?;
            draw(
                tube_rect,
                tube * 1.4,
                with_alpha(neon, (240.0 * glow).trunc()),
                None,
            )?;
            // Optional second tube further in
            if b(v, "double_tube") {
                let inner_offset = border * 0.78;
                let inner = (
                    inner_offset,
                    inner_offset,
                    new_w - inner_offset * 2.0,
                    new_h - inner_offset * 2.0,
                );
                draw(
                    inner,
                    tube * 2.5,
                    with_alpha(neon, (100.0 * glow).trunc()),
                    Some(glow_sigma * 0.25),
                )?;
                draw(inner, tube * 0.8, with_alpha(neon, (200.0 * glow).trunc()), None)?;
            }
            canvas.finish()
        },
    )
}
