//! The import wizard (S-NEW-03) and the import report (S-NEW-04), ported from `$TS packages/ui-dom/test/
//! {import-wizard,import-report}.test.tsx`. Every test names the `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::RefCell;
use sx_feature_settings::SETTINGS_EN;
use sx_feature_settings::flows::{ImportFlow, InertLine, ReportView};
use sx_feature_settings::ui::report::{ReportAction, ReportDraw, show_report};
use sx_feature_settings::ui::wizard::{WizardAction, WizardDraw, WizardForm, show_wizard};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    // The kernel and the settings catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("settings", SETTINGS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    i18n
}

fn report() -> ReportView {
    ReportView {
        source_folder: "C:\\Users\\a\\Documents\\ShareX".to_owned(),
        imported: vec!["settings".to_owned(), "workflows".to_owned()],
        skipped: vec![("history".to_owned(), "No History.db".to_owned())],
        secrets_to_reenter: vec!["dropbox".to_owned()],
        accounts_to_reconnect: vec!["imgur".to_owned(), "dropbox".to_owned()],
        integrations_to_reapply: vec!["Explorer context menu".to_owned()],
        inert: vec![InertLine {
            file: "ApplicationConfig".to_owned(),
            key: "ScreenshotsFolder".to_owned(),
            kind: "path".to_owned(),
            value: "D:\\Shots".to_owned(),
        }],
        ..ReportView::default()
    }
}

/// What a test draws and what the window reported, for both windows.
struct Rig {
    flow: ImportFlow,
    form: WizardForm,
    report: ReportView,
    i18n: I18n,
    theme: Theme,
    wizard: RefCell<Vec<WizardAction>>,
    reported: RefCell<Vec<ReportAction>>,
}

fn rig() -> Rig {
    Rig {
        flow: ImportFlow {
            open: true,
            ..ImportFlow::default()
        },
        form: WizardForm::default(),
        report: report(),
        i18n: i18n(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        wizard: RefCell::new(Vec::new()),
        reported: RefCell::new(Vec::new()),
    }
}

/// A rig with one detected folder that holds an install.
fn detected() -> Rig {
    let mut r = rig();
    r.flow.detected = vec!["/Users/a/Documents/ShareX".to_owned()];
    r.flow
        .states
        .insert("/Users/a/Documents/ShareX".to_owned(), "found".to_owned());
    r
}

fn wizard(rig: Rig) -> Harness<'static, Rig> {
    // Steps: install the kit, draw the wizard, apply what it reports to the form like the window does
    let mut h = Harness::builder()
        .with_size(egui::vec2(640.0, 520.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let draw = WizardDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    flow: &rig.flow,
                };
                // A frame without a click reports nothing
                if let Some(action) = show_wizard(ui, &draw, &mut rig.form) {
                    rig.form.apply(&action);
                    rig.wizard.borrow_mut().push(action);
                }
            },
            rig,
        );
    h.run();
    h
}

fn reporting(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(640.0, 900.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let draw = ReportDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    report: &rig.report,
                };
                // A frame without a click reports nothing
                if let Some(action) = show_report(ui, &draw) {
                    rig.reported.borrow_mut().push(action);
                }
            },
            rig,
        );
    h.run();
    h
}

fn by_id<'a>(h: &'a Harness<'static, Rig>, id: &'static str) -> egui_kittest::Node<'a> {
    h.get_by(|n| n.author_id() == Some(id))
}

fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn off(h: &Harness<'static, Rig>, id: &'static str) -> bool {
    by_id(h, id).accesskit_node().is_disabled()
}

/// Ported: "shows the sections that have content with counts and leaves out the empty ones"
/// Covers: [F-SET-19][F-SET-20][S-NEW-04]
#[test]
fn the_report_shows_the_sections_with_content_and_counts() {
    let h = reporting(rig());
    assert!(h.query_by_label("C:\\Users\\a\\Documents\\ShareX").is_some());
    assert!(h.query_by_label("Imported (2)").is_some());
    assert!(h.query_by_label("Accounts to reconnect (2)").is_some());
    assert!(h.query_by_label("ScreenshotsFolder (path): D:\\Shots").is_some());
    // The warnings section is empty, so it is absent
    assert!(h.query_by_label_contains("Warnings").is_none());
}

/// Covers: [UI-F-6-02][S-NEW-04] a section header folds and unfolds its lines; a section of up to five lines starts open, a longer one closed
#[test]
fn a_section_header_toggles_its_lines() {
    let mut r = rig();
    r.report.warnings = (1..=6).map(|n| format!("warning {n}")).collect();
    let mut h = reporting(r);
    // 1. The two-line section starts open, the six-line one closed
    assert!(h.query_by_label("settings").is_some(), "imported lines are shown");
    assert!(
        h.query_by_label("warning 1").is_none(),
        "a long section starts closed"
    );
    // 2. A click on the header of the open section hides its lines
    by_id(&h, "s-report-imported-toggle").click();
    h.run();
    assert!(h.query_by_label("settings").is_none());
    // 3. A second click shows them again; the closed section opens with its own header
    by_id(&h, "s-report-imported-toggle").click();
    h.run();
    by_id(&h, "s-report-warnings-toggle").click();
    h.run();
    assert!(h.query_by_label("settings").is_some());
    assert!(h.query_by_label("warning 6").is_some());
}

/// Covers: [UI-F-6-03][S-NEW-04] Copy report and Close sit in a footer band pinned to the window's bottom, Close last at 20 px from the right edge
#[test]
fn the_footer_holds_copy_report_and_close_at_the_bottom_of_the_window() {
    let h = reporting(rig());
    let (copy, close) = (
        by_id(&h, "s-report-copy").rect(),
        by_id(&h, "s-report-close").rect(),
    );
    // The window is 640 x 900 and the list is short: the footer is still at the bottom
    assert!(close.max.y > 860.0, "close bottom {}", close.max.y);
    assert_eq!(close.min.y, copy.min.y);
    // Copy report first, Close last with the footer's 20 px right padding (8 px of the harness inset)
    assert!(copy.max.x < close.min.x);
    assert!(
        (close.max.x - (640.0 - 20.0 - 8.0)).abs() <= 1.0,
        "close right {}",
        close.max.x
    );
}

/// Ported: "Reconnect and Open page name the destination; Copy report; Close closes"
/// Covers: [F-SET-19][F-SET-20][S-NEW-04]
#[test]
fn reconnect_copy_and_close_report_what_the_user_chose() {
    // Open the report
    // Click each button
    // The window records the choice
    let mut h = reporting(rig());
    // Each report button is clicked in turn
    for id in [
        "s-report-accounts-action-0",
        "s-report-accounts-action-1",
        "s-report-integrations-open",
        "s-report-copy",
        "s-report-close",
    ] {
        by_id(&h, id).click();
        h.run();
    }
    assert_eq!(
        h.state().reported.borrow().clone(),
        [
            ReportAction::OpenDestination("imgur".to_owned()),
            ReportAction::OpenDestination("dropbox".to_owned()),
            ReportAction::OpenIntegrations,
            ReportAction::Copy,
            ReportAction::Close,
        ]
    );
}

/// Ported: "preselects the detected folder, goes through the six items with the keychain note, runs the import"
/// Covers: [F-SET-20][S-NEW-03]
#[test]
fn the_wizard_preselects_the_detected_folder_and_runs_the_chosen_items() {
    let mut h = wizard(detected());
    // 1. Step 1: Next is ready, Back is locked
    assert!(!off(&h, "s-import-next") && off(&h, "s-import-back"));
    by_id(&h, "s-import-next").click();
    h.run();
    // 2. Step 2: every item ticked, the keychain note shown
    for item in [
        "settings",
        "workflows",
        "destinations",
        "customuploaders",
        "history",
        "imageeffects",
    ] {
        assert!(has(&h, &format!("s-import-item-{item}")), "{item}");
    }
    assert!(
        h.query_by_label("Passwords and tokens are moved to the system keychain.")
            .is_some()
    );
    // 3. Untick history, run: the five items go out and the row of history says skipped
    by_id(&h, "s-import-item-history").click();
    h.run();
    by_id(&h, "s-import-run").click();
    h.run();
    let last = h.state().wizard.borrow().last().cloned();
    assert_eq!(
        last,
        Some(WizardAction::Run {
            folder: "/Users/a/Documents/ShareX".to_owned(),
            items: [
                "settings",
                "workflows",
                "destinations",
                "customUploaders",
                "imageEffects"
            ]
            .map(str::to_owned)
            .to_vec()
        })
    );
    // 4. Running: Cancel and Back are locked
    assert!(off(&h, "s-import-cancel") && off(&h, "s-import-back"));
    assert!(h.query_by_label("History: Skipped").is_some());
}

/// Ported: "nothing found points at Browse…; a folder without settings and an unreadable folder keep Next disabled"
/// Covers: [F-SET-20][S-NEW-03]
#[test]
fn nothing_found_points_at_browse_and_keeps_next_disabled() {
    // 1. Nothing detected: the note and a disabled Next
    let mut h = wizard(rig());
    assert!(h.query_by_label_contains("No ShareX installation").is_some());
    assert!(off(&h, "s-import-next"));
    by_id(&h, "s-import-browse").click();
    h.run();
    assert_eq!(h.state().wizard.borrow().clone(), [WizardAction::Browse]);
    // 2. A picked folder without settings, then an unreadable one
    for (state, text) in [
        (
            "nothing-found",
            "This folder does not contain ShareX settings (ApplicationConfig.json).",
        ),
        ("unreadable", "This folder cannot be read."),
    ] {
        let mut r = rig();
        r.flow.detected.clear();
        r.flow.states.insert("/picked".to_owned(), state.to_owned());
        r.form.selected = Some("/picked".to_owned());
        let h = wizard(r);
        assert!(h.query_by_label(text).is_some(), "{text}");
        assert!(off(&h, "s-import-next"));
    }
}

/// Ported: "Back returns to the source, Import needs one item, the .sxb option hands over and Cancel closes"
/// Covers: [F-SET-20][S-NEW-03]
#[test]
fn back_import_needs_one_item_the_sxb_option_hands_over_and_cancel_closes() {
    let mut h = wizard(detected());
    by_id(&h, "s-import-next").click();
    h.run();
    // 1. Untick all six: Import is disabled
    for item in [
        "settings",
        "workflows",
        "destinations",
        "customuploaders",
        "history",
        "imageeffects",
    ] {
        let id: &'static str = Box::leak(format!("s-import-item-{item}").into_boxed_str());
        by_id(&h, id).click();
        h.run();
    }
    assert!(off(&h, "s-import-run"));
    // 2. Back to the source, the .sxb option and Cancel
    by_id(&h, "s-import-back").click();
    h.run();
    assert!(has(&h, "s-import-sxb"));
    by_id(&h, "s-import-sxb").click();
    h.run();
    by_id(&h, "s-import-cancel").click();
    h.run();
    let seen = h.state().wizard.borrow().clone();
    assert!(
        seen.ends_with(&[WizardAction::ImportBackup, WizardAction::Cancel]),
        "{seen:?}"
    );
}

/// Ported: "a failed import stays on the progress step with its message"
/// Covers: [F-SET-20][S-NEW-03]
#[test]
fn a_failed_import_stays_on_the_progress_step_with_its_message() {
    let mut r = detected();
    r.form.step = sx_feature_settings::ui::wizard::WizardStep::Progress;
    r.flow.error_key = Some("settings.import_failed".to_owned());
    let h = wizard(r);
    let reason = i18n().tr("settings.import_failed");
    assert!(
        h.query_by_label(&format!("The import failed: {reason}"))
            .is_some()
    );
    // Cancel is free again
    assert!(!off(&h, "s-import-cancel"));
}
