//! `InputHooks` on Windows: a low-level mouse hook on a thread with its own message loop.
//!
//! Original: `LowLevelMouseHook` (`SetWindowsHookEx(WH_MOUSE_LL)`). The hook only listens: every event goes on to the next one.

use super::WindowsPlatform;
use super::support::{PhysicalCoords, os_error};
use crate::error::{PlatformError, PlatformResult};
use crate::input::{InputHooks, MouseEvent, MouseSink};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;
use sx_geometry::{Physical, Point};
use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP,
};

/// Where events go. The hook thread calls the sink while holding this lock, so `start` and `stop` wait for a delivery in
/// progress and nothing reaches a replaced or stopped sink once they have returned.
static SINK: Mutex<Option<MouseSink>> = Mutex::new(None);

/// The hook thread of this process, `None` while no hook runs. The lock also serialises `start` and `stop`.
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// Locks `m`; a panic while it was held only means a sink panicked, the data is still valid.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The thread that owns the hook.
struct Running {
    /// Its number, to post the message that ends its loop.
    id: u32,
    thread: JoinHandle<()>,
}

impl Running {
    /// Ends the thread and waits until its hook is gone.
    fn shut_down(self) {
        // Asked again until it has left: a full message queue refuses the message
        while !self.thread.is_finished() {
            // SAFETY: a number that is no thread any more is refused
            let _ = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            std::thread::sleep(Duration::from_millis(2));
        }
        // A thread that panicked has nothing more to tear down
        let _ = self.thread.join();
    }
}

/// The event of the trait for a mouse message, `None` for the wheel and the side buttons.
fn mouse_event(message: u32, at: POINT) -> Option<MouseEvent> {
    let at: Point<Physical> = Point::new(f64::from(at.x), f64::from(at.y));
    // Buttons are 1 left, 2 right, 3 middle
    Some(match message {
        WM_MOUSEMOVE => MouseEvent::Move(at),
        WM_LBUTTONDOWN => MouseEvent::Down(1, at),
        WM_LBUTTONUP => MouseEvent::Up(1, at),
        WM_RBUTTONDOWN => MouseEvent::Down(2, at),
        WM_RBUTTONUP => MouseEvent::Up(2, at),
        WM_MBUTTONDOWN => MouseEvent::Down(3, at),
        WM_MBUTTONUP => MouseEvent::Up(3, at),
        _ => return None,
    })
}

/// The hook procedure, called on the hook thread for every mouse event of the session.
///
/// # Safety
/// Only passed to `SetWindowsHookExW` for `WH_MOUSE_LL`, which calls it with a live `MSLLHOOKSTRUCT`.
unsafe extern "system" fn on_event(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    // Windows asks to pass everything else on unread
    if code == HC_ACTION as i32 {
        // SAFETY: with this code `data` points to the event for the duration of the call
        let at = unsafe { (*(data.0 as *const MSLLHOOKSTRUCT)).pt };
        // A panicking sink must not unwind into Windows' frames
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // Only the mapped messages, and only while someone listens
            if let (Some(event), Some(sink)) = (mouse_event(message.0 as u32, at), lock(&SINK).as_ref()) {
                sink(event);
            }
        }));
    }
    // SAFETY: the arguments are the ones Windows passed; the handle is not used any more
    unsafe { CallNextHookEx(None, code, message, data) }
}

/// The body of the hook thread: installs the hook, tells `start` how it went, then runs its message loop until `stop`.
fn hook_thread(ready: &Sender<PlatformResult<u32>>) {
    let _coords = PhysicalCoords::enter();
    let mut message = MSG::default();
    // SAFETY: `message` is valid; the call creates the queue `stop` posts to
    let _ = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: no name means this program; `on_event` has the right signature and never unwinds
    let installed = unsafe {
        GetModuleHandleW(None)
            .and_then(|module| SetWindowsHookExW(WH_MOUSE_LL, Some(on_event), Some(module.into()), 0))
    };
    // Windows refused the hook
    let hook = match installed {
        Ok(hook) => hook,
        Err(error) => {
            let _ = ready.send(Err(os_error("the mouse hook", &error)));
            // The caller reports why
            return;
        }
    };
    // SAFETY: the call has no arguments
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    // The hook is called from inside this wait; WM_QUIT (0) and an error (-1) end it
    // SAFETY: `message` is valid for the call
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {}
    // SAFETY: the hook was installed above and is removed once
    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

/// Starts the hook thread and waits until its hook exists (or failed).
fn spawn_hook() -> PlatformResult<Running> {
    let (ready, answer) = channel();
    let thread = std::thread::Builder::new()
        .name("sx-mouse-hook".to_owned())
        .spawn(move || hook_thread(&ready))
        .map_err(|e| PlatformError::Io(format!("the mouse hook thread could not start: {e}")))?;
    // The thread always answers once; no answer means it died first
    let id = answer
        .recv()
        .map_err(|_| PlatformError::Io("the mouse hook thread ended before it was ready".into()))??;
    Ok(Running { id, thread })
}

impl InputHooks for WindowsPlatform {
    fn start(&self, sink: MouseSink) -> PlatformResult<()> {
        let mut running = lock(&RUNNING);
        // The sink is in place before the hook exists, so no event after `start` returns is lost
        *lock(&SINK) = Some(sink);
        // A thread that ended on its own is reaped; a running hook only gets the new sink
        if let Some(dead) = running.take_if(|r| r.thread.is_finished()) {
            dead.shut_down();
        }
        // Nothing runs: install the hook
        if running.is_none() {
            // A failed start leaves no sink behind
            *running = Some(spawn_hook().inspect_err(|_| *lock(&SINK) = None)?);
        }
        Ok(())
    }

    fn stop(&self) -> PlatformResult<()> {
        let mut running = lock(&RUNNING);
        // Dropping the sink waits for a delivery in progress, and nothing is delivered after it
        *lock(&SINK) = None;
        // Never started, or already stopped: nothing more to do
        if let Some(thread) = running.take() {
            thread.shut_down();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{WM_MOUSEWHEEL, WM_XBUTTONDOWN};

    /// Covers: [F-T-27] mouse messages become the trait's events; the wheel and the side buttons are left out
    #[test]
    fn mouse_messages_become_events() {
        // Left, right and middle are 1, 2 and 3
        let at = POINT { x: -5, y: 7 };
        let p = Point::new(-5.0, 7.0);
        assert_eq!(mouse_event(WM_MOUSEMOVE, at), Some(MouseEvent::Move(p)));
        assert_eq!(mouse_event(WM_LBUTTONDOWN, at), Some(MouseEvent::Down(1, p)));
        assert_eq!(mouse_event(WM_RBUTTONUP, at), Some(MouseEvent::Up(2, p)));
        assert_eq!(mouse_event(WM_MBUTTONDOWN, at), Some(MouseEvent::Down(3, p)));
        assert_eq!(mouse_event(WM_MOUSEWHEEL, at), None);
        assert_eq!(mouse_event(WM_XBUTTONDOWN, at), None);
    }
}
