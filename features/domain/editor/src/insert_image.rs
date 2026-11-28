//! Insert image (S-ED-05): where an incoming picture goes on a canvas that already has one. Ported from
//! `$TS packages/ui-dom/src/editor/pickers/insert-image.tsx`.

use sx_annotations::pt;
use sx_editor_core::EditorCore;
use sx_raster::RgbaImage;

/// Where the incoming picture goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertPlacement {
    /// In the middle; the canvas keeps its size.
    Center,
    /// Below; the canvas grows downward.
    Below,
    /// On the right; the canvas grows to the right.
    Right,
}

impl InsertPlacement {
    /// All placements in display order.
    pub const ALL: [Self; 3] = [Self::Center, Self::Below, Self::Right];

    /// The id suffix of the choice button (`insert-<id>`).
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Below => "below",
            Self::Right => "right",
        }
    }
}

/// The line that names the incoming size.
#[must_use]
pub fn incoming_size_text(width: u32, height: u32) -> String {
    format!("Incoming image: {width} x {height}px")
}

/// Puts the picture on the canvas: `Center` keeps the canvas, `Below` and `Right` first grow it by the picture's size
/// (transparent), then the picture sits in the new area. False when the canvas could not grow.
pub fn place_incoming_image(
    core: &mut EditorCore,
    image: RgbaImage,
    placement: InsertPlacement,
    image_path: &str,
) -> bool {
    let (cw, ch) = core.canvas_size();
    let (cw, ch) = (f64::from(cw), f64::from(ch));
    let (iw, ih) = (f64::from(image.width()), f64::from(image.height()));
    // No canvas yet: the picture becomes the canvas
    if cw == 0.0 || ch == 0.0 {
        core.load_image(image);
        return true;
    }
    let clear = [0, 0, 0, 0];
    // Each placement picks where the new image's centre lands
    let center = match placement {
        InsertPlacement::Below => {
            // Growing can fail; nothing is inserted then
            if !core.resize_canvas(0, 0, i32::try_from(image.height()).unwrap_or(i32::MAX), 0, clear) {
                return false;
            }
            pt(iw / 2.0, ch + ih / 2.0)
        }
        InsertPlacement::Right => {
            // Same on the right, by the picture width
            if !core.resize_canvas(0, i32::try_from(image.width()).unwrap_or(i32::MAX), 0, 0, clear) {
                return false;
            }
            pt(cw + iw / 2.0, ih / 2.0)
        }
        InsertPlacement::Center => pt(cw / 2.0, ch / 2.0),
    };
    core.insert_image(image, center, image_path);
    true
}
