//! Text annotation renderers: text, step number and speech balloon.
//!
//! Original: `OutlinedTextControl`, `StepControl`, `SpeechBalloonControl`. Ported from: `$TS .../editor/render/text.ts` and
//! `text-layout.ts`. Fonts come from the context's resolver; without one (or without a usable typeface) the text is skipped but
//! the shapes still draw. The raster has no paragraph layout, so lines are broken greedily at spaces; a word wider than the line
//! is placed on its own line.

use sx_raster::{Font, Paint, PaintStyle, Path, PathOp, RasterError, StrokeJoin, Surface};

use crate::behavior::{balloon_tail_polygon, get_bounds, number_display_text, number_tail_polygon};
use crate::colors::parse_annotation_color;
use crate::context::{RenderContext, rect, with_rotation};
use crate::geometry::{bounds_height, bounds_mid_x, bounds_mid_y, bounds_width};
use crate::paints::fill_paint;
use crate::types::{Annotation, Kind, Pt, TextHorizontalAlignment};

/// Padding between a text box and its glyphs.
const TEXT_PADDING: f64 = 8.0;

/// Gap between a balloon's body edge and its text (the text wraps inside the body minus this on every side).
pub const BALLOON_TEXT_PADDING: f64 = 12.0;

/// How far the drawn text sits inside its box on every side: the padding plus the outline width.
pub fn text_inset(stroke_width: f64) -> f64 {
    TEXT_PADDING + stroke_width
}

/// The box of a text whose glyphs start at `origin` and take `size`: the inset is added on every side, so the text is drawn
/// where it was typed and is not wrapped or clipped by its own padding. Returns the start and end points.
pub fn text_box_around(origin: Pt, width: f64, height: f64, stroke_width: f64) -> (Pt, Pt) {
    let inset = text_inset(stroke_width);
    (
        Pt {
            x: origin.x - inset,
            y: origin.y - inset,
        },
        Pt {
            x: origin.x + width + inset,
            y: origin.y + height + inset,
        },
    )
}

/// The text as it is kept when its box closes: trailing empty lines are dropped (Enter only adds a line, so a last Enter
/// before clicking away would leave an empty row of background under the text). Lines in the middle and spaces inside a
/// line stay.
pub fn finished_text(text: &str) -> &str {
    let mut rest = text;
    // Strip "\r?\n" plus the spaces or tabs on the empty line, as long as the text still ends with one
    loop {
        let trimmed = rest.trim_end_matches([' ', '\t']);
        // Only a line break ends the loop body; trailing spaces after real text stay
        let Some(before) = trimmed.strip_suffix('\n') else {
            return rest;
        };
        rest = before.strip_suffix('\r').unwrap_or(before);
    }
}

/// Where the glyphs of a text annotation start (its top-left corner moved in by the inset); the inline editor opens there.
pub fn text_origin_of(a: &Annotation) -> Pt {
    let bounds = get_bounds(a, None);
    let inset = text_inset(a.stroke_width);
    Pt {
        x: bounds.left + inset,
        y: bounds.top + inset,
    }
}

/// One laid-out line.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    /// The text of the line.
    pub text: String,
    /// Its advance width.
    pub width: f64,
}

/// Lines of text with the metrics to place them.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayout {
    /// The lines, top to bottom.
    pub lines: Vec<TextLine>,
    /// Distance between baselines (font ascent + descent + leading).
    pub line_height: f64,
    /// Font ascent.
    pub ascent: f64,
    /// Width of the widest line.
    pub width: f64,
    /// Total height.
    pub height: f64,
}

/// Breaks `text` (hard breaks at line feeds) into lines no wider than `max_width` (0 or less means no wrapping).
pub fn layout_text(text: &str, font: &Font, max_width: f64) -> TextLayout {
    let metrics = font.metrics();
    let line_height = metrics.ascent + metrics.descent + metrics.leading;
    let line = |s: &str| TextLine {
        text: s.to_owned(),
        width: font.measure(s).width,
    };
    let mut lines: Vec<TextLine> = Vec::new();
    // Each paragraph is wrapped on its own; CR LF and CR count as line breaks
    for paragraph in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        // No wrapping, or the paragraph already fits
        if max_width <= 0.0 || font.measure(paragraph).width <= max_width {
            lines.push(line(paragraph));
            continue;
        }
        let mut current = String::new();
        // Greedy: add words while the line stays within the width
        for word in paragraph.split(' ') {
            // The first word of a line needs no leading space
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            // The word fits on the current line (or the line is empty and the word must go somewhere)
            if current.is_empty() || font.measure(&candidate).width <= max_width {
                current = candidate;
            } else {
                lines.push(line(&current));
                current = word.to_owned();
            }
        }
        lines.push(line(&current));
    }
    let width = lines.iter().map(|l| l.width).fold(0.0, f64::max);
    TextLayout {
        height: lines.len() as f64 * line_height,
        lines,
        line_height,
        ascent: metrics.ascent,
        width,
    }
}

/// X offset of a line inside a box of `box_width` for the alignment.
pub fn align_offset(alignment: TextHorizontalAlignment, box_width: f64, line_width: f64) -> f64 {
    // Left is the origin; centre and right use the free space
    match alignment {
        TextHorizontalAlignment::Center => (box_width - line_width) / 2.0,
        TextHorizontalAlignment::Right => box_width - line_width,
        TextHorizontalAlignment::Left => 0.0,
    }
}

/// The font of a text annotation, or `None` without a resolver or a usable typeface.
fn load_font(context: &RenderContext<'_>, family: &str, bold: bool, italic: bool, size: f64) -> Option<Font> {
    let typeface = context.typefaces?.resolve(family, bold, italic)?;
    Font::new(&typeface, size.max(1.0)).ok()
}

/// Where to draw laid-out lines.
struct LinePlace {
    /// Top-left of the text block.
    x: f64,
    y: f64,
    /// Width the lines are aligned inside.
    box_width: f64,
    alignment: TextHorizontalAlignment,
    /// The font size when the text is underlined.
    underline: Option<f64>,
}

/// Draws laid-out lines at the place.
fn draw_lines(
    surface: &mut Surface,
    layout: &TextLayout,
    font: &Font,
    place: &LinePlace,
    paint: &Paint,
) -> Result<(), RasterError> {
    // One draw_text per non-empty line
    for (index, line) in layout.lines.iter().enumerate() {
        // Empty lines only advance the baseline
        if line.text.is_empty() {
            continue;
        }
        let left = place.x + align_offset(place.alignment, place.box_width, line.width);
        let baseline = place.y + layout.ascent + index as f64 * layout.line_height;
        surface.draw_text(&line.text, left, baseline, font, paint)?;
        // Underline: a bar under the baseline, about 1/14 of the font size thick (like common UI fonts), at least 1 px
        if let Some(size) = place.underline {
            let thickness = (size / 14.0).max(1.0);
            surface.draw_rect(rect(left, baseline + thickness, line.width, thickness), paint)?;
        }
    }
    Ok(())
}

/// The text members shared by text annotations and balloons.
struct TextMembers<'a> {
    text: &'a str,
    text_color: &'a str,
    font_size: f64,
    font_family: &'a str,
    is_bold: bool,
    is_italic: bool,
    is_underline: bool,
    alignment: TextHorizontalAlignment,
}

/// The text members of a text annotation or speech balloon.
fn text_members(a: &Annotation) -> Option<TextMembers<'_>> {
    // Only these two kinds carry text members
    match &a.kind {
        Kind::Text {
            text,
            text_color,
            font_size,
            font_family,
            is_bold,
            is_italic,
            is_underline,
            horizontal_alignment,
        }
        | Kind::SpeechBalloon {
            text,
            text_color,
            font_size,
            font_family,
            is_bold,
            is_italic,
            is_underline,
            horizontal_alignment,
            ..
        } => Some(TextMembers {
            text,
            text_color,
            font_size: *font_size,
            font_family,
            is_bold: *is_bold,
            is_italic: *is_italic,
            is_underline: *is_underline,
            alignment: *horizontal_alignment,
        }),
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Line { .. }
        | Kind::Arrow { .. }
        | Kind::Freehand { .. }
        | Kind::Crop {}
        | Kind::CutOut { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::Number { .. }
        | Kind::Blur(_)
        | Kind::Pixelate(_)
        | Kind::Highlight(_)
        | Kind::Magnify(_)
        | Kind::Spotlight { .. } => None,
    }
}

/// Top of the text block that centres the drawn letters in a box of `height`: the gap above the first line's glyphs equals the
/// gap below the last line's. Centring the line boxes instead left the descender room of letters without descenders as extra
/// background at the bottom.
pub fn ink_centered_top(layout: &TextLayout, font: &Font, height: f64) -> f64 {
    // No lines: the plain line-box centring
    let (Some(first), Some(last)) = (layout.lines.first(), layout.lines.last()) else {
        return (height - layout.height) / 2.0;
    };
    let top = font.ink_bounds(&first.text);
    let bottom = font.ink_bounds(&last.text);
    // A blank first or last line has no glyphs: its whole line box counts (an empty line still takes room)
    let ink_top = if top.height > 0.0 {
        layout.ascent + top.y
    } else {
        0.0
    };
    // Without a bottom-edge sample the line box ends at the descent
    let ink_bottom = if bottom.height > 0.0 {
        (layout.lines.len() as f64 - 1.0) * layout.line_height + layout.ascent + bottom.y + bottom.height
    } else {
        layout.height
    };
    // Equal gaps above and below the glyphs
    let centered = (height - ink_top - ink_bottom) / 2.0;
    // A box too short for its text keeps the first line's glyphs inside its top edge (the rest is clipped)
    centered.max(-ink_top)
}

/// Original: `OutlinedTextControl.Render`: the outline (stroke colour, round joins) first, the fill on top.
pub fn draw_text_annotation(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    a: &Annotation,
) -> Result<(), RasterError> {
    // Only text annotations reach this renderer
    let Some(members) = text_members(a) else {
        // Other types draw nothing here
        return Ok(());
    };
    // Empty text draws nothing
    if members.text.is_empty() {
        return Ok(());
    }
    // A missing font draws nothing (the host reports it)
    let Some(font) = load_font(
        context,
        members.font_family,
        members.is_bold,
        members.is_italic,
        members.font_size,
    ) else {
        // No font available
        return Ok(());
    };
    let bounds = get_bounds(a, None);
    let width = bounds_width(&bounds).max(1.0);
    let height = bounds_height(&bounds).max(1.0);
    let padding = text_inset(a.stroke_width);
    let max_text_width = (width - padding * 2.0).max(0.0);
    // The box was sized by the host's measure, which can be a pixel or two narrower than this font's: a little slack (never
    // more than the padding, so the line stays inside the box) keeps a line that fit when typed from wrapping
    let wrap_slack = padding.min((members.font_size * 0.1).max(2.0));
    let layout = layout_text(members.text, &font, max_text_width + wrap_slack);
    let origin_y = ink_centered_top(&layout, &font, height);
    let text_color = parse_annotation_color(members.text_color);
    let stroke_color = parse_annotation_color(&a.stroke_color);
    let underline = members.is_underline.then_some(members.font_size);
    let place = LinePlace {
        x: bounds.left + padding,
        y: bounds.top + origin_y,
        box_width: max_text_width,
        alignment: members.alignment,
        underline,
    };
    with_rotation(
        surface,
        a.rotation_angle,
        bounds.left + width / 2.0,
        bounds.top + height / 2.0,
        |s| {
            s.save();
            // The control clips its drawing to its bounds
            let result = (|| {
                s.clip_rect(rect(bounds.left, bounds.top, width, height), true)?;
                // 0. Background behind everything (rebuild addition); transparent, the default, draws none
                let background = parse_annotation_color(&a.fill_color);
                // Any visible alpha fills the whole box, under the outline and the letters
                if background.a > 0 {
                    s.draw_rect(
                        rect(bounds.left, bounds.top, width, height),
                        &fill_paint(background),
                    )?;
                }
                // 1. Outline behind the fill
                if a.stroke_width > 0.0 && stroke_color.a > 0 {
                    let pen = Paint {
                        color: stroke_color,
                        style: PaintStyle::Stroke,
                        stroke_width: a.stroke_width,
                        join: StrokeJoin::Round,
                        anti_alias: true,
                        ..Paint::default()
                    };
                    draw_lines(s, &layout, &font, &place, &pen)?;
                }
                // 2. Fill on top (a fully transparent text colour means no fill)
                if text_color.a > 0 {
                    draw_lines(s, &layout, &font, &place, &fill_paint(text_color))?;
                }
                Ok(())
            })();
            // The clip is released on every path
            s.restore();
            result
        },
    )
}

/// A closed triangle path.
fn triangle(p: &[Pt; 3]) -> Path {
    // Three corners joined back to the first
    let mut path = Path::new();
    path.move_to(p[0].x, p[0].y);
    path.line_to(p[1].x, p[1].y);
    path.line_to(p[2].x, p[2].y);
    path.close();
    path
}

/// The body unioned with the tail, or the body alone when the backend cannot compute the union.
fn with_tail(body: Path, tail: Option<[Pt; 3]>) -> Path {
    // Without a tail the body is the shape
    let Some(tail) = tail else {
        // Body only
        return body;
    };
    // The union is a new path only when the backend computed it
    body.op(&triangle(&tail), PathOp::Union).unwrap_or(body)
}

/// Fills a path, then strokes it (skipped for a zero width or a transparent colour).
fn fill_then_stroke(surface: &mut Surface, path: &Path, a: &Annotation) -> Result<(), RasterError> {
    surface.draw_path(path, &fill_paint(parse_annotation_color(&a.fill_color)))?;
    let stroke = parse_annotation_color(&a.stroke_color);
    // The outline is skipped for a zero width or a transparent colour
    if a.stroke_width > 0.0 && stroke.a > 0 {
        let pen = Paint {
            color: stroke,
            style: PaintStyle::Stroke,
            stroke_width: a.stroke_width,
            anti_alias: true,
            ..Paint::default()
        };
        surface.draw_path(path, &pen)?;
    }
    Ok(())
}

/// Original: `StepControl.Render`: circle (plus tail) filled then stroked, the label centred in it.
pub fn draw_number_annotation(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    a: &Annotation,
) -> Result<(), RasterError> {
    // Only step numbers reach this renderer
    let Kind::Number {
        font_size,
        text_color,
        is_bold,
        ..
    } = &a.kind
    else {
        // Other types draw nothing here
        return Ok(());
    };
    let body = get_bounds(a, context.text);
    let width = bounds_width(&body).max(2.0);
    let height = bounds_height(&body).max(2.0);
    let mut circle = Path::new();
    circle.add_oval(rect(body.left, body.top, width, height));
    // The tail is a triangle from the circle to the tail point
    let merged = with_tail(circle, number_tail_polygon(a, context.text));
    fill_then_stroke(surface, &merged, a)?;
    // No font: the circle without a label
    let Some(font) = load_font(context, "", *is_bold, false, font_size * 0.6) else {
        return Ok(());
    };
    let label = number_display_text(a);
    let metrics = font.metrics();
    let text_width = font.measure(&label).width;
    let text_height = metrics.ascent + metrics.descent + metrics.leading;
    surface.draw_text(
        &label,
        body.left + (width - text_width) / 2.0,
        body.top + (height - text_height) / 2.0 + metrics.ascent,
        &font,
        &fill_paint(parse_annotation_color(text_color)),
    )
}

/// Original: `SpeechBalloonControl.CreateBodyGeometry` radius rule: clamped to half the shorter side.
fn balloon_radius(corner_radius: f64, width: f64, height: f64) -> f64 {
    corner_radius.max(0.0).min((width.min(height) / 2.0).trunc())
}

/// Original: `SpeechBalloonControl.Render`: rounded body plus tail, filled then stroked, text wrapped inside.
pub fn draw_speech_balloon(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    a: &Annotation,
) -> Result<(), RasterError> {
    // Only balloons reach this renderer
    let Kind::SpeechBalloon { corner_radius, .. } = &a.kind else {
        // Other types draw nothing here
        return Ok(());
    };
    let body = get_bounds(a, None);
    let width = bounds_width(&body).max(20.0);
    let height = bounds_height(&body).max(20.0);
    let radius = balloon_radius(*corner_radius, width, height);
    let mut shape = Path::new();
    shape.add_round_rect(rect(body.left, body.top, width, height), radius, radius);
    let merged = with_tail(shape, balloon_tail_polygon(a));
    with_rotation(
        surface,
        a.rotation_angle,
        bounds_mid_x(&body),
        bounds_mid_y(&body),
        |s| fill_then_stroke(s, &merged, a),
    )?;
    // The text members of the balloon
    let Some(members) = text_members(a) else {
        // Nothing more to draw
        return Ok(());
    };
    // The text is optional
    if members.text.is_empty() {
        return Ok(());
    }
    // A blank family falls back to the original default
    let family = if members.font_family.trim().is_empty() {
        "Segoe UI"
    } else {
        members.font_family
    };
    // No font: the balloon without text
    let Some(font) = load_font(
        context,
        family,
        members.is_bold,
        members.is_italic,
        members.font_size,
    ) else {
        // The balloon stays without text
        return Ok(());
    };
    let max_text_width = (width - BALLOON_TEXT_PADDING * 2.0).max(0.0);
    let layout = layout_text(members.text, &font, max_text_width);
    // Vertically centred with the padding as the lower and upper limit
    let text_y = (body.top + BALLOON_TEXT_PADDING.max((height - layout.height) / 2.0))
        .min(body.top + height - layout.height - BALLOON_TEXT_PADDING);
    let place = LinePlace {
        x: body.left + BALLOON_TEXT_PADDING,
        y: text_y,
        box_width: max_text_width,
        alignment: members.alignment,
        underline: members.is_underline.then_some(members.font_size),
    };
    let paint = fill_paint(parse_annotation_color(members.text_color));
    with_rotation(
        surface,
        a.rotation_angle,
        bounds_mid_x(&body),
        bounds_mid_y(&body),
        |s| draw_lines(s, &layout, &font, &place, &paint),
    )
}
