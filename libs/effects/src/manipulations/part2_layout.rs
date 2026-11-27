//! Geometry and layout manipulations of the second half: resize canvas, resize image, the four rotations, rounded corners,
//! scale, skew, symmetry, tile repeat, tile shuffle, twirl and wave distortion.
//! Original: `ImageEffects/Manipulations/{ResizeCanvas, Resize, Rotate*, RoundedCorners, Scale, Skew, Symmetry, TileRepeat,
//! TileShuffle, Twirl, WaveDistortion}ImageEffect.cs`. Ported from: `$TS manipulations/geometry-effects.ts`.

use super::part1_pixels::{generate_image, pixel_at};
use super::part2_transform::{
    Canvas, RectF, compose, draw_rect, draw_transformed, map_bounds, resize_catmull_rom, rotation,
    rounded_rect_coverage, skewing, translation,
};
use crate::adjustments::pixels::{clamp, clamp_to_byte, fround};
use crate::adjustments::{SLIDER, define_in};
use crate::helpers::{bool_of, color_of, num, str_of};
use crate::{
    EffectCategory, EffectError, EffectParam, ImageEffect, NumericOptions, bool_param, color_param,
    enum_param, float_slider, int_numeric, int_slider,
};
use std::sync::Arc;
use sx_color::{Rgba, round_half_even};
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// Builds an effect of the manipulations category.
pub(super) fn define(
    id: &str,
    name: &str,
    icon_key: &str,
    description: &str,
    parameters: Vec<EffectParam>,
    body: fn(&RgbaImage, &Object) -> Result<RgbaImage, EffectError>,
) -> Arc<dyn ImageEffect> {
    define_in(
        EffectCategory::Manipulations,
        id,
        name,
        icon_key,
        description,
        parameters,
        body,
    )
}

/// An enum parameter; a default that is not an option is a programming error caught by the schema test.
fn choice(key: &str, label: &str, default: &str, options: &[(&str, &str)]) -> EffectParam {
    enum_param(key, label, default, options, None).unwrap_or_else(|_| bool_param(key, label, false, None))
}

/// A whole-number box of the `$TS` builders (increment 1).
fn numeric(key: &str, label: &str, min: f64, max: f64, default: f64) -> EffectParam {
    int_numeric(key, label, min, max, default, &NumericOptions::default())
}

/// A copy of the picture (the result is always a new picture).
fn same(image: &RgbaImage) -> Result<RgbaImage, EffectError> {
    Ok(image.clone())
}

fn rotate_180(image: &RgbaImage, _: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = (i64::from(image.width()), i64::from(image.height()));
    // Both axes mirrored
    generate_image(image.width(), image.height(), |x, y| {
        pixel_at(image, ((height - 1 - y) * width + (width - 1 - x)) as usize)
    })
}

fn rotate_90_counter_clockwise(image: &RgbaImage, _: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    // Canvas translate (0, height of the result) then rotate 270 degrees
    let matrix = compose(&rotation(270.0, 0.0, 0.0), &translation(0.0, width));
    draw_transformed(image, &matrix, height as usize, width as usize, [0; 4])
}

fn rotate_90_clockwise(image: &RgbaImage, _: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    // Canvas translate (width of the result, 0) then rotate 90 degrees
    let matrix = compose(&rotation(90.0, 0.0, 0.0), &translation(height, 0.0));
    draw_transformed(image, &matrix, height as usize, width as usize, [0; 4])
}

fn rotate_custom(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let angle = num(v, "angle");
    let auto_resize = bool_of(v, "auto_resize");
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    // Multiples of 90 with auto resize turn the canvas exactly (Original: RotateOrthogonal)
    if angle % 90.0 == 0.0 && auto_resize {
        let turn = ((angle.trunc() % 360.0) + 360.0) % 360.0;
        let swapped = turn == 90.0 || turn == 270.0;
        // Quarter turns by 90 or 270 swap the sides
        let (w, h) = if swapped { (height, width) } else { (width, height) };
        // Each quarter turn has its own translation after the rotation
        let shift = if turn == 90.0 {
            translation(w, 0.0)
        } else if turn == 180.0 {
            translation(w, h)
        } else if turn == 270.0 {
            translation(0.0, h)
        } else {
            translation(0.0, 0.0)
        };
        let matrix = compose(&rotation(turn, 0.0, 0.0), &shift);
        // The turned picture on the exact canvas
        return draw_transformed(image, &matrix, w as usize, h as usize, [0; 4]);
    }
    // Arbitrary angle with auto resize: the canvas grows to the bounding box of the rotated image
    if auto_resize {
        let (min_x, min_y, max_x, max_y) =
            map_bounds(&rotation(angle, width / 2.0, height / 2.0), width, height);
        let new_width = (max_x - min_x).ceil();
        let new_height = (max_y - min_y).ceil();
        let centered = compose(
            &translation(-width / 2.0, -height / 2.0),
            &rotation(angle, 0.0, 0.0),
        );
        let matrix = compose(&centered, &translation(new_width / 2.0, new_height / 2.0));
        // The rotated picture on the grown canvas
        return draw_transformed(image, &matrix, new_width as usize, new_height as usize, [0; 4]);
    }
    // Without auto resize the rotated image is clipped to the original canvas
    draw_transformed(
        image,
        &rotation(angle, width / 2.0, height / 2.0),
        image.width() as usize,
        image.height() as usize,
        [0; 4],
    )
}

fn resize_canvas(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (left, top) = (num(v, "left"), num(v, "top"));
    let new_width = f64::from(image.width()) + left + num(v, "right");
    let new_height = f64::from(image.height()) + top + num(v, "bottom");
    // An empty canvas leaves the image alone
    if new_width <= 0.0 || new_height <= 0.0 {
        return same(image);
    }
    let color = color_of(v, "background_color");
    draw_transformed(
        image,
        &translation(left, top),
        new_width as usize,
        new_height as usize,
        [color.r, color.g, color.b, color.a],
    )
}

/// Original: ResolveTargetSize for the effect's own parameters (anchor LargestDimension).
fn resolve_target_size(
    source_width: f64,
    source_height: f64,
    requested_width: f64,
    requested_height: f64,
    maintain: bool,
) -> (f64, f64) {
    let width = requested_width.max(0.0);
    let height = requested_height.max(0.0);
    // Free resizing: zero means "keep that dimension"
    if !maintain {
        // A requested size wins, a zero keeps the source size
        return (
            if width > 0.0 { width } else { source_width }, // requested width or source
            // Same rule for the height
            if height > 0.0 { height } else { source_height },
        );
    }
    // Nothing requested
    if width <= 0.0 && height <= 0.0 {
        return (source_width, source_height);
    }
    // Only a height: derive the width
    if width <= 0.0 {
        return (
            round_half_even((height / source_height) * source_width).max(1.0),
            height,
        );
    }
    // Only a width: derive the height
    if height <= 0.0 {
        return (
            width,
            round_half_even((width / source_width) * source_height).max(1.0),
        );
    }
    // Both: scale by the larger ratio so the result covers the requested box
    let ratio = (width / source_width).max(height / source_height);
    (
        round_half_even(source_width * ratio).max(1.0),
        round_half_even(source_height * ratio).max(1.0),
    )
}

fn resize_image(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = resolve_target_size(
        f64::from(image.width()),
        f64::from(image.height()),
        num(v, "width"),
        num(v, "height"),
        bool_of(v, "maintain_aspect_ratio"),
    );
    resize_catmull_rom(image, width as usize, height as usize)
}

fn scale(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (source_width, source_height) = (f64::from(image.width()), f64::from(image.height()));
    let width_percentage = num(v, "width_percentage");
    let height_percentage = num(v, "height_percentage");
    // Both percentages zero: unchanged
    if width_percentage <= 0.0 && height_percentage <= 0.0 {
        return same(image);
    }
    let mut width = round_half_even(fround((width_percentage / 100.0) * source_width));
    let mut height = round_half_even(fround((height_percentage / 100.0) * source_height));
    // A zero dimension follows the other one, keeping the aspect ratio
    if width == 0.0 {
        width = round_half_even((height / source_height) * source_width);
    } else if height == 0.0 {
        height = round_half_even((width / source_width) * source_height);
    }
    // Still empty: unchanged
    if width <= 0.0 || height <= 0.0 {
        return same(image);
    }
    resize_catmull_rom(image, width as usize, height as usize)
}

fn skew(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let horizontally = num(v, "horizontally");
    let vertically = num(v, "vertically");
    // No skew requested
    if horizontally == 0.0 && vertically == 0.0 {
        return same(image);
    }
    let matrix = skewing(
        ((horizontally * std::f64::consts::PI) / 180.0).tan(),
        ((vertically * std::f64::consts::PI) / 180.0).tan(),
    );
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    // Auto resize: the canvas becomes the bounding box of the skewed image, shifted to start at the origin
    if bool_of(v, "auto_resize") {
        let (min_x, min_y, max_x, max_y) = map_bounds(&matrix, width, height);
        return draw_transformed(
            image,
            &compose(&matrix, &translation(-min_x, -min_y)),
            (max_x - min_x).ceil().max(1.0) as usize,
            (max_y - min_y).ceil().max(1.0) as usize,
            [0; 4],
        );
    }
    draw_transformed(
        image,
        &matrix,
        image.width() as usize,
        image.height() as usize,
        [0; 4],
    )
}

fn rounded_corners(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let radius = num(v, "corner_radius");
    // No radius: unchanged
    if radius <= 0.0 {
        return same(image);
    }
    let (width, height) = (image.width() as usize, f64::from(image.height()));
    // Anti-aliased clip: alpha is scaled by the coverage of the rounded rectangle
    generate_image(image.width(), image.height(), |x, y| {
        let pixel = pixel_at(image, y as usize * width + x as usize);
        let coverage = rounded_rect_coverage(x as f64, y as f64, width as f64, height, radius);
        // Fully covered pixels stay as they are
        if coverage >= 1.0 {
            return pixel;
        }
        [
            pixel[0],
            pixel[1],
            pixel[2],
            clamp_to_byte(f64::from(pixel[3]) * coverage),
        ]
    })
}

fn symmetry(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let mut result = Canvas::from_image(image);
    let rect = |left, top, right, bottom| RectF {
        left,
        top,
        right,
        bottom,
    };
    // The half named first is mirrored onto the other half (source-over, like DrawBitmap of the mirrored half)
    match str_of(v, "direction").as_str() {
        // The source rectangle is listed right to left, which mirrors the sampling
        "LeftToRight" => draw_rect(
            &mut result,
            image,
            rect(width / 2.0, 0.0, 0.0, height),
            rect(width / 2.0, 0.0, width, height),
        ),
        "RightToLeft" => draw_rect(
            &mut result,
            image,
            rect(width, 0.0, width / 2.0, height),
            rect(0.0, 0.0, width / 2.0, height),
        ),
        "TopToBottom" => draw_rect(
            &mut result,
            image,
            rect(0.0, height / 2.0, width, 0.0),
            rect(0.0, height / 2.0, width, height),
        ),
        // Bottom to top, also the fallback of an unknown name
        _ => draw_rect(
            &mut result,
            image,
            rect(0.0, height, width, height / 2.0),
            rect(0.0, 0.0, width, height / 2.0),
        ),
    }
    result.into_image()
}

fn tile_repeat(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let cols = num(v, "columns").max(1.0);
    let rows = num(v, "rows").max(1.0);
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let tile_w = fround(width / cols);
    let tile_h = fround(height / rows);
    // The canvas starts empty; the tiles are drawn on top
    let mut result = Canvas::filled(image.width() as usize, image.height() as usize, [0; 4]);
    // The whole picture is the source of every tile
    let whole = RectF {
        left: 0.0,
        top: 0.0,
        right: width,
        bottom: height,
    };
    // One scaled copy of the whole image per grid cell
    for r in 0..rows as usize {
        for c in 0..cols as usize {
            let (c, r) = (c as f64, r as f64);
            let cell = RectF {
                left: c * tile_w,
                top: r * tile_h,
                right: (c + 1.0) * tile_w,
                bottom: (r + 1.0) * tile_h,
            };
            draw_rect(&mut result, image, whole, cell);
        }
    }
    result.into_image()
}

fn tile_shuffle(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let cols = clamp(num(v, "columns"), 1.0, 100.0) as usize;
    let rows = clamp(num(v, "rows"), 1.0, 100.0) as usize;
    let gap = clamp(num(v, "gap"), 0.0, 50.0);
    let gap_color = color_of(v, "gap_color");
    let total_tiles = cols * rows;
    let mut indices: Vec<usize> = (0..total_tiles).collect();
    // Fisher-Yates with a deterministic xorshift32 generator (seed 42), like the original
    let mut rng: i32 = 42;
    // Swap each tile with a pseudo random earlier one
    for i in (1..total_tiles).rev() {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let j = ((rng & 0x7fff_ffff) as usize) % (i + 1);
        indices.swap(i, j);
    }
    let tile_w = fround(f64::from(image.width()) / cols as f64);
    let tile_h = fround(f64::from(image.height()) / rows as f64);
    // Gap color first, then the shuffled tiles on top
    let mut result = Canvas::filled(
        image.width() as usize,
        image.height() as usize,
        [gap_color.r, gap_color.g, gap_color.b, gap_color.a],
    );
    // Draw each destination tile from its shuffled source tile
    for (dest, source) in indices.iter().enumerate() {
        let (src_col, src_row) = ((source % cols) as f64, (source / cols) as f64);
        let (dst_col, dst_row) = ((dest % cols) as f64, (dest / cols) as f64);
        let src = RectF {
            left: src_col * tile_w,
            top: src_row * tile_h,
            right: (src_col + 1.0) * tile_w,
            bottom: (src_row + 1.0) * tile_h,
        };
        let dst = RectF {
            left: dst_col * tile_w + gap * 0.5,
            top: dst_row * tile_h + gap * 0.5,
            right: (dst_col + 1.0) * tile_w - gap * 0.5,
            bottom: (dst_row + 1.0) * tile_h - gap * 0.5,
        };
        draw_rect(&mut result, image, src, dst);
    }
    result.into_image()
}

fn twirl(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let right = width as f64 - 1.0;
    let bottom = height as f64 - 1.0;
    let radius =
        ((width.min(height) as f64 * clamp(num(v, "radius_percentage"), 1.0, 100.0)) / 100.0).max(1.0);
    let cx = (clamp(num(v, "center_x_percentage"), 0.0, 100.0) / 100.0) * right;
    let cy = (clamp(num(v, "center_y_percentage"), 0.0, 100.0) / 100.0) * bottom;
    let angle_rad = (num(v, "angle") * std::f64::consts::PI) / 180.0;
    // No rotation: unchanged
    if angle_rad.abs() < 0.0001 {
        return same(image);
    }
    generate_image(image.width(), image.height(), |x, y| {
        let dx = x as f64 - cx;
        let dy = y as f64 - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        // Outside the radius (and at the center) the pixel stays
        if dist >= radius || dist <= 0.0001 {
            return pixel_at(image, y as usize * width + x as usize);
        }
        // The sampling angle is turned back by an amount that fades toward the edge
        let theta = dy.atan2(dx) - angle_rad * (1.0 - dist / radius);
        let sy = clamp(round_half_even(cy + dist * theta.sin()), 0.0, bottom) as usize;
        let sx = clamp(round_half_even(cx + dist * theta.cos()), 0.0, right) as usize;
        pixel_at(image, sy * width + sx)
    })
}

fn wave_distortion(image: &RgbaImage, v: &Object) -> Result<RgbaImage, EffectError> {
    let amplitude = num(v, "amplitude");
    // No amplitude: unchanged
    if amplitude <= 0.0 {
        return same(image);
    }
    let direction = str_of(v, "direction");
    let freq = (std::f64::consts::PI * 2.0) / num(v, "wavelength").max(10.0);
    let (width, height) = (image.width() as usize, image.height() as usize);
    let horizontal = direction == "Horizontal" || direction == "Both";
    let vertical = direction == "Vertical" || direction == "Both";
    generate_image(image.width(), image.height(), |x, y| {
        // Offsets are truncated toward zero, like the (int) cast of the original
        let sx = if horizontal {
            x as f64 + (amplitude * (y as f64 * freq).sin()).trunc()
        } else {
            x as f64
        };
        // Vertical offsets follow the sine of the column
        let sy = if vertical {
            y as f64 + (amplitude * (x as f64 * freq).sin()).trunc()
        } else {
            y as f64
        };
        // Samples outside the image are transparent
        if sx >= 0.0 && sx < width as f64 && sy >= 0.0 && sy < height as f64 {
            pixel_at(image, sy as usize * width + sx as usize)
        } else {
            [0; 4]
        }
    })
}

/// The fourteen geometry and layout effects of the second half.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let background = color_param(
        "background_color",
        "Background color",
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
        None,
    );
    let gap_color = color_param(
        "gap_color",
        "Gap Color",
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
        None,
    );
    vec![
        define(
            "resize_canvas",
            "Resize canvas",
            "expand",
            "Resizes the canvas.",
            vec![
                numeric("top", "Top", -10000.0, 10000.0, 0.0),
                numeric("right", "Right", -10000.0, 10000.0, 0.0),
                numeric("bottom", "Bottom", -10000.0, 10000.0, 0.0),
                numeric("left", "Left", -10000.0, 10000.0, 0.0),
                background,
            ],
            resize_canvas,
        ),
        define(
            "resize_image",
            "Resize image",
            "scaling",
            "Resizes the image.",
            vec![
                numeric("width", "Width", 0.0, 10000.0, 0.0),
                numeric("height", "Height", 0.0, 10000.0, 0.0),
                bool_param("maintain_aspect_ratio", "Maintain aspect ratio", false, None),
            ],
            resize_image,
        ),
        define(
            "rotate_180",
            "Rotate 180°",
            "rotate_cw",
            "Rotates the image by 180 degrees.",
            Vec::new(),
            rotate_180,
        ),
        define(
            "rotate_90_clockwise",
            "Rotate 90° clockwise",
            "rotate_cw",
            "Rotates the image 90 degrees clockwise.",
            Vec::new(),
            rotate_90_clockwise,
        ),
        define(
            "rotate_90_counter_clockwise",
            "Rotate 90° counter clockwise",
            "rotate_ccw",
            "Rotates the image 90 degrees counter-clockwise.",
            Vec::new(),
            rotate_90_counter_clockwise,
        ),
        define(
            "rotate_custom_angle",
            "Rotate",
            "rotate_cw",
            "Rotates the image by a custom angle.",
            vec![
                float_slider("angle", "Angle", -360.0, 360.0, 0.0, &SLIDER),
                bool_param("auto_resize", "Auto resize", true, None),
            ],
            rotate_custom,
        ),
        define(
            "rounded_corners",
            "Rounded Corners",
            "square_round_corner",
            "Rounds the corners of the image.",
            vec![int_slider(
                "corner_radius",
                "Corner radius",
                0.0,
                500.0,
                20.0,
                &SLIDER,
            )],
            rounded_corners,
        ),
        define(
            "scale",
            "Scale",
            "scaling",
            "Scales the image by width and height percentages.",
            vec![
                float_slider("width_percentage", "Width %", 0.0, 500.0, 100.0, &SLIDER),
                float_slider("height_percentage", "Height %", 0.0, 500.0, 0.0, &SLIDER),
            ],
            scale,
        ),
        define(
            "skew",
            "Skew",
            "move_diagonal",
            "Skews the image horizontally and vertically.",
            vec![
                float_slider("horizontally", "Horizontally", -89.0, 89.0, 0.0, &SLIDER),
                float_slider("vertically", "Vertically", -89.0, 89.0, 0.0, &SLIDER),
                bool_param("auto_resize", "Auto resize", true, None),
            ],
            skew,
        ),
        define(
            "symmetry",
            "Symmetry",
            "flip_horizontal_2",
            "Creates bilateral symmetry by mirroring one half of the image.",
            vec![choice(
                "direction",
                "Direction",
                "LeftToRight",
                &[
                    ("Left → Right", "LeftToRight"),
                    ("Right → Left", "RightToLeft"),
                    ("Top → Bottom", "TopToBottom"),
                    ("Bottom → Top", "BottomToTop"),
                ],
            )],
            symmetry,
        ),
        define(
            "tile_repeat",
            "Tile repeat",
            "layout_grid",
            "Tiles the image into a grid of smaller copies.",
            vec![
                int_slider("columns", "Columns", 2.0, 10.0, 3.0, &SLIDER),
                int_slider("rows", "Rows", 2.0, 10.0, 3.0, &SLIDER),
            ],
            tile_repeat,
        ),
        define(
            "tile_shuffle",
            "Tile Shuffle",
            "shuffle",
            "Divides the image into a grid and randomly rearranges the tiles.",
            vec![
                int_slider("columns", "Columns", 2.0, 20.0, 4.0, &SLIDER),
                int_slider("rows", "Rows", 2.0, 20.0, 4.0, &SLIDER),
                float_slider("gap", "Gap", 0.0, 10.0, 0.0, &SLIDER),
                gap_color,
            ],
            tile_shuffle,
        ),
        define(
            "twirl",
            "Twirl",
            "loader_pinwheel",
            "Applies a twirl distortion to the image.",
            vec![
                float_slider("angle", "Angle", -360.0, 360.0, 90.0, &SLIDER),
                float_slider("radius_percentage", "Radius %", 1.0, 100.0, 50.0, &SLIDER),
                float_slider("center_x_percentage", "Center X %", 0.0, 100.0, 50.0, &SLIDER),
                float_slider("center_y_percentage", "Center Y %", 0.0, 100.0, 50.0, &SLIDER),
            ],
            twirl,
        ),
        define(
            "wave_distortion",
            "Wave distortion",
            "waves",
            "Applies a sine wave distortion to the image.",
            vec![
                int_slider("amplitude", "Amplitude", 1.0, 100.0, 20.0, &SLIDER),
                int_slider("wavelength", "Wavelength", 10.0, 500.0, 100.0, &SLIDER),
                choice(
                    "direction",
                    "Direction",
                    "Horizontal",
                    &[
                        ("Horizontal", "Horizontal"),
                        ("Vertical", "Vertical"),
                        ("Both", "Both"),
                    ],
                ),
            ],
            wave_distortion,
        ),
    ]
}
