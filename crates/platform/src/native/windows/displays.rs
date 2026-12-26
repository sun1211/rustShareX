//! `Displays` on Windows: the monitors of the virtual screen and a hidden window that hears layout changes (R5-02).
//!
//! Original: `Screen.AllScreens` / `SystemEvents.DisplaySettingsChanged` (`WM_DISPLAYCHANGE`).

use super::WindowsPlatform;
use super::support::{PhysicalCoords, last_error, os_error, screens};
use crate::displays::{DisplayInfo, Displays, DisplaysSink};
use crate::error::{PlatformError, PlatformResult};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassW, WINDOW_EX_STYLE,
    WM_DISPLAYCHANGE, WNDCLASSW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

/// Where layout changes go; one slot for the whole process, like its one listening window.
static SINK: Mutex<Option<Arc<DisplaysSink>>> = Mutex::new(None);
/// Whether the listening window exists. It lives as long as the process.
static LISTENING: Mutex<bool> = Mutex::new(false);
/// The class of the listening window.
pub(super) const CLASS: PCWSTR = w!("ShareXDisplayListener");

/// The window procedure of the listening window: forwards a layout change to the sink.
///
/// # Safety
/// Only registered as the procedure of [`CLASS`]; Windows calls it with a live window.
unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Every other message is Windows' own business
    if message == WM_DISPLAYCHANGE {
        // Clone the handle out of the lock so the sink runs without holding it
        let sink = SINK.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Nobody listening yet; a panicking sink must not unwind into Windows' frames
        if let Some(sink) = sink {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (*sink)()));
        }
    }
    // SAFETY: the arguments are the ones Windows passed
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// Creates the hidden window. It is a top-level window: a message-only window never gets the broadcast.
fn create_listener() -> PlatformResult<()> {
    // SAFETY: no name means this program, whose handle needs no release
    let module = unsafe { GetModuleHandleW(None) }.map_err(|e| os_error("GetModuleHandle", &e))?;
    let class = WNDCLASSW {
        lpfnWndProc: Some(on_message),
        hInstance: module.into(),
        lpszClassName: CLASS,
        ..WNDCLASSW::default()
    };
    // SAFETY: the class structure is complete and its strings are static
    let registered = unsafe { RegisterClassW(&raw const class) };
    // Zero is a refusal
    if registered == 0 {
        return Err(last_error("RegisterClass"));
    }
    // SAFETY: the class is registered; the window is never shown and lives as long as its thread
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )
    };
    window.map(|_| ()).map_err(|e| os_error("CreateWindow", &e))
}

/// The body of the listening thread: creates the window, says how it went and delivers its messages.
fn listen(ready: &Sender<PlatformResult<()>>) {
    let _coords = PhysicalCoords::enter();
    let created = create_listener();
    let failed = created.is_err();
    let _ = ready.send(created);
    // No window, no messages
    if failed {
        return;
    }
    let mut message = MSG::default();
    // SAFETY: `message` is valid for the call; 0 is WM_QUIT and -1 an error, both end the loop
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: the message was just filled by `GetMessageW`
        unsafe { DispatchMessageW(&raw const message) };
    }
}

impl Displays for WindowsPlatform {
    fn list(&self) -> PlatformResult<Vec<DisplayInfo>> {
        let _coords = PhysicalCoords::enter();
        Ok(screens()?.into_iter().map(|s| s.info).collect())
    }

    fn set_change_sink(&self, sink: DisplaysSink) -> PlatformResult<()> {
        // Fill the slot first so a change right after the window exists is delivered
        *SINK.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(sink));
        let mut listening = LISTENING.lock().unwrap_or_else(PoisonError::into_inner);
        // The window of the first sink serves every later one
        if *listening {
            return Ok(());
        }
        let (ready, answer) = channel();
        std::thread::Builder::new()
            .name("sx-display-listener".to_owned())
            .spawn(move || listen(&ready))
            .map_err(|e| PlatformError::Io(format!("the display listener could not start: {e}")))?;
        // The thread always answers once; no answer means it died first
        answer
            .recv()
            .map_err(|_| PlatformError::Io("the display listener ended early".into()))??;
        *listening = true;
        Ok(())
    }
}
