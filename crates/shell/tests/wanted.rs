//! What keeps the UI stack up (plan v7 card U7-06): an open recorder bar or scrolling window is a window that is wanted.
//!
//! Spec: card U7-06, step 1 ("active recording/scrolling = wanted"; test `a_recording_keeps_the_ui_up`; break-it "ignore wanted →
//! red"): while one of these windows is open the shell says another window is wanted, so the lifecycle never tears the stack down
//! under a recording; when the window is closed it says no window is wanted.
//! Run: `cargo test -p sx-shell --test wanted`.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use eframe::egui;
use support::{harness, shell};
use sx_kernel::scheduler::FakeClock;
use sx_shell::ViewportKind;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};

/// A window content that draws a label.
struct Plain;

impl WindowContent for Plain {
    fn show(&mut self, ui: &mut egui::Ui, _cx: &mut WindowCx<'_>) {
        ui.label("content");
    }
}

/// Covers: [U7-06] an open recorder bar or scrolling window keeps the stack wanted; a closed one does not.
#[test]
fn a_recording_keeps_the_ui_up() {
    let clock = FakeClock::new();
    let mut h = harness(&clock);
    h.run();
    // Both windows have content, so they can open
    for kind in [ViewportKind::RecorderBar, ViewportKind::ScrollingCapture] {
        shell(&mut h)
            .windows_mut()
            .register(kind, Box::new(Plain))
            .expect("register");
    }
    h.run();
    // 1. Only the main window: nothing else is wanted
    assert!(
        !shell(&mut h).other_window_wanted(),
        "a window is wanted with only the main window"
    );
    // 2. Each of the two windows, open, is wanted; closed again, it is not
    for kind in [ViewportKind::RecorderBar, ViewportKind::ScrollingCapture] {
        shell(&mut h).push_intent(Intent::OpenViewport(kind));
        h.run();
        assert!(
            shell(&mut h).other_window_wanted(),
            "{kind:?} is open and not wanted"
        );
        shell(&mut h).push_intent(Intent::CloseViewport(kind));
        h.run();
        assert!(
            !shell(&mut h).other_window_wanted(),
            "{kind:?} is closed and still wanted"
        );
    }
}
