//! The workflow list and the settings documents stay one thing: loading fills the list from `HotkeysConfig`, an edit of
//! the list is written back to it and saved, and a changed default reaches the workflows (B-17).

use crate::common::{app_on, platform, shots};
use serde_json::json;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_settings::SettingsDocs;
use sx_feature_workflows::WorkflowsState;

/// How many workflows the `HotkeysConfig` holds.
fn stored(app: &crate::common::App) -> usize {
    let docs = app.k.view().get::<SettingsDocs>().unwrap().clone();
    docs.hotkeys
        .as_object()
        .and_then(|o| o.get("Hotkeys"))
        .and_then(|v| v.as_array())
        .map_or(0, <[_]>::len)
}

/// Covers: [F-HK-09][S-SET-03] the loaded settings fill the workflow list
#[test]
fn loading_the_settings_fills_the_workflow_list() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    app.k.settle().unwrap();
    let count = app.k.view().get::<WorkflowsState>().unwrap().count;
    // The first run stores the default workflows, and the list shows them
    assert_eq!(count, stored(&app));
    assert!(count > 0, "the default workflows were not loaded");
}

/// Covers: [F-HK-09][S-SET-03] an edit of the list is written to the hotkeys document and saved
#[test]
fn a_workflow_edit_is_written_back_to_the_hotkeys_document() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    app.k.settle().unwrap();
    let before = stored(&app);
    app.k
        .dispatch_as(Origin::Ui, "workflows.add", json!({ "job": "OCR" }))
        .unwrap();
    app.k.settle().unwrap();
    // The document follows the list
    assert_eq!(stored(&app), before + 1);
}

/// Covers: [S-SET-02] a changed default task setting reaches the workflows
#[test]
fn a_changed_default_reaches_the_workflows() {
    // Load the documents first
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    app.k.settle().unwrap();
    // Then change one default
    app.k
        .dispatch_as(
            Origin::Ui,
            "settings.set",
            json!({ "section": "application", "path": "DefaultTaskSettings.Description", "value": "mine" }),
        )
        .unwrap();
    app.k.settle().unwrap();
    let defaults = app.k.view().get::<WorkflowsState>().unwrap().defaults.clone();
    assert_eq!(
        defaults
            .as_object()
            .and_then(|o| o.get("Description"))
            .and_then(|v| v.as_str()),
        Some("mine")
    );
}
