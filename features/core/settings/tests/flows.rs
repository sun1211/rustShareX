//! The dialog flows of the settings window on the test kernel: the backup dialogs, the personal folder and the import
//! wizard leave their outcome in a slice the window reads (R5-13).
//! Ported from: `$TS packages/ui-dom/test/{backup-dialogs,import-wizard}.test.tsx` (the service side of each case).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Options, Rig};
use serde_json::json;
use std::path::Path;
use sx_feature_settings::flows::{BackupFlow, BackupOp, ImportFlow};

const SRC: &str = "/home/Documents/ShareX";

/// The backup slice after the last command.
fn backup(r: &Rig) -> BackupFlow {
    r.k.view().get::<BackupFlow>().unwrap().clone()
}

/// The import slice after the last command.
fn wizard(r: &Rig) -> ImportFlow {
    r.k.view().get::<ImportFlow>().unwrap().clone()
}

/// A loaded rig with the backup dialog opened for `op`.
fn opened(r: &mut Rig, op: &str) {
    r.load();
    r.ui("settings.backup.open", json!({ "op": op })).unwrap();
}

/// Covers: [F-SET-14] opening a dialog clears the last outcome; closing hides it
#[test]
fn opening_a_backup_dialog_starts_clean_and_closing_hides_it() {
    let mut r = Rig::new();
    opened(&mut r, "export");
    // 1. Open: the op is set and nothing is decided yet
    let flow = backup(&r);
    assert!(flow.open && flow.op == BackupOp::Export);
    assert!(!flow.done && flow.message_key.is_none() && flow.chosen.is_none());
    // 2. A finished run leaves an outcome that a fresh open wipes
    r.ui("settings.backup.run", json!({ "path": "/out/a.sxb" }))
        .unwrap();
    assert!(backup(&r).done);
    r.ui("settings.backup.open", json!({ "op": "reset" })).unwrap();
    assert!(!backup(&r).done);
    // 3. Close hides it
    r.ui("settings.backup.close", json!({})).unwrap();
    assert!(!backup(&r).open);
}

/// Covers: [F-SET-14] Export passes the history choice and the password, and reports Done
#[test]
fn export_writes_the_archive_with_history_and_password_and_reports_done() {
    let mut r = Rig::new();
    r.put(&Rig::at("History.db"), "rows");
    opened(&mut r, "export");
    r.ui(
        "settings.backup.run",
        json!({ "path": "/out/a.sxb", "settings": true, "history": true, "password": "pw" }),
    )
    .unwrap();
    // The archive exists and the outcome is Done without a restart
    let flow = backup(&r);
    assert!(flow.done && !flow.restart && flow.message_key.is_none());
    assert!(r.exists("/out/a.sxb"));
    // Nothing selected is a failure with a reason, not an empty archive
    r.ui(
        "settings.backup.run",
        json!({ "path": "/out/b.sxb", "settings": false, "history": false }),
    )
    .unwrap();
    let flow = backup(&r);
    assert!(!flow.done && flow.message_key.as_deref() == Some("set-backup-failed"));
    assert!(!r.exists("/out/b.sxb"));
}

/// Covers: [F-SET-14] a failed export shows the reason of the host
#[test]
fn an_export_that_cannot_encrypt_shows_the_reason() {
    // Export without a cipher
    // Run the flow
    // The reason is kept
    let mut r = Rig::with(
        Options {
            cipher: false,
            ..Options::default()
        },
        |_| {},
    );
    opened(&mut r, "export");
    r.ui(
        "settings.backup.run",
        json!({ "path": "/out/a.sxb", "password": "pw" }),
    )
    .unwrap();
    let flow = backup(&r);
    assert!(!flow.done);
    assert_eq!(flow.message_key.as_deref(), Some("settings.export_no_cipher"));
}

/// Writes a backup with or without secrets and history and opens the import dialog on it.
fn backup_file(r: &mut Rig, secrets: bool, history: bool) {
    // Choose what the backup holds
    // Pick the file
    // Run the export
    r.load();
    r.put(&Rig::at("History.db"), "rows");
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ProxySettings.Password", "value": "pw-secret"}),
    )
    .unwrap();
    let password = secrets.then_some("pw");
    r.ui(
        "settings.export",
        json!({ "path": "/out/a.sxb", "history": history, "password": password }),
    )
    .unwrap();
    r.ui("settings.backup.open", json!({ "op": "import" })).unwrap();
}

/// Covers: [F-SET-15] a chosen backup is inspected: the password and history questions appear only when needed
#[test]
fn choosing_a_backup_asks_for_a_password_and_history_only_when_needed() {
    // 1. Secrets and history: both questions
    let mut r = Rig::new();
    backup_file(&mut r, true, true);
    r.ui("settings.backup.choose", json!({ "path": "/out/a.sxb" }))
        .unwrap();
    let flow = backup(&r);
    assert!(flow.needs_password && flow.has_history && flow.chosen.as_deref() == Some("/out/a.sxb"));
    // 2. A plain backup: neither
    let mut plain = Rig::new();
    backup_file(&mut plain, false, false);
    plain
        .ui("settings.backup.choose", json!({ "path": "/out/a.sxb" }))
        .unwrap();
    let flow = backup(&plain);
    assert!(!flow.needs_password && !flow.has_history);
    // 3. A file that is no backup keeps the form open with the reason
    plain.put("/out/junk.sxb", "not a zip");
    plain
        .ui("settings.backup.choose", json!({ "path": "/out/junk.sxb" }))
        .unwrap();
    assert_eq!(
        backup(&plain).message_key.as_deref(),
        Some("settings.import_invalid")
    );
}

/// Covers: [F-SET-15] an import without the password stays open and says so; with it, it restores and offers a restart
#[test]
fn import_needs_the_password_then_restores_and_offers_a_restart() {
    let mut r = Rig::new();
    backup_file(&mut r, true, true);
    r.ui("settings.backup.choose", json!({ "path": "/out/a.sxb" }))
        .unwrap();
    // 1. Without the password: refused, the password box stays
    r.ui("settings.backup.run", json!({ "path": "/out/a.sxb" }))
        .unwrap();
    let flow = backup(&r);
    assert!(!flow.done && flow.needs_password);
    assert_eq!(flow.message_key.as_deref(), Some("set-backup-needs-password"));
    // 2. A wrong password: the reason of the host
    r.ui(
        "settings.backup.run",
        json!({ "path": "/out/a.sxb", "password": "bad" }),
    )
    .unwrap();
    assert_eq!(
        backup(&r).message_key.as_deref(),
        Some("settings.import_wrong_password")
    );
    // 3. The right password with the history: done, restart offered
    r.ui(
        "settings.backup.run",
        json!({ "path": "/out/a.sxb", "password": "pw", "restore_history": true }),
    )
    .unwrap();
    let flow = backup(&r);
    assert!(flow.done && flow.restart && flow.message_key.is_none());
}

/// Covers: [F-SET-16] Reset restores the defaults and offers a restart
#[test]
fn reset_runs_from_the_dialog_and_offers_a_restart() {
    let mut r = Rig::new();
    opened(&mut r, "reset");
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ShowTray", "value": false}),
    )
    .unwrap();
    r.ui("settings.backup.run", json!({})).unwrap();
    // The default is back and the dialog says Done with a restart
    assert_eq!(r.app_member("ShowTray"), json!(true));
    let flow = backup(&r);
    assert!(flow.done && flow.restart);
}

/// Covers: [F-SET-14] the personal folder is stored in PersonalPath.cfg; a build that cannot store it says so
#[test]
fn the_personal_folder_is_stored_and_a_refusal_shows_the_reason() {
    // 1. Stored: the file holds the path and a restart is offered
    let mut r = Rig::new();
    opened(&mut r, "personal-folder");
    r.ui("settings.backup.run", json!({ "path": "/new" })).unwrap();
    let flow = backup(&r);
    assert!(flow.done && flow.restart);
    assert_eq!(
        r.read("/home/Documents/ShareX/PersonalPath.cfg").as_deref(),
        Some("/new")
    );
    // 2. Nowhere to store it: the reason
    let mut none = Rig::with(
        Options {
            personal_config: None,
            ..Options::default()
        },
        |_| {},
    );
    opened(&mut none, "personal-folder");
    none.ui("settings.backup.run", json!({ "path": "/bad" })).unwrap();
    let flow = backup(&none);
    assert!(!flow.done);
    assert_eq!(
        flow.message_key.as_deref(),
        Some("settings.personal_folder_failed")
    );
}

/// Seeds an original install.
fn seed(p: &sx_platform::bundle::Platform) {
    let put = |path: &str, text: &str| {
        p.fs.write_atomic(Path::new(path), text.as_bytes(), false)
            .unwrap()
    };
    put(
        &format!("{SRC}/ApplicationConfig.json"),
        r#"{"ApplicationVersion":"21.0.0","ShowTray":false}"#,
    );
}

/// Covers: [F-SET-20][S-NEW-03] the wizard lists the detected installs and the state of any folder
#[test]
fn the_wizard_detects_installs_and_inspects_a_chosen_folder() {
    let mut r = Rig::with(Options::default(), seed);
    r.load();
    r.ui("settings.wizard.open", json!({})).unwrap();
    // 1. The default candidate with a config is found and its state recorded
    let flow = wizard(&r);
    assert!(flow.open);
    assert_eq!(flow.detected, vec![SRC.to_owned()]);
    assert_eq!(flow.states.get(SRC).map(String::as_str), Some("found"));
    // 2. An empty folder and an unreadable one
    r.put("/bad/ApplicationConfig.json", "{ not json");
    r.ui("settings.wizard.inspect", json!({ "folder": "/empty" }))
        .unwrap();
    r.ui("settings.wizard.inspect", json!({ "folder": "/bad" }))
        .unwrap();
    let flow = wizard(&r);
    assert_eq!(
        flow.states.get("/empty").map(String::as_str),
        Some("nothing-found")
    );
    assert_eq!(flow.states.get("/bad").map(String::as_str), Some("unreadable"));
    // 3. With nothing installed there is nothing to list
    let mut empty = Rig::new();
    empty.load();
    empty.ui("settings.wizard.open", json!({})).unwrap();
    assert!(wizard(&empty).detected.is_empty());
}

/// Covers: [F-SET-20][S-NEW-04] the import leaves a report; a failure leaves its message and no report
#[test]
fn the_wizard_run_stores_the_report_and_a_failure_its_message() {
    let mut r = Rig::with(Options::default(), seed);
    r.load();
    r.ui("settings.wizard.open", json!({})).unwrap();
    // 1. Run: settings imported, history skipped (not selected), integrations to re-apply
    r.ui(
        "settings.wizard.run",
        json!({ "folder": SRC, "items": ["settings"] }),
    )
    .unwrap();
    let flow = wizard(&r);
    assert!(flow.error_key.is_none());
    let report = flow.report.unwrap();
    assert_eq!(report.source_folder, SRC);
    // The line of an imported item names what it brought (`$TS` `import-report.tsx`: `${item}: ${detail}`)
    assert!(
        report
            .imported
            .iter()
            .any(|item| item == "settings: ApplicationConfig.json"),
        "{:?}",
        report.imported
    );
    assert!(
        report
            .skipped
            .iter()
            .any(|(item, reason)| item == "history" && reason == "not selected")
    );
    assert!(!report.integrations_to_reapply.is_empty());
    // 2. A refused import keeps the wizard open on its error
    r.ui(
        "settings.wizard.run",
        json!({ "folder": SRC, "items": ["bogus"] }),
    )
    .unwrap();
    let flow = wizard(&r);
    assert!(flow.report.is_none() && flow.error_key.is_some());
}

/// Covers: [UI-F-6-01][S-NEW-04] the wizard's report lists the values that do nothing here: the window line has no file name, the copied text has it
#[test]
fn the_wizard_report_lists_the_inert_values_of_the_import() {
    let mut r = Rig::with(Options::default(), |p| {
        p.fs.write_atomic(
            Path::new(&format!("{SRC}/ApplicationConfig.json")),
            br#"{"ApplicationVersion":"21.0.0","BrowserPath":"/no/such/browser"}"#,
            false,
        )
        .unwrap();
    });
    r.load();
    r.ui("settings.wizard.open", json!({})).unwrap();
    r.ui(
        "settings.wizard.run",
        json!({ "folder": SRC, "items": ["settings"] }),
    )
    .unwrap();
    let report = wizard(&r).report.unwrap();
    // 1. The window's section line is `key (kind): value`
    let sections = report.sections();
    let (_, lines) = sections
        .iter()
        .find(|(heading, _)| *heading == "Inert on this machine")
        .unwrap();
    assert_eq!(lines, &["BrowserPath (path): /no/such/browser".to_owned()]);
    // 2. The copied text names the file as well (`import-report-text.ts`)
    assert!(
        report.text().contains(
            "Inert on this machine (1)\n  - ApplicationConfig BrowserPath (path): /no/such/browser"
        ),
        "{}",
        report.text()
    );
}

/// Covers: [UI-F-6-01][S-NEW-04] the accounts to reconnect are the OAuth2 members that hold a token (`ImgurOAuth2Info`), not the secrets to type again
#[test]
fn the_wizard_report_lists_the_signed_in_accounts_to_reconnect() {
    let mut r = Rig::with(Options::default(), |p| {
        p.fs.write_atomic(
            Path::new(&format!("{SRC}/UploadersConfig.json")),
            br#"{"ApplicationVersion":"21.0.0","ImgurOAuth2Info":{"Token":{"access_token":"tok","refresh_token":""}}}"#,
            false,
        )
        .unwrap();
    });
    r.load();
    r.ui("settings.wizard.open", json!({})).unwrap();
    r.ui(
        "settings.wizard.run",
        json!({ "folder": SRC, "items": ["destinations"] }),
    )
    .unwrap();
    let report = wizard(&r).report.unwrap();
    assert_eq!(report.accounts_to_reconnect, ["ImgurOAuth2Info"]);
    // The token itself is in no line of the report
    assert!(
        !report.text().contains("tok\n") && !report.text().contains(": tok"),
        "{}",
        report.text()
    );
}

/// A report with every section filled but the warnings.
fn sample_report() -> sx_feature_settings::flows::ReportView {
    sx_feature_settings::flows::ReportView {
        source_folder: "C:\\Users\\a\\Documents\\ShareX".to_owned(),
        imported: vec!["settings".to_owned(), "workflows".to_owned()],
        skipped: vec![("history".to_owned(), "No History.db".to_owned())],
        secrets_to_reenter: vec!["dropbox".to_owned()],
        accounts_to_reconnect: vec!["imgur".to_owned(), "dropbox".to_owned()],
        integrations_to_reapply: vec!["Explorer context menu".to_owned()],
        ..Default::default()
    }
}

/// Ported: "the report text lists each non-empty section"
/// Covers: [F-SET-19][F-SET-20][S-NEW-04]
#[test]
fn the_report_text_lists_each_non_empty_section() {
    let text = sample_report().text();
    assert!(
        text.starts_with("Import from C:\\Users\\a\\Documents\\ShareX"),
        "{text}"
    );
    assert!(
        text.contains("Imported (2)\n  - settings\n  - workflows"),
        "{text}"
    );
    assert!(text.contains("Secrets to re-enter (1)\n  - dropbox"), "{text}");
    assert!(
        text.contains("Integrations to re-apply (1)\n  - Explorer context menu"),
        "{text}"
    );
    // Empty sections leave no heading, and no value of a secret is in the text
    assert!(!text.contains("Warnings") && !text.contains("Inert"), "{text}");
}
