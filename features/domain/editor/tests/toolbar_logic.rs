//! The main toolbar, file menu and bottom bar. Ported from `$TS packages/ui-dom/test/editor-toolbars.test.tsx`
//! ("main toolbar" and "bottom bar").
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sx_annotations::pt;
use sx_editor_core::{
    EditorCore, EditorTool, ImageEditorOptions, PointerInput, ToolbarItemOptions, create_toolbar_from_options,
};
use sx_feature_editor::toolbar::{
    BarKind, FileCommand, FileEntry, ToolbarEntry, bottom_bar, file_command, file_menu_entries,
    toolbar_entries, zoom_options,
};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_raster::RgbaImage;

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
        .unwrap();
    i18n
}

fn core() -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(RgbaImage::new(200, 100, vec![255; 200 * 100 * 4]).unwrap());
    core
}

/// Ids of the buttons in order.
fn ids(core: &EditorCore, mac: bool) -> Vec<String> {
    toolbar_entries(core, false, false, mac, &i18n())
        .iter()
        .filter_map(|e| match e {
            ToolbarEntry::Button(b) => Some(b.id.clone()),
            ToolbarEntry::Separator => None,
        })
        .collect()
}

fn button(core: &EditorCore, id: &str, mac: bool) -> sx_feature_editor::toolbar::ToolbarButton {
    toolbar_entries(core, false, false, mac, &i18n())
        .into_iter()
        .find_map(|e| match e {
            ToolbarEntry::Button(b) if b.id == id => Some(b),
            ToolbarEntry::Button(_) | ToolbarEntry::Separator => None,
        })
        .unwrap()
}

/// Covers: [F-ED-05][F-ED-06][S-ED-01] items in order with group separators, the active tool is pressed, tooltips carry hotkeys
#[test]
fn lists_items_in_order_with_separators_and_tooltips() {
    let mut core = core();
    let all = ids(&core, false);
    assert_eq!(
        all[..5],
        ["tb-File", "tb-Select", "tb-Rectangle", "tb-Ellipse", "tb-Line"]
    );
    // Every group's first item and the history buttons exist
    for id in [
        "tb-Crop",
        "tb-CutOut",
        "tb-Background",
        "tb-ImageEffects",
        "tb-undo",
        "tb-redo",
        "tb-delete",
        "tb-delete-all",
    ] {
        assert!(all.iter().any(|a| a == id), "{id}");
    }
    assert_eq!(button(&core, "tb-Rectangle", false).tooltip, "Rectangle (R)");
    core.set_active_tool(EditorTool::Rectangle);
    assert!(button(&core, "tb-Rectangle", false).pressed);
    assert!(!button(&core, "tb-Select", false).pressed);
    // Dividers: Select, Crop and the undo group begin a group
    let separators = toolbar_entries(&core, false, false, false, &i18n())
        .iter()
        .filter(|e| matches!(e, ToolbarEntry::Separator))
        .count();
    assert!(separators >= 3, "{separators}");
    // Background and Image effects reflect their panels
    let entries = toolbar_entries(&core, true, true, false, &i18n());
    let pressed = |id: &str| {
        entries
            .iter()
            .any(|e| matches!(e, ToolbarEntry::Button(b) if b.id == id && b.pressed))
    };
    assert!(pressed("tb-Background") && pressed("tb-ImageEffects"));
    // Tooltips of the history buttons, per platform
    assert_eq!(button(&core, "tb-undo", false).tooltip, "Undo (Ctrl+Z)");
    assert_eq!(button(&core, "tb-redo", false).tooltip, "Redo (Ctrl+Y)");
    assert_eq!(button(&core, "tb-redo", true).tooltip, "Redo (⇧⌘Z)");
    assert_eq!(
        button(&core, "tb-delete-all", false).tooltip,
        "Delete all (Shift+Delete)"
    );
}

/// Covers: [F-ED-05][S-ED-01] hidden items are not drawn; undo, redo, delete and delete all follow the editor state
#[test]
fn hidden_items_and_enabled_states() {
    let mut core = core();
    // Rectangle hidden by its stored setting
    core.set_toolbar(create_toolbar_from_options(Some(&[ToolbarItemOptions {
        id: "Rectangle".to_owned(),
        begin_group: None,
        is_visible: false,
        hotkey: "R".to_owned(),
    }])));
    // Hidden means not drawn
    assert!(!ids(&core, false).contains(&"tb-Rectangle".to_owned()));
    // The four states in order: undo, redo, delete, delete all
    let enabled = |core: &EditorCore| {
        ["tb-undo", "tb-redo", "tb-delete", "tb-delete-all"].map(|id| button(core, id, false).enabled)
    };
    assert_eq!(enabled(&core), [false, false, false, false]);
    // Draw one ellipse: undo, delete and delete all turn on
    core.set_active_tool(EditorTool::Ellipse);
    core.pointer_down(&PointerInput::at(pt(10.0, 10.0)));
    core.pointer_move(&PointerInput::at(pt(90.0, 90.0)));
    core.pointer_up(&PointerInput::at(pt(90.0, 90.0)));
    assert_eq!(enabled(&core), [true, false, true, true]);
    core.undo();
    assert_eq!(enabled(&core), [false, true, false, false]);
}

/// Covers: [F-ED-05][S-ED-01] the File menu lists New, Open, Save, Save as and Exit; recent files add a submenu; each entry maps to a command
#[test]
fn file_menu_entries_and_commands() {
    // No recent files: no submenu
    let none = file_menu_entries(&[]);
    assert!(
        !none
            .iter()
            .any(|e| matches!(e, FileEntry::Submenu { id, .. } if *id == "file-recent"))
    );
    let ids: Vec<&str> = none.iter().map(FileEntry::id).collect();
    assert_eq!(
        ids,
        [
            "file-new",
            "file-open",
            "file-sep-1",
            "file-save",
            "file-save-as",
            "file-sep-2",
            "file-exit"
        ]
    );
    // One recent file adds the submenu with a literal path item
    let recent = vec!["/a/one.png".to_owned()];
    let with = file_menu_entries(&recent);
    // The submenu sits after Open
    let FileEntry::Submenu { items, .. } = &with[2] else {
        panic!("submenu expected")
    };
    assert_eq!(items[0].id(), "file-recent:0");
    // Every id maps to its command
    for (id, want) in [
        ("file-new", FileCommand::New),
        ("file-open", FileCommand::Open),
        ("file-save", FileCommand::Save),
        ("file-save-as", FileCommand::SaveAs),
        ("file-exit", FileCommand::Exit),
        ("file-recent:0", FileCommand::OpenRecent("/a/one.png".to_owned())),
    ] {
        assert_eq!(file_command(id, &recent), Some(want), "{id}");
    }
    assert_eq!(file_command("file-recent:9", &recent), None);
    assert_eq!(file_command("nope", &recent), None);
}

/// Covers: [F-ED-05][S-ED-01] zoom options list the percents and Zoom to Fit; an in-between zoom is added
#[test]
fn zoom_option_list() {
    let labels: Vec<String> = zoom_options(1.0, "Zoom to Fit")
        .into_iter()
        .map(|o| o.label)
        .collect();
    assert_eq!(
        labels,
        [
            "25%",
            "50%",
            "75%",
            "100%",
            "125%",
            "150%",
            "200%",
            "300%",
            "400%",
            "Zoom to Fit"
        ]
    );
    assert!(zoom_options(0.63, "Fit").iter().any(|o| o.value == "63"));
}

/// Covers: [F-ED-05][S-ED-01] standalone shows the action group (print and upload need the host); task mode shows Cancel and Continue
#[test]
fn bottom_bar_modes() {
    let standalone = bottom_bar(1.0, false, false, false, false, false, &i18n());
    let kinds: Vec<BarKind> = standalone.buttons.iter().map(|b| b.kind).collect();
    assert_eq!(
        kinds,
        [
            BarKind::Copy,
            BarKind::Save,
            BarKind::SaveAs,
            BarKind::Pin,
            BarKind::Print,
            BarKind::Upload
        ]
    );
    let by = |kind| standalone.buttons.iter().find(|b| b.kind == kind).unwrap();
    assert_eq!(
        by(BarKind::Copy).tooltip,
        "Copy image to clipboard (Ctrl+Shift+C)"
    );
    assert_eq!(by(BarKind::Save).tooltip, "Save image (Ctrl+S)");
    assert_eq!(by(BarKind::SaveAs).tooltip, "Save image as… (Ctrl+Shift+S)");
    assert_eq!(by(BarKind::Pin).tooltip, "Pin image to screen (Ctrl+P)");
    assert!(!by(BarKind::Print).enabled && !by(BarKind::Upload).enabled);
    // A host that supplies them enables both
    let hosted = bottom_bar(1.0, false, false, false, true, true, &i18n());
    assert!(
        hosted
            .buttons
            .iter()
            .filter(|b| matches!(b.kind, BarKind::Print | BarKind::Upload))
            .all(|b| b.enabled)
    );
    // Task mode: Cancel and Continue only
    let task = bottom_bar(1.0, true, true, false, false, false, &i18n());
    let kinds: Vec<BarKind> = task.buttons.iter().map(|b| b.kind).collect();
    assert_eq!(kinds, [BarKind::Cancel, BarKind::Continue]);
    assert_eq!(task.buttons[1].tooltip, "Run after capture tasks (Enter)");
    let plain = bottom_bar(1.0, true, false, false, false, false, &i18n());
    assert_eq!(plain.buttons[1].tooltip, "Continue (Enter)");
    assert_eq!(standalone.zoom_value, "100");
}
