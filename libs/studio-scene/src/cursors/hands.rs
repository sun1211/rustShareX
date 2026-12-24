//! The hands, built from rounded bars.

use super::{joined, polygon, turned};
use sx_geometry::Rect;
use sx_raster::{Path, RasterError};

/// A bar with round corners from the upper left corner `(x, y)`.
fn bar(x: f64, y: f64, width: f64, height: f64, radius: f64) -> Path {
    let mut path = Path::new();
    path.add_round_rect(Rect::new(x, y, width, height), radius, radius);
    path
}

/// A finger lying at an angle: from `(x, y)` its end is `length` away, `degrees` clockwise from straight up.
fn leaning(x: f64, y: f64, length: f64, width: f64, degrees: f64) -> Vec<Path> {
    let half = width / 2.0;
    let shaft = turned(
        &[(-half, 0.0), (-half, -length), (half, -length), (half, 0.0)],
        degrees,
    );
    let moved: Vec<(f64, f64)> = shaft.iter().map(|(a, b)| (a + x, b + y)).collect();
    let tip = turned(&[(0.0, -length)], degrees);
    // A round end
    let round = tip
        .first()
        .map(|(a, b)| bar(a + x - half, b + y - half, width, width, half));
    std::iter::once(polygon(&moved)).chain(round).collect()
}

/// The hand that points up; the tip of its finger clicks.
pub(super) fn pointing() -> Result<Path, RasterError> {
    let mut parts = vec![
        // The finger, the three bent ones, and the palm
        bar(-0.075, -0.02, 0.15, 0.62, 0.075),
        bar(0.06, 0.32, 0.15, 0.3, 0.07),
        bar(0.195, 0.35, 0.14, 0.3, 0.07),
        bar(0.32, 0.39, 0.13, 0.3, 0.065),
        bar(-0.075, 0.45, 0.525, 0.45, 0.14),
    ];
    parts.extend(leaning(0.02, 0.76, 0.32, 0.14, -48.0));
    joined(parts)
}

/// The open hand; its palm clicks.
pub(super) fn open() -> Result<Path, RasterError> {
    let mut parts = vec![
        // Four fingers and the palm
        bar(-0.235, -0.36, 0.115, 0.5, 0.057),
        bar(-0.105, -0.45, 0.115, 0.55, 0.057),
        bar(0.025, -0.42, 0.115, 0.52, 0.057),
        bar(0.155, -0.31, 0.11, 0.45, 0.055),
        bar(-0.235, -0.03, 0.5, 0.47, 0.17),
    ];
    parts.extend(leaning(-0.13, 0.27, 0.34, 0.12, -45.0));
    joined(parts)
}

/// The closed hand; its palm clicks.
pub(super) fn closed() -> Result<Path, RasterError> {
    joined(vec![
        // The knuckles, the palm and the thumb
        bar(-0.235, -0.16, 0.135, 0.3, 0.065),
        bar(-0.115, -0.2, 0.135, 0.3, 0.065),
        bar(0.005, -0.19, 0.135, 0.3, 0.065),
        bar(0.125, -0.14, 0.14, 0.3, 0.065),
        bar(-0.235, -0.05, 0.5, 0.45, 0.17),
        bar(-0.31, 0.04, 0.2, 0.17, 0.08),
    ])
}
