//! `Displays` on macOS: the active CoreGraphics displays and a reconfiguration callback (R5-02).
//!
//! Original: `Screen.AllScreens` / `SystemEvents.DisplaySettingsChanged`. Ported from `$TS adapters/displays.ts`
//! (`toDisplayInfos`) and Electron's display events.

use super::MacPlatform;
use super::support::screens;
use crate::displays::{DisplayInfo, Displays, DisplaysSink};
use crate::error::{PlatformError, PlatformResult};
use objc2_core_graphics::{
    CGDirectDisplayID, CGDisplayChangeSummaryFlags, CGDisplayRegisterReconfigurationCallback, CGError,
};
use std::ffi::c_void;
use std::sync::{Arc, Mutex, Once};

/// Where layout changes go; one slot for the whole process because the OS callback is process-wide.
static SINK: Mutex<Option<Arc<DisplaysSink>>> = Mutex::new(None);
/// The OS callback is registered once, on the first sink.
static REGISTER: Once = Once::new();

/// Called by CoreGraphics before and after each reconfiguration; only the "after" call is forwarded.
unsafe extern "C-unwind" fn on_reconfigured(
    _display: CGDirectDisplayID,
    flags: CGDisplayChangeSummaryFlags,
    _user_info: *mut c_void,
) {
    // The "begin" call precedes the change; the layout is only readable after it
    if flags.contains(CGDisplayChangeSummaryFlags::BeginConfigurationFlag) {
        return;
    }
    // Clone the handle out of the lock so the sink runs without holding it
    let sink = SINK.lock().ok().and_then(|slot| slot.clone());
    // Nobody listening yet
    if let Some(sink) = sink {
        (*sink)();
    }
}

impl Displays for MacPlatform {
    fn list(&self) -> PlatformResult<Vec<DisplayInfo>> {
        Ok(screens()?.into_iter().map(|s| s.info).collect())
    }

    fn set_change_sink(&self, sink: DisplaysSink) -> PlatformResult<()> {
        // Replace the slot first so a change right after registration is delivered
        match SINK.lock() {
            Ok(mut slot) => *slot = Some(Arc::new(sink)),
            Err(_) => return Err(PlatformError::Io("the display sink lock is poisoned".into())),
        }
        let mut result = Ok(());
        // Register the process-wide callback only once
        REGISTER.call_once(|| {
            // SAFETY: `on_reconfigured` matches the callback signature, never unwinds across the FFI boundary into
            // Rust frames that cannot handle it (it only reads a mutex), and the null user pointer is unused.
            let status = unsafe {
                CGDisplayRegisterReconfigurationCallback(Some(on_reconfigured), std::ptr::null_mut())
            };
            // A refused registration is reported to the first caller
            if status != CGError::Success {
                result = Err(PlatformError::Io(format!(
                    "CGDisplayRegisterReconfigurationCallback failed ({})",
                    status.0
                )));
            }
        });
        result
    }
}
