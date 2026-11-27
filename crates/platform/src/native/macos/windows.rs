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
