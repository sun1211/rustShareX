//! `CursorSource` and the cursor part of `WindowController` on macOS (R5-02).
//!
//! Original: `CursorData` (`GetCursorInfo` + `DrawIconEx`) and `Cursor.Position`. Ported from `$TS adapters/cursor.ts`.

use super::MacPlatform;
use super::support::{cg_image_to_rgba, pointer_points, screen_at_physical, screen_at_point, screens};
use crate::capture::{CursorSnapshot, CursorSource};
use crate::error::{PlatformError, PlatformResult};
use crate::windows::WindowController;
use objc2_app_kit::NSCursor;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGError, CGWarpMouseCursorPosition};
use sx_geometry::{Physical, Point};

impl CursorSource for MacPlatform {
    fn snapshot(&self) -> PlatformResult<Option<CursorSnapshot>> {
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
