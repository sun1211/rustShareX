//! `CursorSource` on X11: the picture, hotspot and name the server draws now (XFixes) (R5-02).
//!
//! Original: `CursorData` (`GetCursorInfo` + `DrawIconEx`).

use super::LinuxPlatform;
use super::displays::monitors;
use super::x11::{X11, lost, refused};
use crate::capture::{CursorSnapshot, CursorSource};
use crate::error::{PlatformError, PlatformResult};
use crate::native::frame::{rgba_image, unpremultiply};
use sx_contracts::cursor::CursorShape;
use sx_geometry::Point;
use x11rb::protocol::xfixes::{ConnectionExt, GetCursorImageAndNameReply};

/// What the server draws now.
fn current(x: &X11) -> PlatformResult<GetCursorImageAndNameReply> {
    // The server refuses XFixes requests of a client that did not say its version (4 has cursor names)
    x.conn
        .xfixes_query_version(4, 0)
        .map_err(lost)?
        .reply()
        .map_err(refused)?;
    x.conn
        .xfixes_get_cursor_image_and_name()
        .map_err(lost)?
        .reply()
        .map_err(refused)
}

/// The shape behind a cursor name: the CSS names of today's themes and the old X11 font names.
fn shape_of(name: &str) -> Option<CursorShape> {
    let shape = match name {
        "default" | "left_ptr" | "arrow" | "top_left_arrow" => CursorShape::Arrow,
        "text" | "xterm" | "ibeam" => CursorShape::Text,
        "pointer" | "hand" | "hand1" | "hand2" | "pointing_hand" => CursorShape::Pointer,
        "crosshair" | "cross" | "tcross" => CursorShape::Crosshair,
        "grab" | "openhand" => CursorShape::OpenHand,
        "grabbing" | "closedhand" => CursorShape::ClosedHand,
        "ew-resize" | "col-resize" | "sb_h_double_arrow" | "size_hor" => CursorShape::ResizeEw,
        "ns-resize" | "row-resize" | "sb_v_double_arrow" | "size_ver" => CursorShape::ResizeNs,
        "not-allowed" | "no-drop" | "crossed_circle" | "forbidden" => CursorShape::NotAllowed,
        "move" | "all-scroll" | "fleur" | "size_all" => CursorShape::Move,
        "nwse-resize" | "size_fdiag" => CursorShape::ResizeNwse,
        "nesw-resize" | "size_bdiag" => CursorShape::ResizeNesw,
        // A program's own cursor
        _ => return None,
    };
    Some(shape)
}

impl CursorSource for LinuxPlatform {
    fn snapshot(&self) -> PlatformResult<Option<CursorSnapshot>> {
        let x = X11::shared()?;
        let cursor = current(&x)?;
        // Each pixel is one number 0xAARRGGBB with the colours multiplied by the alpha
        let mut rgba: Vec<u8> = cursor
            .cursor_image
            .iter()
            .flat_map(|p| {
                let [a, r, g, b] = p.to_be_bytes();
                [r, g, b, a]
            })
            .collect();
        // Programs hide the cursor by setting an empty or fully transparent one
        if rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
            return Ok(None);
        }
        unpremultiply(&mut rgba);
        let image = rgba_image(u32::from(cursor.width), u32::from(cursor.height), rgba)
            .ok_or_else(|| PlatformError::Io("the cursor picture is incomplete".into()))?;
        let position = Point::new(f64::from(cursor.x), f64::from(cursor.y));
        let all = monitors(&x)?;
        // The display under the pointer fixes the scale
        let Some(display) = all.iter().find(|d| d.bounds.contains(position)) else {
            return Ok(None);
        };
        let scale = display.scale_factor;
        Ok(Some(CursorSnapshot {
            image,
            // The server counts the hotspot in pixels, the trait in points
            hotspot: Point::new(f64::from(cursor.xhot) / scale, f64::from(cursor.yhot) / scale),
            position,
            scale_factor: scale,
        }))
    }

    fn shape(&self) -> Option<CursorShape> {
        let cursor = current(&*X11::shared().ok()?).ok()?;
        shape_of(&String::from_utf8_lossy(&cursor.name))
    }
}

#[cfg(test)]
mod tests {
    use super::shape_of;
    use sx_contracts::cursor::CursorShape;

    /// Covers: [F-RL-REC-03] every shape has at least one name, both naming schemes work, and an own cursor has no shape.
    #[test]
    fn cursor_names_become_shapes() {
        // The names of the CSS cursors and of the old X cursor font
        let css = [
            "default",
            "text",
            "pointer",
            "crosshair",
            "grab",
            "grabbing",
            "ew-resize",
            "ns-resize",
            "not-allowed",
            "move",
            "nwse-resize",
            "nesw-resize",
        ];
        assert_eq!(css.map(shape_of), CursorShape::ALL.map(Some));
        assert_eq!(shape_of("left_ptr"), Some(CursorShape::Arrow));
        assert_eq!(shape_of("xterm"), Some(CursorShape::Text));
        assert_eq!(shape_of("my-game-sword"), None);
        assert_eq!(shape_of(""), None);
    }
}
