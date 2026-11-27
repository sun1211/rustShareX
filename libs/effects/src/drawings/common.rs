//! Shared pieces of the drawing effects: placement, rectangles, sampling, rotate/flip, text variables and compositing.
//!
//! Original: `ImageEffects/Drawings/DrawingEffectHelpers.cs` and `DrawingEnums.cs`. Ported from: `$TS drawings/common.ts`.

use super::host::TextEnvironment;
use crate::adjustments::pixels::{clamp_to_byte, fround};
use crate::{EffectError, EffectParam, enum_param};
use sx_color::round_half_even;
use sx_raster::{RgbaImage, Sampling};

/// The nine places of an object inside an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// Top left.
    TopLeft,
    /// Top centre.
    TopCenter,
    /// Top right.
    TopRight,
    /// Middle left.
    MiddleLeft,
    /// Middle centre.
    MiddleCenter,
    /// Middle right.
    MiddleRight,
    /// Bottom left.
    BottomLeft,
    /// Bottom centre.
    BottomCenter,
    /// Bottom right.
    BottomRight,
}

impl Placement {
    /// The placement of a stored name; an unknown name is the top left like the original's default case.
    pub fn from_name(name: &str) -> Self {
        // One arm per stored name
        match name {
            "TopCenter" => Self::TopCenter,
            "TopRight" => Self::TopRight,
            "MiddleLeft" => Self::MiddleLeft,
            "MiddleCenter" => Self::MiddleCenter,
            "MiddleRight" => Self::MiddleRight,
            "BottomLeft" => Self::BottomLeft,
            "BottomCenter" => Self::BottomCenter,
            "BottomRight" => Self::BottomRight,
            _ => Self::TopLeft,
        }
    }
}

/// The `placement` parameter.
pub(crate) fn placement_param(default: &str) -> EffectParam {
    crate::filters::dsl::eparam(
        "placement",
        "Placement",
        default,
        &[
            ("Top left", "TopLeft"),
            ("Top center", "TopCenter"),
            ("Top right", "TopRight"),
            ("Middle left", "MiddleLeft"),
            ("Middle center", "MiddleCenter"),
            ("Middle right", "MiddleRight"),
            ("Bottom left", "BottomLeft"),
            ("Bottom center", "BottomCenter"),
            ("Bottom right", "BottomRight"),
        ],
    )
}

/// An enum parameter whose default is one of its options (checked by the schema test).
pub(crate) fn enum_of(key: &str, label: &str, default: &str, options: &[(&str, &str)]) -> EffectParam {
    // A default that is not an option cannot happen; the checkbox fallback keeps the catalog buildable
    enum_param(key, label, default, options, None)
        .unwrap_or_else(|_| crate::filters::dsl::bparam(key, label, false))
}

/// A rectangle in whole pixels (right and bottom are exclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntRect {
    /// Left edge.
    pub left: i64,
    /// Top edge.
    pub top: i64,
    /// Right edge.
    pub right: i64,
    /// Bottom edge.
    pub bottom: i64,
}

/// Original: GetPosition — top-left corner of an object in an area; right and bottom offsets count inwards.
pub fn get_position(
    placement: Placement,
    offset_x: i64,
    offset_y: i64,
    background_width: i64,
    background_height: i64,
    object_width: i64,
    object_height: i64,
) -> (i64, i64) {
    let mid_x = round_half_even(background_width as f64 / 2.0 - object_width as f64 / 2.0) as i64;
    let mid_y = round_half_even(background_height as f64 / 2.0 - object_height as f64 / 2.0) as i64;
    let right = background_width - object_width;
    let bottom = background_height - object_height;
    // Each placement picks which axes are centred, measured from the far edge, or from the origin
    match placement {
        Placement::TopCenter => (mid_x, offset_y),
        Placement::TopRight => (right - offset_x, offset_y),
        Placement::MiddleLeft => (offset_x, mid_y),
        Placement::MiddleCenter => (mid_x, mid_y),
        Placement::MiddleRight => (right - offset_x, mid_y),
        Placement::BottomLeft => (offset_x, bottom - offset_y),
        Placement::BottomCenter => (mid_x, bottom - offset_y),
        Placement::BottomRight => (right - offset_x, bottom - offset_y),
        Placement::TopLeft => (offset_x, offset_y),
    }
}

/// Original: ApplyAspectRatio — a zero dimension follows the other one using the bitmap's ratio.
pub fn apply_aspect_ratio(width: i64, height: i64, bitmap_width: i64, bitmap_height: i64) -> (i64, i64) {
    // Width 0: derive it from the height
    if width == 0 {
        let ratio = fround(height as f64 / bitmap_height as f64);
        return (round_half_even(ratio * bitmap_width as f64) as i64, height);
    }
    // Height 0: derive it from the width
    if height == 0 {
        let ratio = fround(width as f64 / bitmap_width as f64);
        return (width, round_half_even(ratio * bitmap_height as f64) as i64);
    }
    (width, height)
}

/// The rectangle grown by `amount` on every side.
pub fn inflate_rect(rect: IntRect, amount: i64) -> IntRect {
    IntRect {
        left: rect.left - amount,
        top: rect.top - amount,
        right: rect.right + amount,
        bottom: rect.bottom + amount,
    }
}

/// Whether `outer` holds `inner` completely (equal rectangles do).
pub fn contains_rect(outer: IntRect, inner: IntRect) -> bool {
    inner.left >= outer.left
        && inner.top >= outer.top
        && inner.right <= outer.right
        && inner.bottom <= outer.bottom
}

/// Whether two rectangles share area (touching edges do not count).
pub fn intersects_rect(a: IntRect, b: IntRect) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

/// The whole picture as a rectangle.
pub(crate) fn bounds_of(image: &RgbaImage) -> IntRect {
    IntRect {
        left: 0,
        top: 0,
        right: i64::from(image.width()),
        bottom: i64::from(image.height()),
    }
}

/// Original: GetSamplingOptions — the two "bicubic" names use Mitchell (the bilinear high-quality one too), the default is
/// Catmull-Rom.
pub fn sampling_for(mode: &str) -> Sampling {
    // One arm per stored interpolation name
    match mode {
        "Bicubic" | "HighQualityBilinear" => Sampling::Mitchell,
        "Bilinear" => Sampling::Linear,
        "NearestNeighbor" => Sampling::Nearest,
        _ => Sampling::CatmullRom,
    }
}

/// A new picture whose pixel `(x, y)` is the source pixel `from(x, y)`.
fn permute(
    image: &RgbaImage,
    width: u32,
    height: u32,
    from: impl Fn(u32, u32) -> (u32, u32),
) -> Result<RgbaImage, EffectError> {
    let source = image.data();
    let mut data = Vec::with_capacity(source.len());
    // Rows then columns of the result, each taken from its source pixel
    for y in 0..height {
        for x in 0..width {
            let (sx, sy) = from(x, y);
            let at = ((sy * image.width() + sx) * 4) as usize;
            data.extend_from_slice(&source[at..at + 4]);
        }
    }
    Ok(RgbaImage::new(width, height, data)?)
}

/// Mirrors the columns.
fn flip_x(image: &RgbaImage) -> Result<RgbaImage, EffectError> {
    let w = image.width();
    permute(image, w, image.height(), |x, y| (w - 1 - x, y))
}

/// Mirrors the rows.
fn flip_y(image: &RgbaImage) -> Result<RgbaImage, EffectError> {
    let h = image.height();
    permute(image, image.width(), h, |x, y| (x, h - 1 - y))
}

/// A quarter turn clockwise.
fn rotate_90(image: &RgbaImage) -> Result<RgbaImage, EffectError> {
    let h = image.height();
    permute(image, h, image.width(), |x, y| (y, h - 1 - x))
}

/// A quarter turn counter-clockwise.
fn rotate_270(image: &RgbaImage) -> Result<RgbaImage, EffectError> {
    let w = image.width();
    permute(image, image.height(), w, |x, y| (w - 1 - y, x))
}

/// Original: RotateFlip — the eight `System.Drawing` RotateFlipType values.
pub fn rotate_flip(image: &RgbaImage, mode: &str) -> Result<RgbaImage, EffectError> {
    // One arm per mode; the combined ones rotate first and flip the result
    match mode {
        "Rotate90" => rotate_90(image),
        "Rotate180" => flip_y(&flip_x(image)?),
        "Rotate270" => rotate_270(image),
        "FlipX" => flip_x(image),
        "FlipY" => flip_y(image),
        "Rotate90FlipX" => flip_x(&rotate_90(image)?),
        "Rotate90FlipY" => flip_y(&rotate_90(image)?),
        _ => Ok(image.clone()),
    }
}

/// Source-over of a straight-alpha pixel on a straight-alpha background (channels 0..255).
pub(crate) fn composite_over(background: [f64; 4], top: [f64; 4]) -> [u8; 4] {
    // Opaque top pixels hide the background
    if top[3] == 255.0 {
        return [
            clamp_to_byte(top[0]),
            clamp_to_byte(top[1]),
            clamp_to_byte(top[2]),
            255,
        ];
    }
    let sa = top[3] / 255.0;
    let da = background[3] / 255.0;
    let out_a = sa + da * (1.0 - sa);
    // Nothing visible at all
    if out_a <= 0.0 {
        return [0, 0, 0, 0];
    }
    let mix = |t: f64, b: f64| clamp_to_byte((t * sa + b * da * (1.0 - sa)) / out_a);
    [
        mix(top[0], background[0]),
        mix(top[1], background[1]),
        mix(top[2], background[2]),
        clamp_to_byte(out_a * 255.0),
    ]
}

/// Zero-padded decimal.
fn pad(value: i64, width: usize) -> String {
    format!("{value:0width$}")
}

/// Replaces every case-insensitive occurrence of an ASCII token.
fn replace_ci(text: &str, token: &str, value: &str) -> String {
    // The lower-cased copy has the same byte offsets as the text because only ASCII letters change
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    // Each match copies the text before it, then the value
    for (at, _) in lower.match_indices(token) {
        out.push_str(&text[last..at]);
        out.push_str(value);
        last = at + token.len();
    }
    out.push_str(&text[last..]);
    out
}

/// English month names for `%mon2`.
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// English weekday names for `%w2`, Sunday first.
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// Original: ExpandTextVariables — %width %height %unix %mon2 %mon %yy %y %mo %mi %ms %pm %w2 %w %d %h %s %un %uln %cn %n,
/// replaced in that order, case-insensitively (the order matters: %mon2 before %mon, %mo after %mon, %w2 before %w).
pub fn expand_text_variables(text: &str, width: u32, height: u32, environment: &TextEnvironment) -> String {
    // Empty text expands to nothing
    if text.is_empty() {
        return String::new();
    }
    // %pm in the text switches %h to the twelve hour clock, where midnight and noon read 12
    let twelve_hour = text.to_ascii_lowercase().contains("%pm");
    let mut hour = environment.hour % 12;
    // Midnight and noon
    if hour == 0 {
        hour = 12;
    }
    let invariant_month = MONTHS[(environment.month.clamp(1, 12) - 1) as usize];
    let invariant_day = DAYS[(environment.day_of_week % 7) as usize];
    // The hour shown by %h is the 12-hour clock one; %hh keeps 24
    let shown_hour = if twelve_hour { hour } else { environment.hour };
    let replacements: [(&str, String); 20] = [
        ("%width", width.to_string()),
        ("%height", height.to_string()),
        ("%unix", environment.unix_seconds.to_string()),
        ("%mon2", invariant_month.to_owned()),
        ("%mon", environment.month_name.clone()),
        ("%yy", pad(i64::from(environment.year % 100), 2)),
        ("%y", environment.year.to_string()),
        ("%mo", pad(i64::from(environment.month), 2)),
        ("%mi", pad(i64::from(environment.minute), 2)),
        ("%ms", pad(i64::from(environment.millisecond), 3)),
        (
            "%pm",
            // PM from noon on
            (if environment.hour >= 12 { "PM" } else { "AM" }).to_owned(),
        ),
        ("%w2", invariant_day.to_owned()),
        ("%w", environment.day_name.clone()),
        ("%d", pad(i64::from(environment.day), 2)),
        ("%h", pad(i64::from(shown_hour), 2)),
        ("%s", pad(i64::from(environment.second), 2)),
        ("%un", environment.user_name.clone()),
        ("%uln", environment.user_domain_name.clone()),
        ("%cn", environment.machine_name.clone()),
        ("%n", "\n".to_owned()),
    ];
    let mut expanded = text.to_owned();
    // Replace every token in the original order
    for (token, value) in &replacements {
        expanded = replace_ci(&expanded, token, value);
    }
    expanded
}
