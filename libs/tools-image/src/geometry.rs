//! Shared size and rectangle types of the image tools.

/// A width and height in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// A rectangle; integer for placed pictures, float for source crops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect<T> {
    /// Left edge.
    pub x: T,
    /// Top edge.
    pub y: T,
    /// Width.
    pub width: T,
    /// Height.
    pub height: T,
}
