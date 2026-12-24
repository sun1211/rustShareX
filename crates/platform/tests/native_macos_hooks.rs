//! D5: the native macOS `Platform` has a real global mouse hook (a listen-only event tap), not `Unsupported`.
//!
//! Spec (cited per test): the `InputHooks` trait and `MouseEvent` (`crates/platform/src/input.rs:45-65`: `start`
//! "starts delivering events to `sink`; replaces an earlier sink", `stop` "stopping twice is fine", button 1 left, 2
//! right, 3 middle, positions in physical pixels), the generic suite `contract::input_hooks`
//! (`crates/platform/src/contract/input.rs:46`), the refusal error (`PlatformError::Permission`,
//! `crates/platform/src/error.rs`, as the macOS input synthesizer answers a missing Accessibility grant,
//! `crates/platform/src/native/macos/input.rs`), `$TS` `mouse-highlighter-host.ts` (the highlighter reads position and
//! the three buttons) and the original `LowLevelMouseHook`.
//! The tap needs the Input Monitoring grant. These tests never ask for it: they read the grant with the preflight
//! query (`PermissionInspector::status`, which never prompts) and prove the refusal path when it is missing and the real
//! behaviour when it is held; each test says on stderr which one ran. An implementation must therefore preflight
//! (`CGPreflightListenEventAccess`) before it creates the tap, because creating a tap without the grant prompts.
//! Needs a macOS desktop session. Run: `cargo test -p sx-platform --features native-tests --test native_macos_hooks`.
#![cfg(all(target_os = "macos", feature = "native-tests"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use sx_geometry::{Physical, Point};
use sx_platform::bundle::Platform;
use sx_platform::contract;
use sx_platform::error::PlatformError;
use sx_platform::fake::FakeInputHooks;
use sx_platform::input::{InputHooks, MouseEvent};
use sx_platform::native::platform::{NativeConfig, platform};
use sx_platform::permissions::{PermissionKind, PermissionStatus};

/// The bundle is built once: only one global hotkey manager can exist in a process.
static PLATFORM: OnceLock<Platform> = OnceLock::new();

/// The native macOS platform bundle.
fn bundle() -> &'static Platform {
    // The immutable bundle is cached (one hotkey manager per process, so it cannot be rebuilt per test)
    PLATFORM.get_or_init(|| {
        platform(&NativeConfig {
            user_name: "tester".to_owned(),
            secure_service: "ShareX-native-hooks-test".to_owned(),
            instance_id: "native-hooks-test".to_owned(),
            history_db: None,
            guard: None,
        })
        .expect("the macOS platform builds")
    })
}

/// The mouse hook of the native macOS platform bundle.
fn hooks() -> &'static dyn InputHooks {
    bundle().hooks.as_ref()
}

/// The hooks are one OS resource per process: the tests that start them take turns.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Takes the turn; a panicking test poisons the lock, which guards nothing but the OS, so carry on.
fn exclusive() -> std::sync::MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether this process holds `kind` (the preflight query, never a prompt).
fn granted(kind: PermissionKind) -> bool {
    bundle().permissions.status(kind).unwrap() == PermissionStatus::Granted
}

/// Says on stderr that a branch could not run here, like `native/macos/tests.rs` does.
fn skipped(what: &str) {
    eprintln!("NOT VERIFIED here: {what} (needs the permission this process lacks)");
}

/// Covers: [D5][F-INPUT-HOOKS-CONTRACT] `InputHooks::stop` (`crates/platform/src/input.rs:63`: "stopping twice is
/// fine") and the first line of `contract::input_hooks`: "stopping a hook that never started is fine". It needs no
/// permission and no event, so it is the one hook behaviour that runs on every machine.
#[test]
fn stopping_a_hook_that_never_started_is_fine_and_twice_is_fine() {
    let _turn = exclusive();
    // Never started: stop answers Ok (not the `Unsupported` of the placeholder backend), and so does a second stop
    hooks().stop().unwrap();
    hooks().stop().unwrap();
}

/// Covers: [D5][F-INPUT-HOOKS-CONTRACT] D5 (docs/plan/v3/06-parity-map-and-next-steps.md:610): "contract suites pass
/// natively". With the Input Monitoring grant the whole generic suite runs (start twice replaces the sink, stop twice,
/// restart). Without it `start` is refused with `Permission` (never `Unsupported`, never a silent `Ok`), delivers
/// nothing and leaves `stop` working.
#[test]
fn start_follows_the_input_monitoring_grant() {
    let _turn = exclusive();
    // Branch on the real Input Monitoring state (the preflight query, which never prompts)
    if granted(PermissionKind::InputMonitoring) {
        contract::input_hooks(hooks());
        return;
    }
    // The refusal path: no grant, so the tap cannot be created and the caller is told why
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let started = hooks().start(Box::new(move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    assert!(
        matches!(started, Err(PlatformError::Permission(_))),
        "start without the Input Monitoring grant must be Permission: {started:?}"
    );
    // A refused hook delivers nothing, and stopping it is still fine
    hooks().stop().unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 0, "a refused hook called its sink");
    skipped("the generic hook suite (start twice, restart)");
}

/// The pointer in points (the CoreGraphics global space, top-left origin) and in physical pixels, read now.
fn pointer() -> (CGPoint, Point<Physical>) {
    // A fresh event with no source carries the current pointer location
    let event = CGEvent::new(None).expect("a CGEvent");
    let points = CGEvent::location(Some(&event));
    // The cursor source converts that same position to physical pixels through the display under it
    let physical = bundle()
        .cursor
        .snapshot()
        .unwrap()
        .expect("the pointer is on a display")
        .position;
    (points, physical)
}

/// Posts a pointer-move event at `at` (points). The pointer is already there, so nothing moves on the screen.
fn post_move(at: CGPoint) {
    let event = CGEvent::new_mouse_event(None, CGEventType::MouseMoved, at, CGMouseButton::Left)
        .expect("a mouse-moved event");
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
}

/// Waits (at most 5 s) for a `Move` within one pixel of `expected`; other events (the real mouse) are skipped.
fn wait_for_move(
    rx: &std::sync::mpsc::Receiver<MouseEvent>,
    expected: Point<Physical>,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = Vec::new();
    // Until the wanted move arrives or the time is up
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        // The next event, or the end of the wait
        match rx.recv_timeout(left) {
            // The probe: the same position in physical pixels, within one pixel of rounding
            Ok(MouseEvent::Move(p)) if (p.x - expected.x).abs() <= 1.0 && (p.y - expected.y).abs() <= 1.0 => {
                // Found
                return Ok(());
            }
            // Anything else (a real pointer movement, a click) is not the probe
            Ok(other) => seen.push(other),
            // No more events will come (time is up or the sink is gone): say what was heard instead
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                // Not found
                return Err(format!("no Move near {expected:?} in 5 s; got {seen:?}"));
            }
        }
    }
}

/// Covers: [D5][F-INPUT-HOOKS-CONTRACT] `InputHooks` (`crates/platform/src/input.rs:55`): `start` delivers the events to
/// the sink in physical pixels, a second `start` replaces the first sink, and after `stop` nothing is delivered. The
/// probe is a pointer-move event posted at the pointer's own position, so nothing moves and nothing is clicked.
/// Needs both the Input Monitoring grant (to listen) and Accessibility (to post the probe).
#[test]
fn delivers_a_move_in_physical_pixels_to_the_newest_sink_until_stopped() {
    let _turn = exclusive();
    // Both grants are needed; without them the refusal path of the test above is all that can be proved
    if !(granted(PermissionKind::InputMonitoring) && granted(PermissionKind::Accessibility)) {
        skipped("event delivery (Input Monitoring and Accessibility)");
        return;
    }
    check_delivery(hooks());
}

/// The delivery checks on any hook: two sinks in turn, a probe move, then a stop and a second probe.
fn check_delivery(hook: &dyn InputHooks) {
    // 1. Two sinks in turn: the first must be replaced by the second
    let stopped = Arc::new(AtomicBool::new(false));
    let replaced = Arc::new(AtomicBool::new(false));
    let first_after_replace = Arc::new(AtomicUsize::new(0));
    let late_after_stop = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = channel();
    {
        let (replaced, first_after_replace) = (Arc::clone(&replaced), Arc::clone(&first_after_replace));
        hook.start(Box::new(move |_| {
            // The first sink may hear the real mouse until the second start has returned, never after
            if replaced.load(Ordering::SeqCst) {
                first_after_replace.fetch_add(1, Ordering::SeqCst);
            }
        }))
        .unwrap();
    }
    {
        let (stopped, late_after_stop) = (Arc::clone(&stopped), Arc::clone(&late_after_stop));
        hook.start(Box::new(move |event| {
            // After `stop` returned nothing may arrive
            if stopped.load(Ordering::SeqCst) {
                late_after_stop.fetch_add(1, Ordering::SeqCst);
            } else {
                // The sink only posts to a channel, as the trait requires
                let _ = tx.send(event);
            }
        }))
        .unwrap();
    }
    replaced.store(true, Ordering::SeqCst);
    // 2. A move at the pointer's position arrives as a `Move` at the same physical position
    let (points, physical) = pointer();
    post_move(points);
    let heard = wait_for_move(&rx, physical);
    // 3. Stop, then probe again: nothing may be delivered any more
    hook.stop().unwrap();
    stopped.store(true, Ordering::SeqCst);
    post_move(points);
    std::thread::sleep(Duration::from_millis(500));
    // The checks come after the cleanup so a failure leaves no hook running
    heard.unwrap();
    assert_eq!(
        first_after_replace.load(Ordering::SeqCst),
        0,
        "the replaced sink still got events"
    );
    assert_eq!(
        late_after_stop.load(Ordering::SeqCst),
        0,
        "events arrived after stop"
    );
}

/// Covers: control of the delivery test: the same wait, written against the fake hook, sees a move it is given, so a
/// red run of the native test is the implementation's, not the helper's.
#[test]
fn control_the_move_wait_sees_a_delivered_move() {
    let fake = FakeInputHooks::new();
    let (tx, rx) = channel();
    fake.start(Box::new(move |event| {
        let _ = tx.send(event);
    }))
    .unwrap();
    // A move at the expected place is seen, after another event the wait skips
    assert!(fake.inject(MouseEvent::Down(1, Point::new(9.0, 9.0))));
    assert!(fake.inject(MouseEvent::Move(Point::new(100.0, 50.0))));
    assert_eq!(wait_for_move(&rx, Point::new(100.0, 50.5)), Ok(()));
    // A move elsewhere is not the probe: with the sink gone the wait ends at once with what it saw
    assert!(fake.inject(MouseEvent::Move(Point::new(500.0, 500.0))));
    drop(fake);
    assert!(wait_for_move(&rx, Point::new(100.0, 50.0)).is_err());
}
