//! A window that has been closed for a minute is told to let go of what it holds (plan v6 card L5).
//!
//! Spec: card L5: "60 s after a window closes, `Shell::logic` calls `on_release` on its content: textures and decoded images are
//! dropped, the URIs it owns in `ThumbCache` are forgotten. State that the user would miss (form fields) stays." Test first:
//! "`a_window_closed_for_60_s_is_told_to_release` (fake clock; red: never called)".
//! Run: `cargo test -p sx-shell --test release`.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use eframe::egui;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use support::{harness, shell};
use sx_kernel::scheduler::FakeClock;
use sx_shell::ViewportKind;
use sx_shell::intents::Intent;
use sx_shell::viewports::IDLE_RELEASE;
use sx_shell::windows::{WindowContent, WindowCx};

/// A window content that counts how often it is drawn and how often it is told to release.
struct Counting {
    draws: Arc<AtomicUsize>,
    releases: Arc<AtomicUsize>,
}

impl WindowContent for Counting {
    fn show(&mut self, ui: &mut egui::Ui, _cx: &mut WindowCx<'_>) {
        self.draws.fetch_add(1, Ordering::SeqCst);
        ui.label("content");
    }

    fn on_release(&mut self, _ctx: &egui::Context) {
        self.releases.fetch_add(1, Ordering::SeqCst);
    }
}

/// Covers: [L5-1] a window closed for 60 s is told to release, once; one closed for less is not; one that is open is not.
#[test]
fn a_window_closed_for_60_s_is_told_to_release() {
    let clock = FakeClock::new();
    let mut h = harness(&clock);
    let (draws, releases) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    h.run();
    shell(&mut h)
        .windows_mut()
        .register(
            ViewportKind::Viewer,
            Box::new(Counting {
                draws: draws.clone(),
                releases: releases.clone(),
            }),
        )
        .expect("register");
    // Open, drawn, closed
    shell(&mut h).push_intent(Intent::OpenViewport(ViewportKind::Viewer));
    h.run();
    assert!(draws.load(Ordering::SeqCst) > 0);
    shell(&mut h).push_intent(Intent::CloseViewport(ViewportKind::Viewer));
    h.run();
    // Just short of the minute: nothing is released
    clock.advance(IDLE_RELEASE - Duration::from_millis(1));
    h.run();
    assert_eq!(
        releases.load(Ordering::SeqCst),
        0,
        "released before the minute was over"
    );
    // The minute is over: the content is told, once
    clock.advance(Duration::from_millis(1));
    h.run();
    assert_eq!(
        releases.load(Ordering::SeqCst),
        1,
        "not told after a minute closed"
    );
    clock.advance(Duration::from_secs(120));
    h.run();
    assert_eq!(
        releases.load(Ordering::SeqCst),
        1,
        "told again with no new closing"
    );
}

/// Covers: [L5-1] a window that was opened again within the minute is not released.
#[test]
fn a_window_opened_again_in_time_is_not_released() {
    let clock = FakeClock::new();
    let mut h = harness(&clock);
    let (draws, releases) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    h.run();
    shell(&mut h)
        .windows_mut()
        .register(
            ViewportKind::Viewer,
            Box::new(Counting {
                draws,
                releases: releases.clone(),
            }),
        )
        .expect("register");
    // Open, drawn once, then closed
    shell(&mut h).push_intent(Intent::OpenViewport(ViewportKind::Viewer));
    h.run();
    shell(&mut h).push_intent(Intent::CloseViewport(ViewportKind::Viewer));
    h.run();
    // Back after 30 s, then a long time open: the minute never completes while the window is open
    clock.advance(Duration::from_secs(30));
    shell(&mut h).push_intent(Intent::OpenViewport(ViewportKind::Viewer));
    h.run();
    clock.advance(Duration::from_secs(300));
    h.run();
    assert_eq!(releases.load(Ordering::SeqCst), 0, "an open window was released");
}

/// One frame of the shell at egui time `time`; the delay egui reports for it (what the OS loop obeys).
fn frame_delay(ctx: &egui::Context, shell: &mut sx_shell::Shell, time: f64) -> Duration {
    let input = egui::RawInput {
        time: Some(time),
        ..egui::RawInput::default()
    };
    let output = ctx.run_ui(input, |ui| shell.ui_frame(ui));
    let delay = output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::MAX, |root| root.repaint_delay);
    // Nothing paints here, so the texture uploads have no consumer
    output.drop_without_applying_deltas();
    delay
}

/// Covers: [L5-3] an idle shell wakes itself when a closed window is due: it asks for one frame at the minute, and after the
/// release it asks for nothing (without the wake-up an idle app, which draws no frames, would never run the release).
#[test]
fn the_shell_wakes_up_when_a_closed_window_is_due() {
    let ctx = egui::Context::default();
    let clock = FakeClock::new();
    let mut shell = support::shell_with(&ctx, &clock);
    shell
        .windows_mut()
        .register(
            ViewportKind::Viewer,
            Box::new(Counting {
                draws: Arc::new(AtomicUsize::new(0)),
                releases: Arc::new(AtomicUsize::new(0)),
            }),
        )
        .expect("register");
    // The window opens and closes; the frames settle fonts and layout first
    shell.push_intent(Intent::OpenViewport(ViewportKind::Viewer));
    // Ten frames at 60 a second
    for step in 0..10 {
        frame_delay(&ctx, &mut shell, f64::from(step) / 60.0);
    }
    shell.push_intent(Intent::CloseViewport(ViewportKind::Viewer));
    let mut delay = Duration::ZERO;
    // The frames after the close settle until only the wish for the release is left
    for step in 10..20 {
        delay = frame_delay(&ctx, &mut shell, f64::from(step) / 60.0);
    }
    assert!(
        delay <= IDLE_RELEASE && delay >= IDLE_RELEASE - Duration::from_secs(1),
        "a closed window is due in a minute, the shell asked for a frame after {delay:?}"
    );
    // The minute passes; the frame it asked for releases the window, and then nothing is wanted
    clock.advance(IDLE_RELEASE);
    // Ten more frames, the first of them the one the shell asked for
    for step in 20..30 {
        delay = frame_delay(&ctx, &mut shell, f64::from(step) / 60.0);
    }
    assert_eq!(delay, Duration::MAX, "after the release");
}
