//! When the event loop wakes and which window redraws (plan v7 card K7-08, step a): a table with no OS in it.
//!
//! Spec (card K7-08, tests): "`plan_wake` table (no deadline → Wait; +33 ms → WaitUntil; two → earlier; past → one Poll);
//! `a_second_window_does_not_redraw_the_first`". eframe's rule it mirrors (`check_redraw_requests`): a window whose repaint time
//! has come is asked to redraw and removed from the table; the loop sleeps until the earliest time left.
//!
//! Covers: [CC-1] [RQ-08] the frame loop sleeps when nothing is due.

use std::time::{Duration, Instant};
use sx_ui_host::plan::{HeldState, Plan, Wake};

/// A viewport id of the tests (the host uses egui's `ViewportId`; the plan is generic over the key).
type Win = u32;

/// `plan_wake`: no request leaves the loop asleep; one in the future is a timed sleep; the earliest of two wins; one that is
/// already due is a single poll, however many are due.
#[test]
fn plan_wake_table() {
    let now = Instant::now();
    let after = |ms: u64| now + Duration::from_millis(ms);
    let mut plan = Plan::<Win>::default();
    // No deadline: sleep until an event
    assert_eq!(plan.wake(now), Wake::Wait);
    // One 33 ms ahead: sleep until then
    plan.request(1, after(33));
    assert_eq!(plan.wake(now), Wake::WaitUntil(after(33)));
    // A second, earlier one wins; a later one does not change it
    plan.request(2, after(10));
    plan.request(3, after(500));
    assert_eq!(plan.wake(now), Wake::WaitUntil(after(10)));
    // Past deadlines (two of them): one poll, not two
    let mut due = Plan::<Win>::default();
    due.request(1, after(0));
    due.request(2, now - Duration::from_millis(5));
    assert_eq!(due.wake(now), Wake::Poll);
}

/// A window asks for its own next frame: the other window is neither redrawn nor woken by it, and a window that was redrawn is
/// not asked again until it asks again.
#[test]
fn a_second_window_does_not_redraw_the_first() {
    let now = Instant::now();
    let mut plan = Plan::<Win>::default();
    // Window 1 wants a frame in 100 ms, window 2 right now
    plan.request(1, now + Duration::from_millis(100));
    plan.request(2, now);
    // Only window 2 is due
    assert_eq!(plan.take_due(now), vec![2]);
    // Window 1 still waits for its own time
    assert_eq!(plan.wake(now), Wake::WaitUntil(now + Duration::from_millis(100)));
    // Nothing is due again until someone asks
    assert_eq!(plan.take_due(now), Vec::<Win>::new());
    // Window 1's time comes: it alone is due, once
    assert_eq!(plan.take_due(now + Duration::from_millis(100)), vec![1]);
    assert_eq!(plan.wake(now + Duration::from_millis(100)), Wake::Wait);
}

/// A new request of a window replaces its earlier one only when it is sooner (eframe keeps the earliest time of a window).
#[test]
fn a_window_keeps_its_earliest_request() {
    let now = Instant::now();
    let mut plan = Plan::<Win>::default();
    plan.request(1, now + Duration::from_millis(50));
    // A later request does not push the frame back
    plan.request(1, now + Duration::from_millis(200));
    assert_eq!(plan.wake(now), Wake::WaitUntil(now + Duration::from_millis(50)));
    // A window that is gone leaves the table
    plan.forget(1);
    assert_eq!(plan.wake(now), Wake::Wait);
}

/// Covers: [FS-16] a window that is placed and then shown gets its place again after it is shown (X11 forgets the first), once; a
/// window that is on the screen is left alone.
#[test]
fn a_position_set_while_hidden_follows_the_show_command() {
    use egui::ViewportCommand::{OuterPosition, Visible};
    let (a, b) = (egui::pos2(870.0, 722.0), egui::pos2(5.0, 6.0));
    let mut held = HeldState::default();
    // The same batch, as a notification does; the last of two places counts
    let sent = vec![OuterPosition(b), OuterPosition(a), Visible(true)];
    assert_eq!(
        held.repeat_when_shown(true, sent),
        [
            OuterPosition(b),
            OuterPosition(a),
            Visible(true),
            OuterPosition(a)
        ]
    );
    // Hidden and shown again without a new place: it stays where it is
    let sent = vec![Visible(false), Visible(true)];
    assert_eq!(held.repeat_when_shown(false, sent.clone()), sent);
    // Placed in one batch, shown in a later one
    assert_eq!(
        held.repeat_when_shown(true, vec![OuterPosition(b)]),
        [OuterPosition(b)]
    );
    assert_eq!(
        held.repeat_when_shown(true, vec![Visible(true)]),
        [Visible(true), OuterPosition(b)]
    );
    // A visible window moves as asked
    let sent = vec![OuterPosition(a)];
    assert_eq!(held.repeat_when_shown(false, sent.clone()), sent);
}

/// Covers: [FS-16] a window made to stay above the others is told so again every time it is shown (X11 forgets that too); a level
/// chosen later replaces the first, and an ordinary window gets no extra command.
#[test]
fn a_window_above_the_others_is_above_them_after_each_show() {
    use egui::ViewportCommand::{Visible, WindowLevel};
    use egui::WindowLevel::{AlwaysOnTop, Normal};
    let show = || vec![Visible(true)];
    let mut held = HeldState::with_level(Some(AlwaysOnTop));
    // The first show and one after the window was hidden
    for _ in 0..2 {
        assert_eq!(
            held.repeat_when_shown(true, show()),
            [Visible(true), WindowLevel(AlwaysOnTop)]
        );
    }
    // The user takes the pin off
    held.repeat_when_shown(false, vec![WindowLevel(Normal)]);
    assert_eq!(held.repeat_when_shown(true, show()), show());
    assert_eq!(HeldState::default().repeat_when_shown(true, show()), show());
}

/// Covers: [C2] Linux tells an empty title for every window; the app compares it with the title it wants, so without the one that was
/// set last it would set the title again on every frame and never stop drawing
#[test]
fn the_title_that_was_set_last_is_told_when_the_system_tells_none() {
    let title = |text: &str| vec![egui::ViewportCommand::Title(text.into())];
    let mut held = HeldState::default();
    // Nothing was set: the answer of the system stays
    assert_eq!(held.title(Some(String::new())), Some(String::new()));
    held.set_title(Some("History".into()));
    assert_eq!(held.title(Some(String::new())), Some("History".into()));
    // A later title is passed on to the window and remembered
    assert_eq!(
        held.repeat_when_shown(false, title("History (3)")),
        title("History (3)")
    );
    assert_eq!(held.title(Some(String::new())), Some("History (3)".into()));
    // A title the system does tell wins
    assert_eq!(held.title(Some("Real".into())), Some("Real".into()));
}
