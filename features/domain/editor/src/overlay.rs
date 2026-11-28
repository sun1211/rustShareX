//! The crop overlay on screen: the core's crop region mapped through the viewport. Original: the crop rectangle of
//! `ImageEditorForm` with its eight handles.

use crate::state::EditorState;
use crate::viewport::{Pt, Rect, image_to_screen};

/// The crop region and its handles in screen coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct CropOverlay {
    /// The region.
    pub rect: Rect,
    /// Corner and edge handle centers: top-left, top, top-right, right, bottom-right, bottom, bottom-left, left.
    pub handles: Vec<Pt>,
}

/// The overlay while a crop region exists; `None` otherwise.
#[must_use]
pub fn crop_overlay_screen(state: &EditorState) -> Option<CropOverlay> {
    // No region, no overlay
    let region = state.core.crop_overlay()?;
    let vp = state.viewport();
    let top_left = image_to_screen(
        vp,
        Pt {
            x: region.x,
            y: region.y,
        },
    );
    let (width, height) = (region.width * vp.zoom, region.height * vp.zoom);
    let (right, bottom) = (top_left.x + width, top_left.y + height);
    let (mid_x, mid_y) = (top_left.x + width / 2.0, top_left.y + height / 2.0);
    Some(CropOverlay {
        rect: Rect {
            x: top_left.x,
            y: top_left.y,
            width,
            height,
        },
        handles: vec![
            top_left,
            Pt {
                x: mid_x,
                y: top_left.y,
            },
            Pt {
                x: right,
                y: top_left.y,
            },
            Pt { x: right, y: mid_y },
            Pt { x: right, y: bottom },
            Pt { x: mid_x, y: bottom },
            Pt {
                x: top_left.x,
                y: bottom,
            },
            Pt {
                x: top_left.x,
                y: mid_y,
            },
        ],
    })
}
