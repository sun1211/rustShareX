//! Kittests of the pill (S-STU-01; plan v8 U-05).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use sx_contracts::os::Os;
use sx_feature_studio::STUDIO_EN;
use sx_feature_studio::hud_model::{Hud, HudInput, Popover};
use sx_feature_studio::ui::Look;
use sx_feature_studio::ui::hud::{HudAction, Settle, get_window, render_hud};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_recording_model::devices::{CatalogDevice, DeviceCatalog, MediaDeviceKind};
use sx_recording_model::state_machine::RecorderState;
use sx_studio_model::SourceName;
use sx_ui_kit::theme::{Accent, Mode, Theme};

struct Rig {
    hud: Hud,
    input: HudInput,
    now: f64,
    asked: Vec<HudAction>,
}

fn pill(input: HudInput) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        // As large as the window is with a popover
        .with_size(get_window(pos2(0.0, 0.0), vec2(760.0, 56.0), Some(false)).size())
        // Draws the pill with the real strings and theme
        .build_ui_state(
            |ui, rig: &mut Rig| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "studio", STUDIO_EN).unwrap();
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                rig.hud.observe(&rig.input, rig.now);
                let asked = render_hud(ui, &look, &mut rig.hud, (&rig.input, rig.now), true);
                rig.asked.extend(asked);
            },
            Rig {
                hud: Hud::default(),
                input,
                now: 0.0,
                asked: Vec::new(),
            },
        );
    h.step();
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn label(h: &Harness<'_, Rig>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    // Isolation marks around inserted values are not part of the words
    node.label()
        .or_else(|| node.value())
        .unwrap_or_default()
        .replace(['\u{2068}', '\u{2069}'], "")
}

fn click(h: &mut Harness<'_, Rig>, id: &str) -> Vec<HudAction> {
    h.state_mut().asked.clear();
    h.get_by(|n| n.author_id() == Some(id)).click();
    // One frame for the press, one for the answer
    h.step();
    h.step();
    h.state().asked.clone()
}

/// Brings a row of a list into view; the list shows three rows.
fn scroll_to(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).scroll_to_me();
    // The movement takes some frames
    for _ in 0..30 {
        h.step();
    }
}

fn device(name: &str, kind: MediaDeviceKind) -> CatalogDevice {
    CatalogDevice {
        id: format!("{name}-id"),
        name: name.to_owned(),
        kind,
        index: None,
    }
}

fn studio(state: RecorderState) -> HudInput {
    HudInput {
        state,
        studio: true,
        running: true,
        countdown: Some(3),
        ..HudInput::default()
    }
}

/// The idle row of `Recordly-analysis.md` §4.2 and what its buttons ask for; the source is named after a pick.
/// Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn the_idle_pill_names_the_source_and_records() {
    let mut h = pill(HudInput::default());
    assert_eq!(label(&h, "s-stu-01-source"), "Source");
    assert_eq!(label(&h, "s-stu-01-countdown"), "No countdown");
    // Each button with its action
    for (id, action) in [
        ("s-stu-01-source", HudAction::Pick),
        ("s-stu-01-home", HudAction::Home),
        ("s-stu-01-hide", HudAction::Hide),
        ("s-stu-01-record", HudAction::Record),
    ] {
        assert_eq!(click(&mut h, id), [action]);
    }
    // The three kinds of source
    for (source, text) in [
        (SourceName::Window("Notes".into()), "Source: Notes"),
        (SourceName::Display(2), "Source: Display 2"),
        (SourceName::Area(200, 120), "Source: Area 200 × 120"),
    ] {
        h.state_mut().input.source = Some(source);
        h.step();
        assert_eq!(label(&h, "s-stu-01-source"), text);
    }
    // Something else records: neither a pick nor a second recording
    h.state_mut().input.state = RecorderState::Recording;
    h.step();
    assert!(click(&mut h, "s-stu-01-record").is_empty());
    assert!(click(&mut h, "s-stu-01-source").is_empty());
}

/// U-U05-1, E-U05-4: the rows of a recording; the time stands still while it is paused. Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn the_recording_pill_shows_the_time_and_its_buttons() {
    // The countdown can be cancelled
    let mut h = pill(studio(RecorderState::Countdown));
    assert_eq!(label(&h, "s-stu-01-state"), "Starts in 3");
    assert_eq!(click(&mut h, "s-stu-01-cancel"), [HudAction::Cancel]);
    h.state_mut().input = studio(RecorderState::Recording);
    h.step();
    h.state_mut().now = 65_000.0;
    h.step();
    assert_eq!(label(&h, "s-stu-01-state"), "Recording");
    assert_eq!(label(&h, "s-stu-01-time"), "00:01:05");
    assert!(!has(&h, "s-stu-01-record") && !has(&h, "s-stu-01-audio"));
    // Each button with its action
    for (id, action) in [
        ("s-stu-01-pause", HudAction::Pause),
        ("s-stu-01-stop", HudAction::Stop),
        ("s-stu-01-restart", HudAction::Restart),
        ("s-stu-01-cancel", HudAction::Cancel),
    ] {
        assert_eq!(click(&mut h, id), [action]);
    }
    h.state_mut().input = studio(RecorderState::Paused);
    h.step();
    h.state_mut().now = 90_000.0;
    h.step();
    assert_eq!(label(&h, "s-stu-01-state"), "Paused");
    assert_eq!(label(&h, "s-stu-01-pause"), "Resume");
    assert_eq!(label(&h, "s-stu-01-time"), "00:01:05");
    // The question replaces the buttons
    h.state_mut().input.asking = true;
    h.step();
    assert!(!has(&h, "s-stu-01-stop"));
    assert_eq!(click(&mut h, "s-stu-01-discard"), [HudAction::Answer(true)]);
    assert_eq!(click(&mut h, "s-stu-01-keep"), [HudAction::Answer(false)]);
    h.state_mut().input = studio(RecorderState::Stopping);
    h.step();
    assert_eq!(label(&h, "s-stu-01-state"), "Finishing recording…");
}

/// The sound popover asks for the devices, offers the microphones and refuses computer audio where nothing can record it.
/// Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn the_audio_popover_chooses_a_microphone() {
    let mut h = pill(HudInput::default());
    assert!(click(&mut h, "s-stu-01-audio").contains(&HudAction::Devices(false)));
    assert!(has(&h, "s-stu-01-mic-none"));
    h.state_mut().input.devices = Some(DeviceCatalog {
        platform: Os::Macos,
        microphones: vec![
            device("Desk", MediaDeviceKind::Microphone),
            device("Headset", MediaDeviceKind::Microphone),
        ],
        system_audio: vec![],
        cameras: vec![device("Webcam", MediaDeviceKind::Camera)],
        screens: vec![],
    });
    h.step();
    assert!(has(&h, "s-stu-01-computer-audio-hint"));
    // The list: the default, then the devices by name
    assert_eq!(label(&h, "s-stu-01-mic-2"), "Headset");
    scroll_to(&mut h, "s-stu-01-mic-2");
    click(&mut h, "s-stu-01-mic-2");
    let draft = &h.state().hud.draft;
    assert_eq!(
        (draft.microphone, draft.microphone_device_id.as_str()),
        (true, "Headset-id")
    );
    scroll_to(&mut h, "s-stu-01-mic-off");
    click(&mut h, "s-stu-01-mic-off");
    assert!(!h.state().hud.draft.microphone);
    // The camera closes the sound and has a list of its own
    click(&mut h, "s-stu-01-camera");
    assert!(!has(&h, "s-stu-01-mic-off"));
    click(&mut h, "s-stu-01-cam-1");
    let draft = &h.state().hud.draft;
    assert_eq!(
        (draft.camera, draft.camera_device_id.as_str()),
        (true, "Webcam-id")
    );
    assert_eq!(click(&mut h, "s-stu-01-cam-refresh"), [HudAction::Devices(true)]);
}

/// The pill lies in the middle of its window with all its buttons inside. Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn the_pill_is_in_the_middle_of_its_window() {
    // The room left of the first part and right of the last one
    let room = |h: &Harness<'_, Rig>, first: &str, last: &str| {
        let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
        (rect(first).left(), 760.0 - rect(last).right())
    };
    let mut h = pill(HudInput::default());
    let (left, right) = room(&h, "s-stu-01-source", "s-stu-01-record");
    assert!(left > 0.0 && (left - right).abs() < 1.0, "{left} {right}");
    // The shorter row of a recording, which has a smaller window: 430 points
    h.state_mut().input = studio(RecorderState::Recording);
    h.step();
    let (left, right) = room(&h, "s-stu-01-state", "s-stu-01-cancel");
    assert!(left > 165.0 && (left - right).abs() < 1.0, "{left} {right}");
}

/// A press that moves is a drag of the window and not a click. Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn a_drag_moves_the_pill() {
    let mut h = pill(studio(RecorderState::Recording));
    let from = h
        .get_by(|n| n.author_id() == Some("s-stu-01-time"))
        .rect()
        .center();
    // Press, move, release
    h.drag_at(from);
    h.step();
    h.hover_at(from + vec2(30.0, 0.0));
    h.step();
    h.drop_at(from + vec2(30.0, 0.0));
    h.step();
    assert_eq!(h.state().asked, [HudAction::Drag]);
}

/// The countdowns are 0, 3, 5 and 10 seconds; a choice is shown on the pill. Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn the_countdown_popover_offers_four_lengths() {
    let mut h = pill(HudInput::default());
    click(&mut h, "s-stu-01-countdown");
    // All four, and no other
    for seconds in [0, 3, 5, 10] {
        assert!(has(&h, &format!("s-stu-01-countdown-{seconds}")));
    }
    click(&mut h, "s-stu-01-countdown-5");
    assert_eq!(label(&h, "s-stu-01-countdown"), "5 s");
    assert_eq!(h.state().hud.countdown(), 5);
    assert_eq!(h.state().hud.popover, None::<Popover>);
}

/// The window grows around the pill, which stays where it is. Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn a_popover_grows_the_window_away_from_the_pill() {
    // The pill stays where it is, whichever way the popover opens
    let (anchor, size) = (pos2(500.0, 700.0), vec2(400.0, 56.0));
    let plain = get_window(anchor, size, None);
    assert_eq!(plain, Rect::from_min_size(pos2(300.0, 700.0), size));
    let up = get_window(anchor, size, Some(true));
    assert_eq!((up.bottom(), up.top() < plain.top()), (plain.bottom(), true));
    let down = get_window(anchor, size, Some(false));
    assert_eq!((down.top(), down.height()), (plain.top(), up.height()));
}

/// A moved pill is stored once, when it holds still; the place the app chose is not stored. Covers: [F-RL-REC-07]
#[test]
fn the_place_is_stored_once_after_the_move() {
    let mut settle = Settle::default();
    settle.set(pos2(10.0, 10.0));
    assert_eq!(settle.observe(pos2(10.0, 10.0), 5_000.0), None);
    // It counts as moved once it has held still for a while
    let moved = pos2(200.0, 100.0);
    assert_eq!(settle.observe(pos2(150.0, 90.0), 5_100.0), None);
    assert_eq!(settle.observe(moved, 5_350.0), None);
    assert_eq!(settle.observe(moved, 5_600.0), None);
    assert_eq!(settle.observe(moved, 5_700.0), Some(moved));
    assert_eq!(settle.observe(moved, 9_000.0), None);
    assert!(!settle.is_waiting());
}

/// Every choice of a popover lies inside the window, also with more devices than the list shows. Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn a_popover_fits_into_the_window() {
    let names = ["One", "Two", "Three", "Four", "Five"];
    let cameras = names.map(|name| device(name, MediaDeviceKind::Camera));
    let microphones = names.map(|name| device(name, MediaDeviceKind::Microphone));
    let input = HudInput {
        devices: Some(DeviceCatalog {
            platform: Os::Macos,
            microphones: microphones.to_vec(),
            system_audio: vec![],
            cameras: cameras.to_vec(),
            screens: vec![],
        }),
        ..HudInput::default()
    };
    // The last control of each popover; the devices above them scroll
    for (button, last) in [
        ("s-stu-01-audio", "s-stu-01-mic-refresh"),
        ("s-stu-01-camera", "s-stu-01-preview-rectangle"),
        ("s-stu-01-countdown", "s-stu-01-hide-pill"),
    ] {
        let mut h = pill(input.clone());
        click(&mut h, button);
        let bottom = h.get_by(|n| n.author_id() == Some(last)).rect().bottom();
        let window = h.ctx.content_rect().bottom();
        assert!(bottom < window, "{last} ends at {bottom} of {window}");
    }
}

/// "Hide this bar from recordings" stands with the countdown, on as the settings say, and a press asks for the other value.
/// Covers: [F-RL-REC-09][S-STU-01]
#[test]
fn the_pill_can_stay_in_the_recording() {
    // As the settings say
    for on in [true, false] {
        let mut h = pill(HudInput {
            hides_pill: on,
            ..HudInput::default()
        });
        click(&mut h, "s-stu-01-countdown");
        click(&mut h, "s-stu-01-hide-pill");
        assert_eq!(h.state().asked, [HudAction::Preview("StudioHideHud", json!(!on))]);
    }
}
