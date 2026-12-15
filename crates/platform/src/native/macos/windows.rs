//! `WindowInspector` on macOS: the window server's on-screen list (R5-03).
//!
//! Original: `NativeMethods.EnumWindows` + `GetWindowText` + `DwmGetWindowAttribute`. Ported from
//! `$TS adapters/window-inspector.ts` (`CGWindowListCopyWindowInfo`). Titles of other apps' windows are only reported
//! when Screen Recording is granted; without it the title is empty and everything else is intact.

use super::MacPlatform;
use super::support::{PointRect, rect_to_physical, screens};
use crate::error::{PlatformError, PlatformResult};
use crate::windows::{WindowDetail, WindowInfo, WindowInspector};
use objc2::rc::Retained;
use objc2_app_kit::NSWorkspace;
use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};

/// One window as the window server describes it, before conversion to physical pixels.
struct RawWindow {
    number: i64,
    pid: i64,
    owner: String,
    title: String,
    layer: i64,
    alpha: f64,
    sharing: i64,
    points: PointRect,
}

/// A number stored under `key`.
fn number(dict: &NSDictionary, key: &str) -> Option<Retained<NSNumber>> {
    let value = dict.objectForKey(&NSString::from_str(key))?;
    value.downcast::<NSNumber>().ok()
}

/// A string stored under `key`.
fn text(dict: &NSDictionary, key: &str) -> Option<String> {
    let value = dict.objectForKey(&NSString::from_str(key))?;
    value.downcast::<NSString>().ok().map(|s| s.to_string())
}

/// The windows now on screen, front to back, as the window server reports them.
fn raw_windows() -> PlatformResult<Vec<RawWindow>> {
    let options = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let info = CGWindowListCopyWindowInfo(options, 0)
        .ok_or_else(|| PlatformError::Io("CGWindowListCopyWindowInfo returned nothing".into()))?;
    // SAFETY: CFArray is toll-free bridged with NSArray, and the window list holds only dictionaries; the pointer
    // stays valid while `info` is alive, which outlives this borrow.
    let array: &NSArray<NSDictionary> = unsafe { &*(&*info as *const _ as *const NSArray<NSDictionary>) };
    let mut out = Vec::new();
    // One dictionary per window
    for dict in array.iter() {
        // Bounds are a nested dictionary of X, Y, Width, Height
        let Some(bounds) = dict
            .objectForKey(&NSString::from_str("kCGWindowBounds"))
            .and_then(|b| b.downcast::<NSDictionary>().ok())
        else {
            // A window without a rectangle is not usable
            continue;
        };
        let side = |k: &str| number(&bounds, k).map_or(0.0, |n| n.doubleValue());
        // Windows without a number have no id
        let Some(num) = number(&dict, "kCGWindowNumber") else {
            // No window number, no id
            continue;
        };
        out.push(RawWindow {
            number: num.longLongValue(),
            pid: number(&dict, "kCGWindowOwnerPID").map_or(0, |n| n.longLongValue()),
            owner: text(&dict, "kCGWindowOwnerName").unwrap_or_default(),
            title: text(&dict, "kCGWindowName").unwrap_or_default(),
            layer: number(&dict, "kCGWindowLayer").map_or(0, |n| n.longLongValue()),
            alpha: number(&dict, "kCGWindowAlpha").map_or(1.0, |n| n.doubleValue()),
            sharing: number(&dict, "kCGWindowSharingState").map_or(0, |n| n.longLongValue()),
            points: PointRect {
                x: side("X"),
                y: side("Y"),
                width: side("Width"),
                height: side("Height"),
            },
        });
    }
    Ok(out)
}

/// How far (in points) a window's rectangle may be from the one asked for and still be that window: the window toolkit and the
/// window server round positions and sizes independently.
const OWN_WINDOW_TOLERANCE: f64 = 2.0;

/// The number of the front-most window of process `pid` whose rectangle is `rect` (x, y, width, height in points) within
/// [`OWN_WINDOW_TOLERANCE`]; of several at one place, one with this `title` wins.
fn pick_own_window(all: &[RawWindow], pid: i64, title: &str, rect: [f64; 4]) -> Option<u32> {
    // The windows of this process at that place, front to back (the list is in z-order)
    let here: Vec<&RawWindow> = all
        .iter()
        .filter(|w| {
            let p = &w.points;
            // Position and size each within the tolerance
            w.pid == pid
                && (p.x - rect[0]).abs() <= OWN_WINDOW_TOLERANCE
                && (p.y - rect[1]).abs() <= OWN_WINDOW_TOLERANCE
                && (p.width - rect[2]).abs() <= OWN_WINDOW_TOLERANCE
                && (p.height - rect[3]).abs() <= OWN_WINDOW_TOLERANCE
        })
        .collect();
    // The titled window if there is one, else the front-most
    let chosen = here.iter().find(|w| w.title == title).or_else(|| here.first())?;
    u32::try_from(chosen.number).ok()
}

/// The window server's number of the window of this process at `rect` (points: x, y, width, height) with `title`, if any.
pub(super) fn own_window_number(title: &str, rect: [f64; 4]) -> PlatformResult<Option<u32>> {
    // Every on-screen window of every layer: floating windows (pins, the viewer) are not on layer 0
    let all = raw_windows()?;
    Ok(pick_own_window(&all, i64::from(std::process::id()), title, rect))
}

/// Normal application windows (layer 0) as `WindowInfo`, front to back.
fn windows() -> PlatformResult<Vec<(RawWindow, WindowInfo)>> {
    let all = screens()?;
    let mut out = Vec::new();
    // Layer 0 is the application window layer; menus, the Dock and overlays sit on other layers
    for raw in raw_windows()?.into_iter().filter(|w| w.layer == 0) {
        let bounds = rect_to_physical(&all, raw.points);
        // A window is maximised when it fills the work area of the display that holds it
        let is_maximized = all.iter().any(|s| s.info.work_area == bounds);
        let info = WindowInfo {
            id: raw.number.to_string(),
            title: raw.title.clone(),
            process_name: raw.owner.clone(),
            bounds,
            // Minimised windows are not on screen, so the on-screen list never holds one
            is_minimized: false,
            is_maximized,
            parent_id: None,
        };
        out.push((raw, info));
    }
    Ok(out)
}

impl MacPlatform {
    /// `NotFound` unless `id` is a window listed now.
    pub(super) fn require_window(&self, id: &str) -> PlatformResult<()> {
        // The id is the window number: compare against the live list
        if windows()?.iter().any(|(_, w)| w.id == id) {
            return Ok(());
        }
        Err(PlatformError::NotFound(format!("window {id}")))
    }
}

impl WindowInspector for MacPlatform {
    fn active_window(&self) -> PlatformResult<Option<WindowInfo>> {
        // The frontmost application owns the foreground window
        let front = NSWorkspace::sharedWorkspace().frontmostApplication();
        // No frontmost application
        let Some(pid) = front.map(|app| i64::from(app.processIdentifier())) else {
            // No active window either
            return Ok(None);
        };
        // The list is front to back, so the first window of that process is its frontmost one
        Ok(windows()?
            .into_iter()
            .find(|(raw, _)| raw.pid == pid)
            .map(|(_, info)| info))
    }

    fn list_windows(&self, _include_children: bool) -> PlatformResult<Vec<WindowInfo>> {
        // macOS windows have no child windows at this level, so the flag changes nothing
        Ok(windows()?.into_iter().map(|(_, info)| info).collect())
    }

    fn describe(&self, id: &str) -> PlatformResult<Vec<WindowDetail>> {
        let found = windows()?
            .into_iter()
            .find(|(_, w)| w.id == id)
            .ok_or_else(|| PlatformError::NotFound(format!("window {id}")))?;
        let raw = found.0;
        let row = |name: &str, value: String| WindowDetail {
            name: name.to_owned(),
            value,
        };
        Ok(vec![
            row("pid", raw.pid.to_string()),
            row("layer", raw.layer.to_string()),
            row("alpha", format!("{:.2}", raw.alpha)),
            row("owner", raw.owner),
            row("sharing", raw.sharing.to_string()),
        ])
    }

    fn is_fullscreen_active(&self) -> PlatformResult<bool> {
        // Without an active window
        let Some(active) = self.active_window()? else {
            // Nothing in front: no fullscreen app
            return Ok(false);
        };
        // A window that covers a whole display (menu bar included) is a fullscreen app
        Ok(screens()?.iter().any(|s| s.info.bounds == active.bounds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window of `pid` with this number and title at `x, y` of size `w` x `h` points.
    fn window(number: i64, pid: i64, title: &str, x: f64, y: f64, w: f64, h: f64) -> RawWindow {
        RawWindow {
            number,
            pid,
            owner: String::new(),
            title: title.to_owned(),
            layer: 0,
            alpha: 1.0,
            sharing: 0,
            points: PointRect {
                x,
                y,
                width: w,
                height: h,
            },
        }
    }

    /// Covers: [UI-P-2-06] The window of this process at the asked rectangle is found: another app's window at the same place
    /// is ignored, a rectangle off by more than two points is another window, and of two windows at one place the titled one
    /// wins (else the front-most).
    #[test]
    fn the_own_window_is_the_one_of_this_process_at_the_asked_place() {
        let all = [
            // Front to back: another app's window at the place, then two of ours at the place, then one elsewhere
            window(1, 99, "Other", 100.0, 50.0, 800.0, 600.0),
            window(2, 7, "Print options", 100.0, 50.0, 470.0, 392.0),
            window(3, 7, "About", 100.0, 50.0, 470.0, 392.0),
            window(4, 7, "Ruler", 900.0, 50.0, 470.0, 392.0),
        ];
        let rect = [100.0, 50.0, 470.0, 392.0];
        // Another process's window never counts, the title chooses between ours
        assert_eq!(pick_own_window(&all, 7, "About", rect), Some(3));
        // No title match: the front-most of ours
        assert_eq!(pick_own_window(&all, 7, "", rect), Some(2));
        // One point off still matches, three points off does not
        assert_eq!(
            pick_own_window(&all, 7, "About", [101.0, 50.0, 470.0, 392.0]),
            Some(3)
        );
        assert_eq!(
            pick_own_window(&all, 7, "About", [103.0, 50.0, 470.0, 392.0]),
            None
        );
        // A process with no window there has none
        assert_eq!(pick_own_window(&all, 8, "About", rect), None);
    }
}
