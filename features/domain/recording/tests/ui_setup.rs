//! One kittest per recorder setup bar state (S-REC-02), ported from `$TS packages/ui-dom/test/recorder-setup.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_contracts::os::Os;
use sx_feature_recording::RECORDING_EN;
use sx_feature_recording::ui::render::Look;
use sx_feature_recording::ui::setup::{SetupAnswer, SetupState, render_setup};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_recording_model::devices::{CatalogDevice, DeviceCatalog, MediaDeviceKind};
use sx_recording_model::setup_bar::SetupCapture;
use sx_ui_kit::theme::{Accent, Mode, Theme};

fn rig() -> (I18n, Theme) {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "recording", RECORDING_EN).unwrap();
    (i18n, Theme::new(Mode::Dark, Accent::default_accent()))
}

/// What a test holds: the bar's state and what it answered with.
struct Setup {
    state: SetupState,
    answers: Vec<SetupAnswer>,
}

/// One microphone listed, no camera, no system audio.
fn catalog() -> DeviceCatalog {
    DeviceCatalog {
        platform: Os::Macos,
        microphones: vec![CatalogDevice {
            id: "mic1".to_owned(),
            name: "USB Mic".to_owned(),
            kind: MediaDeviceKind::Microphone,
            index: None,
        }],
        system_audio: Vec::new(),
        cameras: Vec::new(),
        screens: Vec::new(),
    }
}

fn setup(edit: impl FnOnce(&mut SetupCapture)) -> Harness<'static, Setup> {
    // `$TS` request(): system audio off unless the case says otherwise
    let mut capture = SetupCapture {
        system_audio: false,
        ..SetupCapture::default()
    };
    edit(&mut capture);
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 520.0))
        .build_ui_state(
            |ui, s: &mut Setup| {
                let (i18n, theme) = rig();
                theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                s.answers.extend(render_setup(ui, &look, &mut s.state));
            },
            Setup {
                state: SetupState::new(capture, Some(catalog()), false),
                answers: Vec::new(),
            },
        );
    h.run();
    h
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

/// Covers: [F-REC-21], [FS-11-10]
#[test]
fn record_answers_with_the_edited_draft_the_mic_and_cursor_toggles_are_part_of_it() {
    // One microphone listed: switch it on, switch the cursor off, press Record
    let mut h = setup(|c| c.show_cursor = true);
    assert!(!disabled(&h, "rec-setup-microphone"));
    click(&mut h, "rec-setup-microphone");
    click(&mut h, "rec-setup-cursor");
    click(&mut h, "rec-setup-record");
    let answers = &h.state().answers;
    assert_eq!(answers.len(), 1);
    assert!(answers[0].record && answers[0].capture.microphone && !answers[0].capture.show_cursor);
}

/// Covers: [F-REC-21], [FS-11-10]
#[test]
fn cancel_and_escape_answer_no_and_an_unavailable_source_shows_the_error_and_disables_record() {
    // Camera on with no camera attached
    let mut h = setup(|c| c.camera = true);
    let error = h.get_by(|n| n.author_id() == Some("rec-setup-error"));
    assert_eq!(
        error.accesskit_node().value().as_deref(),
        Some("Camera unavailable")
    );
    assert!(disabled(&h, "rec-setup-record"));
    click(&mut h, "rec-setup-cancel");
    // Escape asks first
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.state().answers.len(), 1);
    click(&mut h, "s-escape-yes");
    let records: Vec<bool> = h.state().answers.iter().map(|a| a.record).collect();
    assert_eq!(records, [false, false]);
}

/// Covers: [F-REC-21], [S-REC-02]
#[test]
fn the_panels_open_one_at_a_time_with_their_controls() {
    let mut h = setup(|_| ());
    // 1. The delay panel and a preset
    click(&mut h, "rec-setup-delay-panel");
    assert!(has(&h, "rec-setup-delay-body"));
    click(&mut h, "rec-setup-delay-3");
    // 2. Opening another panel closes the delay one
    click(&mut h, "rec-setup-camera-panel");
    assert!(!has(&h, "rec-setup-delay-body"));
    click(&mut h, "rec-setup-camera-tabs-capture");
    assert!(has(&h, "rec-setup-camera-capture"));
    // 3. Options and its Bar tab
    click(&mut h, "rec-setup-options");
    click(&mut h, "rec-setup-options-tabs-bar");
    assert!(has(&h, "rec-setup-show-timer"));
    click(&mut h, "rec-setup-record");
    assert!((h.state().answers[0].capture.start_delay - 3.0).abs() < f64::EPSILON);
}

/// Covers: [UI-S-07-02] the setup bar is the old capsule (`$TS recorder-setup.tsx`, picture `s-rec-02`): one pill 42 high and 541
/// wide with the record button first; icon buttons 38 wide, their arrows and Cancel 28
#[test]
fn the_setup_bar_is_one_capsule_as_wide_as_its_buttons() {
    let h = setup(|_| {});
    let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let mut queue: Vec<egui::Shape> = h.output().shapes.iter().map(|c| c.shape.clone()).collect();
    let mut pill = None;
    // Groups are opened until the rectangle 42 high is found
    while let Some(shape) = queue.pop() {
        // The pill is the rectangle 42 high
        if let egui::Shape::Rect(r) = &shape
            && (r.rect.height() - 42.0).abs() < 0.5
        {
            pill = Some(r.rect);
        }
        // A group of shapes is opened
        if let egui::Shape::Vec(group) = shape {
            queue.extend(group);
        }
    }
    let pill = pill.expect("a pill 42 high");
    assert!((pill.width() - 541.0).abs() <= 2.0, "{pill:?}");
    // Offsets from the pill's left edge, as measured on the picture
    for (id, left, width) in [
        ("rec-setup-record", 5.0, 38.0),
        ("rec-setup-system-audio", 56.0, 38.0),
        ("rec-setup-system-audio-panel", 96.0, 28.0),
        ("rec-setup-cursor", 347.0, 38.0),
        ("rec-setup-cancel", 508.0, 28.0),
    ] {
        let at = rect(id);
        assert!(
            (at.min.x - pill.min.x - left).abs() <= 1.5 && (at.width() - width).abs() < 0.5,
            "{id}: {at:?} in {pill:?}"
        );
        assert!((at.center().y - pill.center().y).abs() < 0.5, "{id}: {at:?}");
    }
}
