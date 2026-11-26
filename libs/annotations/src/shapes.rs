//! Shape annotation renderers.
//!
//! Original: `AnnotationVisuals/{Rectangle,Ellipse,Line,Freehand,Arrow,Image,Cursor,Emoji,SmartEraser}Annotation.Visual`.
//! Ported from: `$TS .../editor/render/shapes.ts`. Avalonia shapes stroke inside their control, so boxes are deflated by half
//! the stroke width before drawing.

use sx_color::Rgba;
use sx_raster::{
    Image, Paint, PaintStyle, Path, RasterError, RgbaImage, Sampling, StrokeCap, StrokeJoin, Surface,
};

use crate::arrow::{ArrowFigure, PathCommand, arrow_figures, freehand_arrow_head};
use crate::behavior::get_bounds;
use crate::colors::parse_annotation_color;
use crate::context::{rect, with_rotation};
use crate::curved::{has_curve, quadratic_control_point};
use crate::geometry::{bounds_height, bounds_mid_x, bounds_mid_y, bounds_width};
use crate::paints::{fill_paint, stroke_polyline};
use crate::smart_eraser::unpack_color;
use crate::types::{Annotation, BorderStyle, Bounds, Kind, Pt, SmartEraserFillMode};

/// Segments used to flatten one corner arc or quadratic piece of a dashed outline.
const FLATTEN_STEPS: usize = 16;

/// The box of a stroked Avalonia shape: the control bounds deflated by half the stroke width.
fn shape_rect(a: &Annotation, bounds: &Bounds) -> (f64, f64, f64, f64) {
    let half = a.stroke_width / 2.0;
    (
        bounds.left + half,
        bounds.top + half,
        (bounds_width(bounds) - a.stroke_width).max(0.0),
        (bounds_height(bounds) - a.stroke_width).max(0.0),
    )
}

/// Border style and corner radius of rectangles and smart erasers.
fn rectangle_members(a: &Annotation) -> (BorderStyle, f64) {
    // Only these two kinds are drawn as rectangles
    match &a.kind {
        Kind::Rectangle {
            border_style,
            corner_radius,
        }
        | Kind::SmartEraser {
            border_style,
            corner_radius,
            ..
        } => (*border_style, *corner_radius),
        Kind::Ellipse { border_style } => (*border_style, 0.0),
        Kind::Line { .. }
        | Kind::Arrow { .. }
        | Kind::Freehand { .. }
        | Kind::Crop {}
        | Kind::CutOut { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::Text { .. }
        | Kind::Number { .. }
        | Kind::SpeechBalloon { .. }
        | Kind::Blur(_)
        | Kind::Pixelate(_)
        | Kind::Highlight(_)
        | Kind::Magnify(_)
        | Kind::Spotlight { .. } => (BorderStyle::Solid, 0.0),
    }
}

/// The outline of a (rounded) rectangle as a closed polyline starting at the top-left, going clockwise.
fn rounded_rect_polyline(x: f64, y: f64, w: f64, h: f64, rx: f64, ry: f64) -> Vec<Pt> {
    let mut points = Vec::new();
    // Square corners: the four corners
    if rx <= 0.0 || ry <= 0.0 {
        return vec![
            Pt { x, y },
            Pt { x: x + w, y },
            Pt { x: x + w, y: y + h },
            Pt { x, y: y + h },
        ];
    }
    // Each corner is a quarter ellipse; (centre, start angle in degrees) walked clockwise from the top-left
    let corners = [
        (x + rx, y + ry, 180.0),
        (x + w - rx, y + ry, 270.0),
        (x + w - rx, y + h - ry, 0.0),
        (x + rx, y + h - ry, 90.0),
    ];
    // Sample the arc of every corner
    for (cx, cy, start) in corners {
        // One more point than steps so the arc ends on the next straight edge
        for step in 0..=FLATTEN_STEPS {
            let angle = (start + 90.0 * step as f64 / FLATTEN_STEPS as f64).to_radians();
            points.push(Pt {
                x: cx + rx * angle.cos(),
                y: cy + ry * angle.sin(),
            });
        }
    }
    points
}

/// The outline of an ellipse as a closed polyline starting at its right-most point, going clockwise.
fn ellipse_polyline(x: f64, y: f64, w: f64, h: f64) -> Vec<Pt> {
    let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
    // About one point per two pixels of circumference, between 32 and 2048
    let steps = (((rx + ry) * std::f64::consts::PI) / 2.0).clamp(32.0, 2048.0) as usize;
    (0..steps)
        .map(|i| {
            let angle = std::f64::consts::TAU * i as f64 / steps as f64;
            Pt {
                x: cx + rx * angle.cos(),
                y: cy + ry * angle.sin(),
            }
        })
        .collect()
}

/// Draws the fill of a closed shape, then its stroke (skipped for width 0 or a transparent colour).
fn fill_and_stroke(
    surface: &mut Surface,
    a: &Annotation,
    style: BorderStyle,
    outline: &[Pt],
    draw_shape: &dyn Fn(&mut Surface, &Paint) -> Result<(), RasterError>,
) -> Result<(), RasterError> {
    let fill = parse_annotation_color(&a.fill_color);
    // A transparent fill paints nothing
    if fill.a > 0 {
        draw_shape(surface, &fill_paint(fill))?;
    }
    let stroke = parse_annotation_color(&a.stroke_color);
    // No stroke when the width is 0 or the colour is transparent
    if a.stroke_width <= 0.0 || stroke.a == 0 {
        return Ok(());
    }
    // Solid strokes use the shape itself; dashed ones the flattened outline
    if style == BorderStyle::Solid {
        draw_shape(
            surface,
            &crate::paints::stroke_paint(stroke, a.stroke_width, style),
        )
    } else {
        stroke_polyline(surface, outline, true, stroke, a.stroke_width, style)
    }
}

/// Rectangle and smart eraser (solid fill) visual.
pub fn draw_rectangle(surface: &mut Surface, a: &Annotation) -> Result<(), RasterError> {
    let bounds = get_bounds(a, None);
    let (x, y, w, h) = shape_rect(a, &bounds);
    let (style, corner_radius) = rectangle_members(a);
    let radius = corner_radius.max(0.0);
    let (rx, ry) = (radius.min(w / 2.0), radius.min(h / 2.0));
    with_rotation(
        surface,
        a.rotation_angle,
        bounds_mid_x(&bounds),
        bounds_mid_y(&bounds),
        |s| {
            let outline = rounded_rect_polyline(x, y, w, h, rx, ry);
            fill_and_stroke(s, a, style, &outline, &|s, paint| {
                // Square corners use a plain rectangle
                if radius <= 0.0 {
                    s.draw_rect(rect(x, y, w, h), paint)
                } else {
                    s.draw_round_rect(rect(x, y, w, h), rx, ry, paint)
                }
            })
        },
    )
}

/// Ellipse visual.
pub fn draw_ellipse(surface: &mut Surface, a: &Annotation) -> Result<(), RasterError> {
    // Geometry first, then fill and stroke
    let bounds = get_bounds(a, None);
    let (x, y, w, h) = shape_rect(a, &bounds);
    let (style, _) = rectangle_members(a);
    with_rotation(
        surface,
        a.rotation_angle,
        bounds_mid_x(&bounds),
        bounds_mid_y(&bounds),
        |s| {
            let outline = ellipse_polyline(x, y, w, h);
            fill_and_stroke(s, a, style, &outline, &|s, paint| {
                s.draw_oval(rect(x, y, w, h), paint)
            })
        },
    )
}

/// Replays path commands into a path.
fn path_of(commands: &[PathCommand]) -> Path {
    let mut path = Path::new();
    // One path call per command
    for command in commands {
        // Map each command onto the path builder
        match command {
            PathCommand::Move(p) => {
                path.move_to(p.x, p.y);
            }
            PathCommand::Line(p) => {
                path.line_to(p.x, p.y);
            }
            PathCommand::Quad(c, p) => {
                path.quad_to(c.x, c.y, p.x, p.y);
            }
            PathCommand::Close => {
                path.close();
            }
        }
    }
    path
}

/// The commands flattened to one polyline (quadratics sampled).
fn flatten(commands: &[PathCommand]) -> Vec<Pt> {
    let mut points: Vec<Pt> = Vec::new();
    // Walk the commands keeping the current point
    for command in commands {
        // Every command ends at a point
        match command {
            PathCommand::Move(p) | PathCommand::Line(p) => points.push(*p),
            PathCommand::Quad(c, p) => {
                let from = points.last().copied().unwrap_or(*p);
                // Sample the quadratic after its start point
                for step in 1..=FLATTEN_STEPS {
                    let t = step as f64 / FLATTEN_STEPS as f64;
                    let u = 1.0 - t;
                    points.push(Pt {
                        x: u * u * from.x + 2.0 * u * t * c.x + t * t * p.x,
                        y: u * u * from.y + 2.0 * u * t * c.y + t * t * p.y,
                    });
                }
            }
            PathCommand::Close => {}
        }
    }
    points
}

/// Strokes commands with the border style: the real path for Solid, the flattened dashes otherwise.
fn stroke_commands(
    surface: &mut Surface,
    commands: &[PathCommand],
    color: Rgba,
    width: f64,
    style: BorderStyle,
) -> Result<(), RasterError> {
    // Solid keeps the exact curves
    if style == BorderStyle::Solid {
        let paint = crate::paints::stroke_paint(color, width, style);
        return surface.draw_path(&path_of(commands), &paint);
    }
    stroke_polyline(surface, &flatten(commands), false, color, width, style)
}

/// Original: `CreateLineGeometry`: straight or one quadratic segment.
fn line_commands(a: &Annotation) -> Vec<PathCommand> {
    let mut commands = vec![PathCommand::Move(a.start_point)];
    // A dragged curve point bends the line; otherwise it is straight
    if has_curve(a) {
        commands.push(PathCommand::Quad(quadratic_control_point(a), a.end_point));
    } else {
        commands.push(PathCommand::Line(a.end_point));
    }
    commands
}

/// Line visual.
pub fn draw_line(surface: &mut Surface, a: &Annotation) -> Result<(), RasterError> {
    let color = parse_annotation_color(&a.stroke_color);
    // Nothing visible without stroke
    if a.stroke_width <= 0.0 || color.a == 0 {
        return Ok(());
    }
    // Only lines reach this renderer
    let Kind::Line { border_style, .. } = &a.kind else {
        // Other types draw nothing here
        return Ok(());
    };
    stroke_commands(surface, &line_commands(a), color, a.stroke_width, *border_style)
}

/// Original: `CreateSmoothedGeometry`: midpoint quadratic smoothing through the points.
fn smoothed_commands(points: &[Pt]) -> Option<Vec<PathCommand>> {
    // Fewer than two points draw nothing
    let (first, second, last) = (points.first()?, points.get(1)?, points.last()?);
    // Two points: a straight line
    if points.len() == 2 {
        return Some(vec![PathCommand::Move(*first), PathCommand::Line(*second)]);
    }
    let mid = |a: &Pt, b: &Pt| Pt {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
    };
    let mut commands = vec![PathCommand::Move(*first), PathCommand::Line(mid(first, second))];
    // Each inner point is the control of a curve that ends at the midpoint to the next
    for pair in points.windows(3) {
        // The window always holds three points
        if let (Some(_), Some(control), Some(next)) = (pair.first(), pair.get(1), pair.get(2)) {
            commands.push(PathCommand::Quad(*control, mid(control, next)));
        }
    }
    commands.push(PathCommand::Line(*last));
    Some(commands)
}

/// Fills and strokes one closed figure with the same brush (an arrow head).
fn draw_figure(
    surface: &mut Surface,
    figure: &ArrowFigure,
    color: Rgba,
    width: f64,
) -> Result<(), RasterError> {
    let stroke = Paint {
        color,
        style: PaintStyle::Stroke,
        stroke_width: width,
        cap: StrokeCap::Round,
        join: StrokeJoin::Round,
        anti_alias: true,
        ..Paint::default()
    };
    // The degenerate arrow is a small dot
    if let Some(dot) = figure.dot {
        let oval = rect(dot.x - 2.0, dot.y - 2.0, 4.0, 4.0);
        surface.draw_oval(oval, &fill_paint(color))?;
        // The dot has its own outline
        return surface.draw_oval(oval, &stroke);
    }
    let path = path_of(&figure.commands);
    surface.draw_path(&path, &fill_paint(color))?;
    surface.draw_path(&path, &stroke)
}

/// Freehand visual.
pub fn draw_freehand(surface: &mut Surface, a: &Annotation) -> Result<(), RasterError> {
    // Only freehand strokes reach this renderer
    let Kind::Freehand {
        points,
        border_style,
        arrow_head,
        ..
    } = &a.kind
    else {
        // Other types draw nothing here
        return Ok(());
    };
    let color = parse_annotation_color(&a.stroke_color);
    // Too few points, or an invisible stroke
    let Some(commands) = smoothed_commands(points) else {
        // Nothing to stroke
        return Ok(());
    };
    // An invisible stroke draws nothing
    if a.stroke_width <= 0.0 || color.a == 0 {
        // Skip it
        return Ok(());
    }
    stroke_commands(surface, &commands, color, a.stroke_width, *border_style)?;
    // Rebuild addition: the arrow head is solid (never dashed) and filled like an arrow's
    if !*arrow_head {
        return Ok(());
    }
    // The stroke may have no direction yet
    match freehand_arrow_head(points, a.stroke_width) {
        Some(head) => draw_figure(surface, &head, color, a.stroke_width),
        None => Ok(()),
    }
}

/// Arrow visual.
pub fn draw_arrow(surface: &mut Surface, a: &Annotation) -> Result<(), RasterError> {
    let color = parse_annotation_color(&a.stroke_color);
    // Nothing visible
    if color.a == 0 {
        return Ok(());
    }
    // Each figure is filled and stroked with the same brush (open figures have no area, so only the stroke shows)
    for figure in arrow_figures(a) {
        draw_figure(surface, &figure, color, a.stroke_width)?;
    }
    Ok(())
}

/// Image, cursor and emoji annotations: the picture stretched uniformly into the bounds, centred, rotated around the centre.
pub fn draw_picture(surface: &mut Surface, a: &Annotation) -> Result<(), RasterError> {
    // No pixels yet (cursor and emoji images are supplied by the host)
    let Some(picture) = a.pixels() else {
        return Ok(());
    };
    let bounds = get_bounds(a, None);
    let width = bounds_width(&bounds).max(1.0);
    let height = bounds_height(&bounds).max(1.0);
    let (pw, ph) = (f64::from(picture.width()), f64::from(picture.height()));
    let scale = (width / pw).min(height / ph);
    let (draw_w, draw_h) = (pw * scale, ph * scale);
    let image = Image::from_rgba(picture)?;
    with_rotation(
        surface,
        a.rotation_angle,
        bounds.left + width / 2.0,
        bounds.top + height / 2.0,
        |s| {
            s.draw_image_rect(
                &image,
                rect(0.0, 0.0, pw, ph),
                rect(
                    bounds.left + (width - draw_w) / 2.0,
                    bounds.top + (height - draw_h) / 2.0,
                    draw_w,
                    draw_h,
                ),
                Sampling::Linear,
                None,
            )
        },
    )
}

/// Smart eraser: the rectangle filled with its colour, or with the one-pixel-wide edge stretched over the region.
pub fn draw_smart_eraser(surface: &mut Surface, a: &Annotation) -> Result<(), RasterError> {
    // Only smart erasers reach this renderer
    let Kind::SmartEraser {
        fill_mode,
        edge_pixels,
        ..
    } = &a.kind
    else {
        // Other types draw nothing here
        return Ok(());
    };
    let bounds = get_bounds(a, None);
    let target = rect(
        bounds.left,
        bounds.top,
        bounds_width(&bounds),
        bounds_height(&bounds),
    );
    // A solid fill (or no edge data)
    let edge = match edge_pixels {
        Some(edge) if *fill_mode != SmartEraserFillMode::SolidColor && !edge.is_empty() => edge,
        _ => return draw_rectangle(surface, a),
    };
    let horizontal = *fill_mode == SmartEraserFillMode::StretchHorizontally;
    let len = u32::try_from(edge.len()).map_err(|_| RasterError::InvalidArgument("edge is too long"))?;
    // Horizontal stretch fills one pixel wide and as tall as the edge
    let (width, height) = if horizontal { (1, len) } else { (len, 1) };
    // One edge pixel per row (horizontal stretch) or column (vertical stretch)
    let data: Vec<u8> = edge
        .iter()
        .flat_map(|packed| {
            let c = unpack_color(*packed);
            [c.r, c.g, c.b, c.a]
        })
        .collect();
    let image = Image::from_rgba(&RgbaImage::new(width, height, data)?)?;
    with_rotation(
        surface,
        a.rotation_angle,
        bounds_mid_x(&bounds),
        bounds_mid_y(&bounds),
        |s| {
            s.draw_image_rect(
                &image,
                rect(0.0, 0.0, f64::from(width), f64::from(height)),
                target,
                Sampling::Nearest,
                None,
            )
        },
    )
}
