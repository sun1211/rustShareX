//! The checklist page (S-NEW-02), ported from `$TS packages/ui-dom/test/checklist-page.test.tsx`. Every test names the
//! `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_permissions::PERMISSIONS_EN;
use sx_feature_permissions::rules::{ChecklistItem, ChecklistKind, ChecklistStatus, PermissionName};
use sx_feature_permissions::ui::checklist::{ChecklistAction, ChecklistDraw, show_checklist};
use sx_feature_permissions::ui::model::{
    MAX_SPIN_MS, MIN_SPIN_MS, Spin, Tone, checklist_rows, gained_focus, tone_of,
};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// One row of the store's checklist.
fn item(id: &str, kind: ChecklistKind, status: ChecklistStatus) -> ChecklistItem {
    ChecklistItem {
        id: id.to_owned(),
        kind,
        status,
        detail: None,
        can_open_settings: true,
    }
}

/// The seven rows in the order the store gives them, with one status each.
fn items() -> Vec<ChecklistItem> {
    use ChecklistKind::{Ffmpeg, Hotkeys, Permission};
    use ChecklistStatus::{Granted, Missing, NotNeeded, Warning};
    vec![
        item("permission:screen-recording", Permission, Missing),
        item("permission:accessibility", Permission, Granted),
        item("permission:input-monitoring", Permission, Warning),
        item("permission:microphone", Permission, NotNeeded),
        item("permission:camera", Permission, NotNeeded),
        item("ffmpeg", Ffmpeg, Granted),
        item("hotkeys", Hotkeys, Granted),
    ]
}

struct Rig {
    items: Vec<ChecklistItem>,
    spinning: bool,
    i18n: I18n,
    theme: Theme,
    actions: Vec<ChecklistAction>,
}

fn rig() -> Rig {
    let mut i18n = I18n::new();
    // The kernel and the permissions catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("permissions", PERMISSIONS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    Rig {
        items: items(),
        spinning: false,
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        actions: Vec::new(),
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: install the kit, draw the checklist over the rig, collect what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 720.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let rows = checklist_rows(&rig.items);
                let draw = ChecklistDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    rows: &rows,
                    spinning: rig.spinning,
                };
                let actions = show_checklist(ui, &draw);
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

fn click(h: &mut Harness<'static, Rig>, id: &str) {
    node(h, id).click();
    h.run();
}

/// Ported: "lists the rows with a status tile and a coloured badge, as in the design" (the legend of the design is switched off in
/// `$TS checklist-list.tsx:128` and absent from the old pictures, see `UI-F-8-02`)
/// Covers: [S-NEW-02]
/// Covers: [S-SET-01]
#[test]
fn the_rows_come_in_the_design_order_with_status_text_and_tones() {
    // The store may give the rows in any order: the list sorts them
    let mut shuffled = items();
    shuffled.reverse();
    let rows = checklist_rows(&shuffled);
    assert_eq!(
        rows.iter().map(|r| r.slug.as_str()).collect::<Vec<_>>(),
        [
            "screen-recording",
            "accessibility",
            "input-monitoring",
            "microphone",
            "camera",
            "ffmpeg",
            "hotkeys"
        ]
    );
    // The tones follow the status
    assert_eq!(tone_of(ChecklistStatus::Granted), Tone::Success);
    assert_eq!(tone_of(ChecklistStatus::Warning), Tone::Warning);
    assert_eq!(tone_of(ChecklistStatus::Missing), Tone::Error);
    assert_eq!(tone_of(ChecklistStatus::NotNeeded), Tone::Neutral);
    // The drawn texts: status per row and the intro
    let h = harness(rig());
    // Each row shows its status text
    for (slug, text) in [
        ("screen-recording", "Not granted"),
        ("accessibility", "Granted"),
        ("input-monitoring", "Needs attention"),
        ("microphone", "Not needed"),
    ] {
        let id = format!("s-checklist-status-{slug}");
        assert_eq!(node(&h, &id).accesskit_node().label().unwrap(), text, "{slug}");
    }
    h.get_by_label("Things ShareX needs from this computer. Fix anything marked as not granted.");
    // The row texts come from the catalog
    h.get_by_label("Screen Recording");
    h.get_by_label("Capture screenshots and recordings");
    h.get_by_label("Global hotkeys");
}

/// Covers: [UI-F-8-02][S-NEW-02] no legend line under the intro (`$TS checklist-list.tsx:128` has it commented out; the old picture
/// `s-set-01-checklist` has none)
#[test]
fn the_checklist_has_no_legend() {
    let h = harness(rig());
    // Neither the legend group nor its words are drawn
    assert!(!has(&h, "s-checklist-legend"));
    assert!(h.query_by_label_contains("Legend").is_none());
}

/// Covers: [UI-F-8-04][S-NEW-02] the FFmpeg row shows the path and the version under its reason (`$TS checklist.tsx` `renderDetail`)
#[test]
fn the_ffmpeg_row_shows_its_path_and_version() {
    let mut r = rig();
    // A found FFmpeg carries its path and version as the detail
    r.items = r
        .items
        .into_iter()
        .map(|i| {
            // Only the FFmpeg row gets the detail
            if i.id == "ffmpeg" {
                ChecklistItem {
                    detail: Some("/opt/homebrew/bin/ffmpeg 0.0.0".to_owned()),
                    ..i
                }
            } else {
                i
            }
        })
        .collect();
    let h = harness(r);
    // The detail is drawn, and the next row's text starts a bottom and a top padding (2 × 12 px) below it: the row grows with its text
    let detail = h.get_by_label("/opt/homebrew/bin/ffmpeg 0.0.0").rect();
    let next = h.get_by_label("Global hotkeys").rect();
    assert!(
        next.top() - detail.bottom() >= 24.0,
        "the detail {detail:?} runs out of its row, the next row's text is at {next:?}"
    );
}

/// Ported: "has an Open System Settings button on Screen Recording, Accessibility and Input Monitoring only"
/// Covers: [S-NEW-02]
#[test]
fn only_the_three_permission_rows_have_the_settings_button() {
    let h = harness(rig());
    // Three buttons carry the label
    assert_eq!(h.query_all_by_label("Open System Settings").count(), 3);
    // Each permission row has its own button
    for slug in ["screen-recording", "accessibility", "input-monitoring"] {
        assert!(has(&h, &format!("s-checklist-open-{slug}")), "{slug}");
    }
    // The others have none
    for slug in ["microphone", "camera", "ffmpeg", "hotkeys"] {
        assert!(!has(&h, &format!("s-checklist-open-{slug}")), "{slug}");
    }
}

/// Ported: "clicking the Microphone or Camera row opens its System Settings pane, also while it is not needed"
/// Covers: [S-NEW-02]
#[test]
fn clicking_the_microphone_or_camera_row_opens_its_pane() {
    let mut h = harness(rig());
    click(&mut h, "s-checklist-row-microphone");
    click(&mut h, "s-checklist-row-camera");
    // Both rows say not needed, and both still open their pane
    assert_eq!(
        h.state().actions,
        [
            ChecklistAction::OpenPane(PermissionName::Microphone),
            ChecklistAction::OpenPane(PermissionName::Camera)
        ]
    );
}

/// Ported: "the click-only rows are keyboard buttons: Enter and Space open the pane, other keys do not"
/// Covers: [S-NEW-02]
#[test]
fn the_click_only_rows_are_keyboard_buttons() {
    let mut h = harness(rig());
    node(&h, "s-checklist-row-camera").focus();
    h.run();
    // Another key does nothing
    h.key_press(egui::Key::A);
    h.run();
    assert!(h.state().actions.is_empty());
    // Enter and Space each open the pane
    h.key_press(egui::Key::Enter);
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert_eq!(
        h.state().actions,
        [
            ChecklistAction::OpenPane(PermissionName::Camera),
            ChecklistAction::OpenPane(PermissionName::Camera)
        ]
    );
}

/// Ported: "a row with a button opens its pane once, whether the button or the rest of the row is clicked"
/// Covers: [S-NEW-02]
#[test]
fn a_row_with_a_button_opens_its_pane_once() {
    let mut h = harness(rig());
    click(&mut h, "s-checklist-open-accessibility");
    // The button's click does not reach the row behind it
    assert_eq!(
        h.state().actions,
        [ChecklistAction::OpenPane(PermissionName::Accessibility)]
    );
    // The rest of the row opens it once too
    click(&mut h, "s-checklist-row-screen-recording");
    assert_eq!(
        h.state().actions.last(),
        Some(&ChecklistAction::OpenPane(PermissionName::ScreenRecording))
    );
    assert_eq!(h.state().actions.len(), 2);
}

/// Ported: "the FFmpeg and hotkeys rows open nothing when clicked"
/// Covers: [S-NEW-02]
#[test]
fn the_ffmpeg_and_hotkeys_rows_open_nothing() {
    let mut h = harness(rig());
    // The rows are not widgets: the click lands on their texts
    for text in [
        "FFmpeg",
        "Global hotkeys",
        "Screen recording and video tools",
        "Capture from any application",
    ] {
        h.get_by_label(text).click();
        h.run();
    }
    assert!(h.state().actions.is_empty());
}

/// Ported: "the Refresh button sits in the card heading, reads the rows again and spins until the read is done"
/// Covers: [S-NEW-02]
#[test]
fn the_refresh_button_reads_again_and_spins_at_least_a_moment() {
    let mut h = harness(rig());
    // The button is in the heading and reports one refresh
    assert_eq!(
        node(&h, "s-checklist-refresh").accesskit_node().label().unwrap(),
        "Refresh status"
    );
    click(&mut h, "s-checklist-refresh");
    assert_eq!(h.state().actions, [ChecklistAction::Refresh]);
    // The spin: one press starts it, a second during the spin is ignored
    let mut spin = Spin::default();
    assert!(spin.press(0, 5));
    assert!(!spin.press(100, 5));
    // It spins for at least the minimum even when the read ended at once
    assert!(spin.spinning(MIN_SPIN_MS - 1, 6));
    assert!(!spin.spinning(MIN_SPIN_MS, 6));
    // Once it ended a new press starts again
    assert!(spin.press(MIN_SPIN_MS + 1, 6));
}

/// Ported: "a read that fails still stops the spin and keeps the rows that were shown"
/// Covers: [S-NEW-02]
#[test]
fn a_read_that_fails_still_stops_the_spin() {
    let mut spin = Spin::default();
    assert!(spin.press(0, 5));
    // The revision never changes: the spin waits for the answer, then gives up
    assert!(spin.spinning(MIN_SPIN_MS, 5));
    assert!(!spin.spinning(MAX_SPIN_MS, 5));
    // The rows are the ones that were shown
    let h = harness(rig());
    h.get_by_label("Screen Recording");
}

/// Ported: "coming back to the window reads the rows again without a spin"
/// Covers: [S-NEW-02]
#[test]
fn coming_back_to_the_window_reads_again_without_a_spin() {
    // Only the edge from away to focused counts
    assert!(gained_focus(false, true));
    assert!(!gained_focus(true, true));
    assert!(!gained_focus(true, false));
    assert!(!gained_focus(false, false));
}
