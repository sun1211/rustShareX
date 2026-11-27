//! Legacy drawing effects DrawBorder, DrawCheckerboard, DrawImage and DrawParticles (sorted list 18..21).
//!
//! Original: `ShareX.ImageEffectsLib/Drawings/{DrawBorder,DrawCheckerboard,DrawImage,DrawParticles}.cs`.
//! Ported from: `$TS image-effects/legacy/drawings.ts`. DrawCheckerboard, DrawImage and DrawParticles run the editor
//! effect of the same original class over the mapped legacy values (see `part2_support::run_editor`).

use super::part1_define::{LegacyBody, LegacySpec, define_legacy, proper_name, property};
use super::part2_support::{default_value, editor_effect, gradient_pixels, put_pair, run_editor};
use crate::drawings::DrawingHost;
use crate::filters::common::{new_image, rect};
use crate::helpers::{
    Gradient, default_gradient, read_bool, read_color, read_enum_value, read_gradient, read_int, read_number,
    read_string,
};
use crate::{
    EffectCategory, EffectError, EffectParam, ImageEffect, LegacyKind, color_to_value, legacy_param,
    number_value,
};
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::{Image, Paint, PaintStyle, Path, RgbaImage, StrokeJoin, Surface};
use sx_sharex_json::{Object, Value};

/// The dash styles of `ImageDashStyle`.
const DASH_STYLES: [&str; 6] = ["Solid", "Dash", "Dot", "DashDot", "DashDotDot", "Custom"];
/// The placements of `ImageContentAlignment`.
pub(super) const PLACEMENTS: [&str; 9] = [
    "TopLeft",
    "TopCenter",
    "TopRight",
    "MiddleLeft",
    "MiddleCenter",
    "MiddleRight",
    "BottomLeft",
    "BottomCenter",
    "BottomRight",
];
/// The members of `DrawImageSizeMode`.
const SIZE_MODES: [&str; 4] = [
    "DontResize",
    "AbsoluteSize",
    "PercentageOfWatermark",
    "PercentageOfCanvas",
];
/// The members of `ImageRotateFlipType`.
const ROTATE_FLIPS: [&str; 8] = [
    "None",
    "Rotate90",
    "Rotate180",
    "Rotate270",
    "FlipX",
    "Rotate90FlipX",
    "FlipY",
    "Rotate90FlipY",
];
/// The members of `ImageInterpolationMode` the drawing code distinguishes.
const INTERPOLATIONS: [&str; 5] = [
    "HighQualityBicubic",
    "Bicubic",
    "HighQualityBilinear",
    "Bilinear",
    "NearestNeighbor",
];
/// The members of `ImageCompositingMode`.
const COMPOSITINGS: [&str; 2] = ["SourceOver", "SourceCopy"];

/// A choice property: the stored member name with the list of members.
pub(super) fn choice(key: &str, default: &str, options: &[&str]) -> EffectParam {
    legacy_param(
        LegacyKind::Choice,
        key,
        &proper_name(key),
        Value::from(default),
        None,
        Some(options.iter().map(|o| (*o).to_owned()).collect()),
    )
}

/// Builds a drawing of the legacy list.
pub(super) fn drawing(
    type_name: &str,
    name: &str,
    description: &str,
    parameters: Vec<EffectParam>,
    apply: LegacyBody,
) -> Arc<dyn ImageEffect> {
    define_legacy(
        EffectCategory::Drawings,
        LegacySpec {
            type_name,
            name,
            description,
            parameters,
            apply,
        },
    )
}

/// Original: `SkiaDrawing.DashEffect` lengths in multiples of the pen width; Solid and Custom have none.
fn dash_pattern(style: &str, width: f64) -> Option<Vec<f64>> {
    // Each named style repeats its on/off lengths
    match style {
        "Dash" => Some(vec![3.0 * width, width]),
        "Dot" => Some(vec![width, width]),
        "DashDot" => Some(vec![3.0 * width, width, width, width]),
        "DashDotDot" => Some(vec![3.0 * width, width, width, width, width, width]),
        _ => None,
    }
}

/// The points of a stretch `[from, to]` of the closed rectangle outline (clockwise from the top left corner).
fn outline_stretch(corners: &[(f64, f64); 5], starts: &[f64; 5], from: f64, to: f64) -> Vec<(f64, f64)> {
    // The point at a distance along the outline
    let point_at = |distance: f64| {
        let side = (0..4).rev().find(|i| starts[*i] <= distance).unwrap_or(0);
        let length = starts[side + 1] - starts[side];
        // A zero-length side has no gradient to interpolate.
        let t = if length > 0.0 {
            (distance - starts[side]) / length
        } else {
            0.0
        };
        let (a, b) = (corners[side], corners[side + 1]);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    };
    let mut points = vec![point_at(from)];
    // Corners strictly inside the stretch are part of the polyline
    // Visit the three inner corners between the four sides.
    for i in 1..4 {
        // Keep corners strictly inside the requested span.
        if starts[i] > from && starts[i] < to {
            points.push(corners[i]);
        }
    }
    points.push(point_at(to));
    points
}

/// Draws the border rectangle (the pen sits inside it) with a dash pattern, emulating Skia's dash path effect.
fn stroke_rect(
    surface: &mut Surface,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    pen: &Paint,
    dash: Option<&[f64]>,
) -> Result<(), EffectError> {
    // A solid border is one stroked rectangle
    let Some(pattern) = dash else {
        surface.draw_rect(rect(x, y, w, h), pen)?;
        return Ok(());
    };
    let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)];
    let starts = [0.0, w, w + h, 2.0 * w + h, 2.0 * (w + h)];
    let total = starts[4];
    let total_pattern: f64 = pattern.iter().sum();
    // An empty outline or pattern draws nothing (and would never end)
    if total <= 0.0 || total_pattern <= 0.0 {
        return Ok(());
    }
    // Dashes have flat ends, joins stay round
    let dash_pen = Paint {
        join: StrokeJoin::Round,
        ..pen.clone()
    };
    let mut position = 0.0;
    // Walk the outline pattern element by element; even elements are drawn, odd ones are gaps
    for (index, length) in pattern.iter().cycle().enumerate() {
        // Stop once the pattern has covered the whole perimeter.
        if position >= total {
            break;
        }
        let end = (position + length).min(total);
        // The "on" elements become polylines through the corners they cross
        if index % 2 == 0 {
            let points = outline_stretch(&corners, &starts, position, end);
            let mut path = Path::new();
            // Build the polygon path point by point.
            for (i, (px, py)) in points.into_iter().enumerate() {
                // The first point starts the path, the rest extend it.
                if i == 0 {
                    path.move_to(px, py);
                } else {
                    path.line_to(px, py);
                }
            }
            surface.draw_path(&path, &dash_pen)?;
        }
        position += length;
    }
    Ok(())
}

/// The border layer on a transparent canvas: the flat colour, or white that the gradient colours afterwards.
fn border_layer(
    width: u32,
    height: u32,
    size: f64,
    dash: Option<&[f64]>,
    color: Rgba,
    gradient: Option<&Gradient>,
) -> Result<RgbaImage, EffectError> {
    let mut surface = Surface::new(width, height)?;
    let pen = Paint {
        // The gradient takes the colours from its own pixels, so the stroke only provides the coverage
        color: if gradient.is_some() {
            Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            }
        } else {
            color
        },
        style: PaintStyle::Stroke,
        stroke_width: size,
        join: StrokeJoin::Round,
        ..Paint::default()
    };
    // The stroke sits inside the rectangle, so the rectangle is inset by half the pen
    stroke_rect(
        &mut surface,
        size / 2.0,
        size / 2.0,
        (f64::from(width) - size).max(0.0),
        (f64::from(height) - size).max(0.0),
        &pen,
        dash,
    )?;
    let layer = surface.read_rgba()?;
    // A flat colour is done
    let Some(gradient) = gradient else {
        return Ok(layer);
    };
    // The gradient over the whole canvas; its alpha multiplies the stroke coverage
    let colors = gradient_pixels(width as usize, height as usize, gradient)?;
    let mut data = layer.data().to_vec();
    // Pair every layer pixel with its fill pixel.
    for (pixel, fill) in data
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(colors.data().as_chunks::<4>().0)
    {
        let coverage = u32::from(pixel.get(3).copied().unwrap_or(0));
        let fill_alpha = u32::from(fill.get(3).copied().unwrap_or(0));
        // Straight colour from the gradient, alpha is the product of both coverages
        pixel.copy_from_slice(&[
            fill.first().copied().unwrap_or(0),
            fill.get(1).copied().unwrap_or(0),
            fill.get(2).copied().unwrap_or(0),
            (coverage * fill_alpha / 255) as u8,
        ]);
    }
    new_image(width as usize, height as usize, data)
}

/// Original: `DrawBorder` — a border (optionally dashed or gradient) around or inside the picture.
fn draw_border() -> Arc<dyn ImageEffect> {
    drawing(
        "DrawBorder",
        "Border",
        "Draws a border around or inside the image.",
        vec![
            choice("Type", "Outside", &["Outside", "Inside"]),
            property(LegacyKind::Int, "Size", number_value(1.0), None),
            choice("DashStyle", "Solid", &DASH_STYLES),
            property(LegacyKind::ColorText, "Color", Value::from("Black"), None),
            property(LegacyKind::Flag, "UseGradient", Value::Bool(false), None),
            property(
                LegacyKind::Gradient,
                "Gradient",
                default_value(
                    r#"{"Type":"Vertical","Colors":[{"Color":"68, 120, 194","Location":0},{"Color":"13, 58, 122","Location":50},{"Color":"6, 36, 78","Location":50},{"Color":"23, 89, 174","Location":100}]}"#,
                ),
                None,
            ),
        ],
        Arc::new(|image, values, _| {
            // 1. The property keeps the size at 1 or more
            let size = read_int(values, "Size", 1).max(1);
            let inside = read_enum_value(values, "Type", &["Outside", "Inside"], "Outside") == "Inside";
            let style = read_enum_value(values, "DashStyle", &DASH_STYLES, "Solid");
            let dash = dash_pattern(&style, size as f64);
            let gradient = read_gradient(values, "Gradient", default_gradient());
            // 2. The outside border grows the canvas by the border on every side
            let grow = if inside { 0 } else { size as u32 * 2 };
            let (width, height) = (image.width() + grow, image.height() + grow);
            // 3. Only a valid gradient replaces the flat colour
            let use_gradient = read_bool(values, "UseGradient", false) && !gradient.colors.is_empty();
            let layer = border_layer(
                width,
                height,
                size as f64,
                dash.as_deref(),
                read_color(
                    values,
                    "Color",
                    Rgba {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 255,
                    },
                ),
                use_gradient.then_some(&gradient),
            )?;
            let (source, border) = (Image::from_rgba(image)?, Image::from_rgba(&layer)?);
            let mut surface = Surface::new(width, height)?;
            // 4. Inside: the picture first with the border over it; outside: the border first, the picture in the middle
            if inside {
                surface.draw_image(&source, 0.0, 0.0, None)?;
                surface.draw_image(&border, 0.0, 0.0, None)?;
            } else {
                surface.draw_image(&border, 0.0, 0.0, None)?;
                surface.draw_image(&source, size as f64, size as f64, None)?;
            }
            Ok(surface.read_rgba()?)
        }),
    )
}

/// A stored colour as the raw colour of an editor effect.
fn put_color(raw: &mut Object, values: &Object, key: &str, target: &str, fallback: Rgba) {
    raw.insert(target, color_to_value(read_color(values, key, fallback)));
}

/// Original: `DrawCheckerboard` — two colours in 2x2 cells of `size` pixels behind the picture.
fn draw_checkerboard(host: &Arc<dyn DrawingHost>) -> Arc<dyn ImageEffect> {
    let editor = editor_effect(host, "draw_checkerboard");
    drawing(
        "DrawCheckerboard",
        "Checkerboard",
        "Draws a checkerboard pattern behind the image.",
        vec![
            property(LegacyKind::Int, "Size", number_value(10.0), None),
            property(LegacyKind::ColorText, "Color", Value::from("LightGray"), None),
            property(LegacyKind::ColorText, "Color2", Value::from("White"), None),
        ],
        Arc::new(move |image, values, context| {
            let mut raw = Object::new();
            // The property keeps the size at 1 or more
            raw.insert("size", number_value(read_int(values, "Size", 10).max(1) as f64));
            put_color(
                &mut raw,
                values,
                "Color",
                "color",
                Rgba {
                    r: 211,
                    g: 211,
                    b: 211,
                    a: 255,
                },
            );
            put_color(
                &mut raw,
                values,
                "Color2",
                "color2",
                Rgba {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
            );
            run_editor(editor.as_ref(), image, &raw, context)
        }),
    )
}

/// Original: `DrawImage` — a picture placed on the image with placement, resize, rotation, tiling and opacity.
fn draw_image(host: &Arc<dyn DrawingHost>) -> Arc<dyn ImageEffect> {
    // The editor effect handles the interactive part; the drawing wrapper holds the metadata.
    let editor = editor_effect(host, "draw_image");
    drawing(
        "DrawImage",
        "Image",
        "Draws an image on the image.",
        vec![
            property(LegacyKind::String, "ImageLocation", Value::from(""), None),
            choice("Placement", "TopLeft", &PLACEMENTS),
            property(LegacyKind::Point, "Offset", Value::from("0, 0"), None),
            choice("SizeMode", "DontResize", &SIZE_MODES),
            property(LegacyKind::Size, "Size", Value::from("0, 0"), None),
            choice("RotateFlip", "None", &ROTATE_FLIPS),
            property(LegacyKind::Flag, "Tile", Value::Bool(false), None),
            property(LegacyKind::Flag, "AutoHide", Value::Bool(false), None),
            choice("InterpolationMode", "HighQualityBicubic", &INTERPOLATIONS),
            choice("CompositingMode", "SourceOver", &COMPOSITINGS),
            property(LegacyKind::Int, "Opacity", number_value(100.0), None),
        ],
        Arc::new(move |image, values, context| {
            let mut raw = Object::new();
            raw.insert(
                "image_location",
                Value::from(read_string(values, "ImageLocation", "")),
            );
            raw.insert(
                "placement",
                Value::from(read_enum_value(values, "Placement", &PLACEMENTS, "TopLeft")),
            );
            put_pair(&mut raw, values, "Offset", ["offset_x", "offset_y"], (0.0, 0.0));
            raw.insert(
                "size_mode",
                Value::from(read_enum_value(values, "SizeMode", &SIZE_MODES, "DontResize")),
            );
            put_pair(
                &mut raw,
                values,
                "Size",
                ["size_width", "size_height"],
                (0.0, 0.0),
            );
            raw.insert(
                "rotate_flip",
                Value::from(read_enum_value(values, "RotateFlip", &ROTATE_FLIPS, "None")),
            );
            raw.insert("tile", Value::Bool(read_bool(values, "Tile", false)));
            raw.insert("auto_hide", Value::Bool(read_bool(values, "AutoHide", false)));
            raw.insert(
                "interpolation_mode",
                Value::from(read_enum_value(
                    values,
                    "InterpolationMode",
                    &INTERPOLATIONS,
                    "HighQualityBicubic",
                )),
            );
            raw.insert(
                "compositing_mode",
                Value::from(read_enum_value(
                    values,
                    "CompositingMode",
                    &COMPOSITINGS,
                    "SourceOver",
                )),
            );
            // The property clamps the opacity to 0..100
            raw.insert(
                "opacity",
                number_value(read_number(values, "Opacity", 100.0).clamp(0.0, 100.0)),
            );
            run_editor(editor.as_ref(), image, &raw, context)
        }),
    )
}

/// The integer properties of DrawParticles with their editor keys and defaults.
const PARTICLE_INTS: [(&str, &str, f64); 8] = [
    ("ImageCount", "image_count", 1.0),
    ("RandomSizeMin", "random_size_min", 64.0),
    ("RandomSizeMax", "random_size_max", 128.0),
    ("RandomAngleMin", "random_angle_min", 0.0),
    ("RandomAngleMax", "random_angle_max", 360.0),
    ("RandomOpacityMin", "random_opacity_min", 0.0),
    ("RandomOpacityMax", "random_opacity_max", 100.0),
    ("NoOverlapOffset", "no_overlap_offset", 0.0),
];
/// The flags of DrawParticles with their editor keys.
const PARTICLE_FLAGS: [(&str, &str); 6] = [
    ("Background", "background"),
    ("RandomSize", "random_size"),
    ("RandomAngle", "random_angle"),
    ("RandomOpacity", "random_opacity"),
    ("NoOverlap", "no_overlap"),
    ("EdgeOverlap", "edge_overlap"),
];

/// Original: `DrawParticles` — pictures of a folder scattered at random places, sizes, angles and opacities.
fn draw_particles(host: &Arc<dyn DrawingHost>) -> Arc<dyn ImageEffect> {
    let editor = editor_effect(host, "draw_particles");
    let mut parameters = vec![property(LegacyKind::String, "ImageFolder", Value::from(""), None)];
    // Declaration order of the original class
    for (key, default) in [
        ("ImageCount", Some(1.0)),
        ("Background", None),
        ("RandomSize", None),
        ("RandomSizeMin", Some(64.0)),
        ("RandomSizeMax", Some(128.0)),
        ("RandomAngle", None),
        ("RandomAngleMin", Some(0.0)),
        ("RandomAngleMax", Some(360.0)),
        ("RandomOpacity", None),
        ("RandomOpacityMin", Some(0.0)),
        ("RandomOpacityMax", Some(100.0)),
        ("NoOverlap", None),
        ("NoOverlapOffset", Some(0.0)),
        ("EdgeOverlap", None),
    ] {
        // Each kind of default value maps to its own parameter type.
        parameters.push(match default {
            Some(number) => property(LegacyKind::Int, key, number_value(number), None),
            None => property(LegacyKind::Flag, key, Value::Bool(false), None),
        });
    }
    drawing(
        "DrawParticles",
        "Particles",
        "Draws particle images on the image.",
        parameters,
        Arc::new(move |image, values, context| {
            let mut raw = Object::new();
            raw.insert(
                "image_folder",
                Value::from(read_string(values, "ImageFolder", "")),
            );
            // Integer properties keep their stored whole numbers
            for (key, target, default) in PARTICLE_INTS {
                raw.insert(target, number_value(read_int(values, key, default as i64) as f64));
            }
            // The count property clamps to 1..1000
            raw.insert(
                "image_count",
                number_value(read_int(values, "ImageCount", 1).clamp(1, 1000) as f64),
            );
            // Flags
            for (key, target) in PARTICLE_FLAGS {
                raw.insert(target, Value::Bool(read_bool(values, key, false)));
            }
            run_editor(editor.as_ref(), image, &raw, context)
        }),
    )
}

/// DrawBorder, DrawCheckerboard, DrawImage and DrawParticles.
pub(super) fn effects(host: &Arc<dyn DrawingHost>) -> Vec<Arc<dyn ImageEffect>> {
    vec![
        draw_border(),
        draw_checkerboard(host),
        draw_image(host),
        draw_particles(host),
    ]
}
