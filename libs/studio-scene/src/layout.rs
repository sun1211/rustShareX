//! Sizes and places, without drawing.

use sx_geometry::{Image as ImageSpace, Rect};
use sx_studio_model::{FrameLook, Padding, aspect_ratio_value};

/// Share of the canvas side that a padding of 100 takes.
const PADDING_SHARE: f64 = 0.2;
/// Vertical padding of a free side that moves the recording all the way.
const VERTICAL_TRAVEL: f64 = 250.0;
/// Smallest side of a video.
const MIN_SIDE: f64 = 2.0;

/// Where the recording is on the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLayout {
    /// Width and height of the frame.
    pub canvas: (u32, u32),
    /// The visible part of the recording, in canvas pixels.
    pub content: Rect<ImageSpace>,
    /// Corner radius of the recording.
    pub radius: f64,
}

/// The largest even whole number that is not above `value`; encoders refuse odd sides.
fn even(value: f64) -> u32 {
    ((value.max(MIN_SIDE) / 2.0).floor() * 2.0) as u32
}

/// Size of the visible part of a recording of `source` pixels.
fn visible(look: &FrameLook, source: (u32, u32)) -> (f64, f64) {
    (
        f64::from(source.0) * look.crop_region.width,
        f64::from(source.1) * look.crop_region.height,
    )
}

/// The canvas for a recording of `source` pixels: the chosen ratio with `longest` as its longer side. `None` takes the longer
/// side of the recording.
pub fn canvas_size(look: &FrameLook, source: (u32, u32), longest: Option<u32>) -> (u32, u32) {
    let (width, height) = visible(look, source);
    let native = width / height.max(f64::MIN_POSITIVE);
    // A ratio that is not sound counts as the recording's own
    let ratio = aspect_ratio_value(&look.aspect_ratio, native).unwrap_or(native);
    let longest = longest.map_or(width.max(height), f64::from);
    let longest = f64::from(even(longest));
    // The longer side is given, the other follows from ratio = width / height
    if ratio >= 1.0 {
        (even(longest), even(longest / ratio))
    } else {
        (even(longest * ratio), even(longest))
    }
}

impl SceneLayout {
    /// Fits a recording of `source` pixels into the free part of the canvas.
    pub fn new(look: &FrameLook, source: (u32, u32), canvas: (u32, u32)) -> Self {
        let padding = &look.padding;
        let (width, height) = (f64::from(canvas.0), f64::from(canvas.1));
        // A free side can be above 100: it then only moves the recording
        let share = |percent: f64| percent.clamp(0.0, 100.0) / 100.0 * PADDING_SHARE;
        let free_width = width * (1.0 - share(padding.left) - share(padding.right));
        let free_height = height * (1.0 - share(padding.top) - share(padding.bottom));
        let (shown_width, shown_height) = visible(look, source);
        // The largest picture that fits: scale = min(free width / width, free height / height)
        let scale = (free_width / shown_width.max(1.0)).min(free_height / shown_height.max(1.0));
        let (content_width, content_height) = (shown_width * scale, shown_height * scale);
        let content = Rect::new(
            width * share(padding.left) + (free_width - content_width) / 2.0,
            // Free sides place the recording by their difference, linked ones centre it
            if padding.linked {
                height * share(padding.top) + (free_height - content_height) / 2.0
            } else {
                free_top(padding, height - content_height)
            },
            content_width,
            content_height,
        );
        Self {
            canvas,
            content,
            radius: corner_radius(content, (width, height), look.border_radius),
        }
    }
}

/// The top of the recording with free sides: `room` is the height it can move in. Equal sides put it in the middle.
fn free_top(padding: &Padding, room: f64) -> f64 {
    let middle = room.max(0.0) / 2.0;
    (middle + (padding.top - padding.bottom) / VERTICAL_TRAVEL * middle).clamp(0.0, room.max(0.0))
}

/// The corner radius: a share of the shorter side in percent, at most half of it.
fn corner_radius(content: Rect<ImageSpace>, canvas: (f64, f64), percent: f64) -> f64 {
    // Rounding one side to an even number can leave a line of the canvas free; that is still a full canvas
    let slack = (canvas.0 / canvas.1).max(canvas.1 / canvas.0).max(1.0) * MIN_SIDE;
    // A recording that fills the canvas is the picture itself: round corners would only show specks of the background
    if content.width >= canvas.0 - slack && content.height >= canvas.1 - slack {
        return 0.0;
    }
    content.width.min(content.height) * (percent / 100.0).clamp(0.0, 0.5)
}
