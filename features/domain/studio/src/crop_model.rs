//! The rules of the crop editor: what a dragged edge, a typed number and a fixed shape make of the visible part of the recording.
//!
//! Original: none (deviation X19, plan v8 U-34).

use sx_studio_model::Crop;

/// The least width and height in pixels of the recording.
pub const LEAST_PX: f64 = 16.0;

/// What of the frame is held: -1 the left or upper edge, 1 the right or lower one, 0 neither. Neither of both is the middle, which
/// moves the whole frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    /// The left or right edge.
    pub x: i8,
    /// The upper or lower edge.
    pub y: i8,
}

/// The eight handles and the middle.
pub const HANDLES: [Handle; 9] = [
    Handle { x: -1, y: -1 },
    Handle { x: 1, y: -1 },
    Handle { x: -1, y: 1 },
    Handle { x: 1, y: 1 },
    Handle { x: 0, y: -1 },
    Handle { x: 0, y: 1 },
    Handle { x: -1, y: 0 },
    Handle { x: 1, y: 0 },
    Handle { x: 0, y: 0 },
];

/// A crop in pixels: left, top, width, height.
type Pixels = [f64; 4];

/// The crop in pixels of a recording of `size`.
pub fn to_pixels(crop: &Crop, size: (u32, u32)) -> Pixels {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    [crop.x * w, crop.y * h, crop.width * w, crop.height * h]
}

/// The crop of a rectangle in pixels, kept inside the recording.
fn from_pixels([x, y, width, height]: Pixels, size: (u32, u32)) -> Crop {
    let (w, h) = (f64::from(size.0).max(1.0), f64::from(size.1).max(1.0));
    let (width, height) = (width.clamp(LEAST_PX.min(w), w), height.clamp(LEAST_PX.min(h), h));
    Crop {
        x: x.clamp(0.0, w - width) / w,
        y: y.clamp(0.0, h - height) / h,
        width: width / w,
        height: height / h,
    }
}

/// One axis of a dragged frame: the new start and length when the edge `side` moves by `delta`.
fn dragged_axis(start: f64, length: f64, side: i8, delta: f64, full: f64) -> (f64, f64) {
    let end = start + length;
    // The other edge stays where it is
    match side {
        -1 => {
            let start = (start + delta).clamp(0.0, (end - LEAST_PX).max(0.0));
            (start, end - start)
        }
        1 => (
            start,
            (length + delta).clamp(LEAST_PX, (full - start).max(LEAST_PX)),
        ),
        _ => (start, length),
    }
}

/// The crop after `handle` was dragged by `by` pixels. `ratio` (width through height in pixels) keeps the shape.
pub fn drag(from: &Crop, handle: Handle, by: (f64, f64), ratio: Option<f64>, size: (u32, u32)) -> Crop {
    let [x, y, width, height] = to_pixels(from, size);
    // The middle moves all of it
    if (handle.x, handle.y) == (0, 0) {
        return from_pixels([x + by.0, y + by.1, width, height], size);
    }
    let (full_w, full_h) = (f64::from(size.0), f64::from(size.1));
    let (left, wide) = dragged_axis(x, width, handle.x, by.0, full_w);
    let (top, high) = dragged_axis(y, height, handle.y, by.1, full_h);
    // Without a fixed shape both axes are free
    let Some(ratio) = ratio.filter(|ratio| ratio.is_finite() && *ratio > 0.0) else {
        return from_pixels([left, top, wide, high], size);
    };
    // The room from the edge that stays; an edge without a partner grows to the right or down
    let room_w = if handle.x < 0 { x + width } else { full_w - x };
    let room_h = if handle.y < 0 { y + height } else { full_h - y };
    // The edge that is dragged leads, a corner follows the longer way
    let asked = if handle.x == 0 {
        high * ratio
    } else if handle.y == 0 {
        wide
    } else {
        wide.max(high * ratio)
    };
    let least = LEAST_PX.max(LEAST_PX * ratio);
    let new_w = asked.max(least).min(room_w).min(room_h * ratio);
    let new_h = new_w / ratio;
    // The opposite side stays where it is
    let new_x = if handle.x < 0 { x + width - new_w } else { x };
    // The same for the height
    let new_y = if handle.y < 0 { y + height - new_h } else { y };
    from_pixels([new_x, new_y, new_w, new_h], size)
}

/// The largest part with the shape `ratio` in the middle of the crop.
pub fn with_ratio(crop: &Crop, ratio: f64, size: (u32, u32)) -> Crop {
    let [x, y, width, height] = to_pixels(crop, size);
    let new_w = width.min(height * ratio);
    let new_h = new_w / ratio;
    from_pixels(
        [
            x + (width - new_w) / 2.0,
            y + (height - new_h) / 2.0,
            new_w,
            new_h,
        ],
        size,
    )
}

/// The crop with one of its numbers typed in pixels: 0 left, 1 top, 2 width, 3 height. A place keeps the size as far as there is
/// room behind it, a size keeps the place.
pub fn with_pixel(crop: &Crop, field: usize, value: f64, ratio: Option<f64>, size: (u32, u32)) -> Crop {
    let [x, y, width, height] = to_pixels(crop, size);
    let (full_w, full_h) = (f64::from(size.0), f64::from(size.1));
    // The place that was typed, or the one it had
    let x = if field == 0 {
        value.clamp(0.0, full_w - LEAST_PX)
    } else {
        x
    };
    // The same from above
    let y = if field == 1 {
        value.clamp(0.0, full_h - LEAST_PX)
    } else {
        y
    };
    // What is left of the recording is the most
    let width = if field == 2 { value } else { width }.min(full_w - x);
    // The same downwards
    let height = if field == 3 { value } else { height }.min(full_h - y);
    // Without a fixed shape each number is on its own
    let Some(ratio) = ratio else {
        return from_pixels([x, y, width, height], size);
    };
    // The typed size leads; after a place the smaller side does
    let width = match field {
        2 => width.min((full_h - y) * ratio),
        3 => (height * ratio).min(full_w - x),
        _ => width.min(height * ratio),
    };
    from_pixels([x, y, width, width / ratio], size)
}
