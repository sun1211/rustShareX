//! The settings a menu entry writes and the part of the application document the menus may read (F-UI-06, F-UI-08,
//! F-UI-12). Ported from: `$TS apps/desktop/test/tray.test.ts` ("menu actions", "menu context from settings"). The
//! gating of the upload entries is proven on the real menus by the `shell_main_window` and `shell_tray_menu` suites.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::jobs::JobKind;
use sx_menu_model::{
    CatalogEntry, DestinationKind, MenuAction, MenuContext, Platform, ToolId, apply_settings,
    build_tray_menu, destination_in_use, pick_menu_settings, setting_writes,
};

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

/// Covers: [F-UI-06] owner review 2026-12-28 #11: "File uploader" is no host of its own, so the host that gets the uploads is the file
/// destination of images or of text
#[test]
fn the_host_behind_file_uploader_is_the_file_destination_of_its_kind() {
    let application = json!({ "DefaultTaskSettings": {
        "ImageFileDestination": "Box", "TextFileDestination": "Mega", "FileDestination": "OwnCloud"
    } });
    // The menus read the copied members only, so the two must be among them
    let settings = pick_menu_settings(&application);
    assert_eq!(destination_in_use(&settings, "image", "FileUploader"), "file:Box");
    assert_eq!(destination_in_use(&settings, "text", "FileUploader"), "file:Mega");
    // Every other choice is the host itself
    assert_eq!(destination_in_use(&settings, "image", "Imgur"), "image:Imgur");
    // Without a stored name it is the original's default
    assert_eq!(
        destination_in_use(&json!({}), "image", "FileUploader"),
        "file:Dropbox"
    );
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

/// Covers: [FS-16-04] the task order switch reaches the shared view, so the main window can order its tiles by it
#[test]
fn the_shared_view_carries_the_task_order_switch() {
    // On and off are both copied as they are; a document without the member leaves it out
    assert_eq!(
        pick_menu_settings(&json!({ "ShowMostRecentTaskFirst": true }))["ShowMostRecentTaskFirst"],
        true
    );
    assert_eq!(
        pick_menu_settings(&json!({ "ShowMostRecentTaskFirst": false }))["ShowMostRecentTaskFirst"],
        false
    );
    assert!(
        pick_menu_settings(&json!({}))
            .get("ShowMostRecentTaskFirst")
            .is_none()
    );
}

/// The ids of the top-level rows of the tray menu the settings give.
fn tray_ids(settings: &serde_json::Value, recent: &[&str]) -> Vec<String> {
    let mut ctx = MenuContext::new(Platform::Macos, sx_menu_model::Capabilities::default());
    apply_settings(&mut ctx, settings, &[]);
    ctx.recent = recent.iter().map(|s| (*s).to_owned()).collect();
    build_tray_menu(&ctx).iter().map(|n| n.id().to_owned()).collect()
}

/// Covers: [S-SHELL-04][FS-19-01] Recent items is a tray row when RecentTasksShowInTrayMenu is on (the default), disabled while the list is empty, and gone when the setting is off
#[test]
fn recent_items_follow_the_tray_setting_and_are_disabled_while_empty() {
    // 1. Absent setting: the original shows the submenu (default true), between Image history and Actions toolbar
    let ids = tray_ids(&json!({}), &[]);
    let at = ids
        .iter()
        .position(|i| i == "recent")
        .expect("a Recent items row");
    assert_eq!(ids[at + 1], "actions-toolbar");
    // 2. Explicitly on, with one task: the submenu lists it with Copy and Open
    let mut ctx = MenuContext::new(Platform::Macos, sx_menu_model::Capabilities::default());
    apply_settings(&mut ctx, &json!({ "RecentTasksShowInTrayMenu": true }), &[]);
    ctx.recent = vec!["a.png".to_owned()];
    let tree = build_tray_menu(&ctx);
    let recent = tree.iter().find(|n| n.id() == "recent").expect("Recent items");
    // Recent items must be a submenu, not an item
    let sx_menu_model::MenuNode::Submenu(recent) = recent else {
        panic!("a submenu")
    };
    assert!(!recent.disabled);
    assert_eq!(recent.items.len(), 1);
    // 3. Off: no row at all
    assert!(
        !tray_ids(&json!({ "RecentTasksShowInTrayMenu": false }), &["a.png"]).contains(&"recent".to_owned())
    );
}

/// Covers: [F-UI-08] with no stored capture options the menus show the original's defaults: the cursor shown and no delay; stored values win
#[test]
fn the_capture_options_default_to_cursor_shown_and_no_delay_and_stored_values_win() {
    // 1. An empty document: Show cursor is checked and Delay is 0 s
    let mut empty = MenuContext::new(Platform::Macos, sx_menu_model::Capabilities::default());
    apply_settings(&mut empty, &json!({}), &[]);
    assert_eq!(
        (empty.show_cursor, empty.screenshot_delay),
        (Some(true), Some(0.0))
    );
    // 2. Stored values: the cursor hidden and a delay of 3 s
    let stored = json!({ "DefaultTaskSettings": { "CaptureSettings": { "ShowCursor": false, "ScreenshotDelay": 3.0 } } });
    let mut set = MenuContext::new(Platform::Macos, sx_menu_model::Capabilities::default());
    apply_settings(&mut set, &stored, &[]);
    assert_eq!((set.show_cursor, set.screenshot_delay), (Some(false), Some(3.0)));
}

/// Whether the Capture submenu of the tray menu the application document gives is marked to open by itself.
fn capture_expanded(application: &serde_json::Value) -> bool {
    let mut ctx = MenuContext::new(Platform::Macos, sx_menu_model::Capabilities::default());
    // The host hands the menus only the picked members, so the flag has to survive the pick
    apply_settings(&mut ctx, &pick_menu_settings(application), &[]);
    let tree = build_tray_menu(&ctx);
    let capture = tree.iter().find(|n| n.id() == "capture").expect("a Capture row");
    // The Capture row must be a submenu
    let sx_menu_model::MenuNode::Submenu(capture) = capture else {
        panic!("a submenu")
    };
    capture.expanded
}

/// Covers: [F-UI-02][S-SET-01] the Capture submenu opens by itself exactly when TrayAutoExpandCaptureMenu is on
/// Ported: `$TS` `tray.test.ts` "menu context from settings" (`trayAutoExpandCaptureMenu: true` gives `ctx.autoExpandCapture`)
/// and `app-menu.test.ts` ("auto-expand follows the setting"). The schema default is off.
#[test]
fn the_capture_submenu_follows_the_tray_auto_expand_setting() {
    // One row per document: the text the settings hold and what the menu does
    for (document, expected) in [
        (json!({ "TrayAutoExpandCaptureMenu": true }), true),
        (json!({ "TrayAutoExpandCaptureMenu": false }), false),
        // Edge cases: absent and wrongly typed values are the default
        (json!({}), false),
        (json!({ "TrayAutoExpandCaptureMenu": "yes" }), false),
    ] {
        assert_eq!(capture_expanded(&document), expected, "{document}");
    }
}

/// Covers: [F-TASK-27] the shared view carries the Actions list as labels only: the name, else the file name of the path; the
/// programs, folders and arguments stay out
/// Ported: $TS task-actions-service.ts `p.name ?? p.path ?? ""` (the path is cut to its file name so no folder is shared)
#[test]
fn the_shared_view_carries_the_actions_as_labels_without_paths_or_arguments() {
    let application = json!({
        "DefaultTaskSettings": { "ExternalPrograms": [
            { "Name": "Open in Gimp", "Path": "/Users/me/bin/gimp", "Args": "\"%input\"" },
            { "Path": "C:\\Tools\\Paint.exe" },
            { "Name": "", "Path": "/x/y" },
            { "Path": "/usr/bin/open" },
            {}
        ] }
    });
    let defaults = pick_menu_settings(&application)["DefaultTaskSettings"].clone();
    // 1. A name wins (even an empty one), without it the file name of the path (either separator), without both nothing
    assert_eq!(
        defaults["ExternalProgramNames"],
        json!(["Open in Gimp", "Paint.exe", "", "open", ""])
    );
    // 2. The programs themselves are not in the view
    assert!(defaults.get("ExternalPrograms").is_none());
    // 3. No list in the document, no labels in the view
    assert!(
        pick_menu_settings(&json!({ "DefaultTaskSettings": {} }))["DefaultTaskSettings"]
            .get("ExternalProgramNames")
            .is_none()
    );
}
