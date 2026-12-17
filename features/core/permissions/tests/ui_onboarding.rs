//! The onboarding window (S-NEW-01), ported from `$TS packages/ui-dom/test/onboarding.test.tsx`. Every test names the
//! `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_permissions::PERMISSIONS_EN;
use sx_feature_permissions::rules::{ChecklistItem, ChecklistKind, ChecklistStatus, PermissionName};
use sx_feature_permissions::ui::model::{ScreenWatch, onboarding_rows};
use sx_feature_permissions::ui::onboarding::{OnboardingAction, OnboardingDraw, show_onboarding};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// One row of the store's checklist.
fn item(id: &str, kind: ChecklistKind, status: ChecklistStatus) -> ChecklistItem {
    ChecklistItem {
        id: id.to_owned(),
        kind,
        status,
        detail: None,
        can_open_settings: status != ChecklistStatus::NotNeeded,
    }
}

fn permission(slug: &str, status: ChecklistStatus) -> ChecklistItem {
    item(&format!("permission:{slug}"), ChecklistKind::Permission, status)
}

struct Rig {
    items: Vec<ChecklistItem>,
    watch: ScreenWatch,
    i18n: I18n,
    theme: Theme,
    actions: Vec<OnboardingAction>,
}

fn rig(items: Vec<ChecklistItem>) -> Rig {
    let mut i18n = I18n::new();
    // The kernel and the permissions catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("permissions", PERMISSIONS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    Rig {
        items,
        watch: ScreenWatch::default(),
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        actions: Vec::new(),
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: install the kit, note the screen permission, draw the window over the rig, collect what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(720.0, 560.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let restart_needed = rig.watch.observe(&rig.items);
                let rows = onboarding_rows(&rig.items);
                let draw = OnboardingDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    rows: &rows,
                    restart_needed,
                };
                let actions = show_onboarding(ui, &draw);
                rig.actions.extend(actions);
            },
            rig,
        );
    h.run();
    h
}

fn node<'a>(h: &'a Harness<'static, Rig>, id: &'a str) -> egui_kittest::Node<'a> {
    h.get_by(|n| n.author_id() == Some(id))
}

fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// Ported: "shows only the permission rows with their status and the English guidance"
/// Covers: [S-NEW-01]
/// Covers: [F-UI-21]
#[test]
fn only_the_permission_rows_show_with_status_and_guidance() {
    // Scenario: screen recording missing, accessibility granted, microphone not needed, FFmpeg missing
    let items = vec![
        permission("screen-recording", ChecklistStatus::Missing),
        permission("accessibility", ChecklistStatus::Granted),
        permission("microphone", ChecklistStatus::NotNeeded),
        item("ffmpeg", ChecklistKind::Ffmpeg, ChecklistStatus::Missing),
    ];
    // The filter keeps permissions only
    let only = onboarding_rows(&[
        item("ffmpeg", ChecklistKind::Ffmpeg, ChecklistStatus::Missing),
        permission("camera", ChecklistStatus::Granted),
    ]);
    assert_eq!(
        only.iter().map(|r| r.slug.as_str()).collect::<Vec<_>>(),
        ["camera"]
    );
    let h = harness(rig(items));
    // Each permission row shows its status text
    for (slug, text) in [
        ("screen-recording", "Not granted"),
        ("accessibility", "Granted"),
        ("microphone", "Not needed"),
    ] {
        let id = format!("s-onboarding-status-{slug}");
        assert_eq!(node(&h, &id).accesskit_node().label().unwrap(), text, "{slug}");
    }
    assert!(!has(&h, "s-onboarding-row-ffmpeg"));
    assert!(
        shown(&h, "Let ShareX capture your screen"),
        "Let ShareX capture your screen"
    );
    // The sentence of `$TS` `onboarding.tsx:36` (the arrow is part of it)
    h.get_by_label("ShareX needs a few permissions. You can change them later in Settings → Checklist.");
    assert!(
        shown(&h, "Capture screenshots and recordings"),
        "Capture screenshots and recordings"
    );
    // Rows that need nothing have no fix button
    assert!(!has(&h, "s-onboarding-open-microphone"));
    assert!(has(&h, "s-onboarding-open-screen-recording"));
}

/// Whether some node carries this text (a row's name repeats its text).
fn shown(h: &Harness<'static, Rig>, text: &str) -> bool {
    h.query_all_by_label(text).next().is_some()
}

/// Ported: "Open System Settings asks the host for that permission"
/// Covers: [S-NEW-01]
#[test]
fn open_system_settings_asks_for_that_permission() {
    let mut h = harness(rig(vec![permission(
        "screen-recording",
        ChecklistStatus::Missing,
    )]));
    node(&h, "s-onboarding-open-screen-recording").click();
    h.run();
    assert_eq!(
        h.state().actions,
        [OnboardingAction::OpenPane(PermissionName::ScreenRecording)]
    );
}

/// Ported: "Continue, Skip and Esc finish the onboarding"
/// Covers: [S-NEW-01]
/// Covers: [F-UI-21]
#[test]
fn continue_skip_and_escape_finish_the_onboarding() {
    let mut h = harness(rig(vec![permission("accessibility", ChecklistStatus::Missing)]));
    node(&h, "s-onboarding-continue").click();
    h.run();
    node(&h, "s-onboarding-skip").click();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    // Three ways out, three finishes
    assert_eq!(h.state().actions, [OnboardingAction::Finish; 3]);
    h.get_by_label("Skip");
    h.get_by_label("Continue");
}

/// Ported: "granting Screen Recording while the window is open offers a restart"
/// Covers: [S-NEW-01]
#[test]
fn granting_screen_recording_while_open_offers_a_restart() {
    let mut h = harness(rig(vec![permission(
        "screen-recording",
        ChecklistStatus::Missing,
    )]));
    assert!(!has(&h, "s-onboarding-restart"));
    // Scenario: the user grants it in System Settings and comes back
    h.state_mut().items = vec![permission("screen-recording", ChecklistStatus::Granted)];
    h.run();
    assert!(has(&h, "s-onboarding-restart"));
    assert!(shown(&h, "Restart ShareX to apply"), "Restart ShareX to apply");
    node(&h, "s-onboarding-restart-now").click();
    h.run();
    assert_eq!(h.state().actions, [OnboardingAction::Restart]);
    h.get_by_label("Restart");
}

/// Covers: [S-NEW-01]
#[test]
fn a_permission_granted_from_the_start_needs_no_restart() {
    // Only a grant seen while the window is open asks for the restart
    let mut watch = ScreenWatch::default();
    assert!(!watch.observe(&[permission("screen-recording", ChecklistStatus::Granted)]));
    assert!(!watch.observe(&[permission("screen-recording", ChecklistStatus::Granted)]));
    // A row that was missing and stays missing asks nothing
    let mut open = ScreenWatch::default();
    assert!(!open.observe(&[permission("screen-recording", ChecklistStatus::Missing)]));
    assert!(!open.observe(&[permission("screen-recording", ChecklistStatus::Missing)]));
    // Once seen, the offer stays even if the next read fails to show the row
    assert!(open.observe(&[permission("screen-recording", ChecklistStatus::Granted)]));
    assert!(open.observe(&[]));
}

/// The window as the old one opens: 640 x 560 (the harness keeps 8 px at every side).
fn at_old_size(rig: Rig) -> Harness<'static, Rig> {
    // The window opens at the standard size
    let mut h = harness(rig);
    h.set_size(egui::vec2(656.0, 576.0));
    h.run();
    h
}

/// The five permissions as the old picture shows them: Screen Recording refused, Accessibility granted, Input Monitoring needing
/// attention, Microphone and Camera not needed.
fn old_items() -> Vec<ChecklistItem> {
    vec![
        permission("screen-recording", ChecklistStatus::Missing),
        permission("accessibility", ChecklistStatus::Granted),
        permission("input-monitoring", ChecklistStatus::Warning),
        permission("microphone", ChecklistStatus::NotNeeded),
        permission("camera", ChecklistStatus::NotNeeded),
    ]
}

/// Asserts that `rect` is `x`, `y`, `w` by `h` in the old window (+ the harness's 8 px) within `slack` px.
fn assert_old(rect: egui::Rect, (x, y, w, h): (f32, f32, f32, f32), slack: f32, what: &str) {
    let want = egui::Rect::from_min_size(egui::pos2(8.0 + x, 8.0 + y), egui::vec2(w, h));
    // Each edge may be off by the rounding of the old picture only
    assert!(
        (rect.min - want.min).abs().max_elem() <= slack
            && (rect.size() - want.size()).abs().max_elem() <= slack,
        "{what}: {rect:?}, the old window has {want:?}"
    );
}

/// Covers: [UI-S-11-01][S-NEW-01] the onboarding is the old window: 20 px of padding, the title and the subtitle, one framed list
/// whose rows touch (icon, name over reason, a grey status pill, a 28 px *Open System Settings*), and the footer band with *Skip*
/// and the primary *Continue* on the window's bottom edge (s-new-01)
#[test]
fn onboarding_is_the_old_window() {
    // Scenario: the five permissions of the old picture
    let h = at_old_size(rig(old_items()));
    // Row 1 and row 3 are two lines high, row 2 is three (its reason wraps in the column the pill and the button leave): the
    // buttons, centred in their rows, are 59 px apart both times (50 / 2 - 14 + 1 + 66 / 2 - 14 = 59)
    let (b1, b2, b3) = (
        node(&h, "s-onboarding-open-screen-recording").rect(),
        node(&h, "s-onboarding-open-accessibility").rect(),
        node(&h, "s-onboarding-open-input-monitoring").rect(),
    );
    assert!((b2.top() - b1.top() - 59.0).abs() <= 2.0, "{b1:?} {b2:?}");
    assert!((b3.top() - b2.top() - 59.0).abs() <= 2.0, "{b2:?} {b3:?}");
    // The first button is 28 high, 150 wide, ends 11 px (10 padding + the frame's border) before the list's right edge (x 608)
    assert_old(
        b1,
        (459.0, 104.0, 150.0, 28.0),
        6.0,
        "Open System Settings of the first row",
    );
    // The pill is 10 px before the button
    let pill = node(&h, "s-onboarding-status-screen-recording").rect();
    assert!((b1.left() - pill.right() - 10.0).abs() <= 2.0, "{pill:?} {b1:?}");
    assert!((pill.height() - 22.0).abs() <= 1.0, "{pill:?}");
    // The footer: Continue ends 16 px before the window's padding, 34 high, 12 px under the band's top line (y 482)
    let (skip, go) = (
        node(&h, "s-onboarding-skip").rect(),
        node(&h, "s-onboarding-continue").rect(),
    );
    assert_old(go, (519.0, 494.0, 85.0, 34.0), 6.0, "Continue");
    assert!((go.left() - skip.right() - 8.0).abs() <= 2.0, "{skip:?} {go:?}");
    assert!((skip.top() - go.top()).abs() <= 1.0, "{skip:?} {go:?}");
}
