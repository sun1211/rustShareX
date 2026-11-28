//! Pure capture maths: displays and coordinate spaces, the region overlay's decisions, the magnifier, window
//! rectangles with z-order hit testing, transparent-window alpha reconstruction and the overlay info texts.
//!
//! Original: `ScreenCaptureLib/*`, `Screenshot_Transparent`. Ported from: `$TS packages/core/src/features/capture/`.
#![forbid(unsafe_code)]

pub mod coordinates;
pub mod info_text;
pub mod magnifier;
pub mod pin;
pub mod region_actions;
pub mod transparent;
pub mod window_rects;

/// Pixels of an RGBA image (row-major, 4 bytes per pixel).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// `width * height * 4` bytes.
    pub data: Vec<u8>,
}

/// JS `Math.round`: halves go toward +infinity.
pub fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}
