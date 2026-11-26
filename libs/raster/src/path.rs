//! Paths: lines, curves, arcs and shapes, with boolean operations.

use crate::{RasterError, f32_of, rect_back, skia_rect};
use skia_safe::{PathBuilder, RRect};
use sx_geometry::{Image as ImageSpace, Rect};

/// Boolean combination of two paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathOp {
    /// Area in the first and not in the second.
    Difference,
    /// Area in both.
    Intersect,
    /// Area in either.
    Union,
    /// Area in exactly one.
    Xor,
    /// Area in the second and not in the first.
    ReverseDifference,
}

/// A mutable outline built from segments. Coordinates are not checked while building (the engine marks a path with
/// NaN or infinite points as invalid); drawing such a path is refused.
pub struct Path {
    pub(crate) builder: PathBuilder,
}

impl Default for Path {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Path {
    fn clone(&self) -> Self {
        Self {
            builder: PathBuilder::new_path(&self.builder.snapshot()),
        }
    }
}

/// An engine float from a coordinate; out-of-range values become infinite, which marks the path invalid.
fn coord(v: f64) -> f32 {
    f32_of("path", v).unwrap_or(f32::NAN)
}

impl Path {
    /// An empty path.
    pub fn new() -> Self {
        Self {
            builder: PathBuilder::new(),
        }
    }

    /// Starts a new contour at the point.
    pub fn move_to(&mut self, x: f64, y: f64) -> &mut Self {
        self.builder.move_to((coord(x), coord(y)));
        self
    }

    /// Straight segment to the point.
    pub fn line_to(&mut self, x: f64, y: f64) -> &mut Self {
        self.builder.line_to((coord(x), coord(y)));
        self
    }

    /// Quadratic curve with one control point.
    pub fn quad_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) -> &mut Self {
        self.builder.quad_to((coord(cx), coord(cy)), (coord(x), coord(y)));
        self
    }

    /// Cubic curve with two control points.
    pub fn cubic_to(&mut self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) -> &mut Self {
        self.builder.cubic_to(
            (coord(c1x), coord(c1y)),
            (coord(c2x), coord(c2y)),
            (coord(x), coord(y)),
        );
        self
    }

    /// Arc of the oval inscribed in `oval`, from `start` degrees sweeping `sweep` degrees (clockwise positive).
    pub fn arc_to(
        &mut self,
        oval: Rect<ImageSpace>,
        start: f64,
        sweep: f64,
        force_move_to: bool,
    ) -> &mut Self {
        // An invalid rectangle or angle leaves the path unchanged and invalid-looking rather than crashing
        if let Ok(rect) = skia_rect(&oval) {
            self.builder
                .arc_to(rect, coord(start), coord(sweep), force_move_to);
        } else {
            self.builder.move_to((f32::NAN, f32::NAN));
        }
        self
    }

    /// Closes the current contour.
    pub fn close(&mut self) -> &mut Self {
        self.builder.close();
        self
    }

    /// Adds a rectangle contour.
    pub fn add_rect(&mut self, rect: Rect<ImageSpace>) -> &mut Self {
        // A bad rectangle poisons the path so a later draw is refused
        match skia_rect(&rect) {
            Ok(r) => {
                self.builder.add_rect(r, None, None);
            }
            Err(_) => {
                self.builder.move_to((f32::NAN, f32::NAN));
            }
        }
        self
    }

    /// Adds a rounded-rectangle contour with elliptical corners of radii `rx` and `ry`.
    pub fn add_round_rect(&mut self, rect: Rect<ImageSpace>, rx: f64, ry: f64) -> &mut Self {
        // A bad rectangle poisons the path so a later draw is refused
        match skia_rect(&rect) {
            Ok(r) => {
                self.builder
                    .add_rrect(RRect::new_rect_xy(r, coord(rx), coord(ry)), None, None);
            }
            Err(_) => {
                self.builder.move_to((f32::NAN, f32::NAN));
            }
        }
        self
    }

    /// Adds an oval inscribed in the rectangle.
    pub fn add_oval(&mut self, rect: Rect<ImageSpace>) -> &mut Self {
        // A bad rectangle poisons the path so a later draw is refused
        match skia_rect(&rect) {
            Ok(r) => {
                self.builder.add_oval(r, None, None);
            }
            Err(_) => {
                self.builder.move_to((f32::NAN, f32::NAN));
            }
        }
        self
    }

    /// Bounds of all points including curve control points; `None` for an empty or invalid path.
    pub fn bounds(&self) -> Option<Rect<ImageSpace>> {
        // No segments, no bounds
        if self.builder.is_empty() {
            return None;
        }
        self.builder.compute_finite_bounds().map(|r| rect_back(&r))
    }

    /// Boolean combination with another path; `None` when the engine cannot compute it (for example NaN input).
    pub fn op(&self, other: &Path, op: PathOp) -> Option<Path> {
        let op = match op {
            PathOp::Difference => skia_safe::PathOp::Difference,
            PathOp::Intersect => skia_safe::PathOp::Intersect,
            PathOp::Union => skia_safe::PathOp::Union,
            PathOp::Xor => skia_safe::PathOp::XOR,
            PathOp::ReverseDifference => skia_safe::PathOp::ReverseDifference,
        };
        skia_safe::op(&self.builder.snapshot(), &other.builder.snapshot(), op).map(|p| Path {
            builder: PathBuilder::new_path(&p),
        })
    }

    /// The immutable engine path, or an error when a coordinate was not finite.
    pub(crate) fn to_skia(&self) -> Result<skia_safe::Path, RasterError> {
        // A path holding NaN or infinite points would be skipped silently by the engine; say so instead
        if !self.builder.is_finite() {
            return Err(RasterError::NonFinite("path"));
        }
        Ok(self.builder.snapshot())
    }
}
