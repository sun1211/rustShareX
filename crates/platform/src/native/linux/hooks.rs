//! `InputHooks` on X11: the raw mouse events of the XInput2 extension, read on a thread of their own (R5-03).
//!
//! Original: `LowLevelMouseHook`. Raw events arrive whatever window is under the pointer, and listening changes nothing for
//! the program that receives the click.

use super::LinuxPlatform;
use super::x11::{X11, lost, refused};
use crate::error::{PlatformError, PlatformResult};
use crate::input::{InputHooks, MouseEvent, MouseSink};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use sx_geometry::{Physical, Point};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask as DeviceMask, XIEventMask};
use x11rb::protocol::xproto::{
    ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, Window, WindowClass,
};

/// Where events go. The thread calls the sink while holding this lock, so nothing is delivered to a replaced or stopped sink
/// once `start` or `stop` has returned.
static SINK: Mutex<Option<MouseSink>> = Mutex::new(None);

/// The listening thread, `None` while no hook runs. The lock also serialises `start` and `stop`.
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// The thread and the invisible window it owns: a message to that window ends it.
struct Running {
    mailbox: Window,
    thread: JoinHandle<()>,
}

/// Locks `m`; a panic while it was held only means a sink panicked, the data is still valid.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The number the trait uses for a button of X11; `None` for the wheel, which X11 reports as buttons 4 to 7.
fn button(detail: u32) -> Option<u8> {
    match detail {
        1 => Some(1),
        // X11 counts the middle button before the right one
        2 => Some(3),
        3 => Some(2),
        4..=7 | 0 => None,
        // The side buttons count as "another button", as on macOS
        _ => Some(3),
    }
}

/// The trait's event of a raw one at `at`; `None` when it is not a mouse event of this hook.
fn mouse_event(event: &Event, at: Point<Physical>) -> Option<MouseEvent> {
    // The pointer moved
    if let Event::XinputRawMotion(_) = event {
        return Some(MouseEvent::Move(at));
    }
    // A button went down
    if let Event::XinputRawButtonPress(e) = event {
        return button(e.detail).map(|b| MouseEvent::Down(b, at));
    }
    // A button went up; every other event is not of this hook
    let Event::XinputRawButtonRelease(e) = event else {
        return None;
    };
    button(e.detail).map(|b| MouseEvent::Up(b, at))
}

/// Reads events until the mailbox gets a message or the server goes away.
fn listen(x: &X11, mailbox: Window) {
    // Blocks while the mouse rests
    while let Ok(event) = x.conn.wait_for_event() {
        // `stop` asked the thread to leave
        if matches!(&event, Event::ClientMessage(m) if m.window == mailbox) {
            return;
        }
        // Raw events carry movements, not positions: ask where the pointer is
        let Some(pointer) = x.conn.query_pointer(x.root).ok().and_then(|c| c.reply().ok()) else {
            return;
        };
        let at = Point::new(f64::from(pointer.root_x), f64::from(pointer.root_y));
        // Delivered under the lock (see `SINK`)
        if let (Some(event), Some(sink)) = (mouse_event(&event, at), lock(&SINK).as_ref()) {
            sink(event);
        }
    }
}

/// Subscribes to the raw events of all mice and starts the thread that reads them.
fn spawn() -> PlatformResult<Running> {
    let x = X11::connect()?;
    // The server wants to know which version the client speaks before it sends anything
    x.conn
        .xinput_xi_query_version(2, 2)
        .map_err(lost)?
        .reply()
        .map_err(refused)?;
    let mask = DeviceMask {
        deviceid: Device::ALL_MASTER.into(),
        mask: vec![XIEventMask::RAW_MOTION | XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_BUTTON_RELEASE],
    };
    x.conn
        .xinput_xi_select_events(x.root, &[mask])
        .map_err(lost)?
        .check()
        .map_err(refused)?;
    let mailbox = x
        .conn
        .generate_id()
        .map_err(|e| PlatformError::Io(format!("X11 id: {e}")))?;
    // Never shown: it only has an address
    x.conn
        .create_window(
            0,
            mailbox,
            x.root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new(),
        )
        .map_err(lost)?
        .check()
        .map_err(refused)?;
    let thread = std::thread::Builder::new()
        .name("sx-mouse-hook".to_owned())
        .spawn(move || listen(&x, mailbox))
        .map_err(|e| PlatformError::Io(format!("the mouse hook thread could not start: {e}")))?;
    Ok(Running { mailbox, thread })
}

impl InputHooks for LinuxPlatform {
    fn start(&self, sink: MouseSink) -> PlatformResult<()> {
        let mut running = lock(&RUNNING);
        // A thread that ended on its own (the server closed the connection) is replaced
        if running.as_ref().is_none_or(|r| r.thread.is_finished()) {
            *running = Some(spawn()?);
        }
        *lock(&SINK) = Some(sink);
        Ok(())
    }

    fn stop(&self) -> PlatformResult<()> {
        let mut running = lock(&RUNNING);
        // Waits for a delivery in progress; nothing is delivered after it
        *lock(&SINK) = None;
        // Never started, or already stopped: nothing more to do
        let Some(hook) = running.take() else {
            return Ok(());
        };
        // A thread that already ended needs no message
        if !hook.thread.is_finished() {
            let x = X11::shared()?;
            let message = ClientMessageEvent::new(32, hook.mailbox, x.atoms.UTF8_STRING, [0u32; 5]);
            // Without a mask the event goes to the client that created the window: the thread
            x.conn
                .send_event(false, hook.mailbox, EventMask::NO_EVENT, message)
                .map_err(lost)?;
            x.sync()?;
        }
        // A thread that panicked has nothing more to tear down
        let _ = hook.thread.join();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::button;

    /// Covers: [F-INPUT-HOOKS-CONTRACT] X11's left, middle and right become 1, 3 and 2; the wheel is no button.
    #[test]
    fn buttons_map_to_one_two_and_three() {
        assert_eq!([1, 2, 3].map(button), [Some(1), Some(3), Some(2)]);
        assert_eq!([4, 5, 6, 7].map(button), [None; 4]);
        assert_eq!([8, 9].map(button), [Some(3); 2]);
    }
}
