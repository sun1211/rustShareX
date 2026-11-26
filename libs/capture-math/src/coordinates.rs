//! Coordinates across displays: a display keeps both its physical and its DIP bounds, so conversions work with
//! negative origins and mixed scale factors.
//!
//! Ported from: `$TS features/capture/coordinates.ts`.

use crate::js_round;
use sx_geometry::{Dip, Image, Physical, Point, Rect};

/// One display.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// Platform id.
    pub id: String,
    /// Position and size on the virtual desktop in device pixels.
    pub physical_bounds: Rect<Physical>,
    /// Position and size in the OS's DIP space.
    pub dip_bounds: Rect<Dip>,
    /// Device pixels per DIP on this display.
    pub scale_factor: f64,
}

/// A display part of a split region.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayPart {
    /// Index into the display list.
    pub display: usize,
    /// The part of the region on that display.
    pub part: Rect<Physical>,
}

/// Bounding box of the rectangles (empty for none).
pub fn union_of<S>(rects: &[Rect<S>]) -> Rect<S> {
    // Extremes of the left/top and right/bottom edges
    let left = rects.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
    let top = rects.iter().map(|r| r.y).fold(f64::INFINITY, f64::min);
    let right = rects.iter().map(Rect::right).fold(f64::NEG_INFINITY, f64::max);
    let bottom = rects.iter().map(Rect::bottom).fold(f64::NEG_INFINITY, f64::max);
    // No rectangles: nothing
    if rects.is_empty() {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    }
    Rect::new(left, top, right - left, bottom - top)
}

/// The virtual screen: everything all displays cover, in physical pixels (the origin may be negative).
pub fn virtual_screen(displays: &[Display]) -> Rect<Physical> {
    let bounds: Vec<Rect<Physical>> = displays.iter().map(|d| d.physical_bounds).collect();
    union_of(&bounds)
}

/// Squared distance from a point to a display's last pixel box (0 inside).
fn distance(display: &Display, p: Point<Physical>) -> f64 {
    let b = &display.physical_bounds;
    let dx = (b.x - p.x).max(0.0).max(p.x - (b.right() - 1.0));
    let dy = (b.y - p.y).max(0.0).max(p.y - (b.bottom() - 1.0));
    dx * dx + dy * dy
}

/// Index of the display under a physical point; a point in a gap belongs to the nearest one (first on ties).
pub fn display_at_physical_point(displays: &[Display], p: Point<Physical>) -> Option<usize> {
    // A point inside a display belongs to it
    if let Some(hit) = displays.iter().position(|d| d.physical_bounds.contains(p)) {
        return Some(hit);
    }
    let mut best: Option<(usize, f64)> = None;
    // Keep the first display on ties: only a strictly smaller distance replaces the best
    for (index, display) in displays.iter().enumerate() {
        let d = distance(display, p);
        // Strictly nearer than the best so far
        if best.is_none_or(|(_, best_d)| d < best_d) {
            best = Some((index, d));
        }
    }
    best.map(|(index, _)| index)
}

/// A DIP point on a display to physical pixels of the virtual desktop.
pub fn dip_to_physical_point(display: &Display, p: Point<Dip>) -> Point<Physical> {
    Point::new(
        js_round(display.physical_bounds.x + (p.x - display.dip_bounds.x) * display.scale_factor),
        js_round(display.physical_bounds.y + (p.y - display.dip_bounds.y) * display.scale_factor),
    )
}

/// A physical point to the DIP space of the display that contains it (or the nearest one).
pub fn physical_to_dip_point(displays: &[Display], p: Point<Physical>) -> Option<(usize, Point<Dip>)> {
    let index = display_at_physical_point(displays, p)?;
    let display = displays.get(index)?;
    Some((
        index,
        Point::new(
            display.dip_bounds.x + (p.x - display.physical_bounds.x) / display.scale_factor,
            display.dip_bounds.y + (p.y - display.physical_bounds.y) / display.scale_factor,
        ),
    ))
}

/// A DIP rectangle on one display to physical pixels; edges are rounded, not sizes, so neighbours stay flush.
pub fn dip_to_physical_rect(display: &Display, r: Rect<Dip>) -> Rect<Physical> {
    let top_left = dip_to_physical_point(display, Point::new(r.x, r.y));
    let bottom_right = dip_to_physical_point(display, Point::new(r.right(), r.bottom()));
    Rect::new(
        top_left.x,
        top_left.y,
        bottom_right.x - top_left.x,
        bottom_right.y - top_left.y,
    )
}

/// A desktop point to a pixel of a capture that starts at `origin` (1:1 with physical pixels).
pub fn physical_to_image_point(p: Point<Physical>, origin: Point<Physical>) -> Point<Image> {
    Point::new(p.x - origin.x, p.y - origin.y)
}

/// And back: an image pixel to the virtual desktop.
pub fn image_to_physical_point(p: Point<Image>, origin: Point<Physical>) -> Point<Physical> {
    Point::new(p.x + origin.x, p.y + origin.y)
}

/// The part of a physical region on each display it touches, in display order.
pub fn split_region_by_display(region: Rect<Physical>, displays: &[Display]) -> Vec<DisplayPart> {
    let mut parts = Vec::new();
    // Intersect with every display; displays the region misses contribute nothing
    for (index, display) in displays.iter().enumerate() {
        let part = region.intersect(&display.physical_bounds);
        // Keep only the displays the region touches
        if !part.is_empty() {
            parts.push(DisplayPart { display: index, part });
        }
    }
    parts
}

/// Clamps a physical rectangle to the virtual screen; `None` when nothing is left (`RemoveOutsideScreenArea`).
pub fn clamp_to_displays(region: Rect<Physical>, displays: &[Display]) -> Option<Rect<Physical>> {
    // With no displays there is no screen to clamp to
    if displays.is_empty() {
        return None;
    }
    let clipped = region.intersect(&virtual_screen(displays));
    (!clipped.is_empty()).then_some(clipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r<S>(x: f64, y: f64, w: f64, h: f64) -> Rect<S> {
        Rect::new(x, y, w, h)
    }

    fn left() -> Display {
        Display {
            id: "left".into(),
            physical_bounds: r(-3840.0, 0.0, 3840.0, 2160.0),
            dip_bounds: r(-1920.0, 0.0, 1920.0, 1080.0),
            scale_factor: 2.0,
        }
    }

    fn main_display() -> Display {
        Display {
            id: "main".into(),
            physical_bounds: r(0.0, 0.0, 1920.0, 1080.0),
            dip_bounds: r(0.0, 0.0, 1920.0, 1080.0),
            scale_factor: 1.0,
        }
    }

    fn displays() -> Vec<Display> {
        vec![main_display(), left()]
    }

    fn id_at(p: Point<Physical>) -> Option<String> {
        let all = displays();
        display_at_physical_point(&all, p).and_then(|i| all.get(i).map(|d| d.id.clone()))
    }

    /// Covers: [F-CAP-16]
    #[test]
    fn computes_the_virtual_screen_with_a_negative_origin() {
        // Ported: capture.test.ts "computes the virtual screen with a negative origin"
        assert_eq!(virtual_screen(&displays()), r(-3840.0, 0.0, 5760.0, 2160.0));
        assert_eq!(
            union_of(&[r::<Physical>(0.0, 0.0, 10.0, 10.0), r(-5.0, 5.0, 10.0, 10.0)]),
            r(-5.0, 0.0, 15.0, 15.0)
        );
        // Edge: no displays
        assert!(virtual_screen(&[]).is_empty());
    }

    /// Covers: [F-CAP-16]
    #[test]
    fn finds_the_display_under_a_point_with_the_nearest_for_gaps() {
        // Ported: capture.test.ts "finds the display under a point…"
        assert_eq!(id_at(Point::new(-1.0, 10.0)).as_deref(), Some("left"));
        assert_eq!(id_at(Point::new(0.0, 10.0)).as_deref(), Some("main"));
        // In the gap below the 1080p display: 21 px from main, 101 px from left
        assert_eq!(id_at(Point::new(100.0, 1100.0)).as_deref(), Some("main"));
        assert_eq!(id_at(Point::new(100.0, 1500.0)).as_deref(), Some("left"));
        assert_eq!(display_at_physical_point(&[], Point::new(0.0, 0.0)), None);
    }

    /// Covers: [F-CAP-16]
    #[test]
    fn converts_dip_to_physical_per_display_and_back() {
        // Ported: capture.test.ts "converts DIP to physical per display and back…"
        assert_eq!(
            dip_to_physical_point(&left(), Point::new(-960.0, 540.0)),
            Point::new(-1920.0, 1080.0)
        );
        assert_eq!(
            dip_to_physical_point(&main_display(), Point::new(960.0, 540.0)),
            Point::new(960.0, 540.0)
        );
        let back = physical_to_dip_point(&displays(), Point::new(-1920.0, 1080.0));
        assert_eq!(back, Some((1, Point::new(-960.0, 540.0))));
        assert_eq!(physical_to_dip_point(&[], Point::new(0.0, 0.0)), None);
        // Rectangles round their edges, so neighbours stay flush
        assert_eq!(
            dip_to_physical_rect(&left(), r(-1920.0, 0.0, 0.75, 10.0)),
            r(-3840.0, 0.0, 2.0, 20.0)
        );
    }

    /// Covers: [F-CAP-16]
    #[test]
    fn maps_between_desktop_and_image_pixels() {
        let origin = Point::new(-3840.0, 0.0);
        assert_eq!(
            physical_to_image_point(Point::new(-3800.0, 50.0), origin),
            Point::new(40.0, 50.0)
        );
        assert_eq!(
            image_to_physical_point(Point::new(40.0, 50.0), origin),
            Point::new(-3800.0, 50.0)
        );
    }

    /// Covers: [F-CAP-16]
    #[test]
    fn splits_a_region_by_display_and_clamps_it() {
        // Ported: capture.test.ts "splits a region by display and clamps it to the screens"
        let all = displays();
        let parts = split_region_by_display(r(-100.0, 100.0, 300.0, 50.0), &all);
        assert_eq!(
            parts,
            vec![
                DisplayPart {
                    display: 0,
                    part: r(0.0, 100.0, 200.0, 50.0)
                },
                DisplayPart {
                    display: 1,
                    part: r(-100.0, 100.0, 100.0, 50.0)
                },
            ]
        );
        assert!(split_region_by_display(r(9000.0, 0.0, 10.0, 10.0), &all).is_empty());
        assert_eq!(
            clamp_to_displays(r(-5000.0, -10.0, 6000.0, 100.0), &all),
            Some(r(-3840.0, 0.0, 4840.0, 90.0))
        );
        assert_eq!(clamp_to_displays(r(9000.0, 0.0, 10.0, 10.0), &all), None);
        assert_eq!(clamp_to_displays(r(0.0, 0.0, 10.0, 10.0), &[]), None);
    }
}
