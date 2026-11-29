//! The ruler service. Ported from `$TS packages/core/test/services/ruler-service.test.ts` (the input handling).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_feature_tools_screen::ruler::{RulerInput, RulerService};
use sx_feature_tools_screen::screen_picker::{FrozenShot, ScreenFreezer};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::RecordingClipboard;
use sx_tools_data::ruler::{MeasurementKind, RulerAxis};

/// A 10 x 4 picture: columns 0..5 white, columns 6..9 black.
struct Freezer(bool);

impl ScreenFreezer for Freezer {
    fn capture(&self) -> Vec<FrozenShot> {
        // A freezer that captures nothing models a missing permission
        if !self.0 {
            return Vec::new();
        }
        let mut data = Vec::new();
        // Row by row, white then black
        for _ in 0..4 {
            for x in 0..10 {
                // Left 6 columns are white, the rest black
                let v = if x < 6 { 255 } else { 0 };
                data.extend_from_slice(&[v, v, v, 255]);
            }
        }
        vec![FrozenShot {
            width: 10,
            height: 4,
            rgba: Arc::new(data),
            scale_factor: 1.0,
            display: String::new(),
            origin: (0, 0),
        }]
    }
}

fn service() -> (RulerService, Arc<RecordingClipboard>) {
    let clip = Arc::new(RecordingClipboard::default());
    (RulerService::new(Arc::new(Freezer(true)), clip.clone()), clip)
}

/// Covers: [F-T-26][FS-15-11]
#[test]
fn without_a_capture_there_is_no_session_and_inputs_answer_nothing() {
    // Scenario: nothing can be frozen
    let svc = RulerService::new(Arc::new(Freezer(false)), Arc::new(RecordingClipboard::default()));
    assert!(!svc.begin());
    assert!(!svc.active());
    assert!(svc.input(RulerInput::Clear).is_none());
}

/// Covers: [F-T-26][FS-15-11]
#[test]
fn moving_shows_the_hover_run_and_the_wheel_changes_the_tolerance() {
    // Scenario: hover inside the white run
    let (svc, _) = service();
    assert!(svc.begin());
    assert_eq!(svc.frame().unwrap().width, 10);
    let hover = svc.input(RulerInput::Move(2, 1)).unwrap().view.hover.unwrap();
    assert_eq!(
        (hover.kind, hover.bounds.x, hover.bounds.width),
        (MeasurementKind::Line, 0, 6)
    );
    // Scenario: wheel up raises the tolerance, down lowers it
    let up = svc.input(RulerInput::Wheel(1.0, 2, 1)).unwrap().view.tolerance;
    let down = svc.input(RulerInput::Wheel(-1.0, 2, 1)).unwrap().view.tolerance;
    assert!(up > down);
}

/// Covers: [F-T-26][FS-15-11]
#[test]
fn a_click_keeps_a_line_right_click_removes_it_and_copy_puts_its_text_on_the_clipboard() {
    // Scenario: keep, copy, remove
    let (svc, clip) = service();
    svc.begin();
    svc.input(RulerInput::Down(2, 1));
    let kept = svc.input(RulerInput::Up(2, 1)).unwrap().view.measurements;
    assert_eq!(kept.len(), 1);
    let copied = svc.input(RulerInput::Copy).unwrap().copied;
    assert_eq!(copied.as_deref(), Some("6 px"));
    assert_eq!(clip.read_text().unwrap().as_deref(), Some("6 px"));
    let reply = svc.input(RulerInput::Remove(2, 1)).unwrap();
    assert!(reply.removed);
    assert!(reply.view.measurements.is_empty());
    // A second right click finds nothing, so the window would close
    assert!(!svc.input(RulerInput::Remove(2, 1)).unwrap().removed);
}

/// Covers: [F-T-26][FS-15-11]
#[test]
fn axis_keys_set_toggle_and_clear_and_close_ends_the_session() {
    // Scenario: the key inputs
    let (svc, _) = service();
    svc.begin();
    assert_eq!(
        svc.input(RulerInput::Axis(RulerAxis::Vertical))
            .unwrap()
            .view
            .axis,
        RulerAxis::Vertical
    );
    assert_eq!(
        svc.input(RulerInput::ToggleAxis).unwrap().view.axis,
        RulerAxis::Horizontal
    );
    svc.input(RulerInput::Axis(RulerAxis::Horizontal));
    // A middle click flips the axis at the point
    assert_eq!(
        svc.input(RulerInput::Middle(2, 1)).unwrap().view.axis,
        RulerAxis::Vertical
    );
    svc.input(RulerInput::Down(2, 1));
    svc.input(RulerInput::Up(2, 1));
    assert!(svc.input(RulerInput::Clear).unwrap().view.measurements.is_empty());
    // Nothing measured copies nothing
    assert_eq!(svc.input(RulerInput::Copy).unwrap().copied, None);
    svc.close();
    assert!(!svc.active());
}

/// Covers: [F-T-26][FS-15-11]
#[test]
fn a_drag_snaps_to_content_and_nudge_moves_the_pointer() {
    // Scenario: drag over the white block
    let (svc, _) = service();
    svc.begin();
    svc.input(RulerInput::Move(0, 0));
    svc.input(RulerInput::Down(0, 0));
    let drag = svc.input(RulerInput::Move(7, 3)).unwrap().view.drag;
    assert!(drag.is_some());
    let done = svc.input(RulerInput::Up(7, 3)).unwrap().view;
    assert_eq!(done.measurements.len(), 1);
    assert_eq!(done.measurements[0].kind, MeasurementKind::Rectangle);
    // Scenario: a nudge moves the newest rectangle's source
    let before = done.measurements[0].source;
    let moved = svc.input(RulerInput::Nudge(1, 0)).unwrap().view.measurements[0].source;
    assert_eq!(moved.x, (before.x + 1).min(10 - before.width));
}
