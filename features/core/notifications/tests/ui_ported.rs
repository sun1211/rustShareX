//! The toast window (S-SHELL-08, alias S-COM-10), ported from `$TS packages/ui-dom/test/toast.test.tsx` and
//! `apps/desktop/test/toast.test.ts` (placement, sounds). Every test names the `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::cell::RefCell;
use sx_contracts::flags::ToastClickAction;
use sx_feature_notifications::settings::{ToastButton, ToastPlacement};
use sx_feature_notifications::state::Toast;
use sx_feature_notifications::ui::logic::{
    ClickButton, ToastClock, ToastPhase, WorkArea, action_for_click, built_in_tones, closes_toast,
    mime_of_sound, toast_position,
};
use sx_feature_notifications::ui::render::{Draw, show_toast};
use sx_feature_notifications::ui::{Action, NOTIFICATIONS_EN};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The toast every test starts from (the `$TS` fixture).
fn toast() -> Toast {
    Toast {
        id: 1,
        title: "Upload complete".into(),
        text: "https://x/y.png".into(),
        duration_seconds: 4.0,
        fade_seconds: 1.0,
        placement: ToastPlacement::BottomRight,
        size: (400, 300),
        image_path: None,
        file_path: Some("/p/a.png".into()),
        url: Some("https://x/y.png".into()),
        buttons: vec![
            ToastButton {
                action: ToastClickAction::CopyUrl,
                label: None,
                icon: None,
                dismiss_notification: false,
            },
            ToastButton {
                action: ToastClickAction::OpenFile,
                label: Some("Open".into()),
                icon: None,
                dismiss_notification: true,
            },
        ],
        left_click: "OpenUrl".into(),
        right_click: ToastClickAction::CloseNotification,
        middle_click: ToastClickAction::AnnotateImage,
        hovered: false,
        is_image_file: true,
        on_click: None,
    }
}

/// What a test draws and the actions the window reported.
struct Rig {
    toast: Toast,
    hovered: bool,
    i18n: I18n,
    theme: Theme,
    actions: RefCell<Vec<Action>>,
}

fn rig(toast: Toast) -> Rig {
    let mut i18n = I18n::new();
    // Each case is checked in turn
    for (feature, ftl) in [("kernel", KERNEL_EN), ("notifications", NOTIFICATIONS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    Rig {
        toast,
        hovered: false,
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        actions: RefCell::new(Vec::new()),
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: set up, act, then check the result as the ported case does
    let mut h = Harness::builder()
        .with_size(egui::vec2(400.0, 160.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    toast: &rig.toast,
                    hovered: rig.hovered,
                    opacity: 1.0,
                };
                let out = show_toast(ui, &draw);
                rig.actions.borrow_mut().extend(out);
            },
            rig,
        );
    h.run();
    h
}

/// Ported: toast.test.tsx "click mapping and dismissal rules".
/// Covers: [F-TASK-10][FS-16-01] click mapping and dismissal rules.
#[test]
fn click_mapping_and_dismissal_rules() {
    let t = toast();
    let got: Vec<_> = [
        ClickButton::Left,
        ClickButton::Middle,
        ClickButton::Right,
        ClickButton::Other,
    ]
    .into_iter()
    .map(|b| action_for_click(&t, b))
    .collect();
    assert_eq!(
        got,
        vec![
            Some("OpenUrl".to_owned()),
            Some("AnnotateImage".to_owned()),
            Some("CloseNotification".to_owned()),
            None
        ]
    );
    assert_eq!(
        [
            closes_toast("CopyUrl", false),
            closes_toast("CopyUrl", true),
            closes_toast("CloseNotification", false)
        ],
        [false, true, true]
    );
}

/// Ported: toast.test.tsx "shows title, text and a thumbnail; buttons appear only while hovered".
/// Covers: [F-TASK-10][FS-16-01] title and text show; buttons appear only while hovered, with labels or translated defaults.
#[test]
fn title_text_and_hover_only_buttons() {
    let mut h = harness(rig(toast()));
    assert!(h.query_by_label("Upload complete").is_some());
    assert!(h.query_by_label("https://x/y.png").is_some());
    // Not hovered: no buttons
    assert!(h.query_by_label("Copy URL").is_none());
    // Hovered: the default label of CopyUrl and the custom label of OpenFile
    h.state_mut().hovered = true;
    h.run();
    assert!(h.query_by_label("Copy URL").is_some());
    assert!(h.query_by_label("Open").is_some());
    // Leaving hides them again
    h.state_mut().hovered = false;
    h.run();
    assert!(h.query_by_label("Copy URL").is_none());
}

/// Ported: toast.test.tsx "left, middle and right clicks run the configured actions; a button runs its own".
/// Covers: [F-TASK-10][FS-16-01] a button press runs only its own action and a dismissing one also closes.
#[test]
fn a_button_runs_its_own_action_and_a_dismissing_one_closes() {
    let mut r = rig(toast());
    r.hovered = true;
    let mut h = harness(r);
    h.get_by_label("Copy URL").click();
    h.run();
    // The non-dismissing button reports its action only
    assert_eq!(
        h.state().actions.borrow().clone(),
        vec![Action::Click("CopyUrl".to_owned())]
    );
    h.state().actions.borrow_mut().clear();
    h.get_by_label("Open").click();
    h.run();
    // The dismissing one reports the action and the close
    assert_eq!(
        h.state().actions.borrow().clone(),
        vec![Action::Click("OpenFile".to_owned()), Action::Close]
    );
}

/// Each toast button action the original offers, one button at a time: the press reports exactly that action.
/// Covers: [F-TASK-14][F-TASK-15][F-TASK-16][F-TASK-17][F-TASK-18][F-TASK-19][F-TASK-20][F-TASK-21]
/// Covers: [F-TASK-22][F-TASK-23][F-TASK-24][FS-16-01]
#[test]
fn every_toast_action_button_reports_its_own_action() {
    let actions = [
        ToastClickAction::AnnotateImage,
        ToastClickAction::CopyImageToClipboard,
        ToastClickAction::CopyFile,
        ToastClickAction::CopyFilePath,
        ToastClickAction::CopyUrl,
        ToastClickAction::OpenFile,
        ToastClickAction::OpenFolder,
        ToastClickAction::OpenUrl,
        ToastClickAction::Upload,
        ToastClickAction::PinToScreen,
        ToastClickAction::DeleteFile,
    ];
    // One rig per action so every button is on screen
    for action in actions {
        let mut t = toast();
        t.buttons = vec![ToastButton {
            action,
            label: None,
            icon: None,
            dismiss_notification: false,
        }];
        let mut r = rig(t);
        r.hovered = true;
        let mut h = harness(r);
        let name = format!("{action:?}");
        let id = sx_ui_kit::a11y::make_id(&["shell", "08", "button", &name]);
        h.get_by(|n| n.author_id() == Some(id.as_str())).click();
        h.run();
        assert_eq!(
            h.state().actions.borrow().clone(),
            vec![Action::Click(name)],
            "{action:?}"
        );
    }
}

/// Ported: toast.test.tsx "picture URL" (issue 005): the picture is a file URI, no bytes kept by the window.
/// Covers: [F-TASK-10][PERF-SOAK] the toast keeps no picture bytes of its own, only the file URI egui loads and releases.
#[test]
fn the_picture_is_a_file_uri_not_kept_bytes() {
    // Steps: set up, act, then check the result as the ported case does
    let mut t = toast();
    t.image_path = Some("/p/a.png".into());
    let uri = sx_feature_notifications::ui::logic::picture_uri(&t);
    assert_eq!(uri.as_deref(), Some("file:///p/a.png"));
    assert_eq!(sx_feature_notifications::ui::logic::picture_uri(&toast()), None);
}

/// Ported: toast.test.tsx "fades after the duration and ends after the fade".
/// Covers: [F-TASK-11][FS-16-02] shown for the duration, then fading, then closed after the fade.
#[test]
fn fades_after_the_duration_and_ends_after_the_fade() {
    let mut c = ToastClock::new(4.0, 1.0);
    assert_eq!(c.phase(), ToastPhase::Shown);
    c.advance(4.0);
    assert_eq!(c.phase(), ToastPhase::Fading);
    // Half way through the fade the toast is half transparent
    c.advance(0.5);
    assert!(c.opacity() < 1.0 && c.opacity() > 0.0);
    c.advance(0.5);
    assert_eq!(c.phase(), ToastPhase::Closed);
}

/// Ported: toast.test.tsx "hovering keeps the toast open and restarts the cycle when the pointer leaves".
/// Covers: [F-TASK-11][FS-16-02] hovering pauses the countdown and leaving restarts the full cycle.
#[test]
fn hovering_pauses_and_leaving_restarts_the_cycle() {
    let mut c = ToastClock::new(4.0, 1.0);
    c.advance(3.0);
    c.set_hovered(true);
    // An hour of hovering never closes it
    c.advance(3600.0);
    assert_eq!(c.phase(), ToastPhase::Shown);
    c.set_hovered(false);
    c.advance(4.9);
    assert_ne!(c.phase(), ToastPhase::Closed);
    c.advance(0.2);
    assert_eq!(c.phase(), ToastPhase::Closed);
}

/// Ported: toast.test.ts "places the toast in the chosen corner or edge of the work area with a 10 px margin".
/// Covers: [F-TASK-12][FS-16-03] nine placements, a garbage value falls back to BottomRight (the enum has no garbage).
#[test]
fn placement_uses_a_ten_point_margin() {
    // Steps: set up, act, then check the result as the ported case does
    let area = WorkArea {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    };
    let size = (400.0, 200.0);
    let at = |p| toast_position(p, area, size);
    use ToastPlacement::*;
    assert_eq!(
        [
            at(TopLeft),
            at(TopCenter),
            at(TopRight),
            at(MiddleLeft),
            at(MiddleCenter),
            at(MiddleRight),
            at(BottomLeft),
            at(BottomCenter),
            at(BottomRight)
        ],
        [
            (10.0, 10.0),
            (300.0, 10.0),
            (590.0, 10.0),
            (10.0, 300.0),
            (300.0, 300.0),
            (590.0, 300.0),
            (10.0, 590.0),
            (300.0, 590.0),
            (590.0, 590.0)
        ]
    );
}

/// Ported: toast.test.ts "respects a work area that does not start at the origin".
/// Covers: [F-TASK-12][FS-16-03] the work area's own origin is added.
#[test]
fn placement_respects_a_work_area_offset() {
    let area = WorkArea {
        x: 100.0,
        y: 50.0,
        width: 1000.0,
        height: 800.0,
    };
    assert_eq!(
        toast_position(ToastPlacement::TopLeft, area, (400.0, 200.0)),
        (110.0, 60.0)
    );
    assert_eq!(
        toast_position(ToastPlacement::BottomRight, area, (400.0, 200.0)),
        (690.0, 640.0)
    );
}

/// Ported: toast.test.ts "[F-TASK-13] sounds": the mime of a custom file by extension.
/// Covers: [F-TASK-13] mp3 is audio/mpeg, ogg audio/ogg, unknown or none audio/wav.
#[test]
fn sound_mime_by_extension() {
    assert_eq!(mime_of_sound("/s/ding.MP3"), "audio/mpeg");
    assert_eq!(mime_of_sound("a.ogg"), "audio/ogg");
    assert_eq!(mime_of_sound("a.unknown"), "audio/wav");
    assert_eq!(mime_of_sound("noext"), "audio/wav");
}

/// Ported: toast.test.ts "every built-in sound has tones; unknown names are silent".
/// Covers: [F-TASK-13] four built-in sounds have tones, unknown names none.
#[test]
fn built_in_sounds_have_tones() {
    // Each case is checked in turn
    for name in ["capture", "taskCompleted", "actionCompleted", "error"] {
        assert!(!built_in_tones(name).is_empty(), "{name}");
    }
    assert!(built_in_tones("nope").is_empty());
}
