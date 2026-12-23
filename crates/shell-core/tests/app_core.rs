//! The app's window and tray policy runs with no UI at all (plan v7 card K7-07, steps 2 to 4): `AppCore` decides when the main
//! window is shown and hidden, what a tray click does and when the overlay is wanted, and hands the UI `UiRequest`s. Nothing
//! below draws; this crate has no egui in its tree.
//!
//! Covers: [CC-2] [S-SHELL-01] the app split into a core and a drawing part.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;
use sx_contracts::jobs::JobKind;
use sx_kernel::scheduler::FakeClock;
use sx_menu_model::{CloseSettings, TraySettings};
use sx_shell_core::app_core::{AppCore, ClickStep, CloseStep, HintStep, ShowIntent, SilentStep, TrayClick};
use sx_shell_core::{UiRequest, ViewportKind};

/// The core over a clock the test moves; the main window starts on screen unless `hidden`.
fn app(clock: &Arc<FakeClock>, hidden: bool) -> AppCore {
    AppCore::new(ShowIntent::default(), clock.clone(), hidden)
}

/// The tray settings of a user who set a single click and a double click.
fn clicks(single: JobKind, double: JobKind) -> TraySettings {
    TraySettings {
        left_click: single,
        left_double_click: double,
        middle_click: JobKind::None,
    }
}

/// The close settings of a window with a tray icon.
fn tray_close(first_time: bool) -> CloseSettings {
    CloseSettings {
        show_tray: true,
        first_time_minimize_to_tray: first_time,
        exiting: false,
        tray_available: true,
    }
}

/// A second launch, a tray row and a tray click all say "show the window": the UI is asked once per change, not once per ask.
#[test]
fn asking_for_the_main_window_twice_emits_one_want_window() {
    let mut core = app(&Arc::new(FakeClock::new()), true);
    // Two asks before a frame, from two places
    core.show_intent().request();
    core.show_intent().request();
    // The window is visible from the moment the core decides to show it
    assert!(!core.show_intent().is_visible());
    assert_eq!(
        core.take_requests(false),
        vec![UiRequest::WantWindow(ViewportKind::Main)]
    );
    assert!(core.show_intent().is_visible());
    // The next frame has nothing to ask
    assert_eq!(core.take_requests(false), Vec::<UiRequest>::new());
}

/// A single click waits for a second one; the single action runs when the interval has passed, and only once. A job that is
/// the main window's own (`OpenMainWindow`) is a window request, never a job for the app.
#[test]
fn a_left_click_waits_out_the_double_click_interval_and_a_second_click_replaces_it() {
    let clock = Arc::new(FakeClock::new());
    let mut core = app(&clock, false);
    let settings = clicks(JobKind::RectangleRegion, JobKind::OpenMainWindow);
    // The first click waits the whole interval
    assert_eq!(
        core.click(TrayClick::Left, &settings),
        ClickStep::Wait(Duration::from_millis(500))
    );
    // Inside the interval the wait goes on with what is left of it
    clock.advance(Duration::from_millis(100));
    assert_eq!(core.click_wait(), ClickStep::Wait(Duration::from_millis(400)));
    // After it the single action runs once
    clock.advance(Duration::from_millis(400));
    assert_eq!(core.click_wait(), ClickStep::Job(JobKind::RectangleRegion));
    assert_eq!(core.click_wait(), ClickStep::Nothing);
    // A first click and then the OS's double click: the double action runs and the single one never does; it is the main
    // window's own, so it comes out as one window request and no job
    assert_eq!(
        core.click(TrayClick::Left, &settings),
        ClickStep::Wait(Duration::from_millis(500))
    );
    assert_eq!(core.click(TrayClick::Double, &settings), ClickStep::Nothing);
    assert_eq!(core.click_wait(), ClickStep::Nothing);
    assert_eq!(
        core.take_requests(false),
        vec![UiRequest::WantWindow(ViewportKind::Main)]
    );
}

/// The first close of the window gives the hint and keeps the window until the hint's window is open (or two seconds pass);
/// a close while it waits is cancelled; a close after the hint hides at once; a close while quitting goes through.
#[test]
fn the_first_close_gives_the_hint_and_hides_when_its_window_is_open() {
    let clock = Arc::new(FakeClock::new());
    let mut core = app(&clock, false);
    // The first close: the hint, and the flag is to be cleared; nothing is hidden yet
    assert_eq!(
        core.close_requested(&tray_close(true)),
        CloseStep::Hint {
            clear_first_time_flag: true
        }
    );
    assert_eq!(core.take_requests(false), Vec::<UiRequest>::new());
    // A second close while the hint waits is cancelled
    assert_eq!(core.close_requested(&tray_close(true)), CloseStep::Cancel);
    // The hint has no window yet: look again soon
    assert_eq!(core.hint_wait(false), HintStep::Again(Duration::from_millis(50)));
    // Its window is open: the main window hides
    assert_eq!(core.hint_wait(true), HintStep::Hide);
    assert_eq!(
        core.take_requests(false),
        vec![UiRequest::CloseWindow(ViewportKind::Main)]
    );
    assert!(!core.show_intent().is_visible());
    // A hint that never gets a window does not keep the window for ever
    let mut other = app(&clock, false);
    assert_eq!(
        other.close_requested(&tray_close(true)),
        CloseStep::Hint {
            clear_first_time_flag: true
        }
    );
    clock.advance(Duration::from_secs(2));
    assert_eq!(other.hint_wait(false), HintStep::Hide);
    // After the hint a close hides at once; while quitting it is let through
    assert_eq!(other.close_requested(&tray_close(false)), CloseStep::Hidden);
    let quitting = CloseSettings {
        exiting: true,
        ..tray_close(false)
    };
    assert_eq!(other.close_requested(&quitting), CloseStep::Pass);
}

/// A silent start hides the window after the second frame (the first is the one eframe shows it after), and only once.
#[test]
fn a_silent_start_hides_after_the_second_frame_once() {
    let mut core = app(&Arc::new(FakeClock::new()), true);
    // The window starts hidden: the single-instance receiver reads that
    assert!(!core.show_intent().is_visible());
    assert_eq!(core.silent_start(1), SilentStep::Again);
    assert_eq!(core.silent_start(2), SilentStep::Hide);
    assert_eq!(core.silent_start(3), SilentStep::Done);
    // A start that is not silent never hides
    let mut shown = app(&Arc::new(FakeClock::new()), false);
    assert!(shown.show_intent().is_visible());
    assert_eq!(shown.silent_start(2), SilentStep::Done);
}

/// The overlay windows are asked for when a capture wants a selection and asked to go when it is over: one request per change.
#[test]
fn the_overlay_is_asked_for_once_per_change() {
    let mut core = app(&Arc::new(FakeClock::new()), false);
    // Nothing wanted, nothing asked
    assert_eq!(core.take_requests(false), Vec::<UiRequest>::new());
    // Wanted: one request, and none while it stays wanted
    assert_eq!(core.take_requests(true), vec![UiRequest::ShowOverlay]);
    assert_eq!(core.take_requests(true), Vec::<UiRequest>::new());
    // Not wanted any more: one request to go away, and none after it
    assert_eq!(core.take_requests(false), vec![UiRequest::HideOverlay]);
    assert_eq!(core.take_requests(false), Vec::<UiRequest>::new());
}
