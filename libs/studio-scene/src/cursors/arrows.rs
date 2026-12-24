//! The outlines made of straight lines.

use super::{joined, polygon, turned};
use sx_geometry::Rect;
use sx_raster::{Path, PathOp, RasterError};

/// The normal arrow; its tip clicks.
pub(super) fn pointer() -> Path {
    polygon(&[
        (0.0, 0.0),
        (0.0, 0.86),
        (0.2, 0.68),
        (0.33, 0.98),
        (0.47, 0.92),
        (0.34, 0.63),
        (0.61, 0.61),
    ])
}

/// The text beam; its middle clicks.
pub(super) fn beam() -> Result<Path, RasterError> {
    let bar = |x: f64, y: f64, width: f64, height: f64| {
        let mut path = Path::new();
        path.add_rect(Rect::new(x, y, width, height));
        path
    };
    // The bar with a short line at both ends
    joined(vec![
        bar(-0.035, -0.45, 0.07, 0.9),
        bar(-0.16, -0.47, 0.32, 0.07),
        bar(-0.16, 0.4, 0.32, 0.07),
    ])
}

/// The cross; its middle clicks.
pub(super) fn cross() -> Result<Path, RasterError> {
    let bar = [(-0.45, -0.035), (0.45, -0.035), (0.45, 0.035), (-0.45, 0.035)];
    joined(vec![polygon(&bar), polygon(&turned(&bar, 90.0))])
}

/// An arrow with two heads, turned by `degrees` from left-right. `head` is half the width of a head.
pub(super) fn double(degrees: f64, head: f64) -> Path {
    // The heads are a little shorter than half as wide
    let neck = 0.48 - head * 1.1;
    polygon(&turned(
        &[
            (-0.48, 0.0),
            (-neck, -head),
            (-neck, -0.06),
            (neck, -0.06),
            (neck, -head),
            (0.48, 0.0),
            (neck, head),
            (neck, 0.06),
            (-neck, 0.06),
            (-neck, head),
        ],
        degrees,
    ))
}

/// A ring with a bar through it.
pub(super) fn forbidden() -> Result<Path, RasterError> {
    let disc = |radius: f64| {
        let mut path = Path::new();
        path.add_oval(Rect::new(-radius, -radius, radius * 2.0, radius * 2.0));
        path
    };
    // A ring with a bar across it
    let ring = disc(0.4)
        .op(&disc(0.29), PathOp::Difference)
        .ok_or(RasterError::Engine("cursor outline"))?;
    let bar = [(-0.34, -0.055), (0.34, -0.055), (0.34, 0.055), (-0.34, 0.055)];
    joined(vec![ring, polygon(&turned(&bar, 45.0))])
}
