//! Ported from: `$TS packages/ui-dom/test/import-report.test.tsx` (the text-form case).

use sx_config::import_report::{InertValue, InstallImportReport, ReportItem, import_report_text};

/// Covers: [F-SET-19]
#[test]
fn the_report_text_lists_each_non_empty_section() {
    // Scenario: the text form of the sample report; Warnings is empty
    let item = |a: &str, b: &str| ReportItem {
        item: a.to_owned(),
        detail: b.to_owned(),
    };
    let report = InstallImportReport {
        source_folder: "C:\\Users\\a\\Documents\\ShareX".to_owned(),
        imported: vec![
            item("settings", "ApplicationConfig.json"),
            item("workflows", "3 workflows"),
        ],
        skipped: vec![item("history", "No History.db")],
        inert: vec![InertValue {
            file: "ApplicationConfig.json".to_owned(),
            key: "ScreenshotsFolder".to_owned(),
            kind: "path".to_owned(),
            value: "D:\\Shots".to_owned(),
        }],
        secrets_to_reenter: vec!["dropbox".to_owned()],
        accounts_to_reconnect: vec!["imgur".to_owned(), "dropbox".to_owned()],
        integrations_to_reapply: vec!["Explorer context menu".to_owned()],
        warnings: vec![],
    };
    let text = import_report_text(&report);
    assert!(text.contains("Import from C:\\Users\\a\\Documents\\ShareX"));
    assert!(text.contains("Imported (2)\n  - settings: ApplicationConfig.json"));
    assert!(text.contains(
        "Inert on this machine (1)\n  - ApplicationConfig.json ScreenshotsFolder (path): D:\\Shots"
    ));
    assert!(text.contains("Secrets to re-enter (1)\n  - dropbox"));
    assert!(text.contains("Integrations to re-apply (1)\n  - Explorer context menu"));
    assert!(!text.contains("Warnings"));
    // No trailing blank line
    assert!(text.ends_with("Explorer context menu"));
    // An empty report is only the header
    assert_eq!(import_report_text(&InstallImportReport::default()), "Import from");
}
