//! `WindowInspector` on Windows: the visible windows, their controls and their properties (R5-03).
//!
//! Original: `NativeMethods.EnumWindows` + `GetWindowText` + `DwmGetWindowAttribute`; the rows of `describe` are those of
//! `InspectWindowViewModel.UpdateWindowInfo` that the inspect window does not have already. A window id is its handle as the
//! original shows it (`0x000A0B0C`).

use super::WindowsPlatform;
use super::support::{BASE_DPI, PhysicalCoords, os_error, physical, screens, text};
use crate::error::{PlatformError, PlatformResult};
use crate::windows::{ControlInfo, WindowDetail, WindowInfo, WindowInspector};
use std::collections::HashMap;
use std::path::Path;
use sx_geometry::{Physical, Point, Rect};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GA_PARENT, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW,
    GetClientRect, GetDesktopWindow, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, InternalGetWindowText, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    WindowFromPoint,
};
use windows::core::{BOOL, PWSTR};

/// Window classes of the desktop itself: covering the screen is what they are for.
const DESKTOP_CLASSES: [&str; 2] = ["Progman", "WorkerW"];

/// The deepest nesting of controls that is followed.
const MAX_DEPTH: usize = 64;

/// Window styles by bit, the combined caption before its two halves.
const STYLES: [(u32, &str); 17] = [
    (0x8000_0000, "WS_POPUP"),
    (0x4000_0000, "WS_CHILD"),
    (0x2000_0000, "WS_MINIMIZE"),
    (0x1000_0000, "WS_VISIBLE"),
    (0x0800_0000, "WS_DISABLED"),
    (0x0400_0000, "WS_CLIPSIBLINGS"),
    (0x0200_0000, "WS_CLIPCHILDREN"),
    (0x0100_0000, "WS_MAXIMIZE"),
    (0x00C0_0000, "WS_CAPTION"),
    (0x0080_0000, "WS_BORDER"),
    (0x0040_0000, "WS_DLGFRAME"),
    (0x0020_0000, "WS_VSCROLL"),
    (0x0010_0000, "WS_HSCROLL"),
    (0x0008_0000, "WS_SYSMENU"),
    (0x0004_0000, "WS_THICKFRAME"),
    (0x0002_0000, "WS_MINIMIZEBOX"),
    (0x0001_0000, "WS_MAXIMIZEBOX"),
];

/// Extended window styles by bit.
const EXTENDED_STYLES: [(u32, &str); 20] = [
    (0x0000_0001, "WS_EX_DLGMODALFRAME"),
    (0x0000_0004, "WS_EX_NOPARENTNOTIFY"),
    (0x0000_0008, "WS_EX_TOPMOST"),
    (0x0000_0010, "WS_EX_ACCEPTFILES"),
    (0x0000_0020, "WS_EX_TRANSPARENT"),
    (0x0000_0040, "WS_EX_MDICHILD"),
    (0x0000_0080, "WS_EX_TOOLWINDOW"),
    (0x0000_0100, "WS_EX_WINDOWEDGE"),
    (0x0000_0200, "WS_EX_CLIENTEDGE"),
    (0x0000_0400, "WS_EX_CONTEXTHELP"),
    (0x0000_1000, "WS_EX_RIGHT"),
    (0x0001_0000, "WS_EX_CONTROLPARENT"),
    (0x0002_0000, "WS_EX_STATICEDGE"),
    (0x0004_0000, "WS_EX_APPWINDOW"),
    (0x0008_0000, "WS_EX_LAYERED"),
    (0x0010_0000, "WS_EX_NOINHERITLAYOUT"),
    (0x0020_0000, "WS_EX_NOREDIRECTIONBITMAP"),
    (0x0040_0000, "WS_EX_LAYOUTRTL"),
    (0x0200_0000, "WS_EX_COMPOSITED"),
    (0x0800_0000, "WS_EX_NOACTIVATE"),
];

/// The names of the bits set in `value`, one per line; bits without a name are shown as one number.
fn style_text(value: u32, names: &[(u32, &str)]) -> String {
    let mut rest = value;
    let mut lines = Vec::new();
    // A name takes its bits, so the caption is not listed again as border and frame
    for (bits, name) in names {
        // Every bit of the name must still be there
        if rest & bits == *bits {
            rest &= !bits;
            lines.push((*name).to_owned());
        }
    }
    // What has no name stays visible
    if rest != 0 {
        lines.push(format!("0x{rest:08X}"));
    }
    lines.join("\n")
}

/// The id of a window: its handle as the original shows it.
fn id_of(window: HWND) -> String {
    format!("0x{:08X}", window.0 as usize)
}

/// The handle an id names, `None` for text that is no id.
fn parse_id(id: &str) -> Option<HWND> {
    let number = usize::from_str_radix(id.strip_prefix("0x")?, 16).ok()?;
    // Zero is "no window"
    (number != 0).then_some(HWND(number as *mut _))
}

/// The live window behind `id`, or `NotFound`.
pub(super) fn find_window(id: &str) -> PlatformResult<HWND> {
    parse_id(id)
        // SAFETY: the call accepts any value and says whether it is a window
        .filter(|window| unsafe { IsWindow(Some(*window)) }.as_bool())
        .ok_or_else(|| PlatformError::NotFound(format!("window {id}")))
}

/// Collects window handles into the `Vec` behind `list`.
///
/// # Safety
/// Only passed to the window enumerations together with a pointer to a live `Vec<HWND>`.
unsafe extern "system" fn collect_window(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the pointer the enumeration was given, and nothing else uses the vector meanwhile
    let list = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
    list.push(window);
    // Go on with the next window
    BOOL(1)
}

/// Every top-level window, front to back.
fn top_level() -> PlatformResult<Vec<HWND>> {
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the callback gets a pointer to `all`, which outlives the synchronous enumeration
    unsafe { EnumWindows(Some(collect_window), LPARAM(&raw mut all as isize)) }
        .map_err(|e| os_error("EnumWindows", &e))?;
    Ok(all)
}

/// Every control below `window`: each one is followed by its own controls.
fn controls(window: HWND) -> Vec<HWND> {
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the callback gets a pointer to `all`, which outlives the synchronous enumeration; the result has no meaning
    let _ = unsafe { EnumChildWindows(Some(window), Some(collect_window), LPARAM(&raw mut all as isize)) };
    all
}

/// Whether the desktop shows the window: visible and not cloaked (a suspended store app, another virtual desktop).
fn is_shown(window: HWND) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY: the size of the output is passed with it; a refusal leaves 0, which is "not cloaked"
    let _ = unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4) };
    // SAFETY: the call accepts any window handle
    cloaked == 0 && unsafe { IsWindowVisible(window) }.as_bool()
}

/// The rectangle Windows keeps for a window, which includes the invisible resize border of a top-level window.
fn window_rect(window: HWND) -> PlatformResult<RECT> {
    let mut rect = RECT::default();
    // SAFETY: the pointer is valid for the call
    unsafe { GetWindowRect(window, &raw mut rect) }.map_err(|e| os_error("GetWindowRect", &e))?;
    Ok(rect)
}

/// The rectangle a window shows on the screen.
pub(super) fn frame_rect(window: HWND) -> PlatformResult<RECT> {
    let mut rect = RECT::default();
    // SAFETY: the size of the output is passed with it
    let framed = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        )
    };
    // Controls have no frame of their own
    if framed.is_ok() && rect.right > rect.left && rect.bottom > rect.top {
        return Ok(rect);
    }
    window_rect(window)
}

/// The client area of a window on the screen: without title bar and borders.
pub(super) fn client_rect(window: HWND) -> PlatformResult<RECT> {
    let mut size = RECT::default();
    // SAFETY: the pointer is valid for the call
    unsafe { GetClientRect(window, &raw mut size) }.map_err(|e| os_error("GetClientRect", &e))?;
    let mut origin = POINT::default();
    // SAFETY: the pointer is valid for the call
    let placed = unsafe { ClientToScreen(window, &raw mut origin) };
    // The window closed in between
    if !placed.as_bool() {
        return Err(PlatformError::NotFound(format!("window {}", id_of(window))));
    }
    Ok(RECT {
        left: origin.x,
        top: origin.y,
        right: origin.x + size.right,
        bottom: origin.y + size.bottom,
    })
}

/// The caption of a window. It is read from the window manager: asking the window itself would wait for a program that hangs
/// (or for this one's own UI thread).
fn title(window: HWND) -> String {
    let mut buffer = [0_u16; 512];
    // SAFETY: the buffer's length is passed with it
    let len = unsafe { InternalGetWindowText(window, &mut buffer) };
    // The count excludes the NUL and is 0 for no caption
    text(
        buffer
            .get(..usize::try_from(len).unwrap_or(0))
            .unwrap_or_default(),
    )
}

/// The class name of a window.
fn class_name(window: HWND) -> String {
    // Class names have at most 256 characters
    let mut buffer = [0_u16; 257];
    // SAFETY: the buffer's length is passed with it
    let len = unsafe { GetClassNameW(window, &mut buffer) };
    text(
        buffer
            .get(..usize::try_from(len).unwrap_or(0))
            .unwrap_or_default(),
    )
}

/// The process that owns a window.
fn process_id(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: the pointer is valid for the call
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    pid
}

/// The program file of a process; empty when Windows does not say (a protected process).
fn process_file(pid: u32) -> String {
    // SAFETY: the handle is closed below
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        // The process ended or may not be asked
        return String::new();
    };
    // The longest path Windows gives here
    let mut buffer = vec![0_u16; 32_768];
    let mut len = buffer.len() as u32;
    // SAFETY: `len` is the size of the buffer and receives the length of the text
    let read = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut len,
        )
    };
    // SAFETY: the handle was opened above and is not used again
    let _ = unsafe { CloseHandle(process) };
    // A failed read leaves no path
    if read.is_err() {
        return String::new();
    }
    text(buffer.get(..len as usize).unwrap_or_default())
}

/// The process name the app shows: the program file without folder and extension.
fn process_name(file: &str) -> String {
    Path::new(file)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Process names of one listing: a program with many windows is asked once.
#[derive(Default)]
struct ProcessNames(HashMap<u32, String>);

impl ProcessNames {
    /// The name of the program that owns `window`.
    fn of(&mut self, window: HWND) -> String {
        let pid = process_id(window);
        self.0
            .entry(pid)
            .or_insert_with(|| process_name(&process_file(pid)))
            .clone()
    }
}

/// What the app shows of a window; `None` for one without a size or that closed in between.
fn window_info(
    window: HWND,
    rect: PlatformResult<RECT>,
    parent: Option<HWND>,
    names: &mut ProcessNames,
) -> Option<WindowInfo> {
    let bounds: Rect<Physical> = physical(&rect.ok()?);
    // A window without a size cannot be captured
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return None;
    }
    Some(WindowInfo {
        id: id_of(window),
        title: title(window),
        process_name: names.of(window),
        bounds,
        // SAFETY: the call accepts any window handle
        is_minimized: unsafe { IsIconic(window) }.as_bool(),
        // SAFETY: the call accepts any window handle
        is_maximized: unsafe { IsZoomed(window) }.as_bool(),
        parent_id: parent.map(id_of),
    })
}

/// The window a control sits in; `None` for a top-level window, whose parent is the desktop.
fn parent_of(window: HWND) -> Option<HWND> {
    // SAFETY: both calls accept any window handle
    let (parent, desktop) = unsafe { (GetAncestor(window, GA_PARENT), GetDesktopWindow()) };
    (!parent.is_invalid() && parent != desktop).then_some(parent)
}

/// How deep a control sits: 1 for a control directly in its window.
fn depth(window: HWND) -> usize {
    std::iter::successors(parent_of(window), |parent| parent_of(*parent))
        .take(MAX_DEPTH)
        .count()
}

/// Controls come from Windows as "parent, then its children". In z-order a control is in front of what it sits in, so this puts
/// every control behind its own children and keeps the order of siblings.
fn children_first<T>(listed: Vec<(usize, T)>) -> Vec<T> {
    let mut out = Vec::with_capacity(listed.len());
    let mut open: Vec<(usize, T)> = Vec::new();
    // Each control closes the ones at its own depth or deeper: they have no more children
    for (depth, item) in listed {
        // The innermost one is closed first
        while let Some((_, done)) = open.pop_if(|(d, _)| *d >= depth) {
            out.push(done);
        }
        open.push((depth, item));
    }
    out.extend(open.into_iter().rev().map(|(_, item)| item));
    out
}

/// The visible controls of a window, front to back.
fn control_infos(window: HWND, names: &mut ProcessNames) -> Vec<WindowInfo> {
    let shown: Vec<(usize, WindowInfo)> = controls(window)
        .into_iter()
        // SAFETY: the call accepts any window handle; a control in a hidden one counts as hidden
        .filter(|control| unsafe { IsWindowVisible(*control) }.as_bool())
        .filter_map(|control| {
            let info = window_info(control, window_rect(control), parent_of(control), names)?;
            Some((depth(control), info))
        })
        .collect();
    children_first(shown)
}

/// The rows of the inspect window that need the OS.
fn details(window: HWND) -> Vec<WindowDetail> {
    let row = |name: &str, value: String| WindowDetail {
        name: name.to_owned(),
        value,
    };
    // SAFETY: both reads accept any window handle; the styles are 32-bit values
    let (style, extended) = unsafe {
        (
            GetWindowLongPtrW(window, GWL_STYLE) as u32,
            GetWindowLongPtrW(window, GWL_EXSTYLE) as u32,
        )
    };
    let pid = process_id(window);
    let client = physical(&client_rect(window).unwrap_or_default());
    vec![
        row("Class name", class_name(window)),
        row("Process file name", process_file(pid)),
        row("Process identifier", pid.to_string()),
        row(
            "Client rectangle",
            format!(
                "X: {} Y: {} / Width: {} Height: {}",
                client.x, client.y, client.width, client.height
            ),
        ),
        row("Window styles", style_text(style, &STYLES)),
        row("Extended window styles", style_text(extended, &EXTENDED_STYLES)),
    ]
}

/// A window of this process, for the picture of its own content.
pub(super) struct OwnWindow {
    /// Its handle.
    pub(super) handle: HWND,
    /// Its caption.
    pub(super) title: String,
    /// The rectangle Windows keeps for it (what the window toolkit reports as the outer rectangle).
    pub(super) rect: RECT,
    /// The scale of its monitor.
    pub(super) scale: f64,
}

/// The shown top-level windows of this process, front to back.
pub(super) fn own_windows() -> PlatformResult<Vec<OwnWindow>> {
    let me = std::process::id();
    Ok(top_level()?
        .into_iter()
        .filter(|w| process_id(*w) == me && is_shown(*w))
        .filter_map(|handle| {
            Some(OwnWindow {
                handle,
                title: title(handle),
                rect: window_rect(handle).ok()?,
                // SAFETY: the call accepts any window handle; 0 (closed meanwhile) reads as 100 %
                scale: (f64::from(unsafe { GetDpiForWindow(handle) }) / BASE_DPI).max(1.0),
            })
        })
        .collect())
}

impl WindowInspector for WindowsPlatform {
    fn active_window(&self) -> PlatformResult<Option<WindowInfo>> {
        let _coords = PhysicalCoords::enter();
        // SAFETY: the call has no arguments; null means no window is in front
        let window = unsafe { GetForegroundWindow() };
        // Between two windows, or a locked session
        if window.is_invalid() {
            return Ok(None);
        }
        Ok(window_info(
            window,
            frame_rect(window),
            None,
            &mut ProcessNames::default(),
        ))
    }

    fn list_windows(&self, include_children: bool) -> PlatformResult<Vec<WindowInfo>> {
        let _coords = PhysicalCoords::enter();
        let mut names = ProcessNames::default();
        let mut out = Vec::new();
        // Front to back; only what the desktop shows
        for window in top_level()?.into_iter().filter(|w| is_shown(*w)) {
            // Closed in between, or without a size
            let Some(info) = window_info(window, frame_rect(window), None, &mut names) else {
                continue;
            };
            // The controls are in front of the window they sit in; a minimised window shows none
            if include_children && !info.is_minimized {
                out.extend(control_infos(window, &mut names));
            }
            out.push(info);
        }
        Ok(out)
    }

    fn describe(&self, id: &str) -> PlatformResult<Vec<WindowDetail>> {
        let _coords = PhysicalCoords::enter();
        Ok(details(find_window(id)?))
    }

    fn control_at(&self, point: Point<Physical>) -> PlatformResult<Option<ControlInfo>> {
        let _coords = PhysicalCoords::enter();
        // SAFETY: the call takes a plain point; null means no window is there
        let window = unsafe {
            WindowFromPoint(POINT {
                x: point.x.floor() as i32,
                y: point.y.floor() as i32,
            })
        };
        // Outside every display
        if window.is_invalid() {
            return Ok(None);
        }
        let parent = parent_of(window);
        // A top-level window shows its frame, a control its own rectangle
        let rect = if parent.is_some() {
            window_rect(window)
        } else {
            frame_rect(window)
        };
        let info = window_info(window, rect, parent, &mut ProcessNames::default());
        Ok(info.map(|info| ControlInfo {
            window: info,
            details: details(window),
        }))
    }

    fn is_fullscreen_active(&self) -> PlatformResult<bool> {
        let _coords = PhysicalCoords::enter();
        // SAFETY: the call has no arguments; null means no window is in front
        let window = unsafe { GetForegroundWindow() };
        // The desktop always covers its display
        if window.is_invalid() || DESKTOP_CLASSES.contains(&class_name(window).as_str()) {
            return Ok(false);
        }
        // Closed in between: nothing covers the display
        let Ok(rect) = frame_rect(window) else {
            return Ok(false);
        };
        // A window that covers a whole display, taskbar included, is a fullscreen app
        Ok(screens()?.iter().any(|s| {
            rect.left <= s.rect.left
                && rect.top <= s.rect.top
                && rect.right >= s.rect.right
                && rect.bottom >= s.rect.bottom
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-CAP-19] an id is the handle in the original's notation and reads back; anything else names no window
    #[test]
    fn window_ids_round_trip() {
        let window = HWND(0xA_0B0C as *mut _);
        assert_eq!(id_of(window), "0x000A0B0C");
        assert_eq!(parse_id("0x000A0B0C"), Some(window));
        // Not an id
        for bad in ["", "no-such-window", "0x", "0x0", "0xZZ", "655372"] {
            assert_eq!(parse_id(bad), None, "{bad:?}");
        }
    }

    /// Covers: [F-T-25] style names one per line, the caption once, and unnamed bits as a number
    #[test]
    fn styles_are_named_one_per_line() {
        assert_eq!(
            style_text(0x10C8_0000, &STYLES),
            "WS_VISIBLE\nWS_CAPTION\nWS_SYSMENU"
        );
        assert_eq!(
            style_text(0x8080_0003, &STYLES),
            "WS_POPUP\nWS_BORDER\n0x00000003"
        );
        assert_eq!(
            style_text(0x88, &EXTENDED_STYLES),
            "WS_EX_TOPMOST\nWS_EX_TOOLWINDOW"
        );
        assert_eq!(style_text(0, &STYLES), "");
    }

    /// Covers: [F-CAP-19] a control is listed before the control it sits in, siblings keep their order
    #[test]
    fn controls_are_listed_before_what_they_sit_in() {
        let listed = vec![(1, "panel"), (2, "button"), (3, "icon"), (2, "label"), (1, "bar")];
        assert_eq!(
            children_first(listed),
            ["icon", "button", "label", "panel", "bar"]
        );
        assert!(children_first(Vec::<(usize, ())>::new()).is_empty());
    }

    /// Covers: [F-CAP-19] the process name is the file name without its extension
    #[test]
    fn the_process_name_is_the_file_stem() {
        assert_eq!(process_name(r"C:\Program Files\App\My.App.exe"), "My.App");
        assert_eq!(process_name(""), "");
    }
}
