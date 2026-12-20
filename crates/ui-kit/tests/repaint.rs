//! The repaint contract of the kit (plan v6 card C2): the one place that asks egui for a frame, with the reason in the name.
//!
//! Spec: card C2 spec (1) to (5): a frame is requested only for input (egui does it), an animation with a deadline, a task or
//! progress that changed, or a result that arrived; animations use `request_repaint_after(period)` with their own period.
//! What a frame asked for is read from the output of the pass: `repaint_delay` is zero for "again now", the period for a
//! deadline, `Duration::MAX` for nothing.
//! Run: `cargo test -p sx-ui-kit --test repaint`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;
use sx_ui_kit::repaint::{self, FADE_PERIOD, PROGRESS_PERIOD, SPINNER_PERIOD};

/// One pass of `ctx` at `time` seconds, running `body`; the delay it asks for.
fn pass(ctx: &egui::Context, time: f64, body: impl FnOnce(&egui::Context)) -> Duration {
    let input = egui::RawInput {
        time: Some(time),
        ..egui::RawInput::default()
    };
    let mut body = Some(body);
    let output = ctx.run_ui(input, |ui| {
        // The body runs once, in this pass
        if let Some(body) = body.take() {
            body(ui.ctx());
        }
    });
    let delay = output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::MAX, |root| root.repaint_delay);
    // Nothing paints here, so the texture uploads have no consumer
    output.drop_without_applying_deltas();
    delay
}

/// The delay a pass that ran `body` asks for, once a fresh context has settled (its first passes ask for more passes by
/// themselves).
fn asked(body: impl FnOnce(&egui::Context)) -> Duration {
    let ctx = egui::Context::default();
    // Four passes with nothing in them let the context settle
    for step in 0..4 {
        pass(&ctx, f64::from(step) * 0.1, |_| {});
    }
    pass(&ctx, 0.5, body)
}

/// Covers: [C2-1] a pass that asks for nothing wants nothing.
#[test]
fn a_pass_that_asks_for_nothing_wants_no_frame() {
    assert_eq!(asked(|_| {}), Duration::MAX);
}

/// Covers: [C2-1] a queued intent and a changed picture each want the next frame, now.
#[test]
fn an_intent_or_a_change_wants_the_next_frame() {
    assert_eq!(asked(repaint::for_intent), Duration::ZERO);
    assert_eq!(asked(repaint::for_change), Duration::ZERO);
    assert_eq!(asked(repaint::for_result), Duration::ZERO);
}

/// Covers: [C2-2] an animation wants a frame after its own period, and the periods are the card's.
#[test]
fn an_animation_wants_a_frame_after_its_period() {
    assert_eq!(
        asked(|ctx| repaint::animate(ctx, FADE_PERIOD)),
        Duration::from_millis(33)
    );
    assert_eq!(FADE_PERIOD, Duration::from_millis(33));
    assert_eq!(PROGRESS_PERIOD, Duration::from_millis(100));
    assert_eq!(SPINNER_PERIOD, Duration::from_millis(50));
}

/// Covers: [C2-1] a deadline asks for one frame at that time; the earlier of two asks wins.
#[test]
fn a_deadline_wants_one_frame_then_and_the_earlier_ask_wins() {
    // A deadline of five seconds, and the same with an animation next to it: the earlier ask wins
    assert_eq!(
        asked(|ctx| repaint::at(ctx, Duration::from_secs(5))),
        Duration::from_secs(5)
    );
    let both = asked(|ctx| {
        repaint::at(ctx, Duration::from_secs(5));
        repaint::animate(ctx, FADE_PERIOD);
    });
    assert_eq!(both, FADE_PERIOD);
}

/// One pass of `ctx` at `time` seconds in which `body` draws into the root `Ui`; the delay the pass asks for.
fn pass_ui(ctx: &egui::Context, time: f64, body: &mut dyn FnMut(&mut egui::Ui)) -> Duration {
    let input = egui::RawInput {
        time: Some(time),
        ..egui::RawInput::default()
    };
    let output = ctx.run_ui(input, |ui| body(ui));
    let delay = output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::MAX, |root| root.repaint_delay);
    // Nothing paints here, so the texture uploads have no consumer
    output.drop_without_applying_deltas();
    delay
}

/// The delay a settled context asks for after a pass in which `body` draws into the root `Ui` (the pass after four empty ones,
/// as in [`asked`]; the body runs in the last pass only).
fn asked_ui(mut body: impl FnMut(&mut egui::Ui)) -> Duration {
    let ctx = egui::Context::default();
    // The theme installs the fonts before any widget is drawn, as the app does
    let theme = sx_ui_kit::theme::Theme::new(
        sx_ui_kit::theme::Mode::Dark,
        sx_ui_kit::theme::Accent::default_accent(),
    );
    theme.apply(&ctx);
    // Four passes with nothing in them let the context settle
    for step in 0..4 {
        pass_ui(&ctx, f64::from(step) * 0.1, &mut |_| {});
    }
    pass_ui(&ctx, 0.5, &mut body)
}

/// Covers: [RC3] [R-01] a determinate progress bar (a task whose share only changes when a result arrives) asks for no frame;
/// the result that moves it asks for its own.
#[test]
fn a_determinate_progress_bar_asks_for_no_frame() {
    let theme = sx_ui_kit::theme::Theme::new(
        sx_ui_kit::theme::Mode::Dark,
        sx_ui_kit::theme::Accent::default_accent(),
    );
    let delay = asked_ui(|ui| {
        sx_ui_kit::widgets::progress_bar(ui, &theme, "r01-determinate", Some(0.4), 200.0);
    });
    assert_eq!(
        delay,
        Duration::MAX,
        "a bar that only waits for a result asked for a frame after {delay:?}"
    );
}

/// Covers: [RC3] [R-01] the sweep of an indeterminate bar is a visible animation: it asks for the next frame itself (about 60 a
/// second), so the control above is not a test that nothing ever asks.
#[test]
fn an_indeterminate_progress_bar_asks_for_its_sweep() {
    let theme = sx_ui_kit::theme::Theme::new(
        sx_ui_kit::theme::Mode::Dark,
        sx_ui_kit::theme::Accent::default_accent(),
    );
    let delay = asked_ui(|ui| {
        sx_ui_kit::widgets::progress_bar(ui, &theme, "r01-indeterminate", None, 200.0);
    });
    assert!(
        delay <= Duration::from_millis(20),
        "the sweep asked for a frame only after {delay:?}"
    );
}
