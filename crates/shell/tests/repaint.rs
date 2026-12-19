//! The shell asks for a frame only while something on screen moves (plan v6 card C2).
//!
//! Spec: card C2 test first: "an idle shell requests no repaint (a kittest harness runs 120 frames at a fixed step with no input;
//! the delay egui reports for each is `Duration::MAX`)", and progress "bars 100 ms (the bar moves visibly at 10 fps; the 16 ms
//! `PROGRESS_REPAINT` becomes a constant per use, not a global)". The delay a frame reports (`repaint_delay`) is what the OS loop
//! obeys: zero is "again now", `Duration::MAX` is "nothing wanted".
//! Run: `cargo test -p sx-shell --test repaint`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use eframe::egui::{self, Context};
use std::time::Duration;
use support::shell_with;
use sx_kernel::scheduler::FakeClock;
use sx_shell::Shell;

/// One frame of the shell at `time` seconds; the delay egui reports for it.
fn frame(ctx: &Context, shell: &mut Shell, time: f64) -> Duration {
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

/// Covers: [C2-1] a shell with nothing on screen that moves asks for no frame, frame after frame.
#[test]
fn an_idle_shell_requests_no_repaint() {
    let ctx = Context::default();
    let clock = FakeClock::new();
    let mut shell = shell_with(&ctx, &clock);
    // The first frames settle fonts and layout and may ask for more; after 10 of them nothing is asked in 110 more
    for step in 0..10 {
        frame(&ctx, &mut shell, f64::from(step) / 60.0);
    }
    // Frames of an idle shell, 60 a second of the fake clock
    for step in 10..120 {
        let delay = frame(&ctx, &mut shell, f64::from(step) / 60.0);
        assert_eq!(
            delay,
            Duration::MAX,
            "frame {step} of an idle shell asked for another after {delay:?}"
        );
    }
}

/// Covers: [C2-2] a running task's progress asks for a frame every 100 ms, not every 16 ms; when it ends the asking stops.
#[test]
fn progress_asks_every_100_ms_and_stops_when_it_ends() {
    let ctx = Context::default();
    let clock = FakeClock::new();
    let mut shell = shell_with(&ctx, &clock);
    // Frames of a shell with nothing running settle first
    for step in 0..10 {
        frame(&ctx, &mut shell, f64::from(step) / 60.0);
    }
    // A task starts: its bar moves
    let progress = shell.progress().start("Upload");
    // The new area fades in over a few frames of egui's own (about 80 ms), then the frames follow the 100 ms period
    let mut delay = Duration::ZERO;
    // The new area fades in over a few frames of egui's own (about 80 ms)
    for step in 0..12 {
        delay = frame(&ctx, &mut shell, 1.0 + f64::from(step) * 0.02);
    }
    assert_eq!(delay, Duration::from_millis(100), "while a task runs");
    // It ends: the shell prunes it and asks for nothing more once the window settles
    progress.finish();
    // The task has ended and the shell has pruned it: a few frames let egui's own pass finish
    for step in 0..6 {
        frame(&ctx, &mut shell, 1.1 + f64::from(step) / 60.0);
    }
    assert_eq!(
        frame(&ctx, &mut shell, 2.0),
        Duration::MAX,
        "after the task ended"
    );
}

/// Covers: [C2-2] a bar of unknown fraction still pulses with the time, and a known one is the plain colour.
#[test]
fn an_unknown_fraction_pulses_and_a_known_one_does_not() {
    use sx_shell::areas_view::get_progress_fill;
    let base = egui::Color32::from_rgb(40, 120, 220);
    // A known fraction is drawn as it is, at any time
    assert_eq!(get_progress_fill(base, Some(0.4), 0.0), base);
    assert_eq!(get_progress_fill(base, Some(0.4), 1.3), base);
    // An unknown one is full brightness where the cosine is 1 and 70 % where it is 0
    assert_eq!(get_progress_fill(base, None, 0.0), base);
    let dim = get_progress_fill(base, None, std::f64::consts::FRAC_PI_2);
    assert!(
        dim.r() < base.r() && dim.b() < base.b(),
        "the fill did not dim: {dim:?}"
    );
}
