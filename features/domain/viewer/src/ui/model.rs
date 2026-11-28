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

/// Where the picture lies in `stage`: fitted (never enlarged past the stage), then scaled and moved by `t`.
pub fn picture_rect(stage: Rect, image: Vec2, t: &ViewerTransform) -> Rect {
    // A degenerate picture or stage has no rectangle
    if image.x <= 0.0 || image.y <= 0.0 || stage.width() <= 0.0 || stage.height() <= 0.0 {
        return Rect::from_min_size(stage.min, Vec2::ZERO);
    }
    let fit = (stage.width() / image.x).min(stage.height() / image.y);
    let size = image * fit * t.scale as f32;
    let centre = stage.center() + Vec2::new(t.x as f32, t.y as f32);
    Rect::from_center_size(pos2(centre.x, centre.y), size)
}

/// The pointer in stage coordinates measured from the stage centre (where `zoom_viewer_at` keeps the fit).
pub fn stage_local(stage: Rect, pointer: egui::Pos2) -> (f64, f64) {
    let d = pointer - stage.center();
    (f64::from(d.x), f64::from(d.y))
}
