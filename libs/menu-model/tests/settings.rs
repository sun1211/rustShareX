//! The settings a menu entry writes and the part of the application document the menus may read (F-UI-06, F-UI-08,
//! F-UI-12). Ported from: `$TS apps/desktop/test/tray.test.ts` ("menu actions", "menu context from settings"). The
//! gating of the upload entries is proven on the real menus by the `shell_main_window` and `shell_tray_menu` suites.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::jobs::JobKind;
use sx_menu_model::{CatalogEntry, DestinationKind, MenuAction, ToolId, pick_menu_settings, setting_writes};

/// The catalog of two text uploaders.
fn catalog() -> Vec<CatalogEntry> {
    ["Pastebin", "Gist"]
        .into_iter()
        .map(|name| CatalogEntry {
            kind: DestinationKind::Text,
            name: name.to_owned(),
            label: name.to_owned(),
        })
        .collect()
}

/// The value of the only write an action makes.
fn only_write(action: &MenuAction, settings: &serde_json::Value) -> (String, serde_json::Value) {
    let writes = setting_writes(action, settings, &catalog());
    assert_eq!(writes.len(), 1, "{writes:?}");
    (writes[0].path.clone(), writes[0].value.clone())
}

/// Covers: [F-UI-06] a flag toggle writes the flipped flag string in bit order; the last flag off reads `None`
#[test]
fn toggling_a_flag_writes_the_flipped_flag_string_in_bit_order() {
    let settings = json!({ "DefaultTaskSettings": { "AfterCaptureJob": "SaveImageToFile" } });
    let pin = MenuAction::ToggleAfterCapture {
        task: AfterCaptureTasks::PIN_TO_SCREEN,
    };
    // Ticking adds the flag; bit order puts PinToScreen before SaveImageToFile
    let (path, value) = only_write(&pin, &settings);
    assert_eq!(path, "DefaultTaskSettings.AfterCaptureJob");
    assert_eq!(value, json!("PinToScreen, SaveImageToFile"));
    // Unticking the only flag leaves the original's `None`
    let save = MenuAction::ToggleAfterCapture {
        task: AfterCaptureTasks::SAVE_IMAGE_TO_FILE,
    };
    assert_eq!(only_write(&save, &settings).1, json!("None"));
    // The after-upload flags follow the same rule on their own member
    let open = MenuAction::ToggleAfterUpload {
        task: AfterUploadTasks::OPEN_URL,
    };
    assert_eq!(
        only_write(&open, &json!({})),
        ("DefaultTaskSettings.AfterUploadJob".to_owned(), json!("OpenURL"))
    );
}

/// Covers: [F-UI-06][RF-10] a destination of the catalog is stored; an unknown name or category writes nothing
#[test]
fn a_destination_of_the_catalog_is_stored_and_an_unknown_one_is_ignored() {
    let settings = json!({ "DefaultTaskSettings": { "TextDestination": "Pastebin" } });
    let choose = |category: &str, id: &str| MenuAction::Destination {
        category: category.to_owned(),
        id: id.to_owned(),
    };
    assert_eq!(
        only_write(&choose("text", "Gist"), &settings),
        ("DefaultTaskSettings.TextDestination".to_owned(), json!("Gist"))
    );
    // A name the catalog lacks, or a category nobody has, changes nothing
    assert!(setting_writes(&choose("text", "NoSuchHost"), &settings, &catalog()).is_empty());
    assert!(setting_writes(&choose("nope", "Gist"), &settings, &catalog()).is_empty());
}

/// Covers: [F-UI-08] the cursor shows by default so the first toggle hides it; hiding a tool adds its original id
#[test]
fn the_cursor_toggle_starts_from_shown_and_tool_visibility_edits_the_hidden_list() {
    // No stored value means shown, so the toggle writes false first and true next
    assert_eq!(
        only_write(&MenuAction::ToggleShowCursor, &json!({})).1,
        json!(false)
    );
    let hidden = json!({ "DefaultTaskSettings": { "CaptureSettings": { "ShowCursor": false } } });
    assert_eq!(only_write(&MenuAction::ToggleShowCursor, &hidden).1, json!(true));
    // Hiding the Ruler stores the original's id; showing it again removes it
    let ruler = ToolId::Job(JobKind::Ruler);
    let hide = MenuAction::SetToolVisible {
        tool: ruler,
        visible: false,
    };
    assert_eq!(only_write(&hide, &json!({})).1, json!(["MainMenuBuilder_Ruler"]));
    let show = MenuAction::SetToolVisible {
        tool: ruler,
        visible: true,
    };
    assert_eq!(
        only_write(&show, &json!({ "HiddenTools": ["MainMenuBuilder_Ruler"] })).1,
        json!([])
    );
}

/// Covers: [F-UI-12] only the menu members reach the shared view; no path, program or secret member is copied
#[test]
fn the_shared_view_copies_only_the_menu_members() {
    let application = json!({
        "DisableUpload": true, "CustomScreenshotsPath": "/home/x", "ProxySettings": { "Password": "s" },
        "DefaultTaskSettings": {
            "AfterCaptureJob": "SaveImageToFile", "ExternalPrograms": [{ "Path": "/bin/x" }],
            "CaptureSettings": { "ShowCursor": false, "ScreenshotDelay": 1.0, "ScreenRecordFFmpegOptions": {} },
            "ImageSettings": { "ImageEffectPresets": [{ "Name": "A", "Effects": [1, 2] }], "SelectedImageEffectPreset": 0 }
        }
    });
    let view = pick_menu_settings(&application);
    // The switch is copied, the path and the proxy are not
    assert_eq!(view["DisableUpload"], true);
    assert!(view.get("CustomScreenshotsPath").is_none() && view.get("ProxySettings").is_none());
    // Of the default task settings only the flags, destinations, two capture options and the preset names remain
    let defaults = &view["DefaultTaskSettings"];
    assert!(defaults.get("ExternalPrograms").is_none());
    assert_eq!(
        defaults["CaptureSettings"],
        json!({ "ShowCursor": false, "ScreenshotDelay": 1.0 })
    );
    assert_eq!(
        defaults["ImageSettings"]["ImageEffectPresets"],
        json!([{ "Name": "A" }])
    );
}
