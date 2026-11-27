//! The upload feature edits the settings feature's uploaders document: edits persist and `settings.*` sees them, and
//! the other way round.

use crate::common::{app_on, platform, shots};
use serde_json::json;
use std::path::Path;
use std::time::Duration;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_platform::fs::FileSystem;

const FILE: &str = "/test/ShareX/UploadersConfig.json";

/// Covers: [F-CU-12][S-DEST-01]
#[test]
fn an_upload_edit_reaches_the_uploaders_file_through_the_settings_save() {
    // Criterion: a field set on the upload page is written to UploadersConfig.json by the settings debounce
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    app.k
        .dispatch_as(
            Origin::Ui,
            "upload.config.set",
            json!({ "path": "EmailSmtpServer", "value": "mail.example.test" }),
        )
        .unwrap();
    // Nothing is written before the debounce elapses
    app.k.advance(Duration::from_millis(100)).unwrap();
    assert!(!fakes.fs.exists(Path::new(FILE)));
    app.k.advance(Duration::from_millis(600)).unwrap();
    let text = String::from_utf8(fakes.fs.read(Path::new(FILE)).unwrap()).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["EmailSmtpServer"], "mail.example.test", "{text}");
}

/// Covers: [F-CU-12][S-DEST-01]
#[test]
fn a_settings_edit_is_what_the_upload_page_shows() {
    // Criterion: settings.set on the uploaders section is visible to upload.config.view
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    app.k
        .dispatch_as(
            Origin::Ui,
            "settings.set",
            json!({ "section": "uploaders", "path": "EmailSmtpServer", "value": "smtp.other.test" }),
        )
        .unwrap();
    let view = app
        .k
        .dispatch_as(Origin::Ui, "upload.config.view", json!({}))
        .unwrap()
        .output;
    assert!(view.to_string().contains("smtp.other.test"), "{view}");
}

/// Covers: [F-CU-12][S-DEST-01]
#[test]
fn a_custom_uploader_created_on_the_page_survives_in_the_settings_document() {
    // Criterion: the custom library edit lands in the same document the settings feature saves
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    app.k
        .dispatch_as(Origin::Ui, "upload.custom.create", json!({}))
        .unwrap();
    app.k.advance(Duration::from_millis(600)).unwrap();
    let text = String::from_utf8(fakes.fs.read(Path::new(FILE)).unwrap()).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        doc["CustomUploadersList"].as_array().map(Vec::len),
        Some(1),
        "{text}"
    );
}
