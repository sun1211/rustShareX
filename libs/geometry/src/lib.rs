//! Rectangles, points and sizes with explicit coordinate spaces (convention §7).
//!
//! Original: `System.Drawing.Rectangle` semantics used across ShareX.ScreenCaptureLib.
//! Ported from: `$TS packages/core/src/domain/geometry.ts`.
//!
//! `Physical` = device pixels, `Dip` = scaled UI units, `Image` = pixels of an image buffer. Converting between them
//! needs a scale factor or an origin, never a cast.
#![forbid(unsafe_code)]

use std::marker::PhantomData;

/// Device pixels of the virtual screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Physical {}
/// Scaled UI units (device-independent pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dip {}
/// Pixels of an image buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Image {}

/// A point in space `S`.
#[derive(Debug)]
pub struct Point<S> {
    /// Horizontal position.
    pub x: f64,
    /// Vertical position.
    pub y: f64,
    space: PhantomData<S>,
}

/// A size in space `S`.
#[derive(Debug)]
pub struct Size<S> {
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
    space: PhantomData<S>,
}

/// A rectangle in space `S`.
#[derive(Debug)]
pub struct Rect<S> {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width (may be negative until [`Rect::normalize`]).
    pub width: f64,
    /// Height (may be negative until [`Rect::normalize`]).
    pub height: f64,
    space: PhantomData<S>,
}

// Manual impls: derives would demand `S: Clone/PartialEq`, which the marker enums do not need.
impl<S> Clone for Point<S> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<S> Copy for Point<S> {}
impl<S> PartialEq for Point<S> {
    fn eq(&self, o: &Self) -> bool {
        self.x == o.x && self.y == o.y
    }
}
impl<S> Clone for Size<S> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<S> Copy for Size<S> {}
impl<S> PartialEq for Size<S> {
    fn eq(&self, o: &Self) -> bool {
        self.width == o.width && self.height == o.height
    }
}
impl<S> Clone for Rect<S> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<S> Copy for Rect<S> {}
impl<S> PartialEq for Rect<S> {
    fn eq(&self, o: &Self) -> bool {
        self.x == o.x && self.y == o.y && self.width == o.width && self.height == o.height
    }
}

impl<S> Point<S> {
    /// A point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            space: PhantomData,
        }
    }
}

impl<S> Size<S> {
    /// A size of `width` by `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            space: PhantomData,
        }
    }
}

/// JS `Math.round`: halves go toward +infinity (Rust's `round` goes away from zero, which differs below zero).
fn round_half_up(v: f64) -> f64 {
    (v + 0.5).floor()
}

impl<S> Rect<S> {
    /// A rectangle from position and size.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
            space: PhantomData,
        }
    }

    /// Rectangle spanned by two corners given in any order (a drag up/left works).
    pub fn from_points(a: Point<S>, b: Point<S>) -> Self {
        // Either corner may come first, so take the minimum and the absolute distance.
        Self::new(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs())
    }

    /// Flips negative width/height into a positive rectangle covering the same area.
    pub fn normalize(self) -> Self {
        // A negative extent moves the origin by that extent, then the extent becomes positive.
        // Width first, then height, each tested on its own.
        let x = if self.width < 0.0 {
            self.x + self.width
        } else {
            self.x
        };
        // Same rule vertically.
        let y = if self.height < 0.0 {
            self.y + self.height
        } else {
            self.y
        };
        Self::new(x, y, self.width.abs(), self.height.abs())
    }

    /// Right edge.
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    /// Bottom edge.
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// Overlap with `other`, or an empty rectangle at `self`'s origin when they do not overlap.
    pub fn intersect(&self, other: &Self) -> Self {
        // Overlap box = latest left/top edge to earliest right/bottom edge.
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let r = self.right().min(other.right());
        let b = self.bottom().min(other.bottom());
        // Touching or disjoint rectangles do not overlap.
        if r <= x || b <= y {
            return Self::new(self.x, self.y, 0.0, 0.0);
        }
        Self::new(x, y, r - x, b - y)
    }

    /// Smallest rectangle covering both.
    pub fn union(&self, other: &Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    /// True when there is no area.
    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    /// Half-open containment: left/top edges inside, right/bottom outside (like `System.Drawing`).
    pub fn contains(&self, p: Point<S>) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom()
    }

    /// Grows by `dx` left and right and `dy` top and bottom.
    pub fn inflate(&self, dx: f64, dy: f64) -> Self {
        Self::new(
            self.x - dx,
            self.y - dy,
            self.width + dx * 2.0,
            self.height + dy * 2.0,
        )
    }

    /// Multiplies every component by `factor`.
    pub fn scale(&self, factor: f64) -> Self {
        Self::new(
            self.x * factor,
            self.y * factor,
            self.width * factor,
            self.height * factor,
        )
    }

    /// Clamps the rectangle into `bounds` (empty at the rectangle's origin when disjoint).
    pub fn clamp_to(&self, bounds: &Self) -> Self {
        self.intersect(bounds)
    }

    /// Rounds to whole pixels keeping the far edges, so neighbours sharing an edge still share it.
    pub fn round(&self) -> Self {
        // Round the edges, not the sizes.
        let x = round_half_up(self.x);
        let y = round_half_up(self.y);
        Self::new(
            x,
            y,
            round_half_up(self.right()) - x,
            round_half_up(self.bottom()) - y,
        )
    }

    fn retag<T>(self) -> Rect<T> {
        Rect::new(self.x, self.y, self.width, self.height)
    }
}

impl Rect<Dip> {
    /// To device pixels; `scale_factor` is the display's device-pixel ratio.
    pub fn to_physical(&self, scale_factor: f64) -> Rect<Physical> {
        self.scale(scale_factor).round().retag()
    }
}

impl Rect<Physical> {
    /// To UI units; `scale_factor` is the display's device-pixel ratio.
    pub fn to_dip(&self, scale_factor: f64) -> Rect<Dip> {
        self.scale(1.0 / scale_factor).retag()
    }

    /// Translates from virtual-screen space into the pixel space of a capture starting at `origin`.
    pub fn to_image(&self, origin: Point<Physical>) -> Rect<Image> {
        Rect::new(self.x - origin.x, self.y - origin.y, self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    type R = Rect<Physical>;

    /// Ported from `$TS` geometry.test.ts.
    #[test]
    fn builds_a_rect_from_corners_in_any_order() {
        // Criterion: either corner may come first.
        let r = R::from_points(Point::new(10.0, 20.0), Point::new(2.0, 5.0));
        assert_eq!(r, R::new(2.0, 5.0, 8.0, 15.0));
    }

    /// Ported from `$TS` geometry.test.ts.
    #[test]
    fn normalizes_negative_sizes() {
        assert_eq!(
            R::new(10.0, 10.0, -4.0, -6.0).normalize(),
            R::new(6.0, 4.0, 4.0, 6.0)
        );
    }

    /// Ported from `$TS` geometry.test.ts.
    #[test]
    fn intersects_and_unions_with_negative_virtual_screen_origins() {
        let left = R::new(-1920.0, 0.0, 1920.0, 1080.0);
        let main = R::new(0.0, 0.0, 2560.0, 1440.0);
        // Touching rectangles do not overlap.
        assert_eq!(left.intersect(&main).width, 0.0);
        assert_eq!(left.union(&main), R::new(-1920.0, 0.0, 4480.0, 1440.0));
        assert_eq!(
            R::new(-100.0, 10.0, 200.0, 50.0).intersect(&main),
            R::new(0.0, 10.0, 100.0, 50.0)
        );
    }

    /// Ported from `$TS` geometry.test.ts.
    #[test]
    fn uses_half_open_containment() {
        let r = R::new(0.0, 0.0, 10.0, 10.0);
        assert!(r.contains(Point::new(0.0, 0.0)));
        assert!(!r.contains(Point::new(10.0, 5.0)));
    }

    /// Ported from `$TS` geometry.test.ts.
    #[test]
    fn inflates_and_scales() {
        assert_eq!(
            R::new(5.0, 5.0, 10.0, 10.0).inflate(2.0, 2.0),
            R::new(3.0, 3.0, 14.0, 14.0)
        );
        assert_eq!(R::new(1.0, 2.0, 3.0, 4.0).scale(2.0), R::new(2.0, 4.0, 6.0, 8.0));
    }

    /// Ported from `$TS` geometry.test.ts.
    #[test]
    fn rounds_keeping_the_far_edge() {
        assert_eq!(R::new(0.5, 0.5, 10.2, 10.2).round(), R::new(1.0, 1.0, 10.0, 10.0));
    }

    /// Ported from `$TS` geometry.test.ts.
    #[test]
    fn converts_between_spaces_with_mixed_scale_factors() {
        let dip = Rect::<Dip>::new(-100.5, 10.0, 200.0, 100.0);
        // JS rounding sends -150.75 to -151 and 15 stays 15.
        assert_eq!(dip.to_physical(1.5), R::new(-151.0, 15.0, 300.0, 150.0));
        let back = Rect::<Dip>::new(10.0, 10.0, 20.0, 20.0)
            .to_physical(2.0)
            .to_dip(2.0);
        assert_eq!(back, Rect::<Dip>::new(10.0, 10.0, 20.0, 20.0));
        let img = R::new(-1900.0, 20.0, 50.0, 50.0).to_image(Point::new(-1920.0, 0.0));
        assert_eq!(img, Rect::<Image>::new(20.0, 20.0, 50.0, 50.0));
    }

    /// Added: JS rounding parity.
    #[test]
    fn rounding_halves_go_toward_positive_infinity_like_js() {
        // Rust's own round() would give -2 here.
        assert_eq!(round_half_up(-1.5), -1.0);
        assert_eq!(round_half_up(2.5), 3.0);
    }

    proptest! {
        /// Added: JS rounding parity.
        #[test]
        fn whole_pixel_rects_round_trip_through_dip(
            x in -5000i32..5000, y in -5000i32..5000, w in 0i32..4000, h in 0i32..4000, f in 1u8..=4,
        ) {
            // Whole-pixel rects at integer scales survive physical -> dip -> physical.
            let p = R::new(f64::from(x), f64::from(y), f64::from(w), f64::from(h));
            let factor = f64::from(f);
            prop_assert_eq!(p.to_dip(factor).to_physical(factor), p);
        }

        /// Added: property check.
        #[test]
        fn intersection_is_inside_both_and_union_covers_both(
            ax in -500i32..500, ay in -500i32..500, aw in 1i32..500, ah in 1i32..500,
            bx in -500i32..500, by in -500i32..500, bw in 1i32..500, bh in 1i32..500,
        ) {
            let a = R::new(f64::from(ax), f64::from(ay), f64::from(aw), f64::from(ah));
            let b = R::new(f64::from(bx), f64::from(by), f64::from(bw), f64::from(bh));
            let u = a.union(&b);
            // The union must cover both inputs.
            prop_assert!(u.x <= a.x && u.x <= b.x && u.right() >= a.right() && u.right() >= b.right());
            let i = a.intersect(&b);
            // A non-empty overlap must lie inside both inputs.
            if !i.is_empty() {
                prop_assert!(i.x >= a.x && i.x >= b.x && i.right() <= a.right() && i.right() <= b.right());
            }
        }
    }
}
