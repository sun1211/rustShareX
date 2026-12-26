//! `CursorSource` on Windows (R5-02).
//!
//! Original: `CursorData` (`GetCursorInfo` + `DrawIconEx`). The picture is drawn over black and over white: the difference
//! is its transparency, whatever kind of cursor it is (mask, colour or alpha).

use super::WindowsPlatform;
use super::support::{MemoryBitmap, PhysicalCoords, os_error, physical, screens};
use crate::capture::{CursorSnapshot, CursorSource};
use crate::cursor_shape::from_windows_id;
use crate::error::{PlatformError, PlatformResult};
use crate::native::frame;
use sx_contracts::cursor::CursorShape;
use sx_contracts::image::RgbaImage;
use sx_geometry::Point;
use windows::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW, HBITMAP};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo, HCURSOR, HICON, ICONINFO,
    LoadCursorW,
};
use windows::core::PCWSTR;

/// The first and the last number of the system cursors (`IDC_ARROW`, `IDC_HAND`).
const SYSTEM_CURSORS: std::ops::RangeInclusive<u16> = 32_512..=32_649;

/// The cursor shown now, `None` when it is hidden or suppressed (touch input, no mouse).
fn shown() -> PlatformResult<Option<CURSORINFO>> {
    let mut info = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..CURSORINFO::default()
    };
    // SAFETY: `cbSize` gives the size of the output
    unsafe { GetCursorInfo(&raw mut info) }.map_err(|e| os_error("GetCursorInfo", &e))?;
    Ok((info.flags == CURSOR_SHOWING && !info.hCursor.is_invalid()).then_some(info))
}

/// The two bitmaps `GetIconInfo` hands out, deleted on drop.
struct IconBitmaps(ICONINFO);

impl Drop for IconBitmaps {
    fn drop(&mut self) {
        // Both are copies that belong to this process; a mask cursor has no colour bitmap
        for bitmap in [self.0.hbmMask, self.0.hbmColor] {
            // SAFETY: the handle is one of the copies (or null, which is refused) and is deleted once
            let _ = unsafe { DeleteObject(bitmap.into()) };
        }
    }
}

/// Width and height of a bitmap.
fn size_of_bitmap(bitmap: HBITMAP) -> Option<(i32, i32)> {
    let mut data = BITMAP::default();
    // SAFETY: the size of the output is passed with it
    let read = unsafe {
        GetObjectW(
            bitmap.into(),
            size_of::<BITMAP>() as i32,
            Some((&raw mut data).cast()),
        )
    };
    (read != 0).then_some((data.bmWidth, data.bmHeight))
}

/// One pixel from the same drawing over black and over white, as straight RGBA.
fn recover_pixel(black: [u8; 3], white: [u8; 3]) -> [u8; 4] {
    // Over black a pixel is `c * a`; over white it is `c * a + 255 * (1 - a)`
    let gap = |c: usize| i32::from(white[c]) - i32::from(black[c]);
    // An inverting pixel (the text cursor) is dark over white and light over black: it is drawn black, which is what it
    // shows over a light page
    if (0..3).any(|c| gap(c) < 0) {
        return [0, 0, 0, 255];
    }
    let alpha = 255 - gap(0).max(gap(1)).max(gap(2));
    // Nothing was drawn here
    if alpha <= 0 {
        return [0; 4];
    }
    let straight = |c: usize| ((i32::from(black[c]) * 255 + alpha / 2) / alpha).min(255) as u8;
    [straight(0), straight(1), straight(2), alpha as u8]
}

/// The cursor's picture and its hotspot, both in pixels.
fn picture(cursor: HCURSOR) -> PlatformResult<(RgbaImage, (f64, f64))> {
    let icon = HICON(cursor.0);
    let mut info = ICONINFO::default();
    // SAFETY: the cursor handle is the one shown now; a program that destroyed it meanwhile gives an error
    unsafe { GetIconInfo(icon, &raw mut info) }.map_err(|e| os_error("GetIconInfo", &e))?;
    let bitmaps = IconBitmaps(info);
    let unreadable = || PlatformError::Io("the cursor has no picture".into());
    // A mask cursor keeps two pictures on top of each other in its one bitmap
    let (width, height) = if bitmaps.0.hbmColor.is_invalid() {
        let (w, h) = size_of_bitmap(bitmaps.0.hbmMask).ok_or_else(unreadable)?;
        (w, h / 2)
    } else {
        size_of_bitmap(bitmaps.0.hbmColor).ok_or_else(unreadable)?
    };
    let over = |shade: u8| -> PlatformResult<MemoryBitmap> {
        let mut target = MemoryBitmap::new(width, height)?;
        target.fill(shade);
        // SAFETY: the context is live and as large as the drawing
        unsafe { DrawIconEx(target.dc(), 0, 0, icon, width, height, 0, None, DI_NORMAL) }
            .map_err(|e| os_error("DrawIconEx", &e))?;
        Ok(target)
    };
    let (black, white) = (over(0)?, over(255)?);
    // GDI pixels are blue, green, red
    let pixels: Vec<u8> = black
        .bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(white.bytes().as_chunks::<4>().0)
        .flat_map(|(b, w)| recover_pixel([b[2], b[1], b[0]], [w[2], w[1], w[0]]))
        .collect();
    let image = frame::rgba_image(width as u32, height as u32, pixels).ok_or_else(unreadable)?;
    Ok((image, (f64::from(info.xHotspot), f64::from(info.yHotspot))))
}

impl CursorSource for WindowsPlatform {
    fn snapshot(&self) -> PlatformResult<Option<CursorSnapshot>> {
        let _coords = PhysicalCoords::enter();
        // Hidden: nothing to draw
        let Some(info) = shown()? else {
            return Ok(None);
        };
        let position = Point::new(f64::from(info.ptScreenPos.x), f64::from(info.ptScreenPos.y));
        // The display under the pointer fixes the scale
        let Some(screen) = screens()?
            .into_iter()
            .find(|s| physical(&s.rect).contains(position))
        else {
            // Between two displays
            return Ok(None);
        };
        let scale_factor = screen.info.scale_factor;
        let (image, hotspot) = picture(info.hCursor)?;
        Ok(Some(CursorSnapshot {
            image,
            // The contract counts the hotspot in points
            hotspot: Point::new(hotspot.0 / scale_factor, hotspot.1 / scale_factor),
            position,
            scale_factor,
        }))
    }

    fn shape(&self) -> Option<CursorShape> {
        let current = shown().ok()??.hCursor;
        // The system cursors are shared: the same number always gives the same handle
        SYSTEM_CURSORS
            .filter_map(|id| Some((id, from_windows_id(u32::from(id))?)))
            .find(|(id, _)| {
                // SAFETY: a number in place of a name asks for a system cursor, which is shared and never released
                unsafe { LoadCursorW(None, PCWSTR(usize::from(*id) as *const u16)) }
                    .is_ok_and(|system| system == current)
            })
            .map(|(_, shape)| shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-CAP-14] a cursor pixel is recovered from its drawing over black and over white
    #[test]
    fn a_pixel_is_recovered_from_two_drawings() {
        // Untouched: the backgrounds show through
        assert_eq!(recover_pixel([0; 3], [255; 3]), [0; 4]);
        // Opaque: the same over both
        assert_eq!(recover_pixel([10, 20, 30], [10, 20, 30]), [10, 20, 30, 255]);
        // Half-transparent red: 100 over black, 127 more over white: 100 * 255 / 128 = 199.2
        assert_eq!(recover_pixel([100, 0, 0], [227, 127, 127]), [199, 0, 0, 128]);
        // Inverted: white over black and black over white
        assert_eq!(recover_pixel([255; 3], [0; 3]), [0, 0, 0, 255]);
    }
}
