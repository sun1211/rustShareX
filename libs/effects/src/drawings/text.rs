//! Text drawing effects: text and text watermark.
//!
//! Original: `ImageEffects/Drawings/{DrawText, TextWatermark}Effect.cs`. Ported from: `$TS drawings/text-effects.ts`.
//! Fonts and the clock come from the [`DrawingHost`]; without a typeface the effect leaves the picture alone.

use super::common::{
    Placement, bounds_of, contains_rect, expand_text_variables, get_position, placement_param,
};
use super::host::DrawingHost;
use super::{define, draw_on_surface};
use crate::filters::common::rect;
use crate::filters::dsl::{bparam, cparam, fslider, inum};
use crate::helpers::{bool_of, color_of, num, str_of};
use crate::{EffectError, ImageEffect, text_param};
use std::f64::consts::PI;
use std::sync::Arc;
use sx_color::Rgba;
use sx_raster::{Font, Paint, PaintStyle, StrokeJoin, Surface};

/// The two text effects in the order of `$TS`.
pub(super) fn effects(host: Arc<dyn DrawingHost>) -> Vec<Arc<dyn ImageEffect>> {
    vec![draw_text(Arc::clone(&host)), text_watermark(host)]
}

/// The font of a family, weight and style, or `None` when text cannot be drawn.
fn load_font(host: &dyn DrawingHost, family: &str, bold: bool, italic: bool, size: f64) -> Option<Font> {
    let typeface = host.typeface(family, bold, italic)?;
    Font::new(&typeface, size).ok()
}

/// Windows line endings count as one break; the text is then split on `\n`.
fn split_lines(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// A box of ink: left, top, width, height.
type InkBox = (f64, f64, f64, f64);

/// The box that holds both boxes.
fn union_box(a: InkBox, b: InkBox) -> InkBox {
    // Smallest left/top and largest right/bottom of the two
    let left = a.0.min(b.0);
    let top = a.1.min(b.1);
    let right = (a.0 + a.2).max(b.0 + b.2);
    let bottom = (a.1 + a.3).max(b.1 + b.3);
    (left, top, right - left, bottom - top)
}

/// Bounding box of a box rotated by `degrees` around the origin.
fn rotated_bounds(b: InkBox, degrees: f64) -> InkBox {
    let radians = degrees * PI / 180.0;
    let (cos, sin) = (radians.cos(), radians.sin());
    let corners = [
        (b.0, b.1),
        (b.0 + b.2, b.1),
        (b.0 + b.2, b.1 + b.3),
        (b.0, b.1 + b.3),
    ];
    let mut min = (f64::INFINITY, f64::INFINITY);
    let mut max = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    // The four corners, rotated
    for (x, y) in corners {
        let (rx, ry) = (x * cos - y * sin, x * sin + y * cos);
        min = (min.0.min(rx), min.1.min(ry));
        max = (max.0.max(rx), max.1.max(ry));
    }
    (min.0, min.1, max.0 - min.0, max.1 - min.1)
}

/// Where and how the lines of a text are drawn.
struct Lines<'a> {
    /// The text lines.
    lines: &'a [String],
    /// The font.
    font: &'a Font,
    /// Distance from the top to the first baseline.
    baseline: f64,
    /// Distance between baselines.
    line_height: f64,
}

impl Lines<'_> {
    /// Draws every non-empty line with `paint` after moving the origin to `(x, y)` and rotating by `angle`.
    fn draw(
        &self,
        surface: &mut Surface,
        paint: &Paint,
        at: (f64, f64),
        angle: f64,
    ) -> Result<(), EffectError> {
        surface.save();
        surface.translate(at.0, at.1)?;
        surface.rotate(angle)?;
        // One draw per line
        for (index, line) in self.lines.iter().enumerate() {
            // Empty lines draw nothing
            if !line.is_empty() {
                let y = self.baseline + index as f64 * self.line_height;
                surface.draw_text(line, 0.0, y, self.font, paint)?;
            }
        }
        surface.restore();
        Ok(())
    }
}

/// A filled anti-aliased paint.
fn fill(color: Rgba) -> Paint {
    Paint {
        color,
        ..Paint::default()
    }
}

/// An outline paint.
fn stroke(color: Rgba, width: f64) -> Paint {
    Paint {
        color,
        style: PaintStyle::Stroke,
        stroke_width: width,
        join: StrokeJoin::Round,
        ..Paint::default()
    }
}

/// Original: DrawText — text with optional outline, shadow and rotation.
fn draw_text(host: Arc<dyn DrawingHost>) -> Arc<dyn ImageEffect> {
    define(
        "draw_text",
        "Text",
        "type",
        "Draws text on the image.",
        vec![
            text_param("text", "Text", "Text", None),
            placement_param("TopLeft"),
            inum("offset_x", "Offset X", -10000.0, 10000.0, 0.0),
            inum("offset_y", "Offset Y", -10000.0, 10000.0, 0.0),
            inum("angle", "Angle", -360.0, 360.0, 0.0),
            bparam("auto_hide", "Auto hide", false),
            text_param("font_family", "Font family", "Arial", None),
            fslider("font_size", "Font size", 1.0, 500.0, 36.0),
            bparam("bold", "Bold", false),
            bparam("italic", "Italic", false),
            cparam("color", "Color", [235, 235, 235, 255]),
            bparam("outline", "Outline", false),
            inum("outline_size", "Outline size", 1.0, 100.0, 5.0),
            cparam("outline_color", "Outline color", [235, 0, 0, 255]),
            bparam("shadow", "Shadow", false),
            inum("shadow_offset_x", "Shadow offset X", -1000.0, 1000.0, 0.0),
            inum("shadow_offset_y", "Shadow offset Y", -1000.0, 1000.0, 5.0),
            cparam("shadow_color", "Shadow color", [0, 0, 0, 125]),
        ],
        move |image, values, _| {
            let text = str_of(values, "text");
            let font_size = num(values, "font_size");
            // Blank text or a font smaller than one pixel draws nothing
            if text.trim().is_empty() || font_size < 1.0 {
                return Ok(image.clone());
            }
            let family = str_of(values, "font_family");
            let bold = bool_of(values, "bold");
            let italic = bool_of(values, "italic");
            // No font available
            let Some(font) = load_font(host.as_ref(), &family, bold, italic, font_size) else {
                return Ok(image.clone());
            };
            // 1. Line layout: baseline of the first line and the distance between lines
            let lines = split_lines(&text);
            let metrics = font.metrics();
            let line_height = (metrics.descent + metrics.ascent + metrics.leading).max(font_size);
            let baseline = metrics.ascent;
            // 2. Ink bounds of all lines together at their own baselines
            let mut bounds: Option<InkBox> = None;
            // Union the ink box of every line that has ink
            for (index, line) in lines.iter().enumerate() {
                // Empty lines have no ink and leave a gap
                if line.is_empty() {
                    continue;
                }
                let ink = font.ink_bounds(line);
                // Blank (space-only) lines have no ink either
                if ink.width <= 0.0 || ink.height <= 0.0 {
                    continue;
                }
                let found = (
                    ink.x,
                    ink.y + baseline + index as f64 * line_height,
                    ink.width,
                    ink.height,
                );
                bounds = Some(bounds.map_or(found, |known| union_box(known, found)));
            }
            // Nothing drawable
            let Some(bounds) = bounds else {
                return Ok(image.clone());
            };
            // 3. Rotation: the bounds of the rotated text box
            let angle = num(values, "angle");
            // An unrotated box is used as measured
            let path_box = if angle == 0.0 {
                bounds
            } else {
                rotated_bounds(bounds, angle)
            };
            let text_width = path_box.2.ceil() as i64 + 1;
            let text_height = path_box.3.ceil() as i64 + 1;
            let (left, top) = get_position(
                Placement::from_name(&str_of(values, "placement")),
                num(values, "offset_x") as i64,
                num(values, "offset_y") as i64,
                i64::from(image.width()),
                i64::from(image.height()),
                text_width,
                text_height,
            );
            let target = super::common::IntRect {
                left,
                top,
                right: left + text_width,
                bottom: top + text_height,
            };
            // Auto hide: skip when the text rectangle sticks out of the image
            if bool_of(values, "auto_hide") && !contains_rect(bounds_of(image), target) {
                return Ok(image.clone());
            }
            let shift = (left as f64 - path_box.0, top as f64 - path_box.1);
            let outline_size = num(values, "outline_size");
            let outline = bool_of(values, "outline") && outline_size > 0.0;
            let shadow_color = color_of(values, "shadow_color");
            let layout = Lines {
                lines: &lines,
                font: &font,
                baseline,
                line_height,
            };
            draw_on_surface(image, true, |surface, _| {
                // 4. Shadow first (stroked when the text is outlined, filled otherwise), then the outline, then the fill
                if bool_of(values, "shadow") && shadow_color.a > 0 {
                    let paint = if outline {
                        stroke(shadow_color, outline_size.max(1.0))
                    } else {
                        fill(shadow_color)
                    };
                    let moved = (
                        shift.0 + num(values, "shadow_offset_x"),
                        shift.1 + num(values, "shadow_offset_y"),
                    );
                    layout.draw(surface, &paint, moved, angle)?;
                }
                let outline_color = color_of(values, "outline_color");
                // The outline is skipped when its colour is fully transparent
                if outline && outline_color.a > 0 {
                    layout.draw(
                        surface,
                        &stroke(outline_color, outline_size.max(1.0)),
                        shift,
                        angle,
                    )?;
                }
                let color = color_of(values, "color");
                // The fill is skipped when its colour is fully transparent
                if color.a > 0 {
                    layout.draw(surface, &fill(color), shift, angle)?;
                }
                Ok(())
            })
        },
    )
}

/// Draws each line with `paint` starting at `(x, first baseline)`, `line_height` apart.
fn draw_flat(
    surface: &mut Surface,
    layout: &Lines<'_>,
    paint: &Paint,
    origin: (f64, f64),
) -> Result<(), EffectError> {
    // One draw per non-empty line
    for (index, line) in layout.lines.iter().enumerate() {
        // Empty lines draw nothing
        if !line.is_empty() {
            let y = origin.1 + index as f64 * layout.line_height;
            surface.draw_text(line, origin.0, y, layout.font, paint)?;
        }
    }
    Ok(())
}

/// Original: TextWatermark — text on a rounded, bordered box, with `%` variables.
fn text_watermark(host: Arc<dyn DrawingHost>) -> Arc<dyn ImageEffect> {
    define(
        "text_watermark",
        "Text watermark",
        "text_cursor",
        "Draws a text watermark with background on the image.",
        vec![
            text_param("text", "Text", "Text watermark", None),
            placement_param("BottomRight"),
            inum("offset_x", "Offset X", -10000.0, 10000.0, 5.0),
            inum("offset_y", "Offset Y", -10000.0, 10000.0, 5.0),
            bparam("auto_hide", "Auto hide", false),
            text_param("font_family", "Font family", "Arial", None),
            fslider("font_size", "Font size", 1.0, 500.0, 15.0),
            bparam("bold", "Bold", false),
            bparam("italic", "Italic", false),
            cparam("text_color", "Text color", [235, 235, 235, 255]),
            bparam("draw_text_shadow", "Draw text shadow", false),
            cparam("text_shadow_color", "Text shadow color", [0, 0, 0, 255]),
            inum(
                "text_shadow_offset_x",
                "Text shadow offset X",
                -1000.0,
                1000.0,
                -1.0,
            ),
            inum(
                "text_shadow_offset_y",
                "Text shadow offset Y",
                -1000.0,
                1000.0,
                -1.0,
            ),
            inum("corner_radius", "Corner radius", 0.0, 100.0, 4.0),
            inum("padding_left", "Padding left", 0.0, 100.0, 5.0),
            inum("padding_top", "Padding top", 0.0, 100.0, 5.0),
            inum("padding_right", "Padding right", 0.0, 100.0, 5.0),
            inum("padding_bottom", "Padding bottom", 0.0, 100.0, 5.0),
            bparam("draw_border", "Draw border", true),
            cparam("border_color", "Border color", [0, 0, 0, 255]),
            inum("border_size", "Border size", 0.0, 50.0, 1.0),
            bparam("draw_background", "Draw background", true),
            cparam("background_color", "Background color", [42, 47, 56, 255]),
        ],
        move |image, values, _| {
            let font_size = num(values, "font_size");
            // A font smaller than one pixel draws nothing
            if font_size < 1.0 {
                return Ok(image.clone());
            }
            let text = expand_text_variables(
                &str_of(values, "text"),
                image.width(),
                image.height(),
                &host.environment(),
            );
            // Blank text draws nothing
            if text.trim().is_empty() {
                return Ok(image.clone());
            }
            let family = str_of(values, "font_family");
            // No font available
            let Some(font) = load_font(
                host.as_ref(),
                &family,
                bool_of(values, "bold"),
                bool_of(values, "italic"),
                font_size,
            ) else {
                // Nothing to draw: the picture is returned unchanged
                return Ok(image.clone());
            };
            let pad = |key: &str| num(values, key).max(0.0);
            let (pad_left, pad_top) = (pad("padding_left"), pad("padding_top"));
            let (pad_right, pad_bottom) = (pad("padding_right"), pad("padding_bottom"));
            // 1. Text block size from the font metrics and the widest line
            let lines = split_lines(&text);
            let metrics = font.metrics();
            let raw_height = (metrics.descent + metrics.ascent).max(font_size);
            let line_height = (raw_height + metrics.leading).max(font_size);
            let baseline = metrics.ascent;
            let widest = lines
                .iter()
                .map(|line| font.measure(line).width)
                .fold(0.0_f64, f64::max);
            let total_height = raw_height + (lines.len() as f64 - 1.0).max(0.0) * line_height;
            // An empty block draws nothing
            if widest <= 0.0 && total_height <= 0.0 {
                return Ok(image.clone());
            }
            let box_width = (widest + pad_left + pad_right).ceil() as i64;
            let box_height = (total_height + pad_top + pad_bottom).ceil() as i64;
            // A degenerate box draws nothing
            if box_width <= 0 || box_height <= 0 {
                return Ok(image.clone());
            }
            // 2. Position and auto-hide
            let (left, top) = get_position(
                Placement::from_name(&str_of(values, "placement")),
                num(values, "offset_x") as i64,
                num(values, "offset_y") as i64,
                i64::from(image.width()),
                i64::from(image.height()),
                box_width,
                box_height,
            );
            let target = super::common::IntRect {
                left,
                top,
                right: left + box_width,
                bottom: top + box_height,
            };
            // Auto hide: skip when the box sticks out of the image
            if bool_of(values, "auto_hide") && !contains_rect(bounds_of(image), target) {
                return Ok(image.clone());
            }
            let radius = num(values, "corner_radius")
                .max(0.0)
                .min(box_width as f64 / 2.0)
                .min(box_height as f64 / 2.0);
            let frame = rect(left as f64, top as f64, box_width as f64, box_height as f64);
            let layout = Lines {
                lines: &lines,
                font: &font,
                baseline,
                line_height,
            };
            draw_on_surface(image, true, |surface, _| {
                let background = color_of(values, "background_color");
                // 3. Background, then border
                if bool_of(values, "draw_background") && background.a > 0 {
                    surface.draw_round_rect(frame, radius, radius, &fill(background))?;
                }
                let border = color_of(values, "border_color");
                // The border is skipped when transparent or switched off
                if bool_of(values, "draw_border") && border.a > 0 {
                    let paint = Paint {
                        join: StrokeJoin::Miter,
                        ..stroke(border, num(values, "border_size").max(1.0))
                    };
                    surface.draw_round_rect(frame, radius, radius, &paint)?;
                }
                // 4. Text: the shadow first, shifted by its offset
                let origin = (left as f64 + pad_left, top as f64 + pad_top + baseline);
                let shadow = color_of(values, "text_shadow_color");
                // The shadow is skipped when switched off or fully transparent
                if bool_of(values, "draw_text_shadow") && shadow.a > 0 {
                    let moved = (
                        origin.0 + num(values, "text_shadow_offset_x"),
                        origin.1 + num(values, "text_shadow_offset_y"),
                    );
                    draw_flat(surface, &layout, &fill(shadow), moved)?;
                }
                draw_flat(surface, &layout, &fill(color_of(values, "text_color")), origin)
            })
        },
    )
}
