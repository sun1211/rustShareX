//! Settings through the whole catalog: first load, a debounced save to disk, and the same values after a restart.

use crate::common::{app_on, platform, restarted, shots};
use serde_json::json;
use std::path::Path;
use std::time::Duration;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_platform::fs::FileSystem;

const FILE: &str = "/test/ShareX/ApplicationConfig.json";

/// Covers: [FS-01-01]
#[test]
fn a_changed_setting_reaches_the_disk_after_the_debounce() {
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    let loaded = app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    // A fresh profile is a first run
    assert_eq!(loaded.output["firstRun"], true);
    app.k
        .dispatch_as(
            Origin::Ui,
            "settings.set",
            json!({ "section": "application", "path": "ShowTray", "value": false }),
        )
        .unwrap();
    // Nothing is written before the debounce elapses
    app.k.advance(Duration::from_millis(100)).unwrap();
    assert!(!fakes.fs.exists(Path::new(FILE)));
    // After 500 ms the file holds the new value
    app.k.advance(Duration::from_millis(500)).unwrap();
    let text = String::from_utf8(fakes.fs.read(Path::new(FILE)).unwrap()).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["ShowTray"], false, "{text}");
}

/// Covers: [FS-01-01]
#[test]
fn the_saved_value_is_there_after_a_restart() {
    let (p, _fakes) = platform();
    let mut app = app_on(p.clone(), shots(F::SAVE_IMAGE_TO_FILE));
    app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    app.k
        .dispatch_as(
            Origin::Ui,
            "settings.set",
            json!({ "section": "application", "path": "ShowTray", "value": false }),
        )
        .unwrap();
    app.k.advance(Duration::from_millis(600)).unwrap();
    // A second kernel on the same disk reads what the first one wrote
    let mut again = app_on(restarted(&p), shots(F::SAVE_IMAGE_TO_FILE));
    let loaded = again
        .k
        .dispatch_as(Origin::Ui, "settings.load", json!({}))
        .unwrap();
    assert_eq!(loaded.output["firstRun"], false);
    // Saving again writes what the second kernel loaded: the stored value, not the default
    again
        .k
        .dispatch_as(Origin::Ui, "settings.save", json!({ "kind": "application" }))
        .unwrap();
    again.k.settle().unwrap();
    let text = String::from_utf8(again.k.platform().fs.read(Path::new(FILE)).unwrap()).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["ShowTray"], false, "{text}");
}
