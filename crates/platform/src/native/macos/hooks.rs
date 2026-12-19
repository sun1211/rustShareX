//! `InputHooks` on macOS: a listen-only CoreGraphics event tap that delivers the global mouse events (D5).
//!
//! Original: `LowLevelMouseHook` (`SetWindowsHookEx(WH_MOUSE_LL)`). `$TS mouse-highlighter-host.ts` reads the pointer
//! position and the three buttons; this hook delivers the same facts as events.
//! The tap lives on its own thread with its own run loop. Creating a tap without the Input Monitoring grant makes
//! macOS prompt, so `start` only preflights (`CGPreflightListenEventAccess`, never the request function) and answers
//! `Permission` when the grant is missing; asking for it belongs to the permissions screen.

use super::MacPlatform;
use super::support::{Screen, screen_at_point, screens};
use crate::error::{PlatformError, PlatformResult};
use crate::input::{InputHooks, MouseEvent, MouseSink};
use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, CFRunLoopRunResult, kCFRunLoopDefaultMode};
use objc2_core_graphics::{
    CGEvent, CGEventMask, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy,
    CGEventType, CGPreflightListenEventAccess,
};
use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use sx_geometry::{Physical, Point};

/// How long the display table of the tap thread is trusted (displays change rarely; a move happens a thousand times
/// a second).
const SCREENS_TTL: Duration = Duration::from_secs(1);

/// The event types the tap listens to: moves (with or without a button held) and the three buttons.
const LISTENED: [CGEventType; 10] = [
    CGEventType::MouseMoved,
    CGEventType::LeftMouseDragged,
    CGEventType::RightMouseDragged,
    CGEventType::OtherMouseDragged,
    CGEventType::LeftMouseDown,
    CGEventType::LeftMouseUp,
    CGEventType::RightMouseDown,
    CGEventType::RightMouseUp,
    CGEventType::OtherMouseDown,
    CGEventType::OtherMouseUp,
];

/// The event mask of [`LISTENED`]: bit `n` stands for event type `n`.
fn listened_mask() -> CGEventMask {
    LISTENED.iter().fold(0, |mask, kind| mask | (1_u64 << kind.0))
}

/// The mouse event of a CoreGraphics event type at `at` (physical pixels), `None` for any type that is not a mouse
/// move or button. Buttons follow `MouseEvent`: 1 left, 2 right, 3 middle (every "other" button).
fn mouse_event(kind: CGEventType, at: Point<Physical>) -> Option<MouseEvent> {
    let event = match kind {
        // Moving is a move whether or not a button is held (a drag)
        CGEventType::MouseMoved
        | CGEventType::LeftMouseDragged
        | CGEventType::RightMouseDragged
        | CGEventType::OtherMouseDragged => MouseEvent::Move(at),
        CGEventType::LeftMouseDown => MouseEvent::Down(1, at),
        CGEventType::LeftMouseUp => MouseEvent::Up(1, at),
        CGEventType::RightMouseDown => MouseEvent::Down(2, at),
        CGEventType::RightMouseUp => MouseEvent::Up(2, at),
        CGEventType::OtherMouseDown => MouseEvent::Down(3, at),
        CGEventType::OtherMouseUp => MouseEvent::Up(3, at),
        // Keys, scrolling, tablets and the tap's own notices are not mouse events of this hook
        _ => return None,
    };
    Some(event)
}

/// Locks `m`; a panic while it was held only means a sink panicked, the data (a sink or a handle) is still valid.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where events go. The tap thread calls the sink while holding this lock, so `start` and `stop` wait for a delivery
/// in progress and nothing is delivered to a replaced or stopped sink once they have returned. A sink must therefore
/// only post to the inbox (the trait says so): one that calls back into the hook would wait for itself.
static SINK: Mutex<Option<MouseSink>> = Mutex::new(None);

/// The tap thread of this process, `None` while no hook runs. The lock also serialises `start` and `stop`.
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// A run loop that another thread may stop.
struct RunLoopHandle(CFRetained<CFRunLoop>);

// SAFETY: Apple documents `CFRunLoopStop` and `CFRunLoopWakeUp` as callable from any thread; they are the only calls
// made through this handle outside the thread that owns the loop.
unsafe impl Send for RunLoopHandle {}

/// The thread that owns the tap and how to end it.
struct Running {
    /// The thread's run loop, to wake it when `stop` asks it to leave.
    run_loop: RunLoopHandle,
    /// Set by `stop`; the thread leaves its loop when it sees it.
    stop: Arc<AtomicBool>,
    /// The thread, joined by `stop` so the tap is gone when `stop` returns.
    thread: JoinHandle<()>,
}

impl Running {
    /// Ends the thread and waits until its tap is torn down.
    fn shut_down(self) {
        self.stop.store(true, Ordering::Release);
        // Keep waking the loop until the thread has left it: CFRunLoopStop does nothing while the loop is not yet
        // running, so a single call right after `start` could be lost
        while !self.thread.is_finished() {
            self.run_loop.0.stop();
            self.run_loop.0.wake_up();
            std::thread::sleep(Duration::from_millis(2));
        }
        // A thread that panicked has nothing more to tear down
        let _ = self.thread.join();
    }
}

thread_local! {
    /// The tap of this thread, so its callback can switch it on again when the OS disables it.
    static TAP: RefCell<Option<CFRetained<CFMachPort>>> = const { RefCell::new(None) };
    /// The displays and when they were read, for the points → physical conversion of every event.
    static SCREENS: RefCell<Option<(Instant, Vec<Screen>)>> = const { RefCell::new(None) };
}

/// The physical position of a point in the global (points) space, through the display under it, as `cursor.rs` does;
/// `None` when the displays cannot be read.
fn physical_position(x: f64, y: f64) -> Option<Point<Physical>> {
    SCREENS.with(|cell| {
        let mut cached = cell.borrow_mut();
        // Read the displays again when the table is missing or older than the TTL (a failed read is retried at once)
        if cached
            .as_ref()
            .is_none_or(|(read, _)| read.elapsed() > SCREENS_TTL)
        {
            *cached = screens().ok().map(|all| (Instant::now(), all));
        }
        let (_, all) = cached.as_ref()?;
        // The display under the pointer fixes the scale and the physical position
        let screen = screen_at_point(all, x, y)?;
        Some(screen.to_physical(x, y))
    })
}

/// Handles one event of the tap: re-enables a disabled tap, or converts and delivers a mouse event.
fn deliver(kind: CGEventType, event: &CGEvent) {
    // The OS switches a tap off when its callback was too slow or on some input: switch it back on, or the hook would
    // fall silent without anyone noticing
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        TAP.with(|tap| {
            // The tap is stored right after creation, before the loop runs
            if let Some(tap) = tap.borrow().as_ref() {
                CGEvent::tap_enable(tap, true);
            }
        });
        // A notice carries no mouse data
        return;
    }
    // The pointer is in points of the global space; the contract speaks physical pixels
    let at = CGEvent::location(Some(event));
    // Without a readable display layout the event cannot be placed, so it is dropped
    let Some(position) = physical_position(at.x, at.y) else {
        return;
    };
    // Only the mouse types map; the mask lets nothing else in
    let Some(mouse) = mouse_event(kind, position) else {
        return;
    };
    // The sink runs under the lock so `start` and `stop` can wait for it
    if let Some(sink) = lock(&SINK).as_ref() {
        sink(mouse);
    }
}

/// The callback of the tap, called by CoreGraphics on the tap thread for every event of the mask.
///
/// # Safety
/// Only passed to `CGEventTapCreate`, which calls it with a live event.
unsafe extern "C-unwind" fn on_event(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _user_info: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: CoreGraphics passes a live event that stays valid until the callback returns.
    let borrowed = unsafe { event.as_ref() };
    // A panicking sink must not unwind into CoreGraphics' frames (that would abort the process)
    let _ = catch_unwind(AssertUnwindSafe(|| deliver(kind, borrowed)));
    // A listen-only tap cannot change the event, but still returns it
    event.as_ptr()
}

/// The body of the tap thread: creates the tap, tells `start` how it went, then runs the loop until `stop` asks.
fn tap_thread(stop: &AtomicBool, ready: &Sender<PlatformResult<RunLoopHandle>>) {
    // SAFETY: `on_event` has the signature of `CGEventTapCallBack` and never unwinds; `user_info` is null and unused.
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            listened_mask(),
            Some(on_event),
            std::ptr::null_mut(),
        )
    };
    // The OS refused the tap (the grant was withdrawn since the preflight, or there is no window server session)
    let Some(tap) = tap else {
        let _ = ready.send(Err(PlatformError::Io(
            "the mouse event tap could not be created".into(),
        )));
        // Nothing was built, so there is nothing to tear down
        return;
    };
    let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0);
    let run_loop = CFRunLoop::current();
    // Without a run-loop source the tap would never be heard
    let (Some(source), Some(run_loop)) = (source, run_loop) else {
        let _ = ready.send(Err(PlatformError::Io(
            "the mouse event tap has no run loop".into(),
        )));
        // The tap is dropped unused
        return;
    };
    // SAFETY: reading the extern static `kCFRunLoopDefaultMode`, which CoreFoundation initialises at load time.
    let mode = unsafe { kCFRunLoopDefaultMode };
    run_loop.add_source(Some(&source), mode);
    TAP.with(|slot| *slot.borrow_mut() = Some(tap.clone()));
    // The tap is live from here on; `start` may return
    let _ = ready.send(Ok(RunLoopHandle(run_loop)));
    // Until `stop` asks to leave
    while !stop.load(Ordering::Acquire) {
        // A minute per round at most; `CFRunLoopStop` ends a round at once
        let result = CFRunLoop::run_in_mode(mode, 60.0, false);
        // No source left (the OS removed the tap): nothing more will come, so leave instead of spinning
        if result == CFRunLoopRunResult::Finished {
            break;
        }
    }
    // Teardown on the thread that built the tap: no more events, no more sources, no cached display table
    tap.invalidate();
    TAP.with(|slot| *slot.borrow_mut() = None);
    SCREENS.with(|slot| *slot.borrow_mut() = None);
}

/// Starts the tap thread and waits until its tap exists (or failed).
fn spawn_tap() -> PlatformResult<Running> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = channel();
    let thread_stop = Arc::clone(&stop);
    let thread = std::thread::Builder::new()
        .name("sx-mouse-tap".to_owned())
        .spawn(move || tap_thread(&thread_stop, &ready_tx))
        .map_err(|e| PlatformError::Io(format!("the mouse hook thread could not start: {e}")))?;
    // The thread always answers once; no answer means it died first
    match ready_rx.recv() {
        Ok(Ok(run_loop)) => Ok(Running {
            run_loop,
            stop,
            thread,
        }),
        Ok(Err(error)) => {
            // The thread has already returned; reap it
            let _ = thread.join();
            Err(error)
        }
        Err(_) => {
            let _ = thread.join();
            Err(PlatformError::Io(
                "the mouse hook thread ended before it was ready".into(),
            ))
        }
    }
}

impl InputHooks for MacPlatform {
    fn start(&self, sink: MouseSink) -> PlatformResult<()> {
        let mut running = lock(&RUNNING);
        // A thread that left its loop on its own (the OS removed the tap) is not running: reap it and start afresh
        if let Some(dead) = running.take_if(|r| r.thread.is_finished()) {
            dead.shut_down();
        }
        // A running tap only gets the new sink; the old one hears nothing once this returns
        if running.is_some() {
            *lock(&SINK) = Some(sink);
            return Ok(());
        }
        // Creating a tap without the grant would prompt: preflight first, and never request it here
        if !CGPreflightListenEventAccess() {
            return Err(PlatformError::Permission("input-monitoring".into()));
        }
        // The sink is in place before the tap exists, so no event after `start` returns is lost
        *lock(&SINK) = Some(sink);
        // Start the thread and wait for its answer
        match spawn_tap() {
            Ok(thread) => {
                *running = Some(thread);
                Ok(())
            }
            Err(error) => {
                // A failed start leaves no sink behind
                *lock(&SINK) = None;
                Err(error)
            }
        }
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

    /// A point the mapping must carry into the event unchanged.
    const AT: Point<Physical> = Point::new(120.0, 45.0);

    /// Covers: [Z2-d] a sink that panics does not unwind out of the tap callback: `on_event` catches it, so CoreGraphics' frames
    /// are never unwound through (plan v6 card Z2 (d): under `panic = "abort"` the same panic ends the process, which is why
    /// the card measures that variant and does not adopt it, decision D3).
    #[test]
    fn a_panicking_sink_does_not_unwind_out_of_the_callback() {
        use objc2_core_foundation::CGPoint;
        use objc2_core_graphics::CGMouseButton;
        use std::sync::atomic::AtomicUsize;
        // A move event made in memory: making one needs no grant and no tap
        let event = CGEvent::new_mouse_event(
            None,
            CGEventType::MouseMoved,
            CGPoint::new(10.0, 10.0),
            CGMouseButton::Left,
        )
        .expect("an event");
        let called = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&called);
        // The sink counts the call and then fails
        *lock(&SINK) = Some(Box::new(move |_event| {
            seen.fetch_add(1, Ordering::SeqCst);
            panic!("a sink that fails");
        }));
        // SAFETY: the event is live for the call, as CoreGraphics guarantees for the real callback
        let returned = unsafe {
            on_event(
                std::ptr::null_mut(),
                CGEventType::MouseMoved,
                NonNull::from(&*event),
                std::ptr::null_mut(),
            )
        };
        *lock(&SINK) = None;
        // The panic was inside the callback, it came back with the event, and the sink did run (a layout was found)
        assert_eq!(returned, NonNull::from(&*event).as_ptr());
        assert_eq!(
            called.load(Ordering::SeqCst),
            1,
            "the sink did not run: no display layout in this session"
        );
    }

    /// Covers: [D5][F-INPUT-HOOKS-CONTRACT] `MouseEvent` buttons (`crates/platform/src/input.rs:51`: "1 left, 2 right,
    /// 3 middle"): each button's down and up event maps to its number, at the given position.
    #[test]
    fn buttons_map_to_one_two_and_three() {
        // Pairs of (down type, up type, button number) written from the trait's documentation
        let buttons = [
            (CGEventType::LeftMouseDown, CGEventType::LeftMouseUp, 1_u8),
            (CGEventType::RightMouseDown, CGEventType::RightMouseUp, 2),
            (CGEventType::OtherMouseDown, CGEventType::OtherMouseUp, 3),
        ];
        // Each button gives a Down and an Up carrying its number and the position
        for (down, up, number) in buttons {
            assert_eq!(
                mouse_event(down, AT),
                Some(MouseEvent::Down(number, AT)),
                "down {number}"
            );
            assert_eq!(
                mouse_event(up, AT),
                Some(MouseEvent::Up(number, AT)),
                "up {number}"
            );
        }
    }

    /// Covers: [D5][F-INPUT-HOOKS-CONTRACT] a move with no button, and a drag with the left, right or another button
    /// held, are all `Move` at the given position.
    #[test]
    fn moves_and_drags_are_moves() {
        // The four move-like types
        for kind in [
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDragged,
            CGEventType::RightMouseDragged,
            CGEventType::OtherMouseDragged,
        ] {
            assert_eq!(mouse_event(kind, AT), Some(MouseEvent::Move(AT)), "{kind:?}");
        }
    }

    /// Covers: [D5][F-INPUT-HOOKS-CONTRACT] an event type that is not a mouse move or button is ignored: keys, scroll,
    /// tablet, the null type, the tap's own notices and a type nobody defined.
    #[test]
    fn other_event_types_are_ignored() {
        // Types of CGEventTypes.h that are not mouse moves or buttons, plus a made-up one
        for kind in [
            CGEventType::Null,
            CGEventType::KeyDown,
            CGEventType::KeyUp,
            CGEventType::FlagsChanged,
            CGEventType::ScrollWheel,
            CGEventType::TabletPointer,
            CGEventType::TabletProximity,
            CGEventType::TapDisabledByTimeout,
            CGEventType::TapDisabledByUserInput,
            CGEventType(8),
            CGEventType(99),
        ] {
            assert_eq!(mouse_event(kind, AT), None, "{kind:?}");
        }
    }

    /// Covers: [D5][F-INPUT-HOOKS-CONTRACT] the tap's mask listens to exactly the types the mapping understands: a
    /// type in the mask that maps to nothing would be dropped, and a mapped type outside the mask would never arrive.
    #[test]
    fn the_mask_holds_exactly_the_mapped_types() {
        let mask = listened_mask();
        // Every event type the CoreGraphics header defines is below 32
        for number in 0_u32..32 {
            let in_mask = mask >> number & 1 == 1;
            let mapped = mouse_event(CGEventType(number), AT).is_some();
            assert_eq!(in_mask, mapped, "event type {number}");
        }
        // The ten mouse types of the spec: moves 5, left 1 2 6, right 3 4 7, other 25 26 27
        let expected: u64 = [1, 2, 3, 4, 5, 6, 7, 25, 26, 27]
            .iter()
            .fold(0, |m, n| m | 1_u64 << n);
        assert_eq!(mask, expected);
    }
}
