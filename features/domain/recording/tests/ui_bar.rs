//! One kittest per recorder bar state (S-REC-01), ported from `$TS packages/ui-dom/test/recorder-bar.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_recording::RECORDING_EN;
use sx_feature_recording::ui::model::{BarInput, BarSettings, build_bar_view, build_border_view};
use sx_feature_recording::ui::render::{BarAction, Look, render_bar, render_border};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_recording_model::state_machine::RecorderState;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// Translations and theme the shell gives a window.
fn rig() -> (I18n, Theme) {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "recording", RECORDING_EN).unwrap();
    (i18n, Theme::new(Mode::Dark, Accent::default_accent()))
}

/// The bar's state of one test: what the recorder reports, the settings and what the user did.
struct Bar {
    input: BarInput,
    actions: Vec<BarAction>,
}

fn input(state: RecorderState) -> BarInput {
    BarInput {
        state,
        seconds: None,
        percent: None,
        elapsed_ms: 0.0,
        confirming: false,
        settings: BarSettings::default(),
    }
}

fn bar(input: BarInput) -> Harness<'static, Bar> {
    // Draws the bar the way the window does
    let mut h = Harness::builder()
        .with_size(egui::vec2(520.0, 64.0))
        .build_ui_state(
            |ui, s: &mut Bar| {
                let (i18n, theme) = rig();
                theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let actions = render_bar(ui, &look, &build_bar_view(&s.input));
                s.actions.extend(actions);
            },
            Bar {
                input,
                actions: Vec::new(),
            },
        );
    // A fixed number of frames: the encoding spinner never stops asking for another
    h.run_steps(4);
    h
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn enabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    !h.query_by(|n| n.author_id() == Some(id))
        .unwrap()
        .accesskit_node()
        .is_disabled()
}

fn label<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.query_by(|n| n.author_id() == Some(id)).unwrap();
    let node = node.accesskit_node();
    // Buttons carry their name as the label; text widgets as the value
    node.label().or_else(|| node.value()).unwrap_or_default()
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run_steps(4);
}

/// Covers: [F-REC-05], [F-REC-08], [F-REC-09]
#[test]
fn shows_the_state_enables_the_buttons_that_apply_and_sends_each_command() {
    // Recording: stop, pause, restart and abort apply; Pause says Pause
    let mut h = bar(input(RecorderState::Recording));
    assert_eq!(label(&h, "rec-state"), "Recording");
    assert!(
        enabled(&h, "rec-stop")
            && enabled(&h, "rec-pause")
            && enabled(&h, "rec-restart")
            && enabled(&h, "rec-abort")
    );
    assert_eq!(label(&h, "rec-pause"), "Pause");
    // Each button reports its own action
    click(&mut h, "rec-pause");
    click(&mut h, "rec-restart");
    click(&mut h, "rec-stop");
    click(&mut h, "rec-abort");
    assert_eq!(
        h.state().actions,
        [
            BarAction::Pause,
            BarAction::Restart,
            BarAction::Stop,
            BarAction::Abort
        ]
    );
    // Paused: the same button says Resume and resumes
    let mut h = bar(input(RecorderState::Paused));
    assert_eq!(label(&h, "rec-state"), "Paused");
    assert_eq!(label(&h, "rec-pause"), "Resume");
    click(&mut h, "rec-pause");
    assert_eq!(h.state().actions, [BarAction::Resume]);
}

/// Covers: [F-REC-18]
#[test]
fn the_voice_button_shows_whether_sound_is_recorded_and_flips_the_microphone_setting() {
    // Off: the button asks to turn it on and the hint is absent
    let mut state = input(RecorderState::Recording);
    state.settings.microphone = false;
    let mut h = bar(state);
    assert!(label(&h, "rec-voice").starts_with("Record voice"));
    click(&mut h, "rec-voice");
    assert_eq!(h.state().actions, [BarAction::SetMicrophone(true)]);
    // On, after the start: the change is for the next recording
    let mut state = input(RecorderState::Recording);
    state.settings.microphone = true;
    let h = bar(state);
    assert!(label(&h, "rec-voice").contains("next recording"));
    // On during the start delay: it applies at once, so no hint
    let mut state = input(RecorderState::Countdown);
    state.settings.microphone = true;
    let h = bar(state);
    assert!(!label(&h, "rec-voice").contains("next recording"));
}

/// Covers: [F-REC-05]
#[test]
fn countdown_stopping_and_encoding_show_their_own_texts_and_disable_what_no_longer_applies() {
    // Countdown shows the seconds
    let mut state = input(RecorderState::Countdown);
    state.seconds = Some(3);
    let h = bar(state);
    assert_eq!(label(&h, "rec-state"), "Starting in 3");
    // Stopping disables stop, pause and restart; abort stays
    let h = bar(input(RecorderState::Stopping));
    assert_eq!(label(&h, "rec-state"), "Stopping...");
    assert!(!enabled(&h, "rec-stop") && !enabled(&h, "rec-pause") && !enabled(&h, "rec-restart"));
    assert!(enabled(&h, "rec-abort"));
    // Encoding replaces the controls with the percent and a progress bar; abort stays reachable
    let mut state = input(RecorderState::Encoding);
    state.percent = Some(42.4);
    let mut h = bar(state);
    assert_eq!(label(&h, "rec-state"), "Encoding... 42%");
    assert!(has(&h, "rec-progress") && !has(&h, "rec-stop"));
    click(&mut h, "rec-abort");
    assert_eq!(h.state().actions, [BarAction::Abort]);
}

/// Covers: [F-REC-06], [FS-11-02]
#[test]
fn during_the_start_delay_the_first_button_says_start_and_the_end_states_have_their_own_text() {
    // The first button starts at once and sends the stop action
    let mut state = input(RecorderState::Countdown);
    state.seconds = Some(2);
    let mut h = bar(state);
    assert_eq!(label(&h, "rec-stop"), "Start");
    click(&mut h, "rec-stop");
    assert_eq!(h.state().actions, [BarAction::Stop]);
    // Recording: the same button says Stop
    assert_eq!(label(&bar(input(RecorderState::Recording)), "rec-stop"), "Stop");
    // The end states stay readable
    for (state, text) in [
        (RecorderState::Done, "Stopped"),
        (RecorderState::Aborted, "Aborted"),
        (RecorderState::Failed, "Failed"),
    ] {
        assert_eq!(label(&bar(input(state)), "rec-state"), text);
    }
}

/// Covers: [F-REC-06], [FS-11-11]
#[test]
fn the_drag_handle_moves_the_region_only_while_waiting_or_paused() {
    // Waiting (countdown) and paused: the handle is movable
    for state in [RecorderState::Countdown, RecorderState::Paused] {
        let view = build_bar_view(&input(state));
        assert!(view.movable, "{state:?}");
    }
    // Recording and the rest: FFmpeg is capturing, the handle does nothing
    for state in [
        RecorderState::Recording,
        RecorderState::Stopping,
        RecorderState::Encoding,
    ] {
        let view = build_bar_view(&input(state));
        assert!(!view.movable, "{state:?}");
    }
    // The handle is drawn in every state
    assert!(has(&bar(input(RecorderState::Paused)), "rec-handle"));
}

/// Covers: [F-REC-05]
#[test]
fn the_timer_and_the_button_labels_follow_the_settings() {
    // Off by default: no timer, icon-only buttons
    let h = bar(input(RecorderState::Recording));
    assert!(!has(&h, "rec-timer"));
    // On: the timer shows the elapsed time
    let mut state = input(RecorderState::Recording);
    state.settings.show_timer = true;
    state.settings.show_button_labels = true;
    state.elapsed_ms = 65_000.0;
    let h = bar(state);
    assert_eq!(label(&h, "rec-timer"), "00:01:05");
    // With labels on, the buttons carry their text
    assert_eq!(label(&h, "rec-restart"), "Restart");
    assert!(build_bar_view(&state_with_labels()).show_labels);
}

fn state_with_labels() -> BarInput {
    let mut state = input(RecorderState::Recording);
    state.settings.show_button_labels = true;
    state
}

/// Covers: [F-REC-10]
#[test]
fn with_the_confirmation_setting_abort_asks_inline_first_without_it_abort_goes_straight() {
    // Setting on: the first click only asks; the question has Cancel and Abort
    let mut state = input(RecorderState::Recording);
    state.settings.ask_confirmation = true;
    let mut h = bar(state);
    click(&mut h, "rec-abort");
    assert_eq!(h.state().actions, [BarAction::AskAbort]);
    // The question is on screen once the bar's input says so
    h.state_mut().actions.clear();
    h.state_mut().input.confirming = true;
    h.run();
    assert!(has(&h, "rec-confirm"));
    click(&mut h, "rec-confirm-abort");
    assert_eq!(h.state().actions, [BarAction::AbortConfirmed]);
    h.state_mut().actions.clear();
    click(&mut h, "rec-confirm-cancel");
    assert_eq!(h.state().actions, [BarAction::CancelAbort]);
    // Setting off: Abort goes straight
    let mut h = bar(input(RecorderState::Recording));
    click(&mut h, "rec-abort");
    assert_eq!(h.state().actions, [BarAction::Abort]);
}

/// A bar reused for the next recording starts clean: the open question is gone and the timer reads zero.
///
/// Covers: [F-REC-10], [PF-07]
#[test]
fn a_reused_bar_starts_clean() {
    // The recorder says before-start again: the pure input reduction clears the question and the time
    let mut state = input(RecorderState::BeforeStart);
    state.confirming = true;
    state.elapsed_ms = 9_000.0;
    state.settings.show_timer = true;
    let view = build_bar_view(&state);
    assert!(!view.confirming);
    assert_eq!(view.timer.as_deref(), Some("00:00:00"));
}

/// The border shows the countdown number only during the start delay.
///
/// Covers: [F-REC-05]
#[test]
fn the_border_shows_the_countdown_number_only_during_the_start_delay() {
    // Border text per state
    assert_eq!(
        build_border_view(RecorderState::Countdown, Some(2)).countdown,
        "2"
    );
    assert_eq!(build_border_view(RecorderState::Recording, Some(2)).countdown, "");
    // It is drawn with its own id
    let mut h = Harness::builder()
        .with_size(egui::vec2(300.0, 200.0))
        .build_ui(|ui| {
            let (i18n, theme) = rig();
            theme.apply(ui.ctx());
            let look = Look {
                theme: &theme,
                i18n: &i18n,
            };
            render_border(ui, &look, &build_border_view(RecorderState::Countdown, Some(2)));
        });
    h.run();
    assert_eq!(label(&h, "rec-countdown"), "2");
}

/// Covers: [PS-22]
#[test]
fn the_timer_ticks_four_times_a_second_only_while_recording() {
    use std::time::Duration;
    use sx_feature_recording::ui::model::BarClock;
    let mut clock = BarClock::default();
    // Recording: a tick every 250 ms and the time runs
    clock.observe(RecorderState::Recording, 1_000.0);
    assert_eq!(clock.repaint_after(), Some(Duration::from_millis(250)));
    assert_eq!(clock.elapsed(3_000.0), 2_000.0);
    // Paused: no timer, the time stays
    clock.observe(RecorderState::Paused, 3_000.0);
    assert_eq!(clock.repaint_after(), None);
    assert_eq!(clock.elapsed(9_000.0), 2_000.0);
    // Resumed: a timer again and the first reading is not stale
    clock.observe(RecorderState::Recording, 10_000.0);
    assert_eq!(clock.repaint_after(), Some(Duration::from_millis(250)));
    assert_eq!(clock.elapsed(10_500.0), 2_500.0);
    // A restart's start delay: no timer
    clock.observe(RecorderState::Countdown, 11_000.0);
    assert_eq!(clock.repaint_after(), None);
    // A new recording starts from zero
    clock.observe(RecorderState::BeforeStart, 12_000.0);
    assert_eq!(clock.elapsed(13_000.0), 0.0);
}

/// Every painted text of the last frame.
fn painted(h: &Harness<'static, Bar>) -> Vec<String> {
    h.output()
        .shapes
        .iter()
        .filter_map(|clipped| {
            // Only a text shape says what is written
            let egui::Shape::Text(t) = &clipped.shape else {
                return None;
            };
            Some(t.galley.job.text.clone())
        })
        .collect()
}

/// Every painted rectangle of the last frame (a frame with a shadow paints its parts as one group).
fn boxes<S>(h: &Harness<'static, S>) -> Vec<egui::epaint::RectShape> {
    let mut queue: Vec<egui::Shape> = h.output().shapes.iter().map(|c| c.shape.clone()).collect();
    let mut found = Vec::new();
    // Groups are opened until only single shapes are left
    while let Some(shape) = queue.pop() {
        // A painted rectangle is kept
        if let egui::Shape::Rect(r) = &shape {
            found.push(r.clone());
        }
        // A group of shapes is opened
        if let egui::Shape::Vec(group) = shape {
            queue.extend(group);
        }
    }
    found
}

/// Covers: [UI-S-07-02] the recording bar is the old capsule (`$TS recorder-bar.tsx`, picture `s-rec-01`): no word "Recording", a stop
/// outlined in the error colour, 38 x 28 buttons two points apart in a pill 42 high
#[test]
fn the_bar_is_a_capsule_with_a_red_outlined_stop_and_no_state_word() {
    let mut recording = input(RecorderState::Recording);
    recording.settings.show_timer = true;
    let h = bar(recording);
    // The state is for assistive technology only: nothing paints it
    assert!(!painted(&h).iter().any(|t| t == "Recording"), "{:?}", painted(&h));
    assert!(painted(&h).iter().any(|t| t == "00:00:00"), "{:?}", painted(&h));
    let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let (stop, voice) = (rect("rec-stop"), rect("rec-voice"));
    assert!(
        (stop.width() - 38.0).abs() < 0.5 && (stop.height() - 28.0).abs() < 0.5,
        "{stop:?}"
    );
    assert!((voice.min.x - stop.max.x - 2.0).abs() < 0.5, "{stop:?} {voice:?}");
    // The outline of the stop button is the error colour at 45 %
    let (_, theme) = rig();
    let outline = theme.palette().error.gamma_multiply(0.45);
    let outlined = boxes(&h)
        .iter()
        .any(|r| r.stroke.color == outline && (r.rect.center() - stop.center()).length() < 1.0);
    assert!(outlined, "no error outline around {stop:?}");
    // The pill: 42 high, the buttons in its middle, the stop 104 points from its left edge (picture: 109 - 5 padding)
    let pill = boxes(&h)
        .into_iter()
        .find(|r| (r.rect.height() - 42.0).abs() < 0.5)
        .expect("a pill 42 high")
        .rect;
    assert!(
        (pill.center().y - stop.center().y).abs() < 0.5,
        "{pill:?} {stop:?}"
    );
    assert!(
        (stop.min.x - pill.min.x - 108.5).abs() <= 1.5,
        "{pill:?} {stop:?}"
    );
}
