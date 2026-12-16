//! What the viewer shows: pure data built from the session, so the drawing code only reads it.

use crate::rules::{StatusInfo, ViewerTransform, can_navigate_left, can_navigate_right, viewer_status_text};
use egui::{Rect, Vec2, pos2};

/// The viewer screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewerView {
    /// The status line ("2 / 5  |  name  |  640 × 480"); empty without a picture.
    pub status: String,
    /// A previous picture exists.
    pub left: bool,
    /// A next picture exists.
    pub right: bool,
    /// A picture is shown (else the empty hint).
    pub has_picture: bool,
}

/// Builds the viewer view from the position and the decoded size.
pub fn build_viewer_view(
    index: usize,
    count: usize,
    name: Option<&str>,
    size: Option<(u32, u32)>,
) -> ViewerView {
    let has_picture = size.is_some();
    ViewerView {
        status: viewer_status_text(&StatusInfo {
            index,
            count,
            name,
            size,
        }),
        // Without a picture there is nothing to step from
        left: has_picture && can_navigate_left(index, count, false),
        right: has_picture && can_navigate_right(index, count, false),
        has_picture,
    }
}

/// The padding of the picture layer: above, at the sides and below (`.sx-viewer-layer { padding: 50px 90px 54px }`).
const LAYER_PAD: (f32, f32, f32) = (50.0, 90.0, 54.0);

/// The area of `stage` the picture lies in: the stage less the layer's padding (the arrows and the status pill sit in the padding); the
/// whole stage when the padding would leave nothing.
pub fn picture_area(stage: Rect) -> Rect {
    let (top, side, bottom) = LAYER_PAD;
    let area = Rect::from_min_max(
        pos2(stage.left() + side, stage.top() + top),
        pos2(stage.right() - side, stage.bottom() - bottom),
    );
    // A stage too small for the padding keeps all of itself
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return stage;
    }
    area
}

/// Where the picture lies in `stage`: fitted down into the picture area, never enlarged (`max-width: 100%; max-height: 100%`), then scaled
/// and moved by `t`; it is centred on the area.
pub fn picture_rect(stage: Rect, image: Vec2, t: &ViewerTransform) -> Rect {
    let area = picture_area(stage);
    // A degenerate picture or stage has no rectangle
    if image.x <= 0.0 || image.y <= 0.0 || area.width() <= 0.0 || area.height() <= 0.0 {
        return Rect::from_min_size(area.min, Vec2::ZERO);
    }
    // The picture shrinks to fit but keeps its own size when it already fits
    let fit = (area.width() / image.x).min(area.height() / image.y).min(1.0);
    let size = image * fit * t.scale as f32;
    let centre = area.center() + Vec2::new(t.x as f32, t.y as f32);
    Rect::from_center_size(pos2(centre.x, centre.y), size)
}

/// The pointer in stage coordinates measured from the centre of the picture area (where `zoom_viewer_at` keeps the fit).
pub fn stage_local(stage: Rect, pointer: egui::Pos2) -> (f64, f64) {
    let d = pointer - picture_area(stage).center();
    (f64::from(d.x), f64::from(d.y))
}
