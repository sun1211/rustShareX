//! The cursor pictures of the Studio: an own set of outlines for the twelve shapes (plan v8 D8), drawn for this program. They are
//! one unit high as the arrow, with the point that clicks at (0, 0).

mod arrows;
mod hands;

use sx_geometry::Rect;
use sx_raster::{Path, PathOp, RasterError};
use sx_studio_motion::CursorShape;

/// Half the width of an arrow head.
const HEAD: f64 = 0.2;
/// The same for four heads around one point.
const SMALL_HEAD: f64 = 0.15;

/// The outline of a polygon.
fn polygon(points: &[(f64, f64)]) -> Path {
    let mut path = Path::new();
    // The first point begins the outline, the others go on
    for (number, (x, y)) in points.iter().enumerate() {
        // The first point starts the outline
        if number == 0 {
            path.move_to(*x, *y);
        } else {
            path.line_to(*x, *y);
        }
    }
    path.close();
    path
}

/// The points turned by `degrees` clockwise around (0, 0).
fn turned(points: &[(f64, f64)], degrees: f64) -> Vec<(f64, f64)> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    // x' = x cos - y sin,  y' = x sin + y cos
    points
        .iter()
        .map(|(x, y)| (x * cos - y * sin, x * sin + y * cos))
        .collect()
}

/// One outline around all `parts`.
fn joined(parts: Vec<Path>) -> Result<Path, RasterError> {
    let mut whole = Path::new();
    // Part by part
    for part in parts {
        whole = whole
            .op(&part, PathOp::Union)
            .ok_or(RasterError::Engine("cursor outline"))?;
    }
    Ok(whole)
}

/// The outline of `shape`.
///
/// # Errors
/// An error of the drawing engine.
pub(crate) fn outline(shape: CursorShape) -> Result<Path, RasterError> {
    // One outline per shape
    match shape {
        CursorShape::Arrow => Ok(arrows::pointer()),
        CursorShape::Text => arrows::beam(),
        CursorShape::Pointer => hands::pointing(),
        CursorShape::Crosshair => arrows::cross(),
        CursorShape::OpenHand => hands::open(),
        CursorShape::ClosedHand => hands::closed(),
        CursorShape::ResizeEw => Ok(arrows::double(0.0, HEAD)),
        CursorShape::ResizeNs => Ok(arrows::double(90.0, HEAD)),
        CursorShape::ResizeNwse => Ok(arrows::double(45.0, HEAD)),
        CursorShape::ResizeNesw => Ok(arrows::double(-45.0, HEAD)),
        CursorShape::Move => joined(vec![
            arrows::double(0.0, SMALL_HEAD),
            arrows::double(90.0, SMALL_HEAD),
        ]),
        CursorShape::NotAllowed => arrows::forbidden(),
    }
}

/// The dot that stands for every shape.
pub(crate) fn dot() -> Path {
    let mut path = Path::new();
    path.add_oval(Rect::new(-0.25, -0.25, 0.5, 0.5));
    path
}
