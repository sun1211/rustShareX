//! Ported from: `$TS packages/ui-dom/test/import-report.test.tsx` (the text-form case).

use sx_config::import_report::{
    InertValue, InstallImportReport, KindedValue, ReportItem, import_report_text, kinded_values,
    looks_like_windows_path, oauth_accounts,
};
use sx_sharex_json::read_json;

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

/// Covers: [UI-F-6-01] the walk finds the tagged members of nested classes and of list items, under their dotted keys, and skips empty text
#[test]
fn the_walk_finds_path_device_and_font_members_below_nested_classes_and_list_items() {
    // Scenario: a workflow (list item) whose capture settings name a camera, next to an empty and an untagged member
    let doc = read_json(
        r#"{"Hotkeys":[{"TaskSettings":{"CaptureSettings":{"ScreenRecordCameraDeviceId":"cam-1","ScreenRecordMicrophoneDeviceId":""}}}]}"#,
    )
    .unwrap();
    let found = kinded_values("HotkeysConfig", &doc);
    assert_eq!(
        found,
        [KindedValue {
            key: "Hotkeys[0].TaskSettings.CaptureSettings.ScreenRecordCameraDeviceId".to_owned(),
            kind: "device",
            value: "cam-1".to_owned(),
        }]
    );
    // An unknown class and a value that is no object have nothing to visit
    assert!(kinded_values("NoSuchClass", &doc).is_empty());
    assert!(kinded_values("HotkeysConfig", &read_json("[]").unwrap()).is_empty());
}

/// Covers: [UI-F-6-01] an OAuth2 member counts as an account only while it holds a token; the account is named by its key
#[test]
fn a_signed_in_oauth2_member_is_an_account_to_reconnect() {
    // Scenario: Imgur has an access token, Dropbox only a refresh token, Google is signed out
    let doc = read_json(
        r#"{"ImgurOAuth2Info":{"Token":{"access_token":"a","refresh_token":""}},
            "DropboxOAuth2Info":{"Token":{"access_token":"","refresh_token":"r"}},
            "GoogleDriveOAuth2Info":{"Token":{"access_token":"","refresh_token":""}}}"#,
    )
    .unwrap();
    assert_eq!(
        oauth_accounts("UploadersConfig", &doc),
        ["ImgurOAuth2Info", "DropboxOAuth2Info"]
    );
}

/// Covers: [UI-F-6-01] a drive path and a UNC share are Windows paths; a slash path and a bare name are not
#[test]
fn windows_paths_are_told_from_the_others() {
    // Windows paths first, then the paths that are not
    for yes in [r"C:\Users\a", "d:/x", r"\\server\share"] {
        assert!(looks_like_windows_path(yes), "{yes}");
    }
    // Each of these is a plain path or no path at all
    for no in ["/home/a", "C:", "C:x", "ShareX/%y/%mo", ""] {
        assert!(!looks_like_windows_path(no), "{no}");
    }
}
