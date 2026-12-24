//! Which of the telemetry's shapes a cursor of the OS is (plan v8 U-02). A cursor that is not in a table has no shape.
//!
//! Original: none (deviation X19).

use sx_contracts::cursor::CursorShape;

/// The shape of a Windows system cursor, by the number of its `IDC_*` constant.
pub fn from_windows_id(id: u32) -> Option<CursorShape> {
    // `IDC_ARROW`, `IDC_IBEAM`, `IDC_CROSS`, `IDC_SIZENWSE`, `IDC_SIZENESW`, `IDC_SIZEWE`, `IDC_SIZENS`, `IDC_SIZEALL`,
    // `IDC_NO`, `IDC_HAND`
    Some(match id {
        32_512 => CursorShape::Arrow,
        32_513 => CursorShape::Text,
        32_515 => CursorShape::Crosshair,
        32_642 => CursorShape::ResizeNwse,
        32_643 => CursorShape::ResizeNesw,
        32_644 => CursorShape::ResizeEw,
        32_645 => CursorShape::ResizeNs,
        32_646 => CursorShape::Move,
        32_648 => CursorShape::NotAllowed,
        32_649 => CursorShape::Pointer,
        // A cursor of a program
        _ => return None,
    })
}

/// The shape of an X11 cursor, by the name XFixes gives: the names of the X cursor font and of the CSS cursors.
pub fn from_x11_name(name: &str) -> Option<CursorShape> {
    // Themes use either set of names
    Some(match name {
        "left_ptr" | "default" => CursorShape::Arrow,
        "xterm" | "text" => CursorShape::Text,
        "hand2" | "pointer" => CursorShape::Pointer,
        "crosshair" | "cross" => CursorShape::Crosshair,
        "grab" => CursorShape::OpenHand,
        "grabbing" => CursorShape::ClosedHand,
        "sb_h_double_arrow" | "ew-resize" | "col-resize" => CursorShape::ResizeEw,
        "sb_v_double_arrow" | "ns-resize" | "row-resize" => CursorShape::ResizeNs,
        "not-allowed" => CursorShape::NotAllowed,
        "fleur" | "move" | "all-scroll" => CursorShape::Move,
        "nwse-resize" => CursorShape::ResizeNwse,
        "nesw-resize" => CursorShape::ResizeNesw,
        // A cursor of a program or a theme
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use CursorShape as S;

    /// U-U02-1. Covers: [F-RL-REC-03]
    #[test]
    fn windows_cursors_have_their_shape() {
        let table = [
            (32_512, S::Arrow),
            (32_513, S::Text),
            (32_515, S::Crosshair),
            (32_642, S::ResizeNwse),
            (32_643, S::ResizeNesw),
            (32_644, S::ResizeEw),
            (32_645, S::ResizeNs),
            (32_646, S::Move),
            (32_648, S::NotAllowed),
            (32_649, S::Pointer),
        ];
        // Every constant of winuser.h that has a shape
        for (id, shape) in table {
            assert_eq!(from_windows_id(id), Some(shape), "{id}");
        }
        // `IDC_WAIT` has none
        assert_eq!(from_windows_id(32_514), None);
    }

    /// U-U02-1. Covers: [F-RL-REC-03]
    #[test]
    fn x11_cursors_have_their_shape() {
        let table = [
            ("left_ptr", S::Arrow),
            ("xterm", S::Text),
            ("hand2", S::Pointer),
            ("crosshair", S::Crosshair),
            ("grab", S::OpenHand),
            ("grabbing", S::ClosedHand),
            ("sb_h_double_arrow", S::ResizeEw),
            ("sb_v_double_arrow", S::ResizeNs),
            ("not-allowed", S::NotAllowed),
            ("fleur", S::Move),
            ("nwse-resize", S::ResizeNwse),
            ("nesw-resize", S::ResizeNesw),
        ];
        // One name of every shape
        for (name, shape) in table {
            assert_eq!(from_x11_name(name), Some(shape), "{name}");
        }
        assert_eq!((from_x11_name("watch"), from_x11_name("")), (None, None));
    }
}
