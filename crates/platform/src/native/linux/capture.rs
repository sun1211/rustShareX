//! `ScreenCapturer` on X11: the pixels of the root window (R5-02, ADR 0008).
//!
//! Original: `Screenshot.CaptureRectangle` (`BitBlt` of the desktop). As there, a window is the part of the screen inside its
//! rectangle, so what lies in front of it shows.

use super::LinuxPlatform;
use super::displays::monitors;
use super::wayland;
use super::windows::{client_rect, find};
use super::x11::{X11, lost, refused};
use crate::capture::{
    CaptureSupport, CapturedFrame, CursorSource, DisplayCaptureRequest, ScreenCapturer, WindowCaptureRequest,
};
use crate::displays::DisplayInfo;
use crate::error::{PlatformError, PlatformResult};
use crate::native::frame::rgba_image_from_rows;
use crate::with_cursor::draw_cursor;
use sx_contracts::cancel::Cancel;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Point, Rect};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, ImageFormat, ImageOrder};

/// The pixels of the screen inside `area`, which must lie on the screen.
fn grab(x: &X11, area: Rect<Physical>) -> PlatformResult<RgbaImage> {
    let reply = x
        .conn
        .get_image(
            ImageFormat::Z_PIXMAP,
            x.root,
            area.x as i16,
            area.y as i16,
            area.width as u16,
            area.height as u16,
            u32::MAX,
        )
        .map_err(lost)?
        .reply()
        .map_err(refused)?;
    // Every desktop of today has 4 bytes per pixel; a 16-bit screen is told, not guessed
    if !matches!(reply.depth, 24 | 32) {
        return Err(PlatformError::Io(format!(
            "a screen of depth {} is not supported",
            reply.depth
        )));
    }
    // Where red, green, blue and the unused byte sit inside a pixel
    let order = if x.conn.setup().image_byte_order == ImageOrder::LSB_FIRST {
        [2, 1, 0, 3]
    } else {
        [1, 2, 3, 0]
    };
    let (width, height) = (area.width as u32, area.height as u32);
    // The screen has no transparency: the unused byte becomes 255
    rgba_image_from_rows(&reply.data, width, height, width as usize * 4, order, true, false)
        .ok_or_else(|| PlatformError::Io("the screen picture is too short".into()))
}

/// `image` (the screen at `bounds`) with the cursor drawn in; a cursor that cannot be read never fails the capture.
fn with_cursor(bounds: Rect<Physical>, image: RgbaImage) -> RgbaImage {
    match LinuxPlatform.snapshot() {
        Ok(Some(cursor)) => draw_cursor(&image, (bounds.x as i64, bounds.y as i64), &cursor),
        Ok(None) | Err(_) => image,
    }
}

/// The displays of `ids` in their order (all of them for `None`); an unknown id is `NotFound`.
pub(super) fn pick(all: Vec<DisplayInfo>, ids: Option<&[String]>) -> PlatformResult<Vec<DisplayInfo>> {
    // No list means every display
    let Some(ids) = ids else { return Ok(all) };
    ids.iter()
        .map(|id| {
            all.iter()
                .find(|d| &d.id == id)
                .cloned()
                .ok_or_else(|| PlatformError::NotFound(format!("display {id}")))
        })
        .collect()
}

/// Refuses a cancelled request and one for no pixels, before any work.
pub(super) fn check_request(request: &DisplayCaptureRequest, cancel: &dyn Cancel) -> PlatformResult<()> {
    // Cancelled before it began
    if cancel.is_cancelled() {
        return Err(PlatformError::Cancelled);
    }
    // No pixels at all is a bad request
    if request.max_pixels == Some(0) {
        return Err(PlatformError::Invalid("max_pixels must be positive".into()));
    }
    Ok(())
}

impl ScreenCapturer for LinuxPlatform {
    fn supports(&self) -> Vec<CaptureSupport> {
        // The portal shows neither single windows nor the pointer
        if wayland::is_session() {
            return vec![CaptureSupport::Displays];
        }
        vec![
            CaptureSupport::Displays,
            CaptureSupport::Window,
            CaptureSupport::Cursor,
        ]
    }

    fn capture_displays(
        &self,
        request: &DisplayCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>> {
        // The desktop portal takes the picture
        if wayland::is_session() {
            return wayland::capture_displays(request, cancel);
        }
        check_request(request, cancel)?;
        let x = X11::shared()?;
        let mut frames = Vec::new();
        // One frame per display
        for display in pick(monitors(&x)?, request.display_ids.as_deref())? {
            // Cancelling between displays stops the remaining grabs
            if cancel.is_cancelled() {
                return Err(PlatformError::Cancelled);
            }
            let bounds = display.bounds;
            let limit = request.max_pixels.map_or(f64::INFINITY, f64::from);
            // A limited request reads the top-left corner only
            let part = Rect::new(
                bounds.x,
                bounds.y,
                bounds.width.min(limit),
                bounds.height.min(limit),
            );
            let mut image = grab(&x, part)?;
            // The pointer is not part of the root window's pixels (and is not drawn into a cut corner)
            if request.include_cursor && request.max_pixels.is_none() {
                image = with_cursor(bounds, image);
            }
            frames.push(CapturedFrame {
                image,
                bounds,
                scale_factor: display.scale_factor,
            });
        }
        Ok(frames)
    }

    fn capture_window(
        &self,
        request: &WindowCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        // A cancelled request does no work at all
        if cancel.is_cancelled() {
            return Err(PlatformError::Cancelled);
        }
        // Wayland shows no program the windows of others
        if wayland::is_session() {
            return Err(PlatformError::Unsupported("capture.window"));
        }
        let x = X11::shared()?;
        let window = find(&x, &request.window_id)?;
        // The screen has no window backgrounds to take away
        if request.transparent {
            return Err(PlatformError::Unsupported("capture.window.transparent"));
        }
        // Without its frame, or with the title bar and borders
        let wanted = if request.client_area_only {
            client_rect(&x, window.xid)?
        } else {
            window.info.bounds
        };
        let all = monitors(&x)?;
        let screen = all.iter().fold(Rect::new(0.0, 0.0, 0.0, 0.0), |sum, d| {
            // The empty start value must not add the origin to the area
            if sum.width == 0.0 {
                d.bounds
            } else {
                sum.union(&d.bounds)
            }
        });
        let visible = wanted.intersect(&screen);
        // A window that lies outside every display has no pixels
        if visible.width < 1.0 || visible.height < 1.0 {
            return Err(PlatformError::NotFound("the window is not on a display".into()));
        }
        let mut image = grab(&x, visible)?;
        // Drawn on top when asked for
        if request.include_cursor {
            image = with_cursor(visible, image);
        }
        let centre = Point::new(visible.x + visible.width / 2.0, visible.y + visible.height / 2.0);
        // The display that holds the centre gives the scale
        let scale_factor = all
            .iter()
            .find(|d| d.bounds.contains(centre))
            .or_else(|| all.iter().find(|d| d.is_primary))
            .map_or(1.0, |d| d.scale_factor);
        Ok(CapturedFrame {
            image,
            bounds: visible,
            scale_factor,
        })
    }
}
