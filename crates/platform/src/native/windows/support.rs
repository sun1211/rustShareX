//! What the Windows backends share: physical coordinates, UTF-16 text, OS errors, COM apartments, the monitor list and a
//! 32-bit memory bitmap.
//!
//! Original: `CaptureHelpers`, `NativeMethods` and `Screen` (`ShareX.HelpersLib`).

use crate::displays::DisplayInfo;
use crate::error::{PlatformError, PlatformResult};
use crate::native::frame;
use std::sync::OnceLock;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Rect};
use windows::Win32::Foundation::{E_ACCESSDENIED, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DISPLAY_DEVICEW, DeleteDC, DeleteObject, EnumDisplayDevicesW, EnumDisplayMonitors, GdiFlush, GetDC,
    GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO, MONITORINFOEXW, ReleaseDC, SelectObject,
};
use windows::Win32::System::Com::{COINIT, CoIncrementMTAUsage, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::{BOOL, PCWSTR};

/// The DPI of a display at 100 %.
pub(super) const BASE_DPI: f64 = 96.0;

/// While it lives, the calling thread sees physical pixels on every monitor.
///
/// The window toolkit makes the app per-monitor aware, but the CLI and the tests have no window toolkit: Windows would hand
/// them scaled coordinates. The awareness is set for the thread and put back, so the process-wide setting stays the toolkit's.
pub(super) struct PhysicalCoords(DPI_AWARENESS_CONTEXT);

impl PhysicalCoords {
    /// Switches the calling thread to physical pixels.
    pub(super) fn enter() -> Self {
        // SAFETY: the call takes a documented constant and only changes state of the calling thread
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for PhysicalCoords {
    fn drop(&mut self) {
        // A null context means the switch was refused, so there is nothing to put back
        if !self.0.0.is_null() {
            // SAFETY: the context is the one this thread had before `enter`
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

/// `text` as UTF-16 with the closing NUL Windows expects.
pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The text of a fixed buffer, up to its first NUL.
pub(super) fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(buffer.get(..end).unwrap_or_default())
}

/// An OS error as the platform error: a refusal is `Permission`, everything else `Io` with the OS message.
pub(super) fn os_error(what: &str, error: &windows::core::Error) -> PlatformError {
    // Windows refuses access to windows of an elevated program this way
    if error.code() == E_ACCESSDENIED {
        return PlatformError::Permission(what.to_owned());
    }
    PlatformError::Io(format!("{what}: {error}"))
}

/// The error of the last failed Win32 call of this thread.
pub(super) fn last_error(what: &str) -> PlatformError {
    os_error(what, &windows::core::Error::from_thread())
}

/// A COM apartment of the calling thread, left again on drop.
pub(super) struct Apartment;

impl Apartment {
    /// Joins an apartment of `kind`.
    pub(super) fn enter(kind: COINIT) -> PlatformResult<Self> {
        // SAFETY: the reserved pointer is null; each success is paired with one `CoUninitialize` in `drop`
        let joined = unsafe { CoInitializeEx(None, kind) };
        joined.ok().map_err(|e| os_error("COM", &e))?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: pairs with the successful `CoInitializeEx` of `enter` on this thread
        unsafe { CoUninitialize() };
    }
}

/// Keeps COM loaded until the process ends.
///
/// The `windows` crate stores the factories of the Windows Runtime classes for the whole process. Without this, COM would unload
/// their libraries when the last worker leaves, and the next call would use freed memory.
fn keep_com_loaded() -> PlatformResult<()> {
    static KEPT: OnceLock<windows::core::Result<()>> = OnceLock::new();
    KEPT.get_or_init(|| {
        // SAFETY: the call has no arguments; its cookie is only for giving the usage back, which never happens
        unsafe { CoIncrementMTAUsage() }.map(|_| ())
    })
    .as_ref()
    .map_err(|e| os_error("COM", e))
    .copied()
}

/// Runs `work` on a thread of its own inside a COM apartment of `kind` and waits for it. The caller's thread may already be in
/// the other kind of apartment (the UI thread is single-threaded), which cannot be changed.
pub(super) fn in_apartment<T: Send>(
    kind: COINIT,
    work: impl FnOnce() -> PlatformResult<T> + Send,
) -> PlatformResult<T> {
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            keep_com_loaded()?;
            let _apartment = Apartment::enter(kind)?;
            work()
        });
        // A panic in the worker is reported, not passed on
        worker
            .join()
            .unwrap_or_else(|_| Err(PlatformError::Io("a COM worker ended unexpectedly".into())))
    })
}

/// A Win32 rectangle as a rectangle of the virtual screen.
pub(super) fn physical(rect: &RECT) -> Rect<Physical> {
    Rect::new(
        f64::from(rect.left),
        f64::from(rect.top),
        f64::from(rect.right) - f64::from(rect.left),
        f64::from(rect.bottom) - f64::from(rect.top),
    )
}

/// The part two rectangles share, `None` when they do not overlap.
pub(super) fn overlap(a: &RECT, b: &RECT) -> Option<RECT> {
    let shared = RECT {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    };
    (shared.right > shared.left && shared.bottom > shared.top).then_some(shared)
}

/// One monitor: what the app sees and the rectangle the grab needs.
#[derive(Clone, Debug)]
pub(super) struct Screen {
    /// The monitor's handle, valid while the layout does not change.
    pub(super) handle: HMONITOR,
    /// Its place in the virtual screen.
    pub(super) rect: RECT,
    /// What the app sees.
    pub(super) info: DisplayInfo,
}

/// Collects monitor handles into the `Vec` behind `list`.
///
/// # Safety
/// Only passed to `EnumDisplayMonitors` together with a pointer to a live `Vec<HMONITOR>`.
unsafe extern "system" fn collect_monitor(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the pointer `screens` passed, and nothing else uses the vector during the enumeration
    let list = unsafe { &mut *(list.0 as *mut Vec<HMONITOR>) };
    list.push(monitor);
    // Go on with the next monitor
    BOOL(1)
}

/// The monitor behind `handle`; `None` when it was unplugged since it was listed.
fn screen(handle: HMONITOR) -> Option<Screen> {
    let mut data = MONITORINFOEXW::default();
    data.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `cbSize` says the buffer is the extended structure, which starts with a `MONITORINFO`
    let known = unsafe { GetMonitorInfoW(handle, (&raw mut data).cast::<MONITORINFO>()) };
    // Gone in between
    if !known.as_bool() {
        return None;
    }
    let (mut dpi_x, mut dpi_y) = (0_u32, 0_u32);
    // SAFETY: both pointers are valid for the call
    let read = unsafe { GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y) };
    // An unknown DPI is 100 %
    let dpi = if read.is_ok() { f64::from(dpi_x) } else { BASE_DPI };
    let id = text(&data.szDevice);
    let bounds = physical(&data.monitorInfo.rcMonitor);
    Some(Screen {
        handle,
        rect: data.monitorInfo.rcMonitor,
        info: DisplayInfo {
            name: monitor_name(&data.szDevice).unwrap_or_else(|| id.clone()),
            id,
            bounds,
            // The taskbar is never outside the monitor, but a stale value must not be either
            work_area: physical(&data.monitorInfo.rcWork).intersect(&bounds),
            scale_factor: (dpi / BASE_DPI).max(1.0),
            is_primary: data.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        },
    })
}

/// The name of the monitor on the adapter output `device` (`Generic PnP Monitor`), `None` when Windows has none.
fn monitor_name(device: &[u16]) -> Option<String> {
    let mut found = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..DISPLAY_DEVICEW::default()
    };
    // SAFETY: `device` is the NUL-terminated name Windows returned, and `cb` gives the size of the output
    let known = unsafe { EnumDisplayDevicesW(PCWSTR(device.as_ptr()), 0, &raw mut found, 0) };
    let name = text(&found.DeviceString);
    // An output without a named monitor falls back to its id
    (known.as_bool() && !name.trim().is_empty()).then_some(name)
}

/// The monitors now, in the OS's order. The caller holds a [`PhysicalCoords`].
pub(super) fn screens() -> PlatformResult<Vec<Screen>> {
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: the callback gets a pointer to `handles`, which outlives the synchronous enumeration
    let listed = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&raw mut handles as isize),
        )
    };
    // No desktop to list (a service session)
    if !listed.as_bool() {
        return Err(last_error("EnumDisplayMonitors"));
    }
    Ok(handles.into_iter().filter_map(screen).collect())
}

/// The description of a 32-bit picture with its first row on top.
pub(super) fn bitmap_info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // A negative height puts the first row on top
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    }
}

/// The device context of the whole virtual screen, released on drop.
pub(super) struct ScreenDc(pub(super) HDC);

impl ScreenDc {
    /// Opens the screen.
    pub(super) fn open() -> PlatformResult<Self> {
        // SAFETY: no window means the whole screen; the handle is released in `drop`
        let dc = unsafe { GetDC(None) };
        // No desktop to read
        if dc.is_invalid() {
            return Err(last_error("GetDC"));
        }
        Ok(Self(dc))
    }
}

impl Drop for ScreenDc {
    fn drop(&mut self) {
        // SAFETY: the handle came from `GetDC(None)` and is released once
        unsafe { ReleaseDC(None, self.0) };
    }
}

/// A 32-bit picture GDI can draw into and this process can read.
pub(super) struct MemoryBitmap {
    dc: HDC,
    bitmap: HBITMAP,
    /// What the context held before; it must be back before the bitmap is deleted.
    previous: HGDIOBJ,
    bits: *mut u8,
    len: usize,
    width: u32,
    height: u32,
}

impl MemoryBitmap {
    /// An all-zero picture.
    pub(super) fn new(width: i32, height: i32) -> PlatformResult<Self> {
        let size = || PlatformError::Invalid(format!("picture size {width}x{height}"));
        // Negative and empty sizes have no pixels
        let (w, h) = (
            u32::try_from(width).map_err(|_| size())?,
            u32::try_from(height).map_err(|_| size())?,
        );
        let len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .filter(|len| *len > 0)
            .ok_or_else(size)?;
        // SAFETY: a memory context for the screen; deleted in `drop`
        let dc = unsafe { CreateCompatibleDC(None) };
        // Out of GDI handles
        if dc.is_invalid() {
            return Err(last_error("CreateCompatibleDC"));
        }
        let info = bitmap_info(width, height);
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` describes the picture and `bits` receives the address of its pixels, owned by the bitmap
        let created =
            unsafe { CreateDIBSection(Some(dc), &raw const info, DIB_RGB_COLORS, &raw mut bits, None, 0) };
        // The context must not leak when there is no memory for the picture
        let bitmap = match created {
            Ok(bitmap) => bitmap,
            Err(error) => {
                // SAFETY: the context was created above and is not used again
                let _ = unsafe { DeleteDC(dc) };
                // The caller reports why
                return Err(os_error("CreateDIBSection", &error));
            }
        };
        // SAFETY: both handles are live; the previous object is kept for `drop`
        let previous = unsafe { SelectObject(dc, bitmap.into()) };
        Ok(Self {
            dc,
            bitmap,
            previous,
            bits: bits.cast(),
            len,
            width: w,
            height: h,
        })
    }

    /// The context to draw into.
    pub(super) fn dc(&self) -> HDC {
        self.dc
    }

    /// Sets every byte of the picture.
    pub(super) fn fill(&mut self, value: u8) {
        // SAFETY: the flush ends pending drawing; the pointer covers `len` bytes owned by the live bitmap, borrowed mutably
        unsafe {
            let _ = GdiFlush();
            std::ptr::write_bytes(self.bits, value, self.len);
        }
    }

    /// The pixels in blue, green, red, unused order, rows from the top without padding.
    pub(super) fn bytes(&self) -> &[u8] {
        // SAFETY: the flush ends pending drawing; the pointer covers `len` initialised bytes owned by the live bitmap
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.bits, self.len)
        }
    }

    /// The picture as opaque RGBA (GDI leaves the fourth byte undefined).
    pub(super) fn opaque(&self) -> PlatformResult<RgbaImage> {
        let row = self.width as usize * 4;
        frame::rgba_image_from_rows(
            self.bytes(),
            self.width,
            self.height,
            row,
            [2, 1, 0, 3],
            true,
            false,
        )
        .ok_or_else(|| PlatformError::Io("the picture could not be read".into()))
    }
}

impl Drop for MemoryBitmap {
    fn drop(&mut self) {
        // SAFETY: the handles belong to this value; the bitmap is taken out of the context before both are deleted
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-CAP-06] a Win32 rectangle left of the primary monitor keeps its negative origin and its size
    #[test]
    fn a_win32_rectangle_becomes_origin_and_size() {
        let rect = RECT {
            left: -1920,
            top: 10,
            right: 0,
            bottom: 1090,
        };
        assert_eq!(physical(&rect), Rect::new(-1920.0, 10.0, 1920.0, 1080.0));
    }

    /// Covers: [F-CAP-06] the shared part of two rectangles; touching ones share nothing
    #[test]
    fn overlap_is_the_shared_part() {
        let make = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let screen = make(0, 0, 100, 100);
        assert_eq!(
            overlap(&make(-10, 20, 50, 200), &screen),
            Some(make(0, 20, 50, 100))
        );
        assert_eq!(overlap(&make(100, 0, 200, 100), &screen), None);
    }

    /// Covers: [F-CAP-19] UTF-16 text ends at its first NUL and survives the way there and back
    #[test]
    fn utf16_text_round_trips_and_stops_at_nul() {
        assert_eq!(wide("aé"), [0x61, 0xE9, 0]);
        assert_eq!(text(&[0x61, 0xE9, 0, 0x62]), "aé");
        assert_eq!(text(&wide("😀 日本")), "😀 日本");
        assert_eq!(text(&[]), "");
    }

    /// Covers: [F-CAP-06] a memory picture is zeroed, filled, read as opaque RGBA, and refuses empty and negative sizes
    #[test]
    #[allow(clippy::unwrap_used)]
    fn a_memory_picture_is_read_as_opaque_rgba() {
        let mut picture = MemoryBitmap::new(3, 2).unwrap();
        assert_eq!(picture.bytes(), [0; 24]);
        picture.fill(7);
        let image = picture.opaque().unwrap();
        assert_eq!((image.width, image.height), (3, 2));
        assert_eq!(&image.data[..8], [7, 7, 7, 255, 7, 7, 7, 255]);
        // No pixels, no picture
        for (w, h) in [(0, 5), (5, 0), (-1, 5)] {
            assert!(matches!(MemoryBitmap::new(w, h), Err(PlatformError::Invalid(_))));
        }
    }
}
