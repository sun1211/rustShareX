//! `CursorSource` and the cursor part of `WindowController` on macOS (R5-02).
//!
//! Original: `CursorData` (`GetCursorInfo` + `DrawIconEx`) and `Cursor.Position`. Ported from `$TS adapters/cursor.ts`.

use super::MacPlatform;
use super::support::{cg_image_to_rgba, pointer_points, screen_at_physical, screen_at_point, screens};
use crate::capture::{CursorSnapshot, CursorSource};
use crate::error::{PlatformError, PlatformResult};
use crate::windows::WindowController;
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSCursor;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGError, CGWarpMouseCursorPosition};
use std::sync::OnceLock;
use sx_contracts::cursor::CursorShape;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Point};

impl CursorSource for MacPlatform {
    // Both calls run on worker threads. Cocoa frees the pictures it hands out (over 1 MB for one cursor) when the autorelease pool
    // around the call ends, and such a thread has none: without a pool here they stay until the thread ends
    fn snapshot(&self) -> PlatformResult<Option<CursorSnapshot>> {
        autoreleasepool(|_| system_cursor())
    }

    fn shape(&self) -> Option<CursorShape> {
        autoreleasepool(|_| {
            // The system-wide cursor, as below
            #[allow(deprecated)]
            let cursor = NSCursor::currentSystemCursor()?;
            shape_of(&picture_of(&cursor)?)
        })
    }
}

/// The cursor drawn now, with its picture and place; `None` when it is hidden or on no display.
fn system_cursor() -> PlatformResult<Option<CursorSnapshot>> {
    // Without a pointer event the OS cannot tell where the cursor is
    let Some(at) = pointer_points() else {
        return Ok(None);
    };
    let all = screens()?;
    // The display under the pointer fixes the scale and the physical position
    let Some(screen) = screen_at_point(&all, at.x, at.y) else {
        return Ok(None);
    };
    // The system cursor is the one drawn now (I-beam over text, arrow elsewhere)
    // The system-wide cursor (not only this app's); Apple deprecated it in favour of ScreenCaptureKit (R5-08)
    #[allow(deprecated)]
    let current = NSCursor::currentSystemCursor();
    let cursor = current.unwrap_or_else(NSCursor::arrowCursor);
    let hot = cursor.hotSpot();
    let ns_image = cursor.image();
    // Render the picture to a bitmap; a cursor without a bitmap is reported as hidden
    // SAFETY: all three optional arguments may be nil; the call only reads the image.
    // No bitmap for this cursor
    let Some(cg) =
        (unsafe { ns_image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None) })
    else {
        // Reported as hidden
        return Ok(None);
    };
    // Cursor bitmaps are premultiplied; this converts them to straight alpha
    let image = cg_image_to_rgba(&cg, false)?;
    Ok(Some(CursorSnapshot {
        image,
        hotspot: Point::new(hot.x, hot.y),
        position: screen.to_physical(at.x, at.y),
        scale_factor: screen.info.scale_factor,
    }))
}

/// The picture of a cursor in its own size.
pub(super) fn picture_of(cursor: &NSCursor) -> Option<RgbaImage> {
    let image = cursor.image();
    // SAFETY: all three optional arguments may be nil; the call only reads the image.
    let picture = unsafe { image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None) }?;
    cg_image_to_rgba(&picture, false).ok()
}

/// The known cursor with exactly this picture. The system hands out a new object every time, so only the pictures compare.
pub(super) fn shape_of(picture: &RgbaImage) -> Option<CursorShape> {
    static KNOWN: OnceLock<Vec<(CursorShape, RgbaImage)>> = OnceLock::new();
    // The pictures exist once the application object does, so an early call must not keep an empty list
    let known = match KNOWN.get() {
        Some(known) => known,
        None => {
            let known = known_cursors();
            // Asked again next time
            if known.is_empty() {
                return None;
            }
            KNOWN.get_or_init(|| known)
        }
    };
    known
        .iter()
        .find(|(_, one)| one == picture)
        .map(|(shape, _)| *shape)
}

/// The cursors of `NSCursor` that are a shape of the telemetry, with their pictures.
pub(super) fn known_cursors() -> Vec<(CursorShape, RgbaImage)> {
    // Deprecated in favour of the frame-resize cursors of macOS 15; other programs still show these
    #[allow(deprecated)]
    let cursors = [
        (CursorShape::Arrow, NSCursor::arrowCursor()),
        (CursorShape::Text, NSCursor::IBeamCursor()),
        (CursorShape::Pointer, NSCursor::pointingHandCursor()),
        (CursorShape::Crosshair, NSCursor::crosshairCursor()),
        (CursorShape::OpenHand, NSCursor::openHandCursor()),
        (CursorShape::ClosedHand, NSCursor::closedHandCursor()),
        (CursorShape::ResizeEw, NSCursor::resizeLeftRightCursor()),
        (CursorShape::ResizeNs, NSCursor::resizeUpDownCursor()),
        (CursorShape::NotAllowed, NSCursor::operationNotAllowedCursor()),
    ];
    let pictures: Option<Vec<_>> = cursors
        .iter()
        .map(|(shape, cursor)| Some((*shape, picture_of(cursor)?)))
        .collect();
    pictures.unwrap_or_default()
}

impl WindowController for MacPlatform {
    fn can_set_top_most(&self) -> bool {
        // macOS has no public API to change another application's window level
        false
    }

    fn set_top_most(&self, id: &str, _on: bool) -> PlatformResult<()> {
        // Unknown windows are reported as such before the limitation is
        self.require_window(id)?;
        // macOS has no public API to change another application's window level
        Err(PlatformError::Unsupported("window.topMost"))
    }

    fn set_borderless(&self, id: &str, _on: bool) -> PlatformResult<()> {
        self.require_window(id)?;
        // The title bar belongs to the owning app; there is no public API to remove it from outside
        Err(PlatformError::Unsupported("window.borderless"))
    }

    fn set_opacity(&self, id: &str, percent: u8) -> PlatformResult<()> {
        // The documented range is checked first, like the Windows implementation does
        if !(10..=100).contains(&percent) {
            return Err(PlatformError::Invalid(format!(
                "opacity {percent} is outside 10 to 100"
            )));
        }
        self.require_window(id)?;
        // Another app's window alpha cannot be changed from outside on macOS
        Err(PlatformError::Unsupported("window.opacity"))
    }

    fn set_cursor_position(&self, point: Point<Physical>) -> PlatformResult<()> {
        let all = screens()?;
        // Physical coordinates map to points through the display that holds them (mixed DPI)
        let screen = screen_at_physical(&all, point)
            .ok_or_else(|| PlatformError::NotFound("the position is on no display".into()))?;
        let (x, y) = screen.to_points(point);
        let status = CGWarpMouseCursorPosition(CGPoint::new(x, y));
        // A refused warp (no session, secure input) is an I/O failure
        if status != CGError::Success {
            return Err(PlatformError::Io(format!(
                "CGWarpMouseCursorPosition failed ({})",
                status.0
            )));
        }
        Ok(())
    }
}
