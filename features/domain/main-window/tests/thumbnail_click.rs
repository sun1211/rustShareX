//! The action a click or a double click on a thumbnail runs, per `ThumbnailClickAction` (flow 16 section 2, FS-16-04).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sx_feature_main_window::ui::events::thumbnail_action;

/// The action of a click (`double` false) or double click on a tile when the setting is `name`.
fn action(name: &str, double: bool) -> Option<&'static str> {
    thumbnail_action(Some(&json!({ "ThumbnailClickAction": name })), double)
}

/// Covers: [FS-16-04][FS-19-07]
/// Ports: flow 16 section 2, "Default (opens on a click ...), Select (only selects; a double click opens the file ...), open image viewer, open file, open folder, open URL, edit image"
#[test]
fn each_thumbnail_click_action_maps_to_its_task_action_and_default_opens_on_a_double_click() {
    // Default: a click opens the viewer on the shown pictures (any other file with the system), a double click adds nothing
    // (original `MainWindow.axaml.cs:1445-1462` and `:1423-1432`, `$TS` `task-actions-service.ts:162-166` and `:188`)
    assert_eq!(
        (action("Default", false), action("Default", true)),
        (Some("thumbnail-default"), None)
    );
    // Select only selects on a click and opens the file on a double click (original `MainWindow.axaml.cs:1423-1432`
    // `OnThumbnailDoubleTapped`, `$TS` `task-actions-service.ts:188`)
    assert_eq!(
        (action("Select", false), action("Select", true)),
        (None, Some("open-file"))
    );
    // Every other member is the action of a click, and a double click adds nothing
    // OpenImageViewer opens the viewer on that one picture, not the file with the system (original
    // `MainWindow.axaml.cs:1463-1468`, `$TS` `task-actions-service.ts:172-175`)
    assert_eq!(
        (action("OpenImageViewer", false), action("OpenImageViewer", true)),
        (Some("view-image"), None)
    );
    assert_eq!(
        (action("OpenFile", false), action("OpenFile", true)),
        (Some("open-file"), None)
    );
    assert_eq!(
        (action("OpenFolder", false), action("OpenFolder", true)),
        (Some("open-folder"), None)
    );
    assert_eq!(
        (action("OpenURL", false), action("OpenURL", true)),
        (Some("open-result-url"), None)
    );
    assert_eq!(
        (action("EditImage", false), action("EditImage", true)),
        (Some("edit-image"), None)
    );
}

/// Covers: [FS-16-04]
/// Ports: the setting's default is `Default`; the document may use either casing of the key
#[test]
fn a_missing_setting_means_default_and_the_key_reads_in_either_casing() {
    // No document, an empty one and an unknown value: Default, which opens on a click only, so no double-click action
    // (`$TS` `task-actions-service.ts:188` compares with `Select` only), and nothing for a click
    assert_eq!(thumbnail_action(None, true), None);
    assert_eq!(thumbnail_action(Some(&json!({})), true), None);
    assert_eq!(action("NoSuchAction", false), None);
    // The lower-case-first key of the `$TS` document reads the same
    assert_eq!(
        thumbnail_action(Some(&json!({ "thumbnailClickAction": "OpenFolder" })), false),
        Some("open-folder")
    );
}
