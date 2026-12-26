//! `WindowController` on Windows: always on top, borderless, opacity and the pointer (R5-03).
//!
//! Original: `NativeMethods.SetWindowPos`, `BorderlessWindow` and `InspectWindowViewModel`. A borderless window covers its
//! whole display; turning it off restores "the original border and window size" (S-TOOL-22), which this process remembers.

use super::WindowsPlatform;
use super::inspector::find_window;
use super::support::{PhysicalCoords, os_error, physical, screens};
use crate::error::{PlatformError, PlatformResult};
use crate::windows::WindowController;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use sx_geometry::{Physical, Point};
use windows::Win32::Foundation::{COLORREF, HWND, RECT, SetLastError, WIN32_ERROR};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, GetWindowPlacement, HWND_NOTOPMOST, HWND_TOPMOST, IsWindow,
    LWA_ALPHA, SET_WINDOW_POS_FLAGS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSIZE, SWP_NOZORDER, SetCursorPos, SetLayeredWindowAttributes, SetWindowLongPtrW,
    SetWindowPlacement, SetWindowPos, WINDOW_LONG_PTR_INDEX, WINDOWPLACEMENT, WS_CAPTION, WS_EX_CLIENTEDGE,
    WS_EX_DLGMODALFRAME, WS_EX_LAYERED, WS_EX_STATICEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
    WS_THICKFRAME,
};

/// The styles that draw a title bar and borders.
const BORDER_STYLES: u32 =
    WS_CAPTION.0 | WS_THICKFRAME.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0 | WS_SYSMENU.0;
/// The extended styles that draw an edge.
const EDGE_STYLES: u32 = WS_EX_DLGMODALFRAME.0 | WS_EX_CLIENTEDGE.0 | WS_EX_STATICEDGE.0;

/// What a window looked like before its border was removed.
#[derive(Clone, Copy)]
struct Bordered {
    style: isize,
    extended: isize,
    placement: WINDOWPLACEMENT,
}

/// The windows made borderless by this process, by handle.
static BORDERED: Mutex<Option<HashMap<usize, Bordered>>> = Mutex::new(None);

/// The remembered windows; a poisoned lock still holds whole entries.
fn remembered() -> MutexGuard<'static, Option<HashMap<usize, Bordered>>> {
    BORDERED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One style value of a window.
fn style(window: HWND, index: WINDOW_LONG_PTR_INDEX) -> isize {
    // SAFETY: the read accepts any window handle
    unsafe { GetWindowLongPtrW(window, index) }
}

/// Changes one style value of a window.
fn set_style(window: HWND, index: WINDOW_LONG_PTR_INDEX, value: isize) -> PlatformResult<()> {
    // SAFETY: a style is a plain number; the last error is cleared first because 0 is also a valid old value
    let old = unsafe {
        SetLastError(WIN32_ERROR(0));
        SetWindowLongPtrW(window, index, value)
    };
    let error = windows::core::Error::from_thread();
    // Zero with an error set is a refusal (the window of an elevated program)
    if old == 0 && error.code().is_err() {
        return Err(os_error("window style", &error));
    }
    Ok(())
}

/// `SetWindowPos` without activating the window.
fn place(window: HWND, after: Option<HWND>, rect: &RECT, flags: SET_WINDOW_POS_FLAGS) -> PlatformResult<()> {
    // SAFETY: the call takes plain values and accepts any window handle
    unsafe {
        SetWindowPos(
            window,
            after,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            flags | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| os_error("SetWindowPos", &e))
}

/// Removes the border and covers the window's display.
fn remove_border(window: HWND) -> PlatformResult<()> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..WINDOWPLACEMENT::default()
    };
    // SAFETY: `length` gives the size of the output
    unsafe { GetWindowPlacement(window, &raw mut placement) }
        .map_err(|e| os_error("GetWindowPlacement", &e))?;
    let before = Bordered {
        style: style(window, GWL_STYLE),
        extended: style(window, GWL_EXSTYLE),
        placement,
    };
    // SAFETY: the call accepts any window handle
    let home = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    let display = screens()?
        .into_iter()
        .find(|s| s.handle == home)
        .ok_or_else(|| PlatformError::NotFound("the window's display".into()))?;
    set_style(window, GWL_STYLE, before.style & !(BORDER_STYLES as isize))?;
    // The first change went through, so the way back is remembered before anything else can fail
    remembered()
        .get_or_insert_default()
        .insert(window.0 as usize, before);
    set_style(window, GWL_EXSTYLE, before.extended & !(EDGE_STYLES as isize))?;
    place(
        window,
        None,
        &display.rect,
        SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOOWNERZORDER,
    )
}

/// Puts back what `remove_border` changed.
fn restore_border(window: HWND, before: &Bordered) -> PlatformResult<()> {
    set_style(window, GWL_STYLE, before.style)?;
    set_style(window, GWL_EXSTYLE, before.extended)?;
    // SAFETY: the placement is the one Windows gave for this window
    unsafe { SetWindowPlacement(window, &raw const before.placement) }
        .map_err(|e| os_error("SetWindowPlacement", &e))?;
    // The styles take effect with a frame change; place and size stay
    place(
        window,
        None,
        &RECT::default(),
        SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER,
    )
}

/// Percent as the 0 to 255 alpha of a layered window.
fn alpha(percent: u8) -> u8 {
    // Rounded to the nearest step; the caller checked the range
    ((u32::from(percent) * 255 + 50) / 100).min(255) as u8
}

impl WindowController for WindowsPlatform {
    fn can_set_opacity(&self) -> bool {
        true
    }

    fn set_top_most(&self, id: &str, on: bool) -> PlatformResult<()> {
        let window = find_window(id)?;
        // The two special places in the z-order
        let after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
        place(window, Some(after), &RECT::default(), SWP_NOMOVE | SWP_NOSIZE)
    }

    fn set_borderless(&self, id: &str, on: bool) -> PlatformResult<()> {
        let window = find_window(id)?;
        let _coords = PhysicalCoords::enter();
        // Closed windows are forgotten: Windows may give their handle to another window
        if let Some(known) = remembered().as_mut() {
            // SAFETY: the call accepts any value and says whether it is a window
            known.retain(|handle, _| unsafe { IsWindow(Some(HWND(*handle as *mut _))) }.as_bool());
        }
        let key = window.0 as usize;
        let before = remembered().as_ref().and_then(|known| known.get(&key).copied());
        // Only a change of state does anything
        match (on, before) {
            (true, None) => remove_border(window),
            (false, Some(before)) => {
                restore_border(window, &before)?;
                // Forgotten only once it is back
                if let Some(known) = remembered().as_mut() {
                    known.remove(&key);
                }
                Ok(())
            }
            // Already borderless, or never made borderless here
            (true, Some(_)) | (false, None) => Ok(()),
        }
    }

    fn set_opacity(&self, id: &str, percent: u8) -> PlatformResult<()> {
        // The documented range is checked first
        if !(10..=100).contains(&percent) {
            return Err(PlatformError::Invalid(format!(
                "opacity {percent} is outside 10 to 100"
            )));
        }
        let window = find_window(id)?;
        let extended = style(window, GWL_EXSTYLE);
        // Only a layered window has an opacity
        if extended & WS_EX_LAYERED.0 as isize == 0 {
            set_style(window, GWL_EXSTYLE, extended | WS_EX_LAYERED.0 as isize)?;
        }
        // SAFETY: the call takes plain values and accepts any window handle
        unsafe { SetLayeredWindowAttributes(window, COLORREF(0), alpha(percent), LWA_ALPHA) }
            .map_err(|e| os_error("SetLayeredWindowAttributes", &e))
    }

    fn set_cursor_position(&self, point: Point<Physical>) -> PlatformResult<()> {
        let _coords = PhysicalCoords::enter();
        // Windows would move a point outside to the nearest edge without saying so
        if !screens()?.iter().any(|s| physical(&s.rect).contains(point)) {
            return Err(PlatformError::NotFound("the position is on no display".into()));
        }
        // SAFETY: the call takes plain numbers
        unsafe { SetCursorPos(point.x.floor() as i32, point.y.floor() as i32) }
            .map_err(|e| os_error("SetCursorPos", &e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-T-25] opacity percent as window alpha: 26 of 255 at 10 %, 128 at 50 %, opaque at 100 %
    #[test]
    fn opacity_percent_becomes_alpha() {
        assert_eq!([10, 50, 99, 100].map(alpha), [26, 128, 252, 255]);
    }
}
