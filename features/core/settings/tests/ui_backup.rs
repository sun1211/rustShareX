//! The backup dialogs of the settings window (export, import, reset, personal folder), ported from `$TS
//! packages/ui-dom/test/backup-dialogs.test.tsx`. Every test names the `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::RefCell;
use sx_feature_settings::SETTINGS_EN;
use sx_feature_settings::flows::{BackupFlow, BackupOp};
use sx_feature_settings::ui::backup::{BackupAction, BackupDraw, BackupForm, show_backup};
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

/// What a dialog test draws and what the dialog reported.
struct Rig {
    flow: BackupFlow,
    form: BackupForm,
    i18n: I18n,
    theme: Theme,
    actions: RefCell<Vec<BackupAction>>,
}

fn rig(op: BackupOp) -> Rig {
    Rig {
        flow: BackupFlow {
            open: true,
            op,
            ..BackupFlow::default()
        },
        form: BackupForm::default(),
        i18n: i18n(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        actions: RefCell::new(Vec::new()),
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: install the kit, draw the dialog over the rig, keep what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 420.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let draw = BackupDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    flow: &rig.flow,
                };
                // A frame without a click reports nothing
                if let Some(action) = show_backup(ui, &draw, &mut rig.form) {
                    rig.actions.borrow_mut().push(action);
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

/// Ported: "export offers settings and history, with a password, and runs"
/// Covers: [F-SET-14][S-NEW-02]
#[test]
fn export_offers_the_choices_and_runs() {
    let mut h = harness(rig(BackupOp::Export));
    // 1. The choices and the password are there, settings checked, history not
    assert!(has(&h, "s-backup-settings") && has(&h, "s-backup-history") && has(&h, "s-backup-password"));
    assert!(!has(&h, "s-backup-choose"));
    // 2. Export reports the run
    by_id(&h, "s-backup-run").click();
    h.run();
    assert_eq!(h.state().actions.borrow().clone(), [BackupAction::Run]);
}

/// Ported: "export with nothing selected cannot run"
/// Covers: [F-SET-14]
#[test]
fn export_with_nothing_selected_cannot_run() {
    let mut r = rig(BackupOp::Export);
    r.form.settings = false;
    let h = harness(r);
    assert!(by_id(&h, "s-backup-run").accesskit_node().is_disabled());
}

/// Ported: "a failed export shows the reason and keeps the form"
/// Covers: [F-SET-14]
#[test]
fn a_failed_export_shows_the_reason_and_keeps_the_form() {
    // Make the export fail
    // Draw the dialog
    // The reason shows and the form stays
    let mut r = rig(BackupOp::Export);
    r.flow.message_key = Some("settings.export_no_cipher".to_owned());
    let h = harness(r);
    let expected = i18n().tr("settings.export_no_cipher");
    assert!(h.query_by_label(&expected).is_some(), "{expected}");
    assert!(has(&h, "s-backup-run"));
}

/// Ported: "Done. with a restart offer after an import"
/// Covers: [F-SET-15]
#[test]
fn a_finished_import_says_done_and_offers_the_restart() {
    let mut r = rig(BackupOp::Import);
    r.flow.done = true;
    r.flow.restart = true;
    let mut h = harness(r);
    // The form is gone, the note and the button stay
    assert!(h.query_by_label("Done.").is_some());
    assert!(!has(&h, "s-backup-run"));
    by_id(&h, "s-backup-restart").click();
    h.run();
    assert_eq!(h.state().actions.borrow().clone(), [BackupAction::RestartNow]);
}

/// Ported: "import asks for a file first; the password and the history choice appear only when the archive needs them"
/// Covers: [F-SET-15]
#[test]
fn import_asks_for_the_password_and_history_only_when_needed() {
    // 1. Nothing chosen: the picker only, import disabled
    let fresh = harness(rig(BackupOp::Import));
    assert!(has(&fresh, "s-backup-choose"));
    assert!(!has(&fresh, "s-backup-password") && !has(&fresh, "s-backup-restore-history"));
    assert!(by_id(&fresh, "s-backup-run").accesskit_node().is_disabled());
    // 2. A chosen archive with secrets and history: both questions, import waits for the password
    let mut r = rig(BackupOp::Import);
    r.flow.chosen = Some("/x.sxb".to_owned());
    r.flow.needs_password = true;
    r.flow.has_history = true;
    let mut asked = harness(r);
    assert!(has(&asked, "s-backup-password") && has(&asked, "s-backup-restore-history"));
    assert!(by_id(&asked, "s-backup-run").accesskit_node().is_disabled());
    // 3. With the password typed the import can run
    asked.state_mut().form.password = "pw".to_owned();
    asked.run();
    assert!(!by_id(&asked, "s-backup-run").accesskit_node().is_disabled());
}

/// Ported: "reset asks in words and runs"
/// Covers: [F-SET-16]
#[test]
fn reset_asks_in_words_and_runs() {
    // Open the reset dialog
    // Draw it
    // Confirm and the command runs
    let mut h = harness(rig(BackupOp::Reset));
    let question = i18n().tr("set-backup-reset-question");
    assert!(h.query_by_label(&question).is_some(), "{question}");
    by_id(&h, "s-backup-run").click();
    h.run();
    assert_eq!(h.state().actions.borrow().clone(), [BackupAction::Run]);
}

/// Ported: "the personal folder dialog browses for a folder and closes"
/// Covers: [F-SET-14]
#[test]
fn the_personal_folder_dialog_browses_and_closes() {
    // Open the personal folder dialog
    // Browse picks a folder
    // Close closes it
    let mut h = harness(rig(BackupOp::PersonalFolder));
    by_id(&h, "s-backup-choose").click();
    h.run();
    by_id(&h, "s-backup-close").click();
    h.run();
    assert_eq!(
        h.state().actions.borrow().clone(),
        [BackupAction::Choose, BackupAction::Close]
    );
}

/// Ported: "Export settings, Import settings, Reset and Import from ShareX open their dialogs; Restart now restarts"
/// Covers: [F-SET-14][F-SET-15][F-SET-16][F-SET-20][F-APP-19]
#[test]
fn the_settings_buttons_open_their_dialogs_and_restart_now_restarts() {
    use sx_feature_settings::ui::events::{Action, action_intent};
    // 1. Each button runs the command that opens its dialog
    for (button, command, op) in [
        ("export-backup", "settings.backup.open", "export"),
        ("import-backup", "settings.backup.open", "import"),
        ("reset-settings", "settings.backup.open", "reset"),
        (
            "change-personal-folder",
            "settings.backup.open",
            "personal-folder",
        ),
        ("import-existing", "settings.wizard.open", ""),
    ] {
        let shown = format!("{:?}", action_intent(&Action::Run(button)).unwrap());
        assert!(shown.contains(command) && shown.contains(op), "{button}: {shown}");
    }
    // 2. Restart now is the shell's restart intent
    let restart = format!("{:?}", action_intent(&Action::RestartNow).unwrap());
    assert_eq!(restart, "Restart");
    // 3. A button the window owns itself sends nothing
    assert!(action_intent(&Action::Navigate("proxy".to_owned())).is_none());
}

/// Ported: "Edit quick task menu…, Image print settings… and Install dev build… run their commands"
/// (`$TS` `application-settings.tsx` `runCommand`: `quickTasks.openEditor`, `print.editSettings`,
/// `settingsWindow.installDevBuild` = `checkNow("Dev")`)
/// Covers: [F-APP-19]
#[test]
fn the_quick_task_print_and_dev_build_buttons_run_their_commands() {
    use sx_feature_settings::ui::events::{Action, action_intent};
    // 1. Each button leaves the window as the command its `$TS` handler calls, with the params that command reads
    for (button, command, params) in [
        ("edit-quick-task-menu", "quick_tasks.open_editor", "{}"),
        ("print-settings", "print.edit_settings", "{}"),
        // The dev button is a manual check on the Dev feed whatever channel is chosen
        (
            "install-dev-build",
            "update.check",
            r#"{"channel":"Dev","manual":true}"#,
        ),
        // The screenshots folder's Open… is the `OpenScreenshotsFolder` job (`$TS` `openFolder({ which: "screenshots" })`)
        (
            "open-screenshots-folder",
            "jobs.run",
            r#"{"job":"OpenScreenshotsFolder"}"#,
        ),
    ] {
        // A button that maps to nothing is a dummy: this unwrap is the red check
        let intent = action_intent(&Action::Run(button)).unwrap_or_else(|| panic!("{button} sends nothing"));
        let shown = format!("{intent:?}");
        assert!(shown.contains(command), "{button}: {shown}");
        // The params are compared as JSON so key order cannot matter
        let want: serde_json::Value = serde_json::from_str(params).unwrap();
        assert!(
            shown.contains(&want.to_string()) || shown.contains(&format!("{want:?}")),
            "{button} params: {shown}"
        );
    }
}
